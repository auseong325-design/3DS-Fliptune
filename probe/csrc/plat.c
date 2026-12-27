/* SPDX-License-Identifier: GPL-3.0-only */
#include <3ds.h>
#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <opendsp.h>
#include "plat.h"

u32 __stacksize__ = 256 * 1024;

static AptLog apt_log;
static aptHookCookie apt_cookie;
static bool has_ptmu, lights = true;
static void (*leaving)(void);
static u8 *mic_mem; static u32 mic_size;

static void on_apt(APT_HookType t, void *p)
{
    (void)p;
    u64 now = svcGetSystemTick();
    /* the sound stops before the console goes anywhere: one output goes round by itself, the other loses its processor on the way */
    if (t == APTHOOK_ONSUSPEND || t == APTHOOK_ONSLEEP) {
        if (mic_mem) MICU_StopSampling();       /* a recording with a hole in it is thrown away anyway */
        p_light(true);                          /* nobody else would know that the screens are dark */
        if (leaving) leaving();
    }
    switch (t) {
    case APTHOOK_ONSUSPEND: apt_log.suspend++; apt_log.t_suspend = now; break;
    case APTHOOK_ONRESTORE: apt_log.restore++; apt_log.t_restore = now; break;
    case APTHOOK_ONSLEEP:   apt_log.sleep++;   apt_log.t_sleep = now; break;
    case APTHOOK_ONWAKEUP:  apt_log.wakeup++;  apt_log.t_wakeup = now; break;
    case APTHOOK_ONEXIT:    apt_log.exit++; break;
    default: break;
    }
}

bool p_init(void (*fn)(void))
{
    if (R_FAILED(gspInit())) return false;      /* gfxInit would not look, and write to a screen that is not there */
    leaving = fn;
    gfxInit(GSP_BGR8_OES, GSP_BGR8_OES, false);
    has_ptmu = R_SUCCEEDED(ptmuInit());
    aptHook(&apt_cookie, on_apt, NULL);
    return true;
}
void p_exit(void)
{
    p_light(true);
    aptUnhook(&apt_cookie);
    if (has_ptmu) ptmuExit();
    gfxExit(); gspExit();
}
/* The system wants the program to end while something of it still hangs: say goodbye properly, but give no memory back that may still be in use. */
void p_abandon(void)
{
    p_light(true);
    aptExit(); APT_CloseApplication(NULL, 0, 0);
    svcExitProcess();
}
static volatile bool gone;
/* without the right to draw every wait for a picture would last for ever */
bool p_loop(void) { if (!gone && (!aptMainLoop() || !gspHasGpuRight())) gone = true; if (!gone) hidScanInput(); return !gone; }
bool p_gone(void) { return gone; }
#ifdef SIM
void p_sim_gone(void) { gone = true; }
void p_sim_away(void) { on_apt(APTHOOK_ONSUSPEND, NULL); svcSleepThread(1500000000ll); on_apt(APTHOOK_ONRESTORE, NULL); }
void p_sim_sleep(void) { on_apt(APTHOOK_ONSLEEP, NULL); svcSleepThread(1000000000ll); on_apt(APTHOOK_ONWAKEUP, NULL); }
#endif
uint32_t p_thread_id(void) { u32 id = 0; svcGetThreadId(&id, CUR_THREAD_HANDLE); return id; }
void p_aptlog(AptLog *a) { *a = apt_log; }
uint64_t p_tick(void) { return svcGetSystemTick(); }
void p_sleep_us(uint32_t us) { svcSleepThread((s64)us * 1000); }
uint32_t p_keys(void) { return hidKeysDown(); }
bool p_touch(int *x, int *y) { touchPosition t; if (!(hidKeysDown() & KEY_TOUCH)) return false; hidTouchRead(&t); *x = t.px; *y = t.py; return true; }
int p_headset(void) { return osIsHeadsetConnected(); }
int p_lid(void) { u8 s = 1; if (!has_ptmu || R_FAILED(PTMU_GetShellState(&s))) return -1; return s; }
int p_volume(void) { u8 v = 0; return R_SUCCEEDED(HIDUSER_GetSoundVolume(&v)) ? v : -1; }
float p_slider(void) { return osGet3DSliderState(); }
void p_speedup(bool on) { osSetSpeedupEnable(on); }
void p_allow_sleep(bool on) { aptSetSleepAllowed(on); }
void p_allow_home(bool on) { aptSetHomeAllowed(on); }

