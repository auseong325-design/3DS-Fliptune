// SPDX-License-Identifier: GPL-3.0-only
// New 3DS. SSF (Saturn) and DSF (Dreamcast), including PSF library overlays.
#include "psf/container.h"
#include "synth.h"
#include "tags.h"
#include "pages.h"
#include "core/dcsound.h"
#include "core/satsound.h"
#include "core/yam.h"
#include <stdlib.h>
#include <string.h>

enum {
    SATURN = 0x11, DREAMCAST = 0x12, RATE = 44100, QUANTUM = 512,
    MAX_SAVED = 16, PAGE_BUDGET = 48, MAX_INFLATED = 64 * 1024 * 1024
};

typedef struct {
    synth_clock_t clock;
    int32_t gain;
    bool dc;
    uint8_t *state, *ram;
    void *yam;
    unsigned ram_size, header_size;
    int16_t pcm[QUANTUM * 2];
    unsigned buffered, consumed;

    // Invariant pointers (including the core's internal ones) always refer to
    // the live instance. Never run a copy or relocate the live state.
    sega_pages dirty;
    const uint8_t *initial[SEGA_PAGES];
    uint8_t *original, *pool;
    unsigned stored, slots, interval;
    unsigned count[MAX_SAVED];
} player_t;

typedef struct {
    psfc_sink_t sink;
    player_t *p;
    uint8_t addr[4];
    uint32_t at, inflated;
    unsigned start_bytes;
} loader_t;

static bool begin_file(psfc_sink_t *sink, unsigned depth)
{
    (void)sink;
    (void)depth;
    return !rnd_cancelled();
}

// The first four bytes of each inflated file give its own load address.
// Upload as we go. The base library, main image and patches may overlap.
static bool feed(psfc_sink_t *sink, uint32_t pos, const uint8_t *src, uint32_t size)
{
    loader_t *l = (loader_t *)sink;
    player_t *p = l->p;
    if (size > MAX_INFLATED - l->inflated || rnd_cancelled()) return false;
    l->inflated += size;
    if (pos < 4) {
        unsigned n = 4 - pos;
        if (n > size) n = size;
        memcpy(l->addr + pos, src, n);
        src += n;
        size -= n;
        if (pos + n < 4) return true;
        l->at = le32(l->addr);
    }
    if (l->at >= p->ram_size || size > p->ram_size - l->at) return false;
    for (unsigned i = 0; i < size && l->at + i < 8; ++i) l->start_bytes |= 1u << (l->at + i);
    if (p->dc) memcpy(p->ram + l->at, src, size);
    else for (uint32_t i = 0; i < size; i++) p->ram[(l->at + i) ^ 1] = src[i];
    l->at += size;
    return true;
}

static bool end_file(psfc_sink_t *sink, uint32_t size)
{
    (void)sink;
    return size > 4;
}

static bool nonzero(const uint8_t *page)
{
    for (unsigned i = 0; i < SEGA_PAGE; i += 4) {
        uint32_t value;
        memcpy(&value, page + i, 4);
        if (value) return true;
    }
    return false;
}

static bool prepare_seeks(player_t *p)
{
    unsigned n = p->ram_size / SEGA_PAGE, bytes = p->header_size;
    for (unsigned i = 0; i < n; ++i) {
        if (!(i & 31) && rnd_cancelled()) return false;
        uint8_t *page = p->ram + i * SEGA_PAGE;
        if (nonzero(page)) {
            p->initial[i] = page;
            bytes += SEGA_PAGE;
        }
    }
    p->original = malloc(bytes);
    if (!p->original) return false;
    memcpy(p->original, p->state, p->header_size);
    uint8_t *next = p->original + p->header_size;
    for (unsigned i = 0; i < n; ++i) {
        if (!p->initial[i]) continue;
        if (!(i & 31) && rnd_cancelled()) return false;
        memcpy(next, p->initial[i], SEGA_PAGE);
        p->initial[i] = next;
        next += SEGA_PAGE;
    }
    p->slots = (p->clock.end + RATE - 1) / RATE;
    if (p->slots > MAX_SAVED) p->slots = MAX_SAVED;
    while (p->slots > 1) {
        p->pool = malloc((p->slots - 1) * (p->header_size + PAGE_BUDGET * SEGA_PAGE));
        if (p->pool) break;
        p->slots /= 2;
    }
    if (!p->slots) return false;
    uint64_t stride = (p->clock.end + p->slots - 1) / p->slots;
    p->interval = (stride + QUANTUM - 1) / QUANTUM * QUANTUM;
    p->stored = 1;
    return true;
}

