// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <stdint.h>

enum { SEGA_PAGE = 4096, SEGA_PAGES = 0x800000 / SEGA_PAGE };

// Monotonic order through playback and seeks. An earlier snapshot owns the
// first 'count' entries. Later-touched pages come from the original image.
typedef struct {
    unsigned count;
    uint16_t order[SEGA_PAGES];
    uint8_t seen[SEGA_PAGES];
} sega_pages;

static inline void sega_written(sega_pages *pages, uint32_t address)
{
    unsigned i = address / SEGA_PAGE;
    if (pages && i < SEGA_PAGES && !pages->seen[i]) {
        pages->seen[i] = 1;
        pages->order[pages->count++] = i;
    }
}

void ft_sega_arm_track(void *cpu, sega_pages *pages);
void ft_sega_yam_track(void *yam, sega_pages *pages);
uint8_t *ft_sega_saturn_setup(void *state, sega_pages *pages);
uint8_t *ft_sega_dreamcast_setup(void *state, sega_pages *pages);
unsigned ft_sega_levels(void *yam, uint8_t *levels);
