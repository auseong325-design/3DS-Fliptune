// SPDX-License-Identifier: GPL-3.0-only
// Nintendo 64 music, USF 1.2 (https://www.hcs64.com/usf/usf.txt).
// PSF supplies the library order and tag policy. Only the sparse patches
// in its reserved area go to the emulator. No input files stay open.
#include <stdlib.h>
#include <string.h>
#include <usf/fliptune.h>
#include "container.h"
#include "synth.h"
#include "tags.h"

enum {
    VERSION = 0x21, SR64 = 0x34365253, PJ64 = 0x23d8a6c8,
    ROM = 64 << 20, EXTRA = 0x275c, SAVE = (8 << 20) + EXTRA,
    // Total input work over all overlays. This is independent of the
    // renderer's memory limit. In particular, ROM addresses can be sparse.
    MAX_BYTES = 96 << 20, MAX_CHUNKS = 1 << 20, CORE_LIMIT = 48 << 20,
    BLOCK = 256, SKIP = 512, PART = 32 << 10,
};

typedef struct {
    uint32_t at, count, rate;     // Pending frames all belong to one DAC transfer
    uint32_t phase, held_rate;    // Fraction of a source frame, in units of 1/native
    int16_t held[2];             // Used only after a DAC rate change
} cursor_t;

typedef struct {
    void *core;
    psfc_tags_t tags;
    synth_clock_t clock;
    uint32_t native, reciprocal;
    cursor_t cursor;
    int16_t pcm[2 * BLOCK];
} song_t;

typedef struct {
    song_t *song;
    uint32_t chunks, bytes, save_end, since_poll;
    uint8_t header[8];    // Final Project64 signature and RAM size, after patching
    uint8_t scratch[PART];
} loader_t;

static bool fail(decoder_t *d, const char *message)
{
    if (!d->error[0]) snprintf(d->error, sizeof(d->error), "%s", message);
    d->io_failed = true;
    return false;
}

static bool memory(decoder_t *d)
{
    rnd_blame(RND_MEMORY);
    return fail(d, "Not enough memory for USF");
}

static int cancelled(void *unused)
{
    (void)unused;
    return rnd_cancelled();
}

// Delay the large allocation until the first valid patch.
static bool create(song_t *s, decoder_t *d)
{
    if (rnd_cancelled()) return fail(d, "USF loading stopped");
    size_t bytes = usf_get_state_size();
    void *core = bytes && bytes < CORE_LIMIT ? malloc(bytes) : NULL;
    if (!core) return memory(d);
    int error = ftusf_init(core, CORE_LIMIT, cancelled, NULL);
    if (error)
    {
        free(core);
        return error == -2 ? memory(d) : fail(d, "Cannot start USF decoder");
    }
    s->core = core;
    return true;
}

static bool word(decoder_t *d, uint32_t *left, uint32_t *value)
{
    uint8_t bytes[4];
    if (*left < 4 || dio_read(d, bytes, 4) != 4) return fail(d, "Short USF section");
    *left -= 4;
    *value = le32(bytes);
    return true;
}

static bool patch(loader_t *l, decoder_t *d, bool rom, uint32_t at, uint32_t size)
{
    song_t *s = l->song;
    if (!s->core && !create(s, d)) return false;
    if (!rom && at + size > l->save_end) l->save_end = at + size;
    while (size)
    {
        uint32_t n = size < PART ? size : PART;
        const uint8_t *data = dio_view(d, n, l->scratch);
        if (!data) return fail(d, "Short USF patch");
        if (!rom && at < sizeof(l->header))
        {
            size_t part = sizeof(l->header) - at;
            memcpy(l->header + at, data, n < part ? n : part);
        }
        int error = ftusf_upload_fragment(s->core, rom, at, data, n);
        if (error) return error == -2 ? memory(d) : fail(d, "Cannot apply USF patch");
        at += n;
        size -= n;
        // Bound the gap for both long contiguous runs and many tiny patches.
        l->since_poll += n;
        if (l->since_poll >= PART || !(l->chunks % 128))
        {
            l->since_poll = 0;
            if (rnd_cancelled()) return fail(d, "USF loading stopped");
        }
    }
    return true;
}

