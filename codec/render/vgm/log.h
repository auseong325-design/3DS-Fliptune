// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include "tags.h"
#include <string.h>

enum { LOG_LIMIT = 8 << 20, S98_DEVICES = 16 };
// A standard VGM header has only one clock and AY variant per pair.
typedef struct {
    uint32_t hz;
    uint8_t slot, second, pan, ym;
} s98_device_t;
typedef struct {
    s98_device_t device[S98_DEVICES];
    unsigned count;
} s98_setup_t;

// Transcribe once on open. The rack then sees its usual commands, including for
// silent seeks, snapshots and the transition from the last loop into a fade.
typedef struct {
    uint8_t *data;
    uint32_t used, cap, ticks, fraction;
} log_t;

static inline void put32(uint8_t *p, uint32_t x)
{
    p[0] = x; p[1] = x >> 8; p[2] = x >> 16; p[3] = x >> 24;
}
bool emit(log_t *l, unsigned cmd, unsigned a, unsigned b);
bool elapse(log_t *l, uint32_t count, uint32_t num, uint32_t den);
bool transcribe(decoder_t *d, track_info_t *info, uint8_t **file, uint32_t *size, s98_setup_t *setup);
uint8_t *log_space(log_t *l, unsigned n);
bool mdx(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
unsigned zx_kind(const char *ext);
bool zx_tracker(log_t *l, track_info_t *info, const uint8_t *p, unsigned n, unsigned kind);
bool spectrum(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
bool atari(log_t *, track_info_t *, const uint8_t *, unsigned, unsigned);
bool ym(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
bool cmf(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
bool dosfm(log_t *, track_info_t *, const uint8_t *, unsigned);
bool dro(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
bool rix(log_t *, track_info_t *, const uint8_t *, unsigned, unsigned);
bool d00(log_t *, track_info_t *, const uint8_t *, unsigned, unsigned);
bool rol(log_t *, const char *, const uint8_t *, unsigned);
bool admod(log_t *, track_info_t *, const uint8_t *, unsigned);
bool lds(log_t *, track_info_t *, const uint8_t *, unsigned);
bool ksm(log_t *, track_info_t *, const uint8_t *, unsigned);
bool xad(log_t *, track_info_t *, const uint8_t *, unsigned);
bool mkj(log_t *, track_info_t *, const uint8_t *, unsigned);
bool hsc(log_t *, track_info_t *, const uint8_t *, unsigned);
bool rad(log_t *, track_info_t *, const uint8_t *, unsigned);
bool wlf(log_t *, track_info_t *, const uint8_t *, unsigned);
bool imf(log_t *l, track_info_t *info, const uint8_t *p, unsigned n);
