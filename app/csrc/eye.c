/* SPDX-License-Identifier: GPL-3.0-only */
/* The cameras. The service writes raw pictures (YUV 4:2:2), Y2R turns them into tiles where the picture chip reads them; the
 * processor only passes the word on. Each eye has two of both kinds, so that nothing is written that somebody still reads. */
#include <3ds.h>
#include <stdatomic.h>
#include <string.h>
#include "sys.h"

#define MS 1000000LL                                    /* the kernel counts nanoseconds */
enum { RAW = 2 * EYE_W * EYE_H, LARGE = 2 * EYE_LARGE_W * EYE_LARGE_H, TILES = 2 * 512 * 256 };
enum { GAP = 2 * 8 * (512 - EYE_W) };                              /* what follows a row of tiles */
_Static_assert(2 * 8 * 512 < 0x8000 && 2 * 8 * EYE_LARGE_W < 0x8000, "Y2R counts them in 15 bits");

typedef struct {
    u32 camera, port;
    u8 *raw[2]; int catching;                           /* the one that the camera writes into */
    bool seen;                                          /* the other one holds a whole picture */
    Handle got, failed, begins;
} Side;
static Side side[2]; static int sides;
static u32 cameras, ports, unit;
static u32 armed;                                       /* the ports that may still write */
static bool powered, mirrored;
/* A transfer of Y2R whose end could not be confirmed. Its buffers stay out of circulation until process exit. */
static int fault;
static const void *held_input, *held_output;
enum { CAMERA_STUCK = -5, Y2R_STUCK = -6 };
/* A port that is told to stop finishes the picture under way first: up to a tenth of a second in the dark. But one that nobody
 * received has no end: its FIFO has run over, and it says "busy" for as long as it is asked, also after ClearBuffer (both
 * consoles, 26 December 2026: 3 of 9 and 4 of 12 stops, 1.5 s each, all behind photographs). It gets one more picture with
 * somebody who receives it, where it was told to write last, and stops behind that. ONE: a picture, in milliseconds. */
enum { REST = 1500, SHORT = 300, ONE = 150 };
static bool tired;                                      /* it was waited for in vain: from now on only shortly */
static struct { u8 *to; u32 size; } last[2];            /* where the ports 1 and 2 write, or nobody */
/* Ports that had not come to rest when the cameras were closed, and the memory that they may still write into: nobody else
 * gets it before they have been seen at rest. */
enum { KEPT = 14, ONCE = 7 };
static struct { u8 *p; u32 size; } kept[KEPT];
static int keeps, refusals;
static u32 restless;
static EyeStory story;
void eye_story(EyeStory *to) { *to = story; }
static Handle called;                                   /* the main thread wants something else */
static Handle turned;                                   /* Y2R has finished */
static Y2RU_StandardCoefficient colours;

/* What the chip shows and what is written next: bit 0 is the number of the latter, bit 1 says that it is finished, bit 2 that
 * there is a right one, too. */
enum { BACK = 1, READY = 2, PAIR = 4 };
static u16 *tiles[2][2];
static atomic_uint turn;

/* Nothing of what the processor wrote there before may come back out of its cache over a picture. */
static void *room(u32 size)
{
    void *p = linearAlloc(size);
    if (p) GSPGPU_FlushDataCache(p, size);
    return p;
}
/* A QR image may itself be a password. Only after both devices have released the buffer. */
static void erase_picture(void *p, u32 size)
{
    memset(p, 0, size);
    GSPGPU_FlushDataCache(p, size);
    linearFree(p);
}
static void drop(Handle *h) { if (*h) svcCloseHandle(*h); *h = 0; }

/* A film can begin while a camera is still closing, or the reverse. libctru's second y2rInit grants the
 * same session, even while the first one is still starting. One set of DMA registers has one owner. */
