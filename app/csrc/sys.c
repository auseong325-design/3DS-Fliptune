/* SPDX-License-Identifier: GPL-3.0-only */
#include <3ds.h>
#include <malloc.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "sys.h"

/* the screens are built and the lists are sorted here */
u32 __stacksize__ = 128 * 1024;

/* Who a thread is; `h` is good in every thread. `me` is NULL in the ones that libctru makes for itself. */
struct SysThread {
    Thread t;
    Handle h;
    LightEvent ready;
    void (*run)(void *);
    void *arg;
    volatile int priority;
    volatile bool lent;
    uint32_t stack, floor;
    int slot;
};
static SysThread main_thread;
static __thread SysThread *me;

#ifndef NDEBUG
#include "stack.h"
/* Each job has its own starting rank. Start order can change, especially on core 2. */
static StackMark stacks[64];
static __attribute__((noinline)) void mark_stack(SysThread *t)
{
    volatile uint32_t *p = (volatile uint32_t *)((t->floor + 7) & ~7), *here = __builtin_frame_address(0);
    mark_room(&stacks[t->slot], p, here - 32);
}
uint32_t sys_stack_left(int n) { return room_left(&stacks[n]); }
#else
#define mark_stack(t) ((void)(t))
uint32_t sys_stack_left(int n) { (void)n; return 0; }
#endif

/* ---------------------------------------------------------------- the program and the system */
static aptHookCookie apt_cookie;
static void (*tell_apt)(int);
static bool has_ptmu, is_new;

static void on_apt(APT_HookType t, void *p)
{
    (void)p;
    switch (t) {
    case APTHOOK_ONSUSPEND: tell_apt(SYS_AWAY); break;
    case APTHOOK_ONRESTORE: tell_apt(SYS_BACK); break;
    case APTHOOK_ONSLEEP:   tell_apt(SYS_ASLEEP); break;
    case APTHOOK_ONWAKEUP:  tell_apt(SYS_AWAKE); break;
    default: break;
    }
}

/* The system answers "too late" even when the call came just before the wait, or during it. The event itself knows. */
static bool waited(LightEvent *e, s64 ns) { return LightEvent_WaitTimeout(e, ns) == 0 || LightEvent_TryWait(e); }

static volatile uint32_t worked, works_since;
static volatile bool works;
uint32_t sys_worked(void) { return worked; }
uint32_t sys_worked_now(void) { return worked + (works ? (uint32_t)(svcGetSystemTick() >> 6) - works_since : 0); }
void sys_rests(bool begins)
{
    uint32_t now = svcGetSystemTick() >> 6;
    if (begins) { works = false; worked += now - works_since; }
    else { works_since = now; works = true; }
}
/* As `waited`, for the main thread. */
static bool rested(LightEvent *e, s64 ns)
{
    sys_rests(true);
    bool done = waited(e, ns);
    sys_rests(false);
    return done;
}

/* ---------------------------------------------------------------- the beat of the screens
 * libctru waits for the next picture without an end, and gfxInit, gfxExit and citro3d wait through it. A thread that hangs there
 * takes HOME and POWER with it. The linker sends all of them here (--wrap): no picture for a tenth of a second, six of its own
 * lengths, and the program goes on as if there had been one. */
