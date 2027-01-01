/* SPDX-License-Identifier: MIT */
#ifndef LIBXMP_PUMA_EXTRAS_H
#define LIBXMP_PUMA_EXTRAS_H
#include "common.h"

#define PUMA_EXTRAS_MAGIC 0x50554d41u

struct puma_program {
    unsigned count;
    uint8 op[64][4];
};

struct puma_module {
    uint32 magic;
    struct puma_program program[32][2];
};

struct puma_channel {
    uint32 magic;
    int pc[2], left[2];
    int first, last, wave, step;
    int level, period, bend;
};

#define HAS_PUMA(x) ((x).extra && *(const uint32 *)(x).extra == PUMA_EXTRAS_MAGIC)
#define PUMA_CHAN(x) ((struct puma_channel *)(x)->extra)

struct channel_data;
void ft_puma_tick(struct context_data *, struct channel_data *, int);

#endif
