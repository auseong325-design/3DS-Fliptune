/* SPDX-License-Identifier: GPL-3.0-only */
/* The two ways to the speakers. Everything here is called by the thread of the output, except on_dsp, which NDSP calls in its own
 * thread after every frame of the DSP (4.9 ms), in front of all others and on a stack of 4 KB. */
#include <3ds.h>
#include <opendsp.h>
#include <stdatomic.h>
#include <string.h>
#include "sys.h"

/* ---------------------------------------------------------------- NDSP with OpenDSP */
static ndspWaveBuf pieces[DSP_PIECES];
static int16_t *dsp_memory;
static uint32_t next_piece;
static volatile uint32_t longest;       /* ticks between two calls of on_dsp */
static uint64_t called;
static volatile int low;
static volatile bool guard, cut;
/* The music ends with this piece. If the DSP has nothing more to play behind any other one, it ran dry. */
static volatile bool final[DSP_PIECES];
static bool ran;
static atomic_bool dry;

static bool waits(const ndspWaveBuf *w) { return w->status == NDSP_WBUF_QUEUED || w->status == NDSP_WBUF_PLAYING; }
/* It has played all that it had. Was that the end? */
static bool ended(void)
{
    int i = next_piece;
    for (int n = 0; n < DSP_PIECES; n++) {
        i = (i + DSP_PIECES - 1) % DSP_PIECES;
        if (!waits(&pieces[i])) return final[i];        /* what waits behind it has come too late */
    }
    return true;
}
static void on_dsp(void *p)
{
    (void)p;
    uint64_t now = svcGetSystemTick();
    if (called && now - called > longest) longest = now - called;
    called = now;
    /* The frame that has just been made. Where the queue runs dry, NDSP has to start the channel again, and only after this. */
    bool runs = ndspChnIsPlaying(0);
    if (ran && !runs && !cut && !ended()) atomic_store(&dry, true);
    ran = runs;
    int left = 0;
    for (int i = 0; i < DSP_PIECES; i++) left += waits(&pieces[i]);
    if (guard && !sys_headset()) {
        guard = false;
        cut = true;
        ndspSetMasterVol(0);    /* goes to the DSP with the frame that is about to be sent */
        sys_wake(EV_VOICE);
        sys_wake(EV_MAIN);
    } else if (left <= low) sys_wake(EV_VOICE);
}
int32_t dsp_open(float rate)
{
    dsp_memory = linearMemAlign(DSP_PIECES * DSP_PIECE * 4, 0x80);
    if (!dsp_memory) return -1;
    Result rc = sys_offered("dsp::DSP");
    srvSetBlockingPolicy(true);                         /* never wait for a service that others have filled */
    if (R_SUCCEEDED(rc)) rc = opendspInit();
    srvSetBlockingPolicy(false);
    if (R_FAILED(rc)) { linearFree(dsp_memory); dsp_memory = NULL; return rc; }
    memset(pieces, 0, sizeof pieces);
    for (int i = 0; i < DSP_PIECES; i++) pieces[i].data_pcm16 = dsp_memory + i * DSP_PIECE * 2;
    next_piece = 0;
    low = -1;
    guard = cut = ran = false;
    atomic_store(&dry, false);
    called = longest = 0;
    /* The console is set to mono, stereo or surround; the last one would make something else out of music. */
    if (ndspGetOutputMode() != NDSP_OUTPUT_MONO) ndspSetOutputMode(NDSP_OUTPUT_STEREO);
    ndspSetClippingMode(NDSP_CLIP_NORMAL);  /* the soft one bends every loud sound */
    ndspChnReset(0);
    ndspChnSetInterp(0, rate == (float)NDSP_SAMPLE_RATE ? NDSP_INTERP_NONE : NDSP_INTERP_POLYPHASE);
    ndspChnSetRate(0, rate);
    ndspChnSetFormat(0, NDSP_FORMAT_STEREO_PCM16);
    ndspChnSetMix(0, (float[12]){ 1, 1 });
    ndspSetCallback(on_dsp, NULL);
    return 0;
}
void dsp_close(void)
{
    ndspSetCallback(NULL, NULL);
    opendspExit();
    linearFree(dsp_memory);
    dsp_memory = NULL;
}
int16_t *dsp_room(void) { return waits(&pieces[next_piece]) ? NULL : dsp_memory + next_piece * DSP_PIECE * 2; }
void dsp_send(uint32_t frames, bool end)
{
    ndspWaveBuf *w = &pieces[next_piece];
    final[next_piece] = end;
    w->nsamples = frames;
    DSP_FlushDataCache(w->data_pcm16, (frames * 4 + 31) & ~31u);    /* whole lines, as OpenDSP's own players do */
    ndspChnWaveBufAdd(0, w);
    next_piece = (next_piece + 1) % DSP_PIECES;
}
uint32_t dsp_waiting(void)
{
    uint32_t n, seen, played;
    do {
        seen = ndspGetFrameCount();
        n = played = 0;
        for (int i = 0; i < DSP_PIECES; i++) {
            if (!waits(&pieces[i])) continue;
            n += pieces[i].nsamples;
            if (pieces[i].sequence_id == ndspChnGetWaveBufSeq(0)) played = ndspChnGetSamplePos(0);
        }
    } while (seen != ndspGetFrameCount());
    return n > played ? n - played : 0;
}
bool dsp_dry(void) { return atomic_exchange(&dry, false); }
void dsp_low(int n) { low = n; }
void dsp_guard(bool on) { guard = on; }
bool dsp_cut(void) { return cut; }
bool dsp_empty(void)
{
    ndspChnWaveBufClear(0);
    /* The first frame may have been on its way already, the second one carries the news, after the third the DSP has read it. */
    uint32_t from = ndspGetFrameCount();
    for (int i = 0; i < 60; i++) {
        if (ndspGetFrameCount() - from >= 3) return true;
        sys_pause(1000);
    }
    return false;
}
void dsp_heard(void)
{
    cut = false;
    ndspSetMasterVol(1);
}
uint32_t dsp_longest(void) { return longest / (SYSCLOCK_ARM11 / 1000); }