static atomic_flag converting = ATOMIC_FLAG_INIT;
static atomic_uint clashes;
uint32_t eye_clashes(void) { return atomic_load(&clashes); }
Result __real_y2rInit(void);
void __real_y2rExit(void);
Result __wrap_y2rInit(void)
{
    if (atomic_flag_test_and_set(&converting)) {
        atomic_fetch_add(&clashes, 1);
        return (Result)0xD0401834;                     /* no free session */
    }
    Result rc = sys_offered("y2r:u");
    if (R_SUCCEEDED(rc)) rc = __real_y2rInit();
    if (R_FAILED(rc)) atomic_flag_clear(&converting);
    return rc;
}
void __wrap_y2rExit(void)
{
    __real_y2rExit();
    if (!held_output) atomic_flag_clear(&converting);
}

int32_t eye_power(bool on)
{
    if (on && fault) return fault;
    if (on == powered) return 0;
    if (!on) { y2rExit(); camExit(); powered = false; return 0; }
    /* kept from then on, so that it may be signalled at any time */
    if (called) svcClearEvent(called);
    else if (R_FAILED(svcCreateEvent(&called, RESET_ONESHOT))) called = 0;
    Result rc = sys_offered("cam:u");
    if (R_FAILED(rc)) return rc;
    srvSetBlockingPolicy(true);                         /* never wait for a service that others have filled */
    rc = camInit();
    if (R_SUCCEEDED(rc) && R_FAILED(rc = y2rInit())) camExit();
    srvSetBlockingPolicy(false);
    powered = R_SUCCEEDED(rc);
    return rc;
}
void eye_call(void) { if (called) svcSignalEvent(called); }
bool eye_apart(EyeApart *a)
{
    CAMU_StereoCameraCalibrationData c;
    if (!powered || R_FAILED(CAMU_GetStereoCameraCalibrationData(&c)) || c.imageWidth <= 0) return false;
    *a = (EyeApart){c.translationX, c.translationY, c.angleOfViewLeft, c.distanceToChart, c.distanceCameras, c.imageWidth};
    return true;
}

/* ---------------------------------------------------------------- catching */

static Result catch(Side *s, u8 *to, u32 size)
{
    drop(&s->got);
    Result rc = CAMU_SetReceiving(&s->got, to, s->port, size, (s16)unit);
    if (R_FAILED(rc)) s->got = 0;                      /* libctru copies the reply even on a service error */
    else {
        armed |= s->port;
        last[s->port == PORT_CAM2].to = to;
        last[s->port == PORT_CAM2].size = size;
    }
    return rc;
}
static Result sized(s16 w, s16 h)
{
    Result rc = CAMU_GetMaxBytes(&unit, w, h);
    return R_FAILED(rc) ? rc : CAMU_SetTransferBytes(ports, unit, w, h);
}
/* Only the word of the port itself counts, that it is no longer busy: then nobody writes into our memory any more. */
static bool at_rest(u32 which, u32 ms)
{
    for (u64 start = sys_tick();;) {
        bool rest = true;
        for (u32 port = PORT_CAM1; port <= PORT_CAM2; port <<= 1) {
            bool busy = true;
            if (!(which & port)) continue;
            Result rc = CAMU_IsBusy(&busy, port);
            if (rc != 0) story.answer = rc;             /* the value of a reply that failed says nothing */
            if (rc != 0 || busy) rest = false;
        }
        if (rest || sys_tick() - start >= (u64)ms * (SYSCLOCK_ARM11 / 1000)) return rest;
        sys_pause(1000);
    }
}
static bool comes_to_rest(u32 which, u32 ms)
{
    u64 start = sys_tick();
    Result rc = CAMU_StopCapture(which);
    if (rc != 0) story.said = rc;
    for (;;) {
        bool rest = at_rest(which, ONE);
        u32 took = (u32)((sys_tick() - start) / (SYSCLOCK_ARM11 / 1000));
        if (rest || took >= ms) {
            if (took > story.longest) story.longest = took;
            return rest;
        }
        story.again++;
        CAMU_ClearBuffer(which);
        for (int i = 0; i < 2; i++) {
            Handle h = 0;
            if (!(which & PORT_CAM1 << i) || !last[i].to) continue;
            if (R_SUCCEEDED(CAMU_SetReceiving(&h, last[i].to, PORT_CAM1 << i, last[i].size, (s16)unit))) drop(&h);
        }
        CAMU_StartCapture(which);
        CAMU_StopCapture(which);
    }
}
/* Memory that a port may still write into */
static void keep(u8 *p, u32 size)
{
    if (keeps < KEPT) { kept[keeps].p = p; kept[keeps++].size = size; }
}
static void give_kept(void)
{
    while (keeps) { keeps--; erase_picture(kept[keeps].p, kept[keeps].size); }
    restless = 0;
    refusals = 0;
}
/* A picture that is under way is still written to its end. False: the ports did not come to rest within the time. */
static bool stop(u32 which, u32 ms)
{
    if (!(which &= armed)) return true;
    bool rest = comes_to_rest(which, tired && ms > SHORT ? SHORT : ms);
    for (int i = 0; i < sides; i++) if (side[i].port & which) drop(&side[i].got);
    if (rest) {
        armed &= ~which;
        restless &= ~which;
        if (!restless && keeps) give_kept();
        tired = false;
    } else if (ms > SHORT) tired = true;
    story.stops++;
    story.restless += !rest;
    return rest;
}
/* Before the next opening: the ports that would not come to rest are asked again. They may have waited for the end of a picture
 * that no camera sent any more, so one of them looks meanwhile. The third time there is a new beginning all the same, with new
 * memory. False: not now. */