enum { BEATS = 2, BEAT_NS = 100000000 };
static LightEvent beat[BEATS];
static ThreadFunc too[BEATS];                           /* what citro3d wants to be called then */
static volatile uint32_t missed;
static void (*volatile each_beat)(void);
void sys_on_beat(void (*f)(void)) { each_beat = f; }
#ifndef NDEBUG
static volatile bool still;
void sys_stop_beat(void) { still = true; }
#else
enum { still = false };
#endif
static void on_beat(void *screen)
{
    if (still) return;
    int i = (int)screen;
    if (!i && each_beat) each_beat();
    if (too[i]) too[i](NULL);
    LightEvent_Signal(&beat[i]);
}
void __real_gspSetEventCallback(GSPGPU_Event id, ThreadFunc f, void *data, bool once);
void __wrap_gspSetEventCallback(GSPGPU_Event id, ThreadFunc f, void *data, bool once)
{
    u32 i = id - GSPGPU_EVENT_VBlank0;
    if (i < BEATS) too[i] = f; else __real_gspSetEventCallback(id, f, data, once);
}
void __real_gspWaitForEvent(GSPGPU_Event id, bool next);
void __wrap_gspWaitForEvent(GSPGPU_Event id, bool next)
{
    u32 i = id - GSPGPU_EVENT_VBlank0;
    if (i >= BEATS) { __real_gspWaitForEvent(id, next); return; }
    if (next) LightEvent_Clear(&beat[i]);
    if (!rested(&beat[i], BEAT_NS)) { missed++; return; }
    if (!next) LightEvent_Clear(&beat[i]);
}
uint32_t sys_beats_missed(void) { return missed; }
static bool open_beat(void)
{
    for (int i = 0; i < BEATS; i++) LightEvent_Init(&beat[i], RESET_STICKY);
    /* gfxInit would not look whether this worked, and draw on a screen that is not there */
    if (R_FAILED(gspInit())) return false;
    for (int i = 0; i < BEATS; i++) __real_gspSetEventCallback(GSPGPU_EVENT_VBlank0 + i, on_beat, (void *)i, false);
    return true;
}

static LightEvent events[EV_COUNT];
bool sys_open(void (*told)(int))
{
    tell_apt = told;
    for (int i = 0; i < EV_COUNT; i++) LightEvent_Init(&events[i], RESET_ONESHOT);
    if (!open_beat()) return false;
    /* As soon as the app owns the displays, cover loading until gfxInit presents
     * the two cleared buffers. This does not affect the system's launch logo. */
    GSPGPU_SetLcdForceBlack(1);
    srvSetBlockingPolicy(true);                         /* never wait for a service that others have filled */
    has_ptmu = R_SUCCEEDED(ptmuInit());
    srvSetBlockingPolicy(false);
    if (R_FAILED(APT_CheckNew3DS(&is_new))) is_new = false;
    if (R_SUCCEEDED(svcDuplicateHandle(&main_thread.h, CUR_THREAD_HANDLE))) {
        main_thread.priority = 0x30;
        me = &main_thread;
    }
    extern char *fake_heap_start;       /* the stack of the main thread ends where the heap begins */
    main_thread.floor = (uint32_t)fake_heap_start - __stacksize__;
    mark_stack(&main_thread);
    aptHook(&apt_cookie, on_apt, NULL);
    return true;
}
void sys_close(void)
{
    aptUnhook(&apt_cookie);
    if (has_ptmu) ptmuExit();
    gspExit();
}
void sys_abandon(void)
{
    extern void (*__system_retAddr)(void);
    aptExit();
    /* aptExit has either called for the Homebrew Launcher, and then nothing may follow, or left the last word here */
    if (__system_retAddr) __system_retAddr();
    svcExitProcess();
}
#ifndef NDEBUG
/* No emulator has a HOME menu or a lid that puts it to sleep. This goes the way of aptJumpToHomeMenu, aptWaitForWakeUp and
 * aptHandleSleep in libctru's apt.c, the same calls in the same order; only what is asked of the system itself is left out. */
