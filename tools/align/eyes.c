/* SPDX-License-Identifier: GPL-3.0-only */
/* The cameras (app/csrc/eye.c) against ports that behave as the logs of both consoles say during testing, one step a millisecond:
 * - a camera sends one picture after the other, whoever listens; after a change of size the next ones are not whole;
 * - a port writes a picture where it was told to; told to stop, it goes on to the end of the picture;
 * - a picture that nobody receives makes it run over: it says so once, and is busy from then on, whatever it is told, until somebody
 *   receives something;
 * - on a slow console it runs over by itself when two large pictures come at once.
 * Whatever is written into memory that has been given back ends the test. What a real port does beyond that nobody knows. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include "../../app/csrc/eye.c"

/* ---------------------------------------------------------------- time, events, memory */

static u64 now;                                         /* milliseconds */
static struct { bool there, on; } event[64];
static void step(void);
static Handle make(void)
{
    for (int i = 1; i < 64; i++) if (!event[i].there) { event[i].there = true; event[i].on = false; return i; }
    assert(!"handles have leaked");
}
static int handles(void) { int n = 0; for (int i = 1; i < 64; i++) n += event[i].there; return n; }
u64 sys_tick(void) { return now * (SYSCLOCK_ARM11 / 1000); }
void sys_pause(u32 us) { for (u32 i = 0; i < (us + 999) / 1000; i++) step(); }
Result svcCreateEvent(Handle *h, ResetType t) { assert(t == RESET_ONESHOT); *h = make(); return 0; }
Result svcCloseHandle(Handle h) { assert(h && h < 64 && event[h].there); event[h].there = false; return 0; }
Result svcClearEvent(Handle h) { assert(event[h].there); event[h].on = false; return 0; }
Result svcSignalEvent(Handle h) { assert(event[h].there); event[h].on = true; return 0; }
Result svcWaitSynchronizationN(s32 *which, const Handle *h, s32 n, bool all, s64 ns)
{
    assert(!all && ns >= 0 && ns < 5000 * MS);
    for (s64 t = 0; t <= ns / MS; t++) {
        for (int i = 0; i < n; i++) {
            assert(h[i] && event[h[i]].there);
            if (event[h[i]].on) { event[h[i]].on = false; *which = i; return 0; }
        }
        step();
    }
    return 0x09401BFE;
}
Result svcWaitSynchronization(Handle h, s64 ns) { s32 i; return svcWaitSynchronizationN(&i, &h, 1, false, ns); }

static struct { u8 *p; u32 size; } live[64];
static u32 scarce;                                      /* larger ones are not to be had; 0: all are */
void *linearAlloc(size_t n)
{
    if (scarce && n > scarce) return NULL;
    for (int i = 0; i < 64; i++) if (!live[i].p) { live[i].p = calloc(1, n); live[i].size = n; return live[i].p; }
    assert(!"memory has leaked");
}
void linearFree(void *p) { for (int i = 0; i < 64; i++) if (live[i].p == p) { free(p); live[i].p = NULL; return; } assert(!"not ours"); }
static int pieces(void) { int n = 0; for (int i = 0; i < 64; i++) n += live[i].p != NULL; return n; }
static bool ours(const u8 *p, u32 n)
{
    for (int i = 0; i < 64; i++) if (live[i].p && p >= live[i].p && p + n <= live[i].p + live[i].size) return true;
    return false;
}
Result GSPGPU_FlushDataCache(const void *p, u32 n) { assert(ours(p, n)); return 0; }
static Result invalidate;
Result GSPGPU_InvalidateDataCache(const void *p, u32 n) { assert(ours(p, n)); return invalidate; }

/* ---------------------------------------------------------------- the ports */

enum { PERIOD = 50, ACTIVE = 40 };                      /* a picture and the pause behind it: 20 in a second */
typedef struct {
    bool on, stopping, inside, over;                    /* `inside`: a picture is under way; `over`: it has run over */
    u8 *to; u32 size, unit, left;
    Handle got, failed, begins;
    u32 number;                                         /* of the picture under way */
} Port;
static Port port[2];
static u32 awake, context, expects[2], torn, shutters;
static bool heavy, hopeless, deaf, chance;              /* two large ones at once, any large one, no picture at all, by chance */
static u32 pictures;                                    /* the camera has sent so many */
typedef struct { u32 number, size, from; } Stamp;       /* what stands at the beginning of a whole picture */