static bool calm(void)
{
    if (!restless) return true;
    CAMU_Activate(restless == PORT_CAM2 ? SELECT_OUT2 : restless == PORT_CAM1 ? SELECT_OUT1 : SELECT_OUT1_OUT2);
    bool rest = comes_to_rest(restless, REST / 2);
    CAMU_ClearBuffer(restless);
    CAMU_Activate(SELECT_NONE);
    if (rest) give_kept();
    return rest || (++refusals >= 3 && keeps <= KEPT - ONCE);
}
/* All of these ports are told to receive before the first of them sends. What they have lost before is not the fault of the next
 * picture: when both run over at once only the first of the two words is ever fetched. */
static Result go(u32 which, u8 *const to[2], u32 size)
{
    Result rc = 0;
    for (int i = 0; i < sides && R_SUCCEEDED(rc); i++) {
        if (!(side[i].port & which)) continue;
        if (side[i].failed) svcClearEvent(side[i].failed);
        rc = catch(&side[i], to[i], size);
    }
    return R_FAILED(rc) ? rc : CAMU_StartCapture(which);
}
int32_t eye_again(void)
{
    if (!sides) return EYE_CLOSED;
    if (fault) return fault;
    /* At rest or not, the same memory is written again, and it stays ours. */
    stop(ports, SHORT);
    Result rc = CAMU_ClearBuffer(ports);
    if (R_FAILED(rc)) return rc;
    u8 *to[2] = {side[0].raw[side[0].catching], side[1].raw[side[1].catching]};
    return go(ports, to, RAW);
}
/* One picture of this side, or its port has lost something: it stops then, and only `go` helps. */
static Result wait_for(int i, u32 ms)
{
    Handle h[3] = {side[i].got, side[i].failed, called};
    s32 which = -1;
    Result rc = svcWaitSynchronizationN(&which, h, 2 + (called != 0), false, ms * MS);
    if (R_FAILED(rc)) return rc;
    if (R_DESCRIPTION(rc) == RD_TIMEOUT) { story.late++; return EYE_LATE; }
    if (which == 1) story.lost++;
    return which == 0 ? 0 : which == 1 ? EYE_LOST : EYE_CLOSED;
}

/* ---------------------------------------------------------------- opening and closing */