static volatile int away;
void sys_go_away(int how) { away = how; }
static void nothing(APT_HookType t, void *p) { (void)t; (void)p; }
static void call_hooks(APT_HookType t)
{
    aptHookCookie all;                                  /* who comes last gets a copy of the head of the list, and so all of it */
    aptHook(&all, nothing, NULL);
    for (aptHookCookie *c = &all; c && c->callback; c = c->next) c->callback(t, c->param);
    aptUnhook(&all);
}
static void go_away(void)
{
    bool aptDspSleep(void);
    void aptDspWakeup(void), aptDspCancel(void), __ctru_speedup_config(void);
    int how = away;
    away = 0;
    if (how == 1) {                                     /* the HOME menu, for two seconds */
        call_hooks(APTHOOK_ONSUSPEND);
        GSPGPU_SaveVramSysArea();
        aptDspSleep();
        GSPGPU_ReleaseRight();
        for (int i = 0; i < 20 && !aptShouldClose(); i++) svcSleepThread(100000000);
        __ctru_speedup_config();
        if (aptShouldClose()) { aptDspCancel(); return; }       /* closed from there: the right to draw does not come back */
        GSPGPU_AcquireRight(0);
        GSPGPU_RestoreVramSysArea();
        call_hooks(APTHOOK_ONRESTORE);
        aptDspWakeup();
    } else if (how == 2) {                              /* sleep, for two seconds */
        bool dsp = aptDspSleep();
        call_hooks(APTHOOK_ONSLEEP);
        svcSleepThread(2000000000);
        if (dsp) aptDspWakeup();
        GSPGPU_SetLcdForceBlack(0);
        call_hooks(APTHOOK_ONWAKEUP);
    }
}
#else
#define go_away() ((void)0)
#endif
bool sys_loop(void)
{
    static bool over;
    if (!over) go_away();
    if (!over && !aptMainLoop()) over = true;
    return !over;
}
/* Without the right to draw every wait for a picture would last for ever. */
bool sys_may_draw(void) { return gspHasGpuRight(); }
void sys_vblank(void)
{
    uint64_t before = svcGetSystemTick();
    gspWaitForEvent(GSPGPU_EVENT_VBlank0, false);
    /* Too late for this one, and perhaps for the next as well. The thread of libctru that hears of HOME, POWER and sleep comes
     * after this one, so without a wait it would hear nothing for as long as the pictures are slow. */
    if (svcGetSystemTick() - before < SYSCLOCK_ARM11 / 50000) sys_pause(300);
}
/* `language`: CFG_Language, for the buttons that the console puts beside the words */
void sys_say(const char *words, uint8_t language)
{
    static errorConf e;
    errorInit(&e, ERROR_TEXT_WORD_WRAP, language);
    errorText(&e, words);
    errorDisp(&e);
}
void sys_sleep_allowed(bool on) { aptSetSleepAllowed(on); }
void sys_fast(bool on)
{
    if (!is_new) return;
    srvSetBlockingPolicy(true);
    osSetSpeedupEnable(on);
    srvSetBlockingPolicy(false);
}

/* HOME shares this service. Never wait for a free session or keep one between calls. */
static Result lcd_open(void)
{
    srvSetBlockingPolicy(true);
    const Result rc = gspLcdInit();
    srvSetBlockingPolicy(false);
    return rc;
}
#ifndef NDEBUG
/* Azahar has no panel. In a test only, acknowledge and lose the next mode-1 wake requests.
 * Unarmed (including on a console), all three calls below go to the real service. */
__attribute__((used)) volatile struct { u32 mode, power, missed, whole; } ft_lcd = { .power = 7 };
#endif
/* Use the backlight mask even for both screens. Reserve PowerOnAll for recovery. */
int32_t sys_light(uint32_t on, uint32_t off)
{
#ifndef NDEBUG
    if (ft_lcd.mode) {
        if (on && ft_lcd.mode > 1) {
            ft_lcd.mode--;
            ft_lcd.missed++;
        } else {
            ft_lcd.power = (ft_lcd.power | on) & ~off;
        }
        return 0;
    }
#endif
    Result rc = lcd_open();
    if (R_FAILED(rc)) return rc;
    if (on) rc = GSPLCD_PowerOnBacklight(on);
    if (off && R_SUCCEEDED(rc)) rc = GSPLCD_PowerOffBacklight(off);
    gspLcdExit();
    return rc;
}
int32_t sys_light_all(void)
{
#ifndef NDEBUG
    if (ft_lcd.mode) {
        ft_lcd.whole++;
        ft_lcd.power = 7;
        return 0;
    }
#endif
    Result rc = lcd_open();
    if (R_FAILED(rc)) return rc;
    rc = GSPLCD_PowerOnAllBacklights();
    gspLcdExit();
    return rc;
}
/* libctru has no GetPowerState. The service table gives E0000, the command page E0040.
 * Accept only an actual two-word reply. Some emulators acknowledge an unknown command
 * with a one-word success, without reporting anything about the panel. */
