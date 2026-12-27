/* SPDX-License-Identifier: GPL-3.0-only */
#include <3ds.h>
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