static u32 sends(void) { return context == CONTEXT_B ? LARGE : RAW; }
static void run_over(Port *p)
{
    p->over = true;
    if (p->failed && event[p->failed].there) event[p->failed].on = true;
}
static void step(void)
{
    now++;
    u32 at = now % PERIOD;
    if (!at) { pictures++; if (torn) torn--; }
    for (int i = 0; i < 2; i++) {
        Port *p = &port[i];
        if (!at && awake && p->begins && event[p->begins].there) event[p->begins].on = true;
        if (!p->on) continue;
        if (deaf || !awake) continue;                   /* nothing comes, so nothing ends either */
        if (!at && !p->inside && !p->over) { p->inside = true; p->number = pictures; }
        if (!p->inside && !p->over) continue;
        if (p->over || at >= ACTIVE) {
            /* a flushed port that somebody listens to goes on in the middle, and the end of the picture is an end */
            if (at == ACTIVE && !p->over) {
                p->inside = false;
                if (p->to && p->number && !p->left) {
                    assert(ours(p->to, p->size));
                    if (!torn && expects[i] == sends()) *(Stamp *)p->to = (Stamp){p->number, p->size, i};
                    else memset(p->to, 0, sizeof(Stamp));
                    p->to = NULL;
                    if (event[p->got].there) event[p->got].on = true;
                }
                if (p->stopping) p->on = p->stopping = false;
            }
            continue;
        }
        if (!p->to) { if (at) run_over(p); continue; }
        if (p->size != sends() || p->size != expects[i]) torn = torn ? torn : 1;
        p->left = 0;
        bool both = port[0].on && port[1].on && port[0].inside && port[1].inside;
        if (sends() == LARGE && (hopeless || (heavy && both)) && at == 7) run_over(p);
        if (chance && rand() % 900 == 0) run_over(p);
        assert(ours(p->to, p->size));                   /* it writes, now */
    }
}
#define EACH(which) for (int i = 0; i < 2; i++) if ((which) & (PORT_CAM1 << i))
Result CAMU_StartCapture(u32 which) { EACH(which) { port[i].on = true; port[i].stopping = false; } return 0; }
Result CAMU_StopCapture(u32 which)
{
    EACH(which) {
        if (port[i].inside || port[i].over) port[i].stopping = port[i].on;
        else port[i].on = false;
    }
    return 0;
}
static bool no_vga_reply;
Result CAMU_IsBusy(bool *busy, u32 which)
{
    if (no_vga_reply && context == CONTEXT_B) return -77;
    *busy = false;
    EACH(which) *busy |= port[i].on;
    return 0;
}
Result CAMU_ClearBuffer(u32 which)
{
    EACH(which) {
        if (!port[i].over) continue;
        port[i].over = false;
        /* a port that still listens is in the middle of what comes just now */
        port[i].inside = port[i].on;
        port[i].number = 0;
    }
    return 0;
}
static bool refuse_receive;
Result CAMU_SetReceiving(Handle *h, void *to, u32 which, u32 size, s16 n)
{
    Port *p = &port[which == PORT_CAM2];
    assert((which == PORT_CAM1 || which == PORT_CAM2) && ours(to, size) && size % n == 0);
    if (refuse_receive) return -77;
    p->to = to; p->size = size; p->unit = n; p->left = size;
    p->got = *h = make();
    return 0;
}
Result CAMU_GetBufferErrorInterruptEvent(Handle *h, u32 which) { port[which == PORT_CAM2].failed = *h = make(); return 0; }
static bool mute;                                       /* no word when a picture begins */
Result CAMU_GetVsyncInterruptEvent(Handle *h, u32 which)
{
    if (mute) { *h = 0xBAD; return -1; }
    port[which == PORT_CAM2].begins = *h = make();
    return 0;
}
Result CAMU_GetMaxBytes(u32 *to, s16 w, s16 h) { u32 n = 2560; while (w * h * 2 % n) n -= 256; *to = n; return 0; }
Result CAMU_SetTransferBytes(u32 which, u32 n, s16 w, s16 h) { assert(w * h * 2 % n == 0); EACH(which) expects[i] = 2 * w * h; return 0; }
Result CAMU_SwitchContext(u32 which, CAMU_Context c) { (void)which; if (context != c) torn = 2; context = c; return 0; }
Result CAMU_Activate(u32 which)
{
    /* a camera that is switched off in the middle of a picture is what others have crashed with */
    if (!which) for (int i = 0; i < 2; i++) assert(!port[i].on || port[i].over || deaf || restless);
    if (which && !awake) torn = 2;
    awake = which;
    return 0;
}
Result CAMU_PlayShutterSound(CAMU_ShutterSoundType t) { (void)t; shutters++; return 0; }

