/* SPDX-License-Identifier: GPL-3.0-only */
#include <3ds.h>
#include <3ds/services/cdcchk.h>
#include <malloc.h>
#include <stdlib.h>
#include <string.h>
#include "sys.h"

/* The service writes round and round into memory that it shares with us; its last word is the place where it is. Nothing says
 * whether it writes past our cache, so nothing of ours may lie in there: neither the zeroes from before the beginning, which could
 * come out over the first sounds, nor what was read one round ago (the New ones keep up to 2 MB). */
enum { ROOM = 0x20000 };
_Static_assert(EAR_ROOM == (ROOM - 4) / 2, "all but the last word");
static uint8_t *memory;

/* The microphone contact needs bias while the inline switch is in use.
 * Page and switch observations on 2DS by PeppiDev (Sound3DS, source/headset.c).
 * Keep this service entirely separate from the voice recorder. The application
 * never reads from the small scratch page, including for level measurement. */
enum { BIAS_SIZE = 4096, DETECT = 0x43, ENABLE = 0x80, KEY_PAGE = 100, KEY_REG = 0x2c, KEY_BIT = 2 };
static struct {
    uint8_t *scratch;
    bool codec, mic, closed, sampling, restore;
    uint8_t original;
} jack;

void ear_buttons_stop(void)
{
    if (jack.mic) {
        if (jack.sampling) MICU_StopSampling();
        if (jack.closed) MICU_SetAllowShellClosed(false);
        micExit();
    }
    if (jack.restore) CDCCHK_WriteRegisters2(0, DETECT, &jack.original, 1);
    if (jack.codec) cdcChkExit();
    if (jack.scratch) {
        memset(jack.scratch, 0, BIAS_SIZE);
        sys_clean(jack.scratch, BIAS_SIZE);
        free(jack.scratch);
    }
    memset(&jack, 0, sizeof jack);
}

static bool ear_enable_buttons(void)
{
    if (R_FAILED(sys_offered("cdc:CHK")) || R_FAILED(sys_offered("mic:u"))) return false;
    srvSetBlockingPolicy(true);
    Result r = cdcChkInit();
    srvSetBlockingPolicy(false);
    if (R_FAILED(r)) return false;
    jack.codec = true;
    if (R_FAILED(CDCCHK_ReadRegisters2(0, DETECT, &jack.original, 1))) return false;
    jack.scratch = memalign(0x1000, BIAS_SIZE);
    if (!jack.scratch) return false;
    memset(jack.scratch, 0, BIAS_SIZE);
    sys_clean(jack.scratch, BIAS_SIZE);
    srvSetBlockingPolicy(true);
    r = micInit(jack.scratch, BIAS_SIZE);
    srvSetBlockingPolicy(false);
    if (R_FAILED(r)) return false;
    jack.mic = true;
    if (R_FAILED(MICU_SetAllowShellClosed(true))) return false;
    jack.closed = true;
    if (R_FAILED(MICU_StartSampling(MICU_ENCODING_PCM16_SIGNED, MICU_SAMPLE_RATE_8180, 0,
                                    micGetSampleDataSize(), true))) return false;
    jack.sampling = true;
    if (!(jack.original & ENABLE)) {
        /* Keep the jack debounce. Status bits 6..5 are read-only. */
        uint8_t detect = ENABLE | (jack.original & 0x1c) | 2;
        jack.restore = true;
        if (R_FAILED(CDCCHK_WriteRegisters2(0, DETECT, &detect, 1))) return false;
    }
    return true;
}

int32_t ear_button(void)
{
    if (memory) return EAR_BUSY;
#ifndef NDEBUG
    extern uint32_t ear_fake_button(void);
    uint32_t v = ear_fake_button();
    if (v) {
        if (jack.codec) ear_buttons_stop();
        return v == 3 ? EAR_BROKEN : (v == 2);
    }
#endif
    uint8_t value = 0;
    if ((jack.sampling || ear_enable_buttons()) &&
        R_SUCCEEDED(CDCCHK_ReadRegisters2(KEY_PAGE, KEY_REG, &value, 1)))
        return (value & KEY_BIT) != 0;
    ear_buttons_stop();
    return EAR_BROKEN;
}

void ear_stop(void)
{
    if (!memory) return;
    MICU_StopSampling();
    MICU_SetPower(false);
    micExit();
    free(memory);
    memory = NULL;
}
int32_t ear_start(int gain)
{
    if (memory) return EAR_BUSY;
    ear_buttons_stop();
    uint8_t *p = memalign(0x1000, ROOM);
    if (!p) return EAR_NO_MEMORY;
    memset(p, 0, ROOM);
    sys_clean(p, ROOM);
    Result rc = sys_offered("mic:u");
    srvSetBlockingPolicy(true);                         /* never wait for a service that others have filled */
    if (R_SUCCEEDED(rc)) rc = micInit(p, ROOM);
    srvSetBlockingPolicy(false);
    if (R_FAILED(rc)) { free(p); return rc; }
    memory = p;
    rc = MICU_SetPower(true);
    if (R_SUCCEEDED(rc)) rc = MICU_SetGain(gain);
    if (R_SUCCEEDED(rc)) rc = MICU_StartSampling(MICU_ENCODING_PCM16_SIGNED, MICU_SAMPLE_RATE_16360, 0, 2 * EAR_ROOM, true);
    if (R_FAILED(rc)) ear_stop();
    return rc;
}
int32_t ear_at(void)
{
    if (memory) sys_clean(memory + ROOM - 32, 32);
    uint32_t n = memory ? micGetLastSampleOffset() : ROOM;
    return n > 2 * EAR_ROOM || (n & 1) ? EAR_BROKEN : (int32_t)(n / 2);
}
bool ear_copy(uint32_t at, int16_t *to, uint32_t n)
{
    if (!memory || at > EAR_ROOM || n > EAR_ROOM - at) return false;
    /* The last line also holds the service's cursor. It all belongs to this page-aligned ring. */
    uint32_t first = 2 * at & ~31u, end = (2 * (at + n) + 31) & ~31u;
    if (n) sys_clean(memory + first, end - first);
    memcpy(to, memory + 2 * at, 2 * n);
    return true;
}