static Result settle(const EyeWindow *w)
{
    Result rc;
#define DO(call) if (R_FAILED(rc = (call))) return rc
    DO(CAMU_SetOutputFormat(cameras, OUTPUT_YUV_422, CONTEXT_BOTH));
    for (int i = 0; i < sides; i++) {
        rc = CAMU_SetDetailSize(side[i].camera, EYE_W, EYE_H, w[i].x, w[i].y, w[i].x + w[i].w - 1, w[i].y + w[i].h - 1, CONTEXT_A);
        /* the console's own window for this size, if it does not like ours: the two sides fit less well, but there is a picture */
        if (R_FAILED(rc)) DO(CAMU_SetSize(side[i].camera, SIZE_CTR_TOP_LCD, CONTEXT_A));
    }
    DO(CAMU_SetSize(cameras, SIZE_VGA, CONTEXT_B));
    /* as in a mirror while one looks, but as it is on the photograph */
    DO(CAMU_FlipImage(cameras, mirrored ? FLIP_HORIZONTAL : FLIP_NONE, CONTEXT_A));
    DO(CAMU_FlipImage(cameras, FLIP_NONE, CONTEXT_B));
    /* From here on wishes: a camera that refuses one of them still shows something.
     * Two that shall look at the same moment need one fixed rate; one alone may take its time in the dark. */
    CAMU_SetFrameRate(cameras, sides == 2 ? FRAME_RATE_20 : FRAME_RATE_30_TO_10);
    CAMU_SetNoiseFilter(cameras, true);
    CAMU_SetAutoExposure(cameras, true);
    CAMU_SetAutoWhiteBalance(cameras, true);
    DO(CAMU_SetTrimming(ports, false));
    DO(sized(EYE_W, EYE_H));
    DO(CAMU_Activate(cameras));
    CAMU_SwitchContext(cameras, CONTEXT_A);             /* where it begins by itself */
    for (int i = 0; i < sides; i++) {
        rc = CAMU_GetBufferErrorInterruptEvent(&side[i].failed, side[i].port);
        if (R_FAILED(rc)) { side[i].failed = 0; return rc; }
        /* only a wish: `pass` does without */
        if (R_FAILED(CAMU_GetVsyncInterruptEvent(&side[i].begins, side[i].port))) side[i].begins = 0;
    }
    if (sides == 2) {
        CAMU_SetBrightnessSynchronization(true);
        CAMU_SynchronizeVsyncTiming(SELECT_OUT1, SELECT_OUT2);      /* in the order of the ports, as devkitPro's example */
    }
#undef DO
    if (R_FAILED(CAMU_GetSuitableY2rStandardCoefficient(&colours))) colours = COEFFICIENT_ITU_R_BT_601_SCALING;
    rc = Y2RU_SetTransferEndInterrupt(true);
    if (R_SUCCEEDED(rc)) rc = Y2RU_GetTransferEndEvent(&turned);
    if (R_FAILED(rc)) turned = 0;
    return rc;
}
int32_t eye_open(int which, const EyeWindow w[2])
{
    if (!powered) return EYE_CLOSED;
    eye_close();
    if (fault) return fault;
    if (!calm()) return CAMERA_STUCK;
    tired = false;
    sides = which == EYE_BOTH ? 2 : 1;
    mirrored = which == EYE_INNER;
    /* the left one of the outer pair is number 2 */
    side[0].camera = which == EYE_INNER ? SELECT_IN1 : SELECT_OUT2;
    /* the inner one and the right one share a port, as on the DSi */
    side[0].port = which == EYE_INNER ? PORT_CAM1 : PORT_CAM2;
    side[1].camera = SELECT_OUT1;
    side[1].port = PORT_CAM1;
    cameras = side[0].camera | (sides == 2 ? SELECT_OUT1 : 0);
    ports = side[0].port | (sides == 2 ? PORT_CAM1 : 0);
    for (int i = 0; i < 2 * sides; i++) {
        u8 **raw = &side[i / 2].raw[i & 1];
        u16 **t = &tiles[i / 2][i & 1];
        if (!(*raw = room(RAW))) { eye_close(); return EYE_NO_MEMORY; }
        if (*t) continue;                               /* the chip has not let go of it since the last time */
        if (!(*t = linearAlloc(TILES))) { eye_close(); return EYE_NO_MEMORY; }
        memset(*t, 0, TILES);
        GSPGPU_FlushDataCache(*t, TILES);
    }
    atomic_fetch_and(&turn, BACK);
    Result rc = settle(w);
    if (R_SUCCEEDED(rc)) rc = eye_again();
    if (R_FAILED(rc)) eye_close();
    return rc;
}
void eye_close(void)
{
    if (!sides) return;
    bool rest = stop(ports, REST);
    CAMU_ClearBuffer(ports);
    CAMU_Activate(SELECT_NONE);
    if (turned) Y2RU_StopConversion();
    drop(&turned);
    for (int i = 0; i < 2; i++) {
        drop(&side[i].failed);
        drop(&side[i].begins);
        /* better to put 768 KB aside than to let a camera write into what lies there next */
        for (int k = 0; k < 2; k++) {
            u8 *raw = side[i].raw[k];
            if (!raw || raw == held_input) continue;
            if (rest) erase_picture(raw, RAW); else keep(raw, RAW);
        }
    }
    /* Only ports actually checked by stop can release buffers from an earlier opening. */
    if (!rest) restless |= armed;
    memset(side, 0, sizeof side);
    sides = 0;
    armed = 0;
}