Result camInit(void) { return 0; }
void camExit(void) { for (int i = 0; i < 2; i++) port[i] = (Port){0}; awake = 0; context = CONTEXT_A; }
Result __real_y2rInit(void) { return 0; }
void __real_y2rExit(void) {}
Result y2rInit(void) { return __wrap_y2rInit(); }
void y2rExit(void) { __wrap_y2rExit(); }
int32_t sys_offered(const char *name) { (void)name; return 0; }
void srvSetBlockingPolicy(bool b) { (void)b; }
Result CAMU_GetStereoCameraCalibrationData(CAMU_StereoCameraCalibrationData *c) { memset(c, 0, sizeof *c); return -1; }
Result CAMU_SetOutputFormat(u32 a, CAMU_OutputFormat b, CAMU_Context c) { (void)a; (void)b; (void)c; return 0; }
Result CAMU_SetDetailSize(u32 a, s16 b, s16 c, s16 d, s16 e, s16 f, s16 g, CAMU_Context h)
{ (void)a; (void)b; (void)c; (void)d; (void)e; (void)f; (void)g; (void)h; return 0; }
Result CAMU_SetSize(u32 a, CAMU_Size b, CAMU_Context c) { (void)a; (void)b; (void)c; return 0; }
Result CAMU_FlipImage(u32 a, CAMU_Flip b, CAMU_Context c) { (void)a; (void)b; (void)c; return 0; }
Result CAMU_SetFrameRate(u32 a, CAMU_FrameRate b) { (void)a; (void)b; return 0; }
Result CAMU_SetNoiseFilter(u32 a, bool b) { (void)a; (void)b; return 0; }
Result CAMU_SetAutoExposure(u32 a, bool b) { (void)a; (void)b; return 0; }
Result CAMU_SetAutoWhiteBalance(u32 a, bool b) { (void)a; (void)b; return 0; }
Result CAMU_SetTrimming(u32 a, bool b) { (void)a; (void)b; return 0; }
Result CAMU_SetBrightnessSynchronization(bool a) { (void)a; return 0; }
Result CAMU_SynchronizeVsyncTiming(u32 a, u32 b) { (void)a; (void)b; return 0; }
Result CAMU_GetSuitableY2rStandardCoefficient(Y2RU_StandardCoefficient *c) { *c = COEFFICIENT_ITU_R_BT_601; return 0; }

/* the converter only carries the stamp over */
static const u8 *source; static u8 *target; static u32 much;
static int refuses;                                     /* so many conversions do not end */
Result Y2RU_SetTransferEndInterrupt(bool b) { (void)b; return 0; }
Result Y2RU_GetTransferEndEvent(Handle *h) { *h = make(); return 0; }
Result Y2RU_SetConversionParams(const Y2RU_ConversionParams *p) { much = 2 * p->input_line_width * p->input_lines; return 0; }
Result Y2RU_SetSendingYUYV(const void *p, u32 n, s16 a, s16 b) { (void)a; (void)b; assert(n == much && ours(p, n)); source = p; return 0; }
Result Y2RU_SetReceiving(void *p, u32 n, s16 a, s16 b) { (void)a; (void)b; assert(n == much && ours(p, n)); target = p; return 0; }
Result Y2RU_StartConversion(void) { step(); step(); memcpy(target, source, sizeof(Stamp)); event[turned].on = true; return 0; }
Result Y2RU_IsDoneReceiving(bool *done) { *done = !refuses; return 0; }
Result Y2RU_StopConversion(void) { if (refuses) refuses--; return 0; }
Result Y2RU_IsBusyConversion(bool *busy) { *busy = false; return 0; }

/* ---------------------------------------------------------------- what is tried */