/* gsp::Lcd lets in only a few programs at a time, and the HOME menu is one of them. Whoever keeps it open makes HOME and POWER
   wait for ever (seen on a 3DS XL and a New 3DS XL with version 0.1.0). So it is open for the length of one call,
   and never waited for: a full service says so at once. */
static bool light_once(bool on)
{
    srvSetBlockingPolicy(true); Result rc = gspLcdInit(); srvSetBlockingPolicy(false);
    if (R_FAILED(rc)) return false;
    rc = on ? GSPLCD_PowerOnAllBacklights() : GSPLCD_PowerOffAllBacklights();
    gspLcdExit();
    return R_SUCCEEDED(rc);
}
bool p_light(bool on)
{
    if (on == lights) return true;
    /* dark is a wish; light is a must */
    for (int i = on ? 100 : 5; i > 0; i--) { if (light_once(on)) { lights = on; return true; } svcSleepThread(10000000); }
    return false;
}
int p_core1(int percent)
{
    u32 got = 0;
    if (R_FAILED(APT_SetAppCpuTimeLimit(percent)) || R_FAILED(APT_GetAppCpuTimeLimit(&got))) return -1;
    return got;
}
int p_core_id(void) { return svcGetProcessorID(); }
void p_clock(char out[20]) { time_t t = time(NULL); struct tm *m = gmtime(&t); strftime(out, 20, "%Y%m%d-%H%M%S", m); }

static u32 largest(bool linear, u32 top)
{
    u32 lo = 0, hi = top;
    while (hi - lo > 0x10000) {
        /* volatile: a block that is only given back again is left out by the compiler, and then every size fits */
        u32 mid = lo + (hi - lo) / 2; void *volatile p = linear ? linearAlloc(mid) : malloc(mid);
        if (p) { if (linear) linearFree(p); else free(p); lo = mid; } else hi = mid;
    }
    return lo;
}
void p_sysinfo(SysInfo *s)
{
    memset(s, 0, sizeof *s);
    u8 v = 0xFF; bool b = false; s64 q = 0; bool has_cfgu = R_SUCCEEDED(cfguInit());
    s->model = has_cfgu && R_SUCCEEDED(CFGU_GetSystemModel(&v)) ? v : -1;
    s->region = has_cfgu && R_SUCCEEDED(CFGU_SecureInfoGetRegion(&v)) ? v : -1;
    s->language = has_cfgu && R_SUCCEEDED(CFGU_GetSystemLanguage(&v)) ? v : -1;
    if (has_cfgu) cfguExit();                   /* nothing is held that is not needed all the time */
    s->is_new = R_SUCCEEDED(APT_CheckNew3DS(&b)) ? b : -1;
    s->homebrew = envIsHomebrew(); s->runflags = envGetSystemRunFlags();
    s->memtype = osGetApplicationMemType(); s->kernel = osGetKernelVersion();
    if (R_SUCCEEDED(svcGetSystemInfo(&q, 0x10000, 0))) s->luma = (u32)q;
    s->app_total = osGetMemRegionSize(MEMREGION_APPLICATION); s->app_free = osGetMemRegionFree(MEMREGION_APPLICATION); if (s->app_free > s->app_total) s->app_free = 0;
    void *v0 = vramAlloc(0x80); vramFree(v0);      /* the pool is only counted once it has been used */
    s->linear_free = linearSpaceFree(); s->vram_free = vramSpaceFree();
    s->heap_block = largest(false, 256u << 20); s->linear_block = largest(true, 256u << 20);
    s->battery = has_ptmu && R_SUCCEEDED(PTMU_GetBatteryLevel(&v)) ? v : -1;
    s->charging = has_ptmu && R_SUCCEEDED(PTMU_GetBatteryChargeState(&v)) ? v : -1;
    s->wifi = osGetWifiStrength();
}

