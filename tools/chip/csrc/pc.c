/* SPDX-License-Identifier: GPL-3.0-only */
/* What app/csrc/gfx.c, citro3d and the greater part of libctru's picture code find under them on this PC: the two memories of the
 * chip at the addresses of the console, the queue of orders, and the screens. The rest of both libraries is their own code.
 * What the chip is asked to do goes to src/lib.rs, which looks at it. */
#include <3ds.h>
#include <citro3d.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>

/* On the Rust side */
void chip_order(const u32 *words);
void chip_shown(u32 screen, u32 left, u32 right, u32 stride, u32 mode);
void chip_wrong(const char *what);

/* Fail one allocation inside shaderProgram.c, including the ones whose failure does not reach its caller. */
static int fail_shader;
void *chip_shader_alloc(size_t size) { return fail_shader && --fail_shader == 0 ? NULL : malloc(size); }
void chip_fail_shader(int n) { fail_shader = n; }

/* ---------------------------------------------------------------- memory */

/* As much as our own heap leaves to the chip on both consoles, where a kernel of today puts it */
u32 __ctru_linear_heap = OS_FCRAM_VADDR, __ctru_linear_heap_size = 31168 << 10;
typedef struct { u32 at, size, live; } Piece;
enum { MOST = 8192 };
static struct { u32 from, size; Piece p[MOST]; int n; bool open; } linear, vram[2];

static void open_memory(void)
{
    if (linear.open) return;
    linear.from = __ctru_linear_heap; linear.size = __ctru_linear_heap_size;
    for (int i = 0; i < 2; i++) { vram[i].size = OS_VRAM_SIZE / 2; vram[i].from = OS_VRAM_VADDR + i * OS_VRAM_SIZE / 2; vram[i].open = true; }
    linear.open = true;
    const struct { u32 at, size; } m[] = {{linear.from, linear.size}, {OS_VRAM_VADDR, OS_VRAM_SIZE}, {OS_SHAREDCFG_VADDR, 4096}};
    for (int i = 0; i < 3; i++) {
        void *at = (void *)(uintptr_t)m[i].at;
        if (mmap(at, m[i].size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0) != at) { perror("memory of the chip"); abort(); }
    }
    *(float *)&OS_SharedConfig->slider_3d = 1;          /* the diagnosis app looks for itself */
}
static u32 take(void *pool, size_t size)
{
    __typeof__(linear) *m = pool;
    u32 want = (size + 127) & ~127u, at = m->from;
    int i = 0;
    if (size == 0 || m->n == MOST) return 0;
    for (; i < m->n && m->p[i].at - at < want; i++) at = m->p[i].at + ((m->p[i].size + 127) & ~127u);
    if (i == m->n && m->from + m->size - at < want) return 0;
    memmove(&m->p[i + 1], &m->p[i], (m->n - i) * sizeof *m->p);
    m->p[i] = (Piece){at, size, 1};
    m->n++;
    return at;
}
static void give(void *pool, void *p)
{
    __typeof__(linear) *m = pool;
    for (int i = 0; i < m->n; i++) if (m->p[i].at == (u32)(uintptr_t)p) {
        memset(p, 0xEE, m->p[i].size);                  /* whoever still reads it, sees it */
        m->n--;
        memmove(&m->p[i], &m->p[i + 1], (m->n - i) * sizeof *m->p);
        return;
    }
    if (p) chip_wrong("memory given back that was not taken");
}
/* How many bytes from this place on belong to the same piece of memory; 0 if it belongs to nobody */
u32 chip_piece(u32 at)
{
    __typeof__(linear) *all[3] = {&linear, (void *)&vram[0], (void *)&vram[1]};
    for (int k = 0; k < 3; k++) for (int i = 0; i < all[k]->n; i++) {
        const Piece *p = &all[k]->p[i];
        if (at >= p->at && at - p->at < p->size) return p->size - (at - p->at);
    }
    return 0;
}
void *linearAlloc(size_t size) { open_memory(); void *p = (void *)(uintptr_t)take(&linear, size); if (p) memset(p, 0xAA, size); return p; }
void *linearMemAlign(size_t size, size_t align) { if (align > 128) chip_wrong("alignment"); return linearAlloc(size); }
void linearFree(void *p) { give(&linear, p); }
u32 linearSpaceFree(void) { u32 n = linear.size; for (int i = 0; i < linear.n; i++) n -= (linear.p[i].size + 127) & ~127u; return n; }
void *vramAllocAt(size_t size, vramAllocPos pos)
{
    open_memory();
    u32 p = pos & VRAM_ALLOC_A ? take(&vram[0], size) : 0;
    if (!p && pos & VRAM_ALLOC_B) p = take(&vram[1], size);
    return (void *)(uintptr_t)p;
}
void *vramAlloc(size_t size) { return vramAllocAt(size, VRAM_ALLOC_ANY); }
void vramFree(void *p) { give((u32)(uintptr_t)p < vram[1].from ? &vram[0] : &vram[1], p); }