int32_t sys_lit(SysLcdReply *reply)
{
#ifndef NDEBUG
    if (ft_lcd.mode) {
        *reply = (SysLcdReply){0};
        return (int32_t)ft_lcd.power;
    }
#endif
    static u32 request = 0x000E0000;
    *reply = (SysLcdReply){ .request = request, .result = lcd_open() };
    if (R_FAILED(reply->result)) return -1;
    u32 *const cmd = getThreadCommandBuffer();
    cmd[0] = request;
    cmd[1] = cmd[2] = 0;
    reply->result = svcSendSyncRequest(*gspLcdGetSessionHandle());
    int32_t state = -1;
    if (R_SUCCEEDED(reply->result)) {
        reply->reply = cmd[0];
        reply->result = (int32_t)cmd[1];
        if (cmd[0] == IPC_MakeHeader(0x0E, 2, 0)) {
            state = cmd[2] & 0xFF;
        } else if (R_FAILED(reply->result)) {
            /* No state and a rejected header: try the other documented form next time. */
            request = IPC_MakeHeader(0x0E, 1, 0);
        }
    }
    gspLcdExit();
    return state;
}

void sys_console(SysConsole *c)
{
    extern u32 __ctru_heap_size, __ctru_linear_heap_size;
    u8 model = CFG_MODEL_2DS, language = CFG_LANGUAGE_EN, region = CFG_REGION_EUR, sound = 1;     /* unknown: the one that can do the least */
    srvSetBlockingPolicy(true);
    bool identified = false;
    Result rc = cfguInit();
    srvSetBlockingPolicy(false);
    if (R_SUCCEEDED(rc)) {
        identified = R_SUCCEEDED(CFGU_GetSystemModel(&model));
        if (!identified) model = CFG_MODEL_2DS;
        if (R_FAILED(CFGU_GetSystemLanguage(&language))) language = CFG_LANGUAGE_EN;
        if (R_FAILED(CFGU_SecureInfoGetRegion(&region))) region = CFG_REGION_EUR;
        if (R_FAILED(CFGU_GetConfigInfoBlk2(sizeof sound, 0x70001, &sound))) sound = 1;
        cfguExit();
    }
    c->is_new = is_new;
    c->flat = model == CFG_MODEL_2DS || model == CFG_MODEL_N2DSXL;
    c->lid = model != CFG_MODEL_2DS;
    c->model = identified ? model : 0xFF;
    c->one_light = identified && model == CFG_MODEL_2DS;
    c->mono = sound == 0;
    c->language = language;
    c->region = region;
    c->heap = __ctru_heap_size;
    c->linear = __ctru_linear_heap_size;
}
int32_t sys_offered(const char *name)
{
    bool there;
    Result rc = srvIsServiceRegistered(&there, name);
    /* who may not ask is told so by the service manager when he opens it, and at once */
    return R_FAILED(rc) || there ? 0 : (int32_t)0xD0406401;     /* its own number for this */
}
bool sys_installed(void) { return !envIsHomebrew(); }
uint64_t sys_tick(void) { return svcGetSystemTick(); }
int64_t sys_clock(void) { return (int64_t)osGetTime() - 2208988800000ll; }   /* the system counts from 1900 */
#ifndef NDEBUG
/* No emulator has a lid, headphones, a battery that runs down, a volume slider, or a depth slider that moves. tools/emu writes here: 0 what the console says,
 * shut and headset: 1 no, 2 yes; battery: level + 1, and 8 more while it is charged; loud: 0 to 63, + 1; deep: 0 to 100, + 1. */