/* ---------------------------------------------------------------- pictures */

static Result colour(const u8 *raw, u16 w, u16 h, void *to, bool large)
{
    Y2RU_ConversionParams p = {
        .input_format = INPUT_YUV422_BATCH, .output_format = OUTPUT_RGB_16_565, .rotation = ROTATION_NONE,
        .block_alignment = large ? BLOCK_LINE : BLOCK_8_BY_8, .input_line_width = w, .input_lines = h,
        .standard_coefficient = colours, .alpha = 0xFF};
    u32 size = 2 * w * h;
    svcClearEvent(turned);
    Result rc = Y2RU_SetConversionParams(&p);
    if (R_SUCCEEDED(rc)) rc = Y2RU_SetSendingYUYV(raw, size, 2 * w, 0);
    /* Eight lines at once: with one line consoles have said "finished" right after the beginning (y2r.h of libctru). */
    if (R_SUCCEEDED(rc)) rc = Y2RU_SetReceiving(to, size, 2 * 8 * w, large ? 0 : GAP);
    if (R_SUCCEEDED(rc)) rc = Y2RU_StartConversion();
    if (R_FAILED(rc)) return rc;
    /* 2 to 8 ms, estimated. Whatever the event says, the last word has the count of what has arrived. */
    if (svcWaitSynchronization(turned, 100 * MS) == 0) {
        for (int i = 0; i < 50; i++) {
            bool all;
            if (Y2RU_IsDoneReceiving(&all) != 0) break;
            if (all) return 0;
            sys_pause(1000);
        }
    }
    bool busy;
    if (Y2RU_StopConversion() != 0 || Y2RU_IsBusyConversion(&busy) != 0 || busy) {
        held_input = raw;
        held_output = to;
        fault = Y2R_STUCK;
        return fault;
    }
    return EYE_LATE;
}
int32_t eye_look(uint32_t ms)
{
    if (fault) return fault;
    if (!sides || !side[0].got || (sides == 2 && !side[1].got)) return EYE_CLOSED;
    Result rc;
    for (int i = 0; i < sides; i++) {
        if ((rc = wait_for(i, ms))) return rc;
        /* at once, and not after the other side: the next picture begins a few milliseconds later */
        side[i].catching ^= 1;
        side[i].seen = true;
        if (R_FAILED(rc = catch(&side[i], side[i].raw[side[i].catching], RAW))) return rc;
    }
    tired = false;
    /* taken back if the chip has not fetched the last one */
    unsigned back = atomic_fetch_and(&turn, BACK) & BACK;
    for (int i = 0; i < sides; i++)
        if ((rc = colour(side[i].raw[side[i].catching ^ 1], EYE_W, EYE_H, tiles[i][back], false))) return rc;
    atomic_fetch_or(&turn, sides == 2 ? READY | PAIR : READY);
    return 0;
}
bool eye_ready(void) { return atomic_load(&turn) & READY; }
bool eye_take(const uint16_t *to[2])
{
    unsigned t = atomic_load(&turn);
    while (t & READY)
        if (atomic_compare_exchange_weak(&turn, &t, (t & BACK) ^ BACK)) {
            to[0] = tiles[0][t & BACK]; to[1] = t & PAIR ? tiles[1][t & BACK] : NULL;
            return true;
        }
    return false;
}
void eye_forget(void)
{
    atomic_store(&turn, 0);
    for (int i = 0; i < 4; i++) {
        u16 **p = &tiles[i / 2][i & 1];
        if (*p && *p != held_output) erase_picture(*p, TILES);
        *p = NULL;
    }
}
/* An image may already be in memory while an older one remains in the cache. */
static Result fresh(const void *p, u32 size)
{
    Result rc = GSPGPU_InvalidateDataCache(p, size);
    if (R_FAILED(rc)) story.cache = rc;
    return rc;
}
bool eye_grey(uint8_t *to)
{
    if (!sides || fault || !side[0].seen) return false;
    const u8 *raw = side[0].raw[side[0].catching ^ 1];
    if (R_FAILED(fresh(raw, RAW))) return false;
    for (u32 y = 0; y < EYE_H; y++, raw += 2 * EYE_W)
        for (u32 x = 0; x < EYE_W; x++) *to++ = raw[2 * (mirrored ? EYE_W - 1 - x : x)];
    return true;
}