// Each segment is either one zero word, or 'SR64' followed by (length,
// offset, data) records and a zero length. Offsets need not be aligned.
static bool segment(loader_t *l, decoder_t *d, uint32_t *left, bool rom)
{
    uint32_t mark;
    if (!word(d, left, &mark)) return false;
    if (!mark) return true;
    if (mark != SR64) return fail(d, "Invalid SR64 signature");
    uint32_t limit = rom ? ROM : SAVE;
    for (;;)
    {
        uint32_t size, at;
        if (!word(d, left, &size)) return false;
        if (!size) return true;
        if (!word(d, left, &at)) return false;
        if (size > *left || at > limit || size > limit - at) return fail(d, "Invalid USF patch");
        if (++l->chunks > MAX_CHUNKS) return fail(d, "Too many USF patches");
        if (!patch(l, d, rom, at, size)) return false;
        *left -= size;
    }
}

static bool section(void *user, decoder_t *d, uint32_t bytes)
{
    loader_t *l = user;
    if (rnd_cancelled()) return fail(d, "USF loading stopped");
    if (!bytes) return true;     // A miniUSF can consist of tags alone
    if (bytes > MAX_BYTES - l->bytes) return fail(d, "USF data too large");
    l->bytes += bytes;
    if (!segment(l, d, &bytes, true) || !segment(l, d, &bytes, false)) return false;
    // Some writers pad the reserved area with zeros.
    while (bytes)
    {
        if (rnd_cancelled()) return fail(d, "USF loading stopped");
        uint32_t n = bytes < PART ? bytes : PART;
        const uint8_t *p = dio_view(d, n, l->scratch);
        if (!p) return fail(d, "Short USF padding");
        for (uint32_t i = 0; i < n; i++) if (p[i]) return fail(d, "Unexpected USF data");
        bytes -= n;
    }
    return true;
}

static bool load(song_t *s, decoder_t *d, track_info_t *info)
{
    loader_t *l = calloc(1, sizeof(*l));
    if (!l) return memory(d);
    l->song = s;
    bool ok = psfc_sections(d, info, VERSION, &s->tags, section, l);
    if (ok)
    {
        uint32_t ram = le32(l->header + 4);
        if (le32(l->header) != PJ64 || (ram != 4 << 20 && ram != 8 << 20) || l->save_end > ram + EXTRA)
            ok = fail(d, "Missing or invalid USF save state");
    }
    free(l);
    return ok;
}

static void close_song(decoder_t *d)
{
    song_t *s = d->priv;
    if (!s) return;
    if (s->core) usf_shutdown(s->core);
    free(s->core);
    free(s);
    d->priv = NULL;
}

// Drain at most one DMA. A track can change its DAC rate between transfers.
static bool refill(decoder_t *d, song_t *s)
{
    cursor_t *c = &s->cursor;
    int32_t rate = 0;
    const char *error = usf_render(s->core, NULL, 0, &rate);
    if (error) return !strncmp(error, "USF memory", 10) ? memory(d) : fail(d, error);
    size_t available = ftusf_available(s->core);
    if (!available || rate < 1000 || rate > 200000) return fail(d, "Invalid USF audio block");
    c->rate = (uint32_t)rate;
    c->at = 0;
    c->count = available < BLOCK ? (uint32_t)available : BLOCK;
    error = usf_render(s->core, s->pcm, c->count, NULL);
    return !error || fail(d, error);
}

static bool open_song(decoder_t *d, track_info_t *info)
{
    song_t *s = calloc(1, sizeof(*s));
    if (!s) return memory(d);
    d->priv = s;
    if (!load(s, d, info)) return false;
    usf_set_compare(s->core, s->tags.enable_compare);
    usf_set_fifo_full(s->core, s->tags.enable_fifo);
    usf_set_hle_audio(s->core, 1);

    // The first audio transfer establishes the duration and seek time base.
    if (rnd_cancelled()) return fail(d, "USF loading stopped");
    if (!refill(d, s)) return false;
    s->native = s->cursor.rate;
    s->reciprocal = (uint32_t)((UINT64_C(1) << 40) / s->native);
    uint64_t body;
    uint32_t fade;
    psfc_length(&s->tags, s->native, &body, &fade);
    synth_length(&s->clock, body, fade);
    strcpy(info->codec, "USF");
    info->rate = s->native;
    info->channels = 2;
    info->bits = 16;
    info->total_frames = s->clock.end;
    return true;
}