__attribute__((used)) volatile struct { uint32_t shut, headset, battery, loud, deep, remote; } ft_poke;
uint32_t ear_fake_button(void) { return ft_poke.remote; }
#define POKED(what, value) if (ft_poke.what) return (value)
#else
#define POKED(what, value)
#endif
int sys_battery(bool *charging)
{
    u8 level, on = 0;
    POKED(battery, (*charging = (ft_poke.battery - 1) & 8, (ft_poke.battery - 1) & 7));
    if (!has_ptmu || R_FAILED(PTMU_GetBatteryLevel(&level))) return -1;
    *charging = R_SUCCEEDED(PTMU_GetBatteryChargeState(&on)) && on;
    return level;
}
int sys_lid(void)
{
    u8 s;
    POKED(shut, ft_poke.shut == 1);
    return has_ptmu && R_SUCCEEDED(PTMU_GetShellState(&s)) ? s : -1;
}
bool sys_headset(void)
{
    POKED(headset, ft_poke.headset == 2);
    return osIsHeadsetConnected();
}
int sys_loud(void)
{
    u8 v;
    POKED(loud, (int)ft_poke.loud - 1);
    return R_SUCCEEDED(HIDUSER_GetSoundVolume(&v)) ? v : -1;
}

static float slider(void)
{
    POKED(deep, (ft_poke.deep - 1) / 100.0f);
    return osGet3DSliderState();
}
void sys_input(SysInput *in)
{
    touchPosition t;
    circlePosition c;
    accelVector a;
    hidScanInput();
    in->keys = hidKeysHeld();
    hidTouchRead(&t); in->touch[0] = t.px; in->touch[1] = t.py;
    hidCircleRead(&c); in->pad[0] = c.dx; in->pad[1] = c.dy;
    irrstCstickRead(&c); in->stick[0] = c.dx; in->stick[1] = c.dy;      /* stays 0 where there is none */
    hidAccelRead(&a); in->gravity[0] = a.x; in->gravity[1] = a.y; in->gravity[2] = a.z;
    in->depth = slider();
}
uint32_t sys_sensors(uint32_t which)
{
    static uint32_t have;
    if ((which ^ have) & 1) {
        Result rc = which & 1 ? HIDUSER_EnableAccelerometer() : HIDUSER_DisableAccelerometer();
        if (R_SUCCEEDED(rc)) have ^= 1;
    }
    if ((which ^ have) & 2) {
        Result rc = which & 2 ? HIDUSER_EnableGyroscope() : HIDUSER_DisableGyroscope();
        if (R_SUCCEEDED(rc)) have ^= 2;
    }
    return have;
}

/* ---------------------------------------------------------------- threads */
void sys_wake(int who) { LightEvent_Signal(&events[who]); }
bool sys_wait(int who, uint32_t us) { return (who == EV_MAIN ? rested : waited)(&events[who], (s64)us * 1000); }
void sys_pause(uint32_t us)
{
    bool main = me == &main_thread;
    if (main) sys_rests(true);
    svcSleepThread((s64)us * 1000);
    if (main) sys_rests(false);
}