/* ---------------------------------------------------------------- a photograph */

/* So many tries for a picture that comes whole, and the time for all of them, in milliseconds */
enum { TRIES = 3, SHOOTS = 2000 };
static bool poor;                                       /* two at once were too much the last time: one try, and no more */
/* The pictures after a change of size are not whole: let some begin and end while nobody receives. */
static void pass(int pictures)
{
    for (Handle h = side[0].begins; pictures; pictures--) {
        if (h) svcClearEvent(h);
        /* a camera that says nothing has had its time then, too */
        if (!h || R_FAILED(svcWaitSynchronization(h, ONE * MS))) sys_pause(1000 * ONE / 2);
    }
}
/* One whole large picture through each of these ports, of the same moment, into raw[0] and raw[1]. What follows goes into raw[2]:
 * nobody wants it, but a port that nobody receives runs over and cannot stop. */
static Result whole(u32 which, u8 *const raw[3], int tries, u64 until)
{
    Result rc = EYE_LATE;
    for (int n = 0; n < tries && sys_tick() < until; n++) {
        rc = CAMU_ClearBuffer(which);
        if (R_SUCCEEDED(rc)) rc = go(which, raw, LARGE);
        for (int i = 0; i < sides && R_SUCCEEDED(rc); i++) {
            if (!(side[i].port & which)) continue;
            rc = wait_for(i, 500);
            if (R_SUCCEEDED(rc)) catch(&side[i], raw[2], LARGE);
        }
        stop(which, SHORT);
        if (rc != EYE_LOST && rc != EYE_LATE) break;
    }
    return rc;
}
/* As points, row by row, in memory of its own */
static Result rows(const u8 *raw, u16 w, u16 h, uint16_t **to)
{
    u32 size = 2 * w * h;
    if (!(*to = room(size))) return EYE_NO_MEMORY;
    Result rc = colour(raw, w, h, *to, true);
    /* Nobody has read here since `room` cleaned it: even if that is refused, the photograph is right. */
    if (R_SUCCEEDED(rc)) { fresh(*to, size); return 0; }
    if (*to != held_output) erase_picture(*to, size);
    *to = NULL;
    return rc;
}
/* The larger size lies ready in the other set of settings, so the camera keeps its light and colours. Two such pictures at once
 * are much for the memory of an old console while it plays and draws (26 December 2026: none of three came whole): then one
 * eye after the other, a twentieth of a second apart. And if that fails, too, what the finder has shown last: who presses gets
 * a picture. */