static uint8_t *checkpoint(player_t *p, unsigned slot)
{
    if (!slot) return p->original;
    return p->pool + (slot - 1) * (p->header_size + PAGE_BUDGET * SEGA_PAGE);
}

static void save(player_t *p)
{
    if (p->stored >= p->slots || p->clock.pos != (uint64_t)p->interval * p->stored) return;
    // The set of dirty pages only grows. If it no longer fits, all earlier
    // checkpoints and exact forward emulation remain usable.
    if (p->dirty.count > PAGE_BUDGET) {
        p->slots = p->stored;
        return;
    }
    uint8_t *dst = checkpoint(p, p->stored);
    p->count[p->stored++] = p->dirty.count;
    memcpy(dst, p->state, p->header_size);
    dst += p->header_size;
    for (unsigned i = 0; i < p->dirty.count; ++i) {
        memcpy(dst, p->ram + p->dirty.order[i] * SEGA_PAGE, SEGA_PAGE);
        dst += SEGA_PAGE;
    }
}

static bool restore(player_t *p, unsigned slot)
{
    uint8_t *src = checkpoint(p, slot);
    memcpy(p->state, src, p->header_size);
    src += p->header_size;
    for (unsigned i = 0; i < p->dirty.count; ++i) {
        if (!(i & 31) && rnd_cancelled()) return false;
        unsigned page = p->dirty.order[i];
        uint8_t *dst = p->ram + page * SEGA_PAGE;
        if (i < p->count[slot]) memcpy(dst, src + i * SEGA_PAGE, SEGA_PAGE);
        else if (p->initial[page]) memcpy(dst, p->initial[page], SEGA_PAGE);
        else memset(dst, 0, SEGA_PAGE);
    }
    p->consumed = p->buffered = 0;
    p->clock.pos = (uint64_t)slot * p->interval;
    return true;
}

// Always use the same native quantum regardless of read and seek chunk sizes.
static bool fill_native(player_t *p)
{
    int want = synth_want(&p->clock, QUANTUM);
    if (!want || rnd_cancelled()) return false;
    save(p);
    p->buffered = p->consumed = 0;
    while (p->buffered < (unsigned)want) {
        uint32_t n = want - p->buffered;
        int16_t *out = p->pcm + 2 * p->buffered;
        int cycles = p->dc ? dcsound_execute(p->state, QUANTUM * 256, out, &n)
                           : satsound_execute(p->state, QUANTUM * 256, out, &n);
        if (cycles < 0 || !n || n > (unsigned)want - p->buffered) return false;
        p->buffered += n;
    }
    return true;
}