static void begin(void *p)
{
    me = p;
    /* The child may already run when svcCreateThread still has the handle in a register. */
    LightEvent_Wait(&me->ready);
    me->floor = (uint32_t)__builtin_frame_address(0) - me->stack + 256;
    mark_stack(me);
    me->run(me->arg);
}
SysThread *sys_thread(void (*run)(void *), void *arg, uint32_t stack, int priority, int core)
{
    SysThread *s = malloc(sizeof *s);
    if (!s) return NULL;
    *s = (SysThread){ .run = run, .arg = arg, .priority = priority, .stack = stack, .slot = priority };
    LightEvent_Init(&s->ready, RESET_ONESHOT);
    s->t = threadCreate(begin, s, stack, priority, core, false);
    if (!s->t) { free(s); return NULL; }
    s->h = threadGetHandle(s->t);
    LightEvent_Signal(&s->ready);
    return s;
}
/* threadJoin asks a mark that is set a few instructions before the thread leaves its stack; the handle says the truth.
 * threadGetHandle does not give it any more once the mark is set, but it stays good until threadFree. */
bool sys_thread_over(SysThread *s, uint32_t ms)
{
    if (svcWaitSynchronization(s->h, (s64)ms * 1000000) != 0) return false;
#ifndef NDEBUG
    retire_stack(&stacks[s->slot]);
#endif
    threadFree(s->t);
    free(s);
    return true;
}
void sys_priority(SysThread *s, int priority)
{
    s->priority = priority;
    svcSetThreadPriority(s->h, priority);
}
int sys_core(void) { return svcGetProcessorID(); }

/* Where everybody is, for the log. What a thread is at lies on its stack below the place where it said `sys_here`. */
static struct { const uint32_t *volatile from; uint32_t floor; const volatile uint32_t *tls; } place[EV_COUNT];
void sys_here(int who)
{
    if (!me) return;
    place[who].floor = me->floor;
    place[who].tls = getThreadLocalStorage();
    place[who].from = __builtin_frame_address(0);
}
uint32_t sys_where(int who, uint32_t *to, uint32_t room)
{
    extern const uint32_t __start__[], __exidx_start[];
    uint32_t n = 0;
    if (!place[who].from || !room) return 0;
    to[n++] = place[who].tls[0x80 / 4];                 /* the head of its last order to a service */
    for (const uint32_t *p = place[who].from; n < room && (uint32_t)p > place[who].floor; p--) {
        const uint32_t *back = (const uint32_t *)*p;
        if (((uint32_t)back & 3) || back <= __start__ || back >= __exidx_start) continue;
        uint32_t before = back[-1];                     /* only what follows a call is a place to return to: BL or BLX */
        if ((before & 0x0F000000) == 0x0B000000 || (before & 0x0FFFFFF0) == 0x012FFF30) to[n++] = (uint32_t)back;
    }
    return n;
}
uint32_t sys_thread_mark(void) { return (uint32_t)getThreadLocalStorage(); }

/* ---------------------------------------------------------------- memory
 * Every thread but the one of the sound asks for memory, and all ask the same two heaps. If a thread of low rank is inside when
 * one of high rank comes, those in between could keep it there for as long as they like. So whoever waits lends the one inside
 * its own rank. Who leaves gives it back at once: threads of one rank do not take turns, so with a lent one it would go on until
 * it has to wait for something itself, a tenth of a second or more, and only then whoever asked for the memory.
 * Taking the lock and saying who has it is one and the same store: were it two, a thread that is stopped between them could not
 * be helped, and the pictures would wait until Cook has filled its ring. */
typedef struct { SysThread *volatile who; volatile uint32_t inside; int depth; } Lock;
static Lock heap, linear;
static SysThread stranger = { .priority = 0 };          /* a thread that libctru has made: nobody can lend it anything */