/* As in libctru */
u32 osConvertVirtToPhys(const void *addr)
{
    u32 v = (uintptr_t)addr;
    if ((uintptr_t)addr >> 32) { chip_wrong("an address that is none of the chip's"); return 0; }
    if (v >= OS_FCRAM_VADDR && v < OS_FCRAM_VADDR + OS_FCRAM_SIZE) return v + (OS_FCRAM_PADDR - OS_FCRAM_VADDR);
    if (v >= OS_VRAM_VADDR && v < OS_VRAM_VADDR + OS_VRAM_SIZE) return v + (OS_VRAM_PADDR - OS_VRAM_VADDR);
    return 0;
}

/* ---------------------------------------------------------------- the queue; every order is done at once */

static gxCmdQueue_s *queue; static bool active;
static const void *clean_at;
static u32 clean_bytes;
static bool whole_heap;
static void work_off(void)
{
    bool any = false;
    while (queue->curEntry < queue->numEntries) {
        const u32 *w = queue->entries[queue->curEntry++].data;
        /* C3D_FrameEnd(0) writes the linear heap back after building the list and before starting the queue. */
        if ((w[0] & 255) == 1 && !whole_heap) chip_wrong("list: linear memory was not flushed before submission");
        if ((w[0] & 255) == 4 && ((uintptr_t)clean_at != w[1] || clean_bytes < w[3]))
            chip_wrong("texture copy: source was not flushed");
        chip_order(w);
        queue->lastEntry++;
        any = true;
    }
    if (any && queue->callback) queue->callback(queue);
}
void gxCmdQueueAdd(gxCmdQueue_s *q, const gxCmdEntry_s *e)
{
    if (q->numEntries == q->maxEntries) { chip_wrong("too many orders in the queue"); return; }
    q->entries[q->numEntries++] = *e;
    if (q == queue && active) work_off();
}
void gxCmdQueueRun(gxCmdQueue_s *q) { queue = q; active = true; work_off(); }
void gxCmdQueueStop(gxCmdQueue_s *q) { (void)q; active = false; }
void gxCmdQueueClear(gxCmdQueue_s *q) { q->numEntries = q->curEntry = q->lastEntry = 0; whole_heap = false; }
/* A missing completion and a missing VBlank can be played independently. */
bool chip_busy, chip_no_vblank;
bool __wrap_gxCmdQueueWait(gxCmdQueue_s *q, s64 t);
bool __real_gxCmdQueueWait(gxCmdQueue_s *q, s64 t) { (void)q; (void)t; return !chip_busy; }
bool gxCmdQueueWait(gxCmdQueue_s *q, s64 t) { return __wrap_gxCmdQueueWait(q, t); }
void gxCmdQueueInterrupt(GSPGPU_Event e) { (void)e; chip_wrong("invented completion"); chip_busy = false; }
/* While its chip does not come back, gsp may not answer either: whoever asks it then never comes back himself. */
static void asked(const char *what) { if (chip_busy) chip_wrong(what); }
Result GSPGPU_ReadHWRegs(u32 at, u32 *to, u8 size) { (void)at; asked("a question to gsp while the chip is away"); memset(to, 0, size); return 0; }
Result gspSubmitGxCommand(const u32 c[8]) { (void)c; chip_wrong("an order beside the queue"); return 0; }

/* ---------------------------------------------------------------- screens and time */