static const EyeWindow window[2] = {{0, 48, 640, 384}, {0, 48, 640, 384}};
static void all_given_back(int called_too)
{
    eye_close();
    eye_power(false);
    eye_forget();
    if (pieces() || handles() != called_too || armed || restless) printf("pieces %d handles %d armed %u restless %u\n", pieces(), handles(), armed, restless);
    assert(!pieces() && handles() == called_too && !armed && !restless && !sides);
}
static void open_it(int which)
{
    assert(eye_power(true) == 0);
    assert(eye_open(which, window) == 0);
    for (int n = 0, tries = 0; n < 4; tries++) {
        int32_t rc = eye_look(1000);
        if (rc) eye_again(); else n++;
        assert(tries < 20);
    }
}
/* A photograph, whole, of one moment in both eyes or of two shortly after each other; how long it took */
static u32 shot(int way, u32 size, bool one)
{
    uint16_t *to[2];
    EyeSize s;
    u32 before = story.shots[way], sound = shutters;
    u64 from = now;
    int32_t rc = eye_shoot(to, &s);
    u32 took = (u32)(now - from);
    assert(rc == 0 && story.shots[way] == before + 1 && 2u * s.w * s.h == size && to[0] && !!to[1] == !one);
    Stamp *a = (Stamp *)to[0], *b = (Stamp *)to[1];
    if (!(mirrored && way == EYE_FINDER)) assert(a->number && a->size == size);
    if (b) {
        assert(b->number && b->size == size && a->from == 1 && b->from == 0);
        assert(way == EYE_APART ? b->number > a->number && b->number < a->number + 12 : a->number == b->number);
    }
    for (int i = 0; i < 2; i++) eye_shot_free(to[i], s);
    assert(shutters <= sound + 1);
    /* the finder goes on by itself */
    int n = 0;
    while (eye_look(300)) { eye_again(); assert(++n < 4); }
    return took;
}
static void a_console_that_keeps_up(void)
{
    for (int which = EYE_OUTER; which <= EYE_INNER; which++) for (int m = 0; m < 2; m++) {
        mute = m;
        open_it(which);
        u32 not = story.restless, late = story.late;
        for (int i = 0; i < 6; i++) {
            u32 ms = shot(EYE_AT_ONCE, LARGE, which != EYE_BOTH);
            if (ms > 600) printf("%u ms\n", ms);
            assert(ms <= 600);
        }
        assert(story.restless == not && story.late == late);
        all_given_back(1);
    }
    mute = false;
}
static void two_large_ones_are_too_much(void)
{
    heavy = true;
    open_it(EYE_BOTH);
    u32 lost = story.lost, not = story.restless;
    u32 first = shot(EYE_APART, LARGE, false);
    u32 next = shot(EYE_APART, LARGE, false);
    assert(first <= 2500 && next < first && next <= 1300 && poor);
    assert(story.lost > lost && story.restless == not);
    /* one alone is no trouble; and when it goes well again two are tried again */
    heavy = false;
    shot(EYE_AT_ONCE, LARGE, false);
    assert(!poor);
    all_given_back(1);
}
static void nothing_large_comes_whole(void)
{
    hopeless = true;
    for (int which = EYE_OUTER; which <= EYE_INNER; which++) {
        open_it(which);
        u32 not = story.restless, ms = shot(EYE_FINDER, RAW, which != EYE_BOTH);
        if (ms > 3000) printf("%u ms\n", ms);
        assert(ms <= 3000 && story.restless == not);
        all_given_back(1);
    }
    hopeless = false;
    /* no room for the large ones, but for the small ones */
    open_it(EYE_BOTH);
    scarce = 300000;
    assert(shot(EYE_FINDER, RAW, false) < 300);
    scarce = 0;
    all_given_back(1);
}
static void somebody_calls(void)
{
    open_it(EYE_BOTH);
    uint16_t *to[2];
    EyeSize s;
    deaf = true;
    eye_call();
    u64 from = now;
    assert(eye_shoot(to, &s) == EYE_CLOSED && !to[0] && !to[1]);
    printf("called away in the middle of it: %u ms\n", (u32)(now - from));
    deaf = false;
    all_given_back(1);
}
/* A port whose picture nobody received comes to rest behind the next one; before, it was asked for 1.5 s in vain. */
static void run_over_and_stopped(void)
{
    for (int phase = 0; phase < PERIOD; phase++) {
        open_it(EYE_BOTH);
        sys_pause(1000 * phase);
        /* the thread was late, and both have run over */
        port[0].to = port[1].to = NULL;
        sys_pause(2 * 1000 * PERIOD);
        assert(port[0].over && port[1].over);
        u64 from = now;
        u32 not = story.restless;
        eye_close();
        assert(now - from <= 2 * ONE + PERIOD && story.restless == not && !keeps);
        all_given_back(1);
    }
}
/* The third opening may try fresh memory even while a previous port is still busy.
 * A failed allocation says nothing about that port. */