static void give_back(SysThread *s) { if (s) svcSetThreadPriority(s->h, s->priority); }
static void enter(Lock *k)
{
    uint32_t self = sys_thread_mark();
    if (k->inside == self) { k->depth++; return; }
    SysThread *helped = NULL, *s = NULL;
    while (!__atomic_compare_exchange_n(&k->who, &s, me ? me : &stranger, false, __ATOMIC_ACQUIRE, __ATOMIC_RELAXED)) {
        s32 mine;
        if (helped != s) { give_back(helped); helped = NULL; }
        if (s && R_SUCCEEDED(svcGetThreadPriority(&mine, CUR_THREAD_HANDLE)) && mine < s->priority) {
            s->lent = true;
            svcSetThreadPriority(s->h, mine);
            helped = s;
        }
        sys_pause(50);
        s = NULL;
    }
    give_back(helped);
    k->inside = self;
    k->depth = 1;
}
static void leave(Lock *k)
{
    if (--k->depth) return;
    k->inside = 0;
    __atomic_store_n(&k->who, NULL, __ATOMIC_RELEASE);
    if (me && me->lent) { me->lent = false; give_back(me); }
}
uint32_t sys_untouched(void)
{
    extern char *fake_heap_end;
    return fake_heap_end - (char *)sbrk(0);
}
#ifndef NDEBUG
void sys_heap(uint32_t n[3])
{
    struct mallinfo m = mallinfo();
    n[0] = m.uordblks;
    n[1] = m.fordblks - m.keepcost;
    n[2] = m.ordblks;
}
#endif
/* libctru would give the chips 32 MB, and everything else 26 MB on an old console. The chips never have more than 17 (chapter 2
 * of docs/ARCHITECTURE.md), and a library that is made anew beside the old one needs more than 26. On the New ones the space for
 * everything else ends after 96 MB, so the chips get what is above 90. */
enum { CHIPS = 22 << 20, REST = 90 << 20 };
void __real___system_allocateHeaps(void);
void __wrap___system_allocateHeaps(void)
{
    extern u32 __ctru_linear_heap_size;
    s64 all = 0, used = 0;
    Handle limit;
    ResourceLimitType memory = RESLIMIT_COMMIT;
    if (R_SUCCEEDED(svcGetResourceLimit(&limit, CUR_PROCESS_HANDLE))) {
        svcGetResourceLimitLimitValues(&all, limit, &memory, 1);
        svcGetResourceLimitCurrentValues(&used, limit, &memory, 1);
        svcCloseHandle(limit);
    }
    s64 left = (all - used) & ~0xFFFll;
    if (left > 2 * CHIPS) __ctru_linear_heap_size = left > CHIPS + REST ? left - REST : CHIPS;
    __real___system_allocateHeaps();
#ifndef NDEBUG
    /* The emulator hands out memory full of zeros, and nobody promises that of a console. So here it is full of what is no number,
     * no address and no silence: whoever reads what nobody has written is seen, heard or stopped on the PC. */
    extern u32 __ctru_heap, __ctru_heap_size, __ctru_linear_heap;
    for (u32 *p = (u32 *)__ctru_heap, *end = p + __ctru_heap_size / 4; p < end; p++) *p = 0x7FA57FA5;
    for (u32 *p = (u32 *)__ctru_linear_heap, *end = p + __ctru_linear_heap_size / 4; p < end; p++) *p = 0x7FA57FA5;
#endif
}
#ifndef NDEBUG
/* gsp, dsp and csnd clean the cache only for the memory of the chips. For anything else they say no, and nobody listens: the caller
 * goes on as if it were clean. sys_clean() is for the rest. */
static void of_chips(const void *p, u32 size)
{
    extern u32 __ctru_linear_heap, __ctru_linear_heap_size;
    u32 at = (u32)p - __ctru_linear_heap;
    if (at > __ctru_linear_heap_size || size > __ctru_linear_heap_size - at) svcBreak(USERBREAK_PANIC);
}
#define HEARD(f) Result __real_##f(const void *, u32); Result __wrap_##f(const void *p, u32 size) { of_chips(p, size); return __real_##f(p, size); }
HEARD(GSPGPU_FlushDataCache) HEARD(DSP_FlushDataCache) HEARD(CSND_FlushDataCache)
#endif
/* What the processor still holds of memory that a device has written since. No console has told us yet whether gsp ever refuses this.
 * If it does, the other call throws the same lines away: nothing of ours is waiting in them to be written. */