void *p_thread(void (*fn)(void *), void *arg, uint32_t stack, int prio, int core) { return threadCreate(fn, arg, stack, prio, core, false); }
bool p_join(void *t, uint32_t ms)
{
    if (!t) return true;
    if (threadJoin(t, (u64)ms * 1000000ull) != 0) return false;
    svcSleepThread(2000000);                    /* it says it is finished a few instructions before it is */
    threadFree(t);
    return true;
}
int p_prio(void) { s32 p = 0x30; svcGetThreadPriority(&p, CUR_THREAD_HANDLE); return p; }
void p_set_prio(int prio) { svcSetThreadPriority(CUR_THREAD_HANDLE, prio); }

void *p_linear(uint32_t size) { return linearMemAlign(size, 0x80); }
void p_linear_free(void *p) { if (p) linearFree(p); }
void p_flush(const void *p, uint32_t size) { GSPGPU_FlushDataCache(p, size); }

void *p_open(const char *path, const char *mode) { FILE *f = fopen(path, mode); if (f) setvbuf(f, NULL, _IONBF, 0); return f; }
int p_read(void *f, void *b, uint32_t n) { return fread(b, 1, n, f); }
int p_write(void *f, const void *b, uint32_t n) { return fwrite(b, 1, n, f); }
bool p_seek(void *f, uint32_t pos) { return fseek(f, pos, SEEK_SET) == 0; }
bool p_close(void *f) { int a = fflush(f), b = fclose(f); return a == 0 && b == 0; }
bool p_mkdir(const char *p) { struct stat s; if (stat(p, &s) == 0) return S_ISDIR(s.st_mode); return mkdir(p, 0777) == 0; }
bool p_remove(const char *p) { return remove(p) == 0; }
bool p_rename(const char *a, const char *b) { return rename(a, b) == 0; }
bool p_exists(const char *p) { struct stat s; return stat(p, &s) == 0; }

void p_blit(int screen, const uint16_t *px, int w, int h)
{
    if (gone) return;
    gfxScreen_t g = screen ? GFX_BOTTOM : GFX_TOP;
    u16 fh, fw; u8 *fb = gfxGetFramebuffer(g, GFX_LEFT, &fh, &fw);
    if (!fb || fw < w || fh < h) return;
    /* the glass is turned on its side: one column of the picture is one row of memory, bottom to top */
    for (int x0 = 0; x0 < w; x0 += 16) {
        int x1 = x0 + 16 < w ? x0 + 16 : w;
        for (int y = 0; y < h; y++) {
            const uint16_t *s = px + y * w + x0; u8 *d = fb + (x0 * fh + (fh - 1 - y)) * 3;
            for (int x = x0; x < x1; x++, d += fh * 3) {
                unsigned c = *s++, r = c >> 11, gg = c >> 5 & 63, b = c & 31;
                d[0] = b << 3 | b >> 2; d[1] = gg << 2 | gg >> 4; d[2] = r << 3 | r >> 2;
            }
        }
    }
    GSPGPU_FlushDataCache(fb, fw * fh * 3);
    gfxScreenSwapBuffers(g, false);
}

