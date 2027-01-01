/* SPDX-License-Identifier: MIT */
#ifndef LIBXMP_FTM_EXTRA_H
#define LIBXMP_FTM_EXTRA_H
#include "common.h"

#define FTM_EXTRA_MAGIC 0x46544d4eu
#define HAS_FTM(x) ((x).extra && *(const uint32 *)(x).extra == FTM_EXTRA_MAGIC)

/* Immutable fractional pitch per compiled tick, allocated only for measures
 * that use it. Runtime playback and seeking never evaluate module scripts. */
struct ftm_extra {
    uint32 magic;
    int16 *pitch[256];
};

#endif