static uint32_t kept_old;
uint32_t sys_kept_old(void) { return __atomic_load_n(&kept_old, __ATOMIC_RELAXED); }
Result __real_GSPGPU_InvalidateDataCache(const void *, u32);
Result __wrap_GSPGPU_InvalidateDataCache(const void *p, u32 size)
{
#ifndef NDEBUG
    of_chips(p, size);
#endif
    Result rc = __real_GSPGPU_InvalidateDataCache(p, size);
    if (R_SUCCEEDED(rc)) return rc;
    __atomic_fetch_add(&kept_old, 1, __ATOMIC_RELAXED);
    return GSPGPU_FlushDataCache(p, size);
}
void sys_clean(const void *p, uint32_t size) { svcFlushProcessDataCache(CUR_PROCESS_HANDLE, (u32)p, size); }
struct _reent;
void __malloc_lock(struct _reent *r) { (void)r; enter(&heap); }
void __malloc_unlock(struct _reent *r) { (void)r; leave(&heap); }

/* libctru guards this one with nothing at all. The linker sends all callers here (--wrap). */
void *__real_linearMemAlign(size_t size, size_t align);
void __real_linearFree(void *p);
static uint32_t linear_least = UINT32_MAX;
uint32_t sys_linear_least(void) { return linear_least; }
void *__wrap_linearMemAlign(size_t size, size_t align)
{
    enter(&linear);
    void *p = __real_linearMemAlign(size, align);
    uint32_t left = p ? linearSpaceFree() : 0;
    if (left < linear_least) linear_least = left;
    leave(&linear);
    return p;
}
void *__wrap_linearAlloc(size_t size) { return __wrap_linearMemAlign(size, 0x80); }
void __wrap_linearFree(void *p)
{
    enter(&linear);
    __real_linearFree(p);
    leave(&linear);
}

/* ---------------------------------------------------------------- after a crash */
static void (*tell_crash)(const uint32_t *, int, uint32_t, uint32_t);
static u32 *main_tls;
static u8 crash_stack[8 * 1024] __attribute__((aligned(8)));

/* Puts all registers back and goes on where the fault was. */
__attribute__((naked, noreturn)) static void again(const CpuRegisters *r __attribute__((unused)))
{
    __asm__("mov lr, r0\n"
            "ldr r1, [lr, #64]\n"           /* cpsr */
            "msr cpsr_fs, r1\n"
            "ldr r0, [lr, #60]\n"           /* pc, odd for Thumb */
            "tst r1, #0x20\n"
            "orrne r0, r0, #1\n"
            "ldr sp, [lr, #52]\n"
            "str r0, [sp, #-8]\n"
            "ldr r0, [lr, #56]\n"
            "str r0, [sp, #-4]\n"
            "msr cpsr_fs, r1\n"             /* tst changed the flags */
            "ldmia lr, {r0-r12}\n"
            "ldr lr, [sp, #-4]\n"
            "ldr pc, [sp, #-8]\n");
}
static void on_crash(ERRF_ExceptionInfo *e, CpuRegisters *r)
{
    main_tls[0x40 / 4] = 0;     /* from here on every fault belongs to Luma3DS, also one in the lines below */
    __dsb();
    tell_crash(r->r, e->type, e->fsr, e->far);
    again(r);
}
/* What the main thread sets holds for every thread that has nothing of its own. */
void sys_on_crash(void (*tell)(const uint32_t *, int, uint32_t, uint32_t))
{
    tell_crash = tell;
    main_tls = getThreadLocalStorage();
    threadOnException(on_crash, crash_stack + sizeof crash_stack, WRITE_DATA_TO_HANDLER_STACK);
}
void sys_break(void) { for (;;) svcBreak(USERBREAK_PANIC); }