static bool open_image(decoder_t *d, track_info_t *info, unsigned version)
{
    psfc_tags_t tags;
    if (d->song > 1 || rnd_cancelled() || !psfc_tags(d, info, version, &tags)) return false;
    uint64_t body;
    uint32_t fade;
    psfc_length(&tags, RATE, &body, &fade);
    info->rate = RATE;
    info->channels = 2;
    info->bits = 16;
    info->total_frames = body + fade;
    if (!info->total_frames || info->total_frames > (uint64_t)RATE * 86400) return false;
    player_t *p = d->priv = calloc(1, sizeof(*p));
    if (!p) return false;
    p->dc = version == DREAMCAST;
    memcpy(info->codec, p->dc ? "DSF" : "SSF", 4);
    p->ram_size = p->dc ? 0x800000 : 0x80000;
    unsigned bytes = p->dc ? dcsound_get_state_size() : satsound_get_state_size();
    p->state = calloc(1, bytes);
    if (!p->state) return false;
    if (p->dc) {
        dcsound_clear_state(p->state);
        p->ram = ft_sega_dreamcast_setup(p->state, &p->dirty);
        p->yam = dcsound_get_yam_state(p->state);
    } else {
        satsound_clear_state(p->state);
        p->ram = ft_sega_saturn_setup(p->state, &p->dirty);
        p->yam = satsound_get_yam_state(p->state);
    }
    p->header_size = p->ram - p->state;
    if (p->header_size > bytes || p->ram_size > bytes - p->header_size) return false;
    loader_t l = {.sink = {begin_file, feed, end_file}, .p = p};
    if (!psfc_load(d, version, &tags, &l.sink) || rnd_cancelled()) return false;
    if (p->dc) {
        if ((l.start_bytes & 15) != 15 || !le32(p->ram)) return false;
    } else {
        if (l.start_bytes != 255) return false;
        // Reset once after the final overlay has established SP and PC.
        ft_sega_saturn_reset(p->state);
        uint32_t pc = satsound_get_pc(p->state);
        if ((pc & 1) || pc >= p->ram_size) return false;
    }
    p->gain = tags.gain;
    synth_length(&p->clock, body, fade);
    return prepare_seeks(p) && fill_native(p);
}

static bool open_ssf(decoder_t *d, track_info_t *info) { return open_image(d, info, SATURN); }
static bool open_dsf(decoder_t *d, track_info_t *info) { return open_image(d, info, DREAMCAST); }

static int consume(decoder_t *d, int16_t *out, int count)
{
    player_t *p = d->priv;
    int want = synth_want(&p->clock, count), done = 0;
    while (done < want) {
        if (d->io_failed || rnd_cancelled() ||
            (p->consumed == p->buffered && !fill_native(p))) {
            d->io_failed = true;
            return -1;
        }
        int n = p->buffered - p->consumed;
        if (n > want - done) n = want - done;
        if (out) {
            const int16_t *src = p->pcm + 2 * p->consumed;
            int16_t *dst = out + 2 * done;
            if (p->gain == 4096) memcpy(dst, src, n * 4);
            else for (int i = 0; i < n * 2; ++i) {
                int32_t v = (src[i] * p->gain) >> 12;
                dst[i] = v < -32768 ? -32768 : v > 32767 ? 32767 : (int16_t)v;
            }
            synth_advance(&p->clock, dst, n, 2);
        } else p->clock.pos += n;
        p->consumed += n;
        done += n;
    }
    return done;
}

static uint64_t seek_image(decoder_t *d, uint64_t to)
{
    player_t *p = d->priv;
    if (to > p->clock.end) to = p->clock.end;
    unsigned slot = to / p->interval;
    if (slot >= p->stored) slot = p->stored - 1;
    if (to < p->clock.pos || (uint64_t)slot * p->interval > p->clock.pos) {
        if (!restore(p, slot)) {
            d->io_failed = true;
            return p->clock.pos;
        }
    }
    while (p->clock.pos < to) {
        unsigned n = to - p->clock.pos;
        if (consume(d, NULL, n > QUANTUM ? QUANTUM : (int)n) <= 0) {
            d->io_failed = true;
            break;
        }
        if (!decoder_continue()) break;
    }
    return p->clock.pos;
}

static unsigned levels(const decoder_t *d, uint8_t value[DECODER_LEVELS])
{
    const player_t *p = d->priv;
    return ft_sega_levels(p->yam, value);
}

static void close_image(decoder_t *d)
{
    player_t *p = d->priv;
    free(p->pool);
    free(p->original);
    free(p->state);
    free(p);
    d->priv = NULL;
}

const decoder_ops_t ssf_ops = {
    .open = open_ssf, .read16 = consume, .seek = seek_image,
    .close = close_image, .levels = levels
};
const decoder_ops_t dreamcast_ops = {
    .open = open_dsf, .read16 = consume, .seek = seek_image,
    .close = close_image, .levels = levels
};