int32_t eye_shoot(uint16_t *to[2], EyeSize *size)
{
    to[0] = to[1] = NULL;
    if (!sides) return EYE_CLOSED;
    if (fault) return fault;
    u64 start = sys_tick(), until = start + (u64)SHOOTS * (SYSCLOCK_ARM11 / 1000);
    u8 *raw[3] = {NULL, NULL, NULL};
    int way = EYE_AT_ONCE;
    Result rc = 0;
    /* At rest or not: what follows is written into other memory, and the smaller pictures keep theirs. */
    stop(ports, REST);
    /* Leave space to retain this shot and all four preview buffers if stopping fails again. */
    if (keeps > KEPT - ONCE) rc = EYE_NO_MEMORY;
    for (int i = 0; i < 3 && R_SUCCEEDED(rc); i++)
        if ((i < sides || i == 2) && !(raw[i] = room(LARGE))) rc = EYE_NO_MEMORY;
    bool turned_over = R_SUCCEEDED(rc);
    if (turned_over) {
        rc = CAMU_SwitchContext(cameras, CONTEXT_B);
        if (R_SUCCEEDED(rc)) rc = sized(EYE_LARGE_W, EYE_LARGE_H);
    }
    if (R_SUCCEEDED(rc)) {
        pass(2);
        /* the sound that the console wants to be heard with every photograph, however low the volume is */
        CAMU_PlayShutterSound(SHUTTER_SOUND_TYPE_NORMAL);
        rc = whole(ports, raw, sides == 2 && poor ? 1 : TRIES, until);
        if (sides == 2) poor = rc == EYE_LOST || rc == EYE_LATE;
        if (sides == 2 && poor) {
            way = EYE_APART;
            for (int i = 0; i < 2 && (!i || rc == 0); i++) rc = whole(side[i].port, raw, TRIES, until);
        }
    }
    *size = (EyeSize){EYE_LARGE_W, EYE_LARGE_H};
    for (int i = 0; i < sides && R_SUCCEEDED(rc); i++) rc = rows(raw[i], EYE_LARGE_W, EYE_LARGE_H, &to[i]);
    for (int i = 0; i < 3; i++) {
        if (!raw[i] || raw[i] == held_input) continue;
        if (!armed) erase_picture(raw[i], LARGE);
        else { keep(raw[i], LARGE); restless |= armed; }
    }
    if (R_FAILED(rc) && rc != EYE_CLOSED && !fault && side[0].seen && side[sides - 1].seen) {
        way = EYE_FINDER;
        for (int i = 0; i < 2; i++) { eye_shot_free(to[i], *size); to[i] = NULL; }
        *size = (EyeSize){EYE_W, EYE_H};
        rc = 0;
        for (int i = 0; i < sides && R_SUCCEEDED(rc); i++) rc = rows(side[i].raw[side[i].catching ^ 1], EYE_W, EYE_H, &to[i]);
        /* as it is, and not as in the mirror */
        for (u16 *row = to[0]; mirrored && R_SUCCEEDED(rc) && row < to[0] + EYE_W * EYE_H; row += EYE_W)
            for (int x = 0; x < EYE_W / 2; x++) { u16 p = row[x]; row[x] = row[EYE_W - 1 - x]; row[EYE_W - 1 - x] = p; }
    }
    if (R_FAILED(rc)) {
        way = EYE_NONE;
        for (int i = 0; i < 2; i++) { eye_shot_free(to[i], *size); to[i] = NULL; }
    }
    if (rc != EYE_CLOSED) story.shots[way]++;
    if (way == EYE_NONE) story.said = rc;
    /* Never offer a preview buffer to a port that may still be set up for VGA. */
    if (fault || (turned_over && (R_FAILED(CAMU_SwitchContext(cameras, CONTEXT_A)) || R_FAILED(sized(EYE_W, EYE_H))))) {
        eye_close();
        eye_power(false);
    } else {
        if (turned_over && rc != EYE_CLOSED) pass(1);
        eye_again();
    }
    u32 took = (u32)((sys_tick() - start) / (SYSCLOCK_ARM11 / 1000));
    if (took > story.shot) story.shot = took;
    return rc;
}
void eye_shot_free(uint16_t *shot, EyeSize size) { if (shot && shot != held_output) erase_picture(shot, 2u * size.w * size.h); }