static void no_room_to_reopen(void)
{
    open_it(EYE_BOTH);
    sys_pause(20000);
    deaf = true;
    eye_close();
    assert(restless == PORT_BOTH && keeps == 4);
    assert(eye_open(EYE_BOTH, window) == CAMERA_STUCK);
    assert(eye_open(EYE_BOTH, window) == CAMERA_STUCK);
    scarce = 1;
    assert(eye_open(EYE_BOTH, window) == EYE_NO_MEMORY);
    assert(restless == PORT_BOTH && keeps == 4);
    scarce = 0;
    refuse_receive = true;
    assert(eye_open(EYE_BOTH, window) == -77);
    refuse_receive = false;
    assert(restless == PORT_BOTH && keeps == 4);
    /* All retry destinations still belong to the camera. */
    for (int i = 0; i < 2; i++) assert(!last[i].to || ours(last[i].to, last[i].size));
    deaf = false;
    open_it(EYE_BOTH);
    all_given_back(1);
}
/* Each return to the finder confirms both ports idle. The old VGA buffers must
 * fit again, even after more shots than there are entries in kept. */
static void repeated_vga_recovery(void)
{
    open_it(EYE_BOTH);
    no_vga_reply = true;
    for (int i = 0; i < 6; i++) shot(EYE_AT_ONCE, LARGE, false);
    no_vga_reply = false;
    all_given_back(1);
}
/* A camera or converter can have finished without the CPU being ready to read. */
static void no_fresh_pixels(void)
{
    static u8 grey[EYE_W * EYE_H];
    open_it(EYE_OUTER);
    invalidate = -77;
    assert(!eye_grey(grey) && story.cache == -77);
    shot(EYE_AT_ONCE, LARGE, true);                     /* but no photograph is lost for that */
    invalidate = 0;
    assert(eye_grey(grey));
    shot(EYE_AT_ONCE, LARGE, true);
    all_given_back(1);
}
static void whatever_happens(void)
{
    srand(5);
    for (int round = 0; round < 300; round++) {
        chance = round & 1;
        heavy = round % 5 == 2;
        mute = round % 7 == 3;
        open_it(EYE_OUTER + rand() % 3);
        for (int n = rand() % 30; n; n--) {
            uint16_t *to[2];
            EyeSize s;
            switch (rand() % 8) {
            case 0: case 1:
                if (eye_shoot(to, &s) == 0) {
                    assert(to[0] && (sides == 1) == !to[1]);
                    Stamp *a = (Stamp *)to[0];
                    if (s.w == EYE_LARGE_W) assert(a->number && a->size == LARGE);
                    for (int i = 0; i < 2; i++) eye_shot_free(to[i], s);
                }
                break;
            case 2: sys_pause(1000 * (rand() % 90)); break;      /* the thread gets no time */
            case 3: refuses = rand() % 2; break;
            default: if (eye_look(300)) eye_again();
            }
            if (!sides) break;
        }
        refuses = 0;
        if (!sides) { assert(!powered); eye_power(true); }
        all_given_back(1);
    }
    chance = heavy = mute = false;
}
int main(void)
{
    a_console_that_keeps_up();
    two_large_ones_are_too_much();
    nothing_large_comes_whole();
    somebody_calls();
    run_over_and_stopped();
    no_room_to_reopen();
    repeated_vga_recovery();
    no_fresh_pixels();
    whatever_happens();
    printf("eyes: stopped %u times, at rest after at most %u ms, one more picture %u times, not %u; lost %u, late %u; "
           "photographs %u %u %u %u, the longest %u ms\n",
           story.stops, story.longest, story.again, story.restless, story.lost, story.late, story.shots[0], story.shots[1],
           story.shots[2], story.shots[3], story.shot);
}