/* ---- NDSP */
#define NBUF 8
static ndspWaveBuf wave[NBUF];
static s16 *wave_mem;
static int wave_frames, wave_count;
static LightEvent dsp_tick;
static bool ndsp_is_open;
static u32 dropped_before;
static void on_ndsp(void *p) { (void)p; LightEvent_Signal(&dsp_tick); }
int32_t p_ndsp_open(void)
{
    LightEvent_Init(&dsp_tick, RESET_ONESHOT);
    dropped_before = ndspGetDroppedFrames();
    Result rc = opendspInit();
    if (R_FAILED(rc)) return rc;
    ndsp_is_open = true;
    ndspSetOutputMode(NDSP_OUTPUT_STEREO);
    ndspSetCallback(on_ndsp, NULL);
    return 0;
}
bool p_ndsp_start(int frames, int count)
{
    if (!ndsp_is_open || count > NBUF) return false;
    if (!wave_mem || wave_frames * wave_count < frames * count) {
        if (wave_mem) linearFree(wave_mem);
        wave_mem = linearMemAlign(frames * count * 4, 0x80);
    }
    if (!wave_mem) return false;
    memset(wave, 0, sizeof wave);
    wave_frames = frames; wave_count = count;
    for (int i = 0; i < count; i++) wave[i].data_pcm16 = wave_mem + i * frames * 2;
    ndspChnReset(0);
    ndspChnSetInterp(0, NDSP_INTERP_NONE);
    ndspChnSetRate(0, (float)NDSP_SAMPLE_RATE);
    ndspChnSetFormat(0, NDSP_FORMAT_STEREO_PCM16);
    float mix[12] = {1.0f, 1.0f};
    ndspChnSetMix(0, mix);
    return true;
}
int p_ndsp_free(void) { for (int i = 0; i < wave_count; i++) if (wave[i].status == NDSP_WBUF_FREE || wave[i].status == NDSP_WBUF_DONE) return i; return -1; }
int16_t *p_ndsp_buf(int i) { return wave[i].data_pcm16; }
void p_ndsp_queue(int i, int frames)
{
    wave[i].nsamples = frames; wave[i].status = NDSP_WBUF_FREE; wave[i].looping = false;
    DSP_FlushDataCache(wave[i].data_pcm16, frames * 4);
    ndspChnWaveBufAdd(0, &wave[i]);
}
int p_ndsp_waiting(void) { int n = 0; for (int i = 0; i < wave_count; i++) n += wave[i].status == NDSP_WBUF_QUEUED || wave[i].status == NDSP_WBUF_PLAYING; return n; }
bool p_ndsp_wait(uint32_t us) { return LightEvent_WaitTimeout(&dsp_tick, (s64)us * 1000) == 0; }
uint32_t p_ndsp_frames(void) { return ndspGetFrameCount(); }
uint32_t p_ndsp_dropped(void) { return ndspGetDroppedFrames() - dropped_before; }
bool p_ndsp_stop(void)
{
    if (!ndsp_is_open) return true;
    ndspChnWaveBufClear(0);
    u32 from = ndspGetFrameCount();             /* the DSP hears of it with its next frame, 5 ms each */
    for (int i = 0; i < 200; i++) { if (ndspGetFrameCount() - from >= 2) return true; svcSleepThread(1000000); }
    return false;
}
void p_ndsp_close(void)
{
    if (!ndsp_is_open) return;
    ndspSetCallback(NULL, NULL);
    opendspExit();
    ndsp_is_open = false;
    if (wave_mem) { linearFree(wave_mem); wave_mem = NULL; }
}
int32_t p_ndsp_load(float *now, float *peak)
{
    if (!ndsp_is_open) return -1;
    opendspStats s = { .struct_size = sizeof s };
    Result rc = opendspGetStats(&s, true);
    if (R_FAILED(rc)) return rc;
    *now = s.load; *peak = s.load_max;
    return 0;
}

