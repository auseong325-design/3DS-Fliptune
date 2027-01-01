// SPDX-License-Identifier: GPL-3.0-only
// PSF 02: virtual disk, relocatable IOP program and two SPU2 cores.
// No firmware, user patches or host-side guest code execution.
#include "state.h"

static void close_psf2(decoder_t *d)
{
    p2_t *s = d->priv;
    if (!s) return;
    for (unsigned i = 0; i < s->disk.count; i++) free(s->disk.files[i].data);
    free(s->mem);
    free(s);
    d->priv = NULL;
}

static bool next(p2_t *s)
{
    uint64_t left = s->clock.end - s->m.samples;
    unsigned n = left < P2_BLOCK ? (unsigned)left : P2_BLOCK;
    if (!n || !p2_block(s, n)) return false;
    s->pos = 0;
    s->have = n;
    return true;
}

static bool open_psf2(decoder_t *d, track_info_t *info)
{
    p2_t *s = calloc(1, sizeof(*s));
    if (!s) { rnd_blame(RND_MEMORY); return false; }
    d->priv = s;
    s->d = d;
    if (!psfc_sections(d, info, 2, &s->tags, p2_section, &s->disk)) return false;
    if (!p2_find(s, "psf2.irx")) { rnd_blame(RND_MISSING); return false; }
    s->mem = malloc(15 + LINES + PSX_RAM + P2_SRAM);
    if (!s->mem) { rnd_blame(RND_MEMORY); return false; }
    uint64_t body;
    uint32_t fade;
    psfc_length(&s->tags, P2_RATE, &body, &fade);
    synth_length(&s->clock, body, fade);
    strcpy(info->codec, "PSF2");
    info->rate = P2_RATE;
    info->channels = 2;
    info->bits = 32;
    info->total_frames = s->clock.end;
    if (!s->tags.gain || !p2_reset(s)) { rnd_blame(RND_UNSUPPORTED); return false; }
    // Verify a real, audible startup. Keep the first non-zero block and
    // account for the leading silence so seeking can replay the same timeline.
    while (s->m.samples < P2_RATE * 3u && s->m.samples < s->clock.end) {
        if (!next(s)) break;
        if (s->m.spu.triggered)
            for (unsigned j = 0; j < s->have * 2; j++) if (s->held[j]) return true;
    }
    rnd_blame(RND_UNSUPPORTED);
    return false;
}

static int read_psf2(decoder_t *d, int32_t *out, int max)
{
    p2_t *s = d->priv;
    int n = synth_want(&s->clock, max);
    if (n <= 0) return 0;
    if (s->pos == s->have && !next(s)) { d->io_failed = true; return -1; }
    uint64_t at = s->m.samples - s->have + s->pos;
    if (s->clock.pos < at) {
        uint64_t gap = at - s->clock.pos;
        if ((uint64_t)n > gap) n = (int)gap;
        memset(out, 0, (size_t)n * 8);
    } else {
        if ((unsigned)n > s->have - s->pos) n = (int)(s->have - s->pos);
        const int32_t *p = s->held + 2 * s->pos;
        if (s->tags.gain == 4096) memcpy(out, p, (size_t)n * 8);
        else for (int j = 0; j < n * 2; j++) {
            int64_t v = (int64_t)p[j] * s->tags.gain >> 12;
            out[j] = v > INT32_MAX ? INT32_MAX : v < INT32_MIN ? INT32_MIN : (int32_t)v;
        }
        s->pos += (unsigned)n;
    }
    synth_advance32(&s->clock, out, n, 2);
    return n;
}

static uint64_t seek_psf2(decoder_t *d, uint64_t target)
{
    p2_t *s = d->priv;
    if (target > s->clock.end) target = s->clock.end;
    if (target < s->clock.pos && !p2_reset(s)) { d->io_failed = true; return UINT64_MAX; }
    while (s->clock.pos < target) {
        if (target <= s->m.samples) {
            uint64_t from = s->m.samples - s->have;
            s->pos = target > from ? (unsigned)(target - from) : 0;
            s->clock.pos = target;
            break;
        }
        s->pos = s->have;
        s->clock.pos = s->m.samples;
        if (!decoder_continue()) break;
        if (!next(s)) { d->io_failed = true; return UINT64_MAX; }
    }
    return s->clock.pos;
}

static unsigned levels_psf2(const decoder_t *d, uint8_t level[DECODER_LEVELS])
{
    const p2_t *s = d->priv;
    for (unsigned i = 0; i < 48; i++) {
        const p2_voice *v = &s->m.spu.core[i / 24].voice[i % 24];
        level[i] = v->phase ? decoder_level(v->level, 15) : 0;
    }
    return 48;
}

const decoder_ops_t psf2_ops = {
    .open = open_psf2, .read = read_psf2, .seek = seek_psf2, .close = close_psf2, .levels = levels_psf2
};