// Read and seek pass through the same cursor. Steady-rate tracks need
// only a widening copy. Interpolate at the first rate if it ever changes.
static bool advance(decoder_t *d, song_t *s, int32_t *out, uint32_t n)
{
    cursor_t *c = &s->cursor;
    if (rnd_cancelled()) return fail(d, "USF playback stopped");
    while (n)
    {
        if (c->at == c->count && !refill(d, s)) return false;
        if (!c->held_rate && c->rate == s->native)
        {
            uint32_t take = c->count - c->at;
            if (take > n) take = n;
            if (out)
            {
                const int16_t *src = s->pcm + c->at * 2;
                for (uint32_t i = 0; i < take * 2; i++) *out++ = src[i] * 65536;
            }
            c->at += take;
            n -= take;
            continue;
        }
        while (!c->held_rate || c->phase >= s->native)
        {
            if (c->at == c->count && !refill(d, s)) return false;
            if (c->held_rate)
            {
                c->phase -= s->native;
                // Carry the elapsed time into the new sample spacing.
                if (c->held_rate != c->rate)
                    c->phase = (uint32_t)(((uint64_t)c->phase * c->rate + c->held_rate / 2) / c->held_rate);
            }
            c->held_rate = c->rate;
            c->held[0] = s->pcm[2 * c->at];
            c->held[1] = s->pcm[2 * c->at + 1];
            c->at++;
        }
        if (out)
        {
            if (!c->phase)
            {
                *out++ = c->held[0] * 65536;
                *out++ = c->held[1] * 65536;
            }
            else
            {
                if (c->at == c->count && !refill(d, s)) return false;
                int32_t f = (int32_t)(((uint64_t)c->phase * s->reciprocal + (1 << 23)) >> 24);
                for (int ch = 0; ch < 2; ch++)
                    *out++ = c->held[ch] * (65536 - f) + s->pcm[2 * c->at + ch] * f;
            }
        }
        c->phase += c->held_rate;
        n--;
    }
    return true;
}

static int read_song(decoder_t *d, int32_t *out, int max)
{
    song_t *s = d->priv;
    if (d->io_failed) return -1;
    int n = synth_want(&s->clock, max < BLOCK ? max : BLOCK);
    if (n <= 0) return 0;
    if (!advance(d, s, out, n)) return -1;
    if (s->tags.gain != 4096)
        for (int i = 0; i < n * 2; i++)
        {
            int64_t v = ((int64_t)out[i] * s->tags.gain) >> 12;
            out[i] = v > INT32_MAX ? INT32_MAX : v < INT32_MIN ? INT32_MIN : (int32_t)v;
        }
    synth_advance32(&s->clock, out, n, 2);
    return n;
}

static uint64_t seek_song(decoder_t *d, uint64_t frame)
{
    song_t *s = d->priv;
    if (d->io_failed) return s->clock.pos;
    if (rnd_cancelled())
    {
        fail(d, "USF seek stopped");
        return s->clock.pos;
    }
    if (frame > s->clock.end) frame = s->clock.end;
    if (frame < s->clock.pos)
    {
        // Reuse the patched image. Its files have already been closed.
        usf_restart(s->core);
        s->cursor = (cursor_t){0};
        s->clock.pos = 0;
    }
    while (frame > s->clock.pos)
    {
        uint64_t left = frame - s->clock.pos;
        unsigned n = left < SKIP ? (unsigned)left : SKIP;
        if (!advance(d, s, NULL, n)) break;
        s->clock.pos += n;
        if (!decoder_continue()) break;
    }
    return s->clock.pos;
}

const decoder_ops_t usf_ops = {
    .open = open_song, .read = read_song, .seek = seek_song, .close = close_song,
};