/* ---- CSND: two looping channels started by one list of commands */
static int ch_l = -1, ch_r = -1;
int32_t p_csnd_open(uint32_t *channels)
{
    Result rc = csndInit();
    if (R_FAILED(rc)) return rc;
    *channels = csndChannels; ch_l = ch_r = -1;
    for (int i = 0; i < 32; i++) if (csndChannels >> i & 1) { if (ch_l < 0) ch_l = i; else if (ch_r < 0) { ch_r = i; break; } }
    if (ch_r < 0) { csndExit(); return -2; }
    return 0;
}
/* The sound process marks the first command of a list when it is through; libctru waits on that mark for ever, this one gives up. */
static vu8 *csnd_head(void) { return (vu8 *)csndAddCmd(0x300) - 4; }
static bool csnd_run(vu8 *done, uint32_t ms)
{
    u64 end = svcGetSystemTick() + (u64)ms * 268111;
    if (R_FAILED(csndExecCmds(false))) return false;
    while (!*done) { if (svcGetSystemTick() > end) return false; svcSleepThread(100000); }
    return true;
}
int32_t p_csnd_start(const int16_t *left, const int16_t *right, uint32_t frames, uint32_t timer, uint64_t *t0, uint64_t *t1)
{
    u32 size = frames * 2;
    CSND_FlushDataCache(left, size); CSND_FlushDataCache(right, size);
    vu8 *h = csnd_head();
    for (int k = 0; k < 2; k++) {
        const s16 *d = k ? right : left; u32 pa = osConvertVirtToPhys(d), vol = k ? 0x8000u << 16 : 0x8000u;
        CSND_SetChnRegs(SOUND_ENABLE | SOUND_CHANNEL(k ? ch_r : ch_l) | SOUND_REPEAT | SOUND_FORMAT_16BIT | (timer << 16), pa, pa, size, vol, vol);
    }
    *t0 = svcGetSystemTick();
    bool ok = csnd_run(h, 200);
    *t1 = svcGetSystemTick();
    return ok ? 0 : -3;
}
int p_csnd_playing(void)
{
    if (ch_r < 0 || !csnd_run(csnd_head(), 50)) return -1;
    return csndGetChnInfo(ch_l)->active != 0 && csndGetChnInfo(ch_r)->active != 0;
}
bool p_csnd_stop(void)
{
    if (ch_r < 0) return true;
    vu8 *h = csnd_head(); CSND_SetPlayState(ch_l, 0); CSND_SetPlayState(ch_r, 0);
    if (!csnd_run(h, 100)) return false;
    /* the list was carried out; now ask, because its first entry was answered before the stop */
    for (int i = 0; i < 10; i++) {
        if (!csnd_run(csnd_head(), 50)) return false;
        if (!csndGetChnInfo(ch_l)->active && !csndGetChnInfo(ch_r)->active) return true;
        svcSleepThread(4000000);
    }
    return false;
}
void p_csnd_close(void) { if (ch_r < 0) return; p_csnd_stop(); csndExit(); ch_l = ch_r = -1; }

/* ---- the microphone listens to the speakers */
int32_t p_mic_open(uint32_t size, int gain)
{
    mic_mem = memalign(0x1000, size); mic_size = size;
    if (!mic_mem) return -1;
    memset(mic_mem, 0, size);
    Result rc = micInit(mic_mem, size);
    if (R_FAILED(rc)) { free(mic_mem); mic_mem = NULL; return rc; }
    if (R_FAILED(rc = MICU_SetPower(true)) || R_FAILED(rc = MICU_SetGain(gain))) { p_mic_close(); return rc; }
    return 0;
}
int32_t p_mic_start(void) { return mic_mem ? MICU_StartSampling(MICU_ENCODING_PCM16_SIGNED, MICU_SAMPLE_RATE_32730, 0, micGetSampleDataSize() & ~1u, false) : -1; }
int p_mic_stop(const int16_t **data)
{
    if (!mic_mem) return -1;
    /* the block holds four seconds and no recording is that long: if it is no longer sampling, something is wrong */
    bool on = false; Result a = MICU_IsSampling(&on); u32 end = micGetLastSampleOffset(), room = micGetSampleDataSize() & ~1u;
    Result b = MICU_StopSampling();
    if (R_FAILED(a) || R_FAILED(b) || !on || end > room || (end & 1) || room > mic_size) return -2;
    *data = (const int16_t *)mic_mem;
    return end / 2;
}
void p_mic_close(void) { if (!mic_mem) return; MICU_SetPower(false); micExit(); free(mic_mem); mic_mem = NULL; }