bool chip_right = true;
static struct { ThreadFunc call; void *data; } called[GSPGPU_EVENT_MAX];
static bool pending[2];
static u64 ticks;
u64 svcGetSystemTick(void) { return ticks += 1000; }
double osTickCounterRead(const TickCounter *t) { return t->elapsed / CPU_TICKS_PER_MSEC; }
void svcBreak(UserBreakType why) { (void)why; chip_wrong("the library gives up"); abort(); }
Result gspInit(void) { open_memory(); return 0; }
void gspExit(void) {}
bool gspHasGpuRight(void) { return chip_right; }
void gspSetEventCallback(GSPGPU_Event id, ThreadFunc f, void *data, bool once) { (void)once; called[id].call = f; called[id].data = data; }
static void vblank(void) { for (int i = 0; i < 2; i++) { pending[i] = false; if (called[GSPGPU_EVENT_VBlank0 + i].call) called[GSPGPU_EVENT_VBlank0 + i].call(called[GSPGPU_EVENT_VBlank0 + i].data); } }
void gspWaitForEvent(GSPGPU_Event id, bool next) { (void)next; if (!chip_no_vblank && (id == GSPGPU_EVENT_VBlank0 || id == GSPGPU_EVENT_VBlank1)) vblank(); }
GSPGPU_Event gspWaitForAnyEvent(void) { vblank(); return GSPGPU_EVENT_VBlank0; }
bool gspIsPresentPending(unsigned screen) { return pending[screen]; }
static unsigned start_black;
unsigned chip_black_screens(void) { return start_black; }
bool gspPresentBuffer(unsigned screen, unsigned swap, const void *a, const void *b, u32 stride, u32 mode)
{
    (void)swap;
    if (start_black != 3 && screen < 2) {
        unsigned n = (screen == GFX_TOP ? 400 : 320) * stride;
        if (a && chip_piece((uintptr_t)a) >= n) {
            unsigned i = 0;
            while (i < n && ((const u8 *)a)[i] == 0) ++i;
            if (i == n) start_black |= 1u << screen;
        }
    }
    chip_shown(screen, (uintptr_t)a, (uintptr_t)b, stride, mode);
    bool was = pending[screen];
    pending[screen] = true;
    return was;
}
Result GSPGPU_SetLcdForceBlack(u8 on) { (void)on; return 0; }
Result GSPGPU_FlushDataCache(const void *at, u32 size)
{
    asked("gsp shall clean the cache while the chip is away");
    clean_at = at;
    clean_bytes = size;
    if ((uintptr_t)at == linear.from && size == linear.size) whole_heap = true;
    else if ((uintptr_t)at < linear.from || (uintptr_t)at - linear.from >= linear.size || chip_piece((uintptr_t)at) < size)
        chip_wrong("flush: outside a live linear allocation");
    return 0;
}
Result GSPGPU_InvalidateDataCache(const void *at, u32 size) { (void)at; (void)size; return 0; }
/* app/csrc/sys.c: nobody measures this program */
void sys_rests(bool begins) { (void)begins; }
/* What the kernel has written back of the pictures that the processor paints. For each screen: the one that is painted next, and the
 * one before it. Swapped twice, so that everything is as before. */
static struct { const u8 *at; u32 size; } cleaned[4];
static int cleanings;
void sys_clean(const void *p, uint32_t size) { cleaned[cleanings++ % 4] = (__typeof__(*cleaned)){p, size}; }
bool chip_cleaned(const u8 *picture, u32 size) { for (int i = 0; i < 4; i++) if (cleaned[i].at == picture && cleaned[i].size >= size) return true; return false; }
void chip_pictures(const u8 *all[4])
{
    for (int i = 0; i < 4; i++) {
        all[i] = gfxGetFramebuffer(i % 2 ? GFX_BOTTOM : GFX_TOP, GFX_LEFT, NULL, NULL);
        gfxScreenSwapBuffers(i % 2 ? GFX_BOTTOM : GFX_TOP, false);
    }
}
void aptHook(aptHookCookie *c, aptHookFn f, void *p) { (void)c; (void)f; (void)p; }
void aptUnhook(aptHookCookie *c) { (void)c; }
void svcSleepThread(s64 ns) { (void)ns; }