/* ---------------------------------------------------------------- CSND: two channels that go round */
static int16_t *ring;
static int left_channel, right_channel;

/* The sound process marks the first command of a list when it is through. libctru waits for that mark for ever, this gives up. */
static volatile uint8_t *first_command(void) { return (volatile uint8_t *)csndAddCmd(0x300) - 4; }
static bool run_commands(const volatile uint8_t *done)
{
    if (R_FAILED(csndExecCmds(false))) return false;
    for (int i = 0; i < 1000 && !*done; i++) sys_pause(100);
    return *done;
}
static bool stop(void)
{
    volatile uint8_t *done = first_command();
    CSND_SetPlayState(left_channel, 0);
    CSND_SetPlayState(right_channel, 0);
    if (!run_commands(done)) return false;
    /* The list tells the state at its beginning, so the answer to "are they still?" needs another one. */
    for (int i = 0; i < 10; i++) {
        if (!run_commands(first_command())) return false;
        if (!csndGetChnInfo(left_channel)->active && !csndGetChnInfo(right_channel)->active) return true;
        sys_pause(1000);
    }
    return false;
}
int32_t csnd_open(void)
{
    ring = linearMemAlign(CSND_RING * 4, 0x80);
    if (!ring) return -1;
    Result rc = sys_offered("csnd:SND");
    srvSetBlockingPolicy(true);
    if (R_SUCCEEDED(rc)) rc = csndInit();
    srvSetBlockingPolicy(false);
    if (R_SUCCEEDED(rc)) {
        left_channel = right_channel = -1;
        for (int i = 0; i < 32; i++) {
            if (!(csndChannels >> i & 1)) continue;
            if (left_channel < 0) left_channel = i;
            else { right_channel = i; break; }
        }
        if (right_channel >= 0) return 0;
        csndExit();
        rc = -2;
    }
    linearFree(ring);
    ring = NULL;
    return rc;
}
int16_t *csnd_memory(void) { return ring; }
void csnd_flush(uint32_t from, uint32_t frames)
{
    /* Whole lines of the cache: nobody says what the system does with a piece that begins or ends inside of one. */
    uint32_t end = (from + frames + 15) & ~15u;
    from &= ~15u;
    CSND_FlushDataCache(ring + from, (end - from) * 2);
    CSND_FlushDataCache(ring + CSND_RING + from, (end - from) * 2);
}
int32_t csnd_start(uint32_t timer, uint64_t *t0, uint64_t *t1)
{
    volatile uint8_t *done = first_command();
    for (int right = 0; right < 2; right++) {
        u32 at = osConvertVirtToPhys(ring + right * CSND_RING), volume = right ? 0x8000u << 16 : 0x8000u;
        CSND_SetChnRegs(SOUND_ENABLE | SOUND_CHANNEL(right ? right_channel : left_channel) | SOUND_REPEAT | SOUND_FORMAT_16BIT |
                        timer << 16, at, at, CSND_RING * 2, volume, volume);
    }
    *t0 = svcGetSystemTick();
    bool ok = run_commands(done);
    *t1 = svcGetSystemTick();
    return ok ? 0 : -3;
}
int csnd_runs(void)
{
    if (!run_commands(first_command())) return -1;
    return csndGetChnInfo(left_channel)->active && csndGetChnInfo(right_channel)->active;
}
void csnd_close(void)
{
    bool still = stop();
    csndExit();
    /* Channels that did not answer may go on reading: better to lose 32 KB than to let them play what comes there next. */
    if (still) linearFree(ring);
    ring = NULL;
}
