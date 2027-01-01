// SPDX-License-Identifier: GPL-3.0-only
#include "render.h"
#include "formats.h"
extern const decoder_ops_t hively_ops, hippel_ops, tfmx_ops;
#include <string.h>
#include <errno.h>
#include <strings.h>
#undef malloc
#undef free
#undef realloc
#undef calloc

enum { BLOCK = 256, MAX_INPUT = 16 << 20 };
struct rnd {
    rnd_options opt;
    rnd_info_t info;
    decoder_t d;
    const decoder_ops_t *ops;
    size_t used;
    enum rnd_why why;           // While it was opened
    uint64_t pos;
    unsigned rate, native, phase;
    uint32_t part;                  // 2^44 / rate: a division for every sample would cost more than the music
    int index, valid;
    int32_t buf[BLOCK + 1][2];
    int16_t narrow[BLOCK * 2];
};

// Set only for the duration of a call. Each allocation belongs to one song.
static rnd_t *active;
bool rnd_cancelled(void)
{
    if (!active || !active->opt.cancelled) return false;
    const rnd_options *o = &active->opt;
    return o->cancelled(o->cancel_user ? o->cancel_user : o->user) != 0;
}
static int patience;            // Pieces of work until decoder_continue says no; negative: never
bool decoder_continue(void)
{
    if (patience > 0) patience--;
    return patience != 0;
}
typedef union { size_t bytes; uint64_t align; } header;
static void *resize(const rnd_options *o, void *ptr, size_t old, size_t n)
{
    if (o->resize) return o->resize(o->user, ptr, old, n);
    if (n) return realloc(ptr, n);
    free(ptr);
    return NULL;
}
void *rnd_realloc(void *ptr, size_t n)
{
    header *old = ptr ? (header *)ptr - 1 : NULL;
    size_t live = active->used - (old ? old->bytes : 0);
    if (n && (n > active->opt.budget || live + sizeof(header) > active->opt.budget - n)) {
        active->why = RND_MEMORY;
        errno = ENOMEM;
        return NULL;
    }
    size_t size = n ? sizeof(header) + n : 0;
    header *h = resize(&active->opt, old, old ? old->bytes : 0, size);
    if (n && !h) {
        active->why = RND_MEMORY;
        return NULL;
    }
    active->used = live + size;
    if (!n) return NULL;
    h->bytes = size;
    return h + 1;
}
void *rnd_malloc(size_t n) { return rnd_realloc(NULL, n); }
void rnd_free(void *p) { if (p) rnd_realloc(p, 0); }
void *rnd_calloc(size_t n, size_t size)
{
    if (!size || n > SIZE_MAX / size) return NULL;
    void *p = rnd_malloc(n * size);
    if (p) memset(p, 0, n * size);
    return p;
}

static bool start(rnd_t *r)
{
    decoder_t *d = &r->d;
    d->ops = r->ops;
    d->io_pos = 0;
    d->priv = NULL;
    d->exact_seek = true;
    r->pos = r->phase = r->valid = r->index = 0;
    track_info_t t = {0};
    if (!d->ops->open(d, &t) || t.rate < 1000 || t.rate > 200000 ||
        (t.channels != 1 && t.channels != 2) || t.total_frames > (uint64_t)t.rate * 86400 ||
        (d->song && d->song > (t.songs ? t.songs : 1))) return false;
    d->channels = t.channels;
    r->native = t.rate;
    r->part = ((uint64_t)1 << 44) / r->rate;
    r->info.frames = (t.total_frames * r->rate + r->native - 1) / r->native;
    r->info.songs = t.songs ? t.songs : 1;
    r->info.loops = t.loops;
    memcpy(r->info.title, t.tags.title, TAG_LEN);
    memcpy(r->info.artist, t.tags.artist, TAG_LEN);
    memcpy(r->info.game, t.tags.album, TAG_LEN);
    return true;
}

static const decoder_ops_t *select_ops(int kind, const uint8_t *bytes, size_t len, const char *name)
{
    static const decoder_ops_t *const ops[] = {
        [RND_XMP] = &xmp_ops,
        [RND_MIDI] = &midi_ops,
        [RND_GME] = &gme_ops,
        [RND_VGM] = &vgm_ops,
        [RND_SID] = &sid_ops,
        [RND_SDAT] = &sdat_ops,
        [RND_GSF] = &gsf_ops,
        [RND_PSF] = &psf_ops,
        [RND_USF] = &usf_ops,
        [RND_ATARI] = &atari_ops,
        [RND_QSF] = &qsf_ops,
        [RND_SSF] = &ssf_ops,
        [RND_DREAMCAST] = &dreamcast_ops,
        [RND_PSF2] = &psf2_ops,
    };
    if (kind < 1 || (size_t)kind >= sizeof(ops)/sizeof(*ops)) return NULL;
    // Imago Orpheus and id Software use the same suffix.
    const char *ext = name ? strrchr(name,'.') : NULL;
    if (kind == RND_XMP && bytes && ext && !strcasecmp(ext,".imf") &&
        (len < 64 || memcmp(bytes+60,"IM10",4))) kind = RND_VGM;
    const decoder_ops_t *selected = ops[kind];
    if (kind == RND_XMP && bytes && len >= 16 && (!memcmp(bytes,"HVL",3) || !memcmp(bytes,"THX",3))) selected = &hively_ops;
    if (kind == RND_XMP && bytes && len >= 32 &&
        (!memcmp(bytes,"SMOD",4) || !memcmp(bytes,"FC14",4) || !memcmp(bytes,"COSO",4) || !memcmp(bytes,"TFMX",5)))
        selected = &hippel_ops;
    if (kind == RND_XMP && bytes && len >= 512 &&
        (!memcmp(bytes,"TFMX-",5) || !memcmp(bytes,"TFMX ",5) || !memcmp(bytes,"TFHD",4)))
        selected = &tfmx_ops;
    return selected;
}

rnd_t *rnd_open_with(int kind, const uint8_t *bytes, size_t len, unsigned song, unsigned rate,
                     const rnd_options *options)
{
    rnd_options o = options ? *options : (rnd_options){0};
    // Only the New-family USF decoder needs a larger arena. Its caller gates the machine.
    const size_t ceiling = (kind == RND_USF ? 48u : 32u) << 20;
    if (!o.budget || o.budget > ceiling) o.budget = ceiling;
    if (o.why) *o.why = RND_DAMAGED;
    const decoder_ops_t *selected = select_ops(kind, bytes, len, o.name);
    if (!selected || (bytes && !len) || (!bytes && !o.open) ||
        len > MAX_INPUT || song > UINT16_MAX || rate < 8000 || rate > 96000) return NULL;
    rnd_t *r = o.budget < sizeof(rnd_t) ? NULL : resize(&o, NULL, 0, sizeof(*r));
    if (!r) {
        if (o.why) *o.why = RND_MEMORY;
        return NULL;
    }
    *r = (rnd_t){.opt = o, .ops = selected, .rate = rate, .used = sizeof(*r)};
    active = r;
    patience = -1;
    decoder_t *self = NULL;
    if (!bytes && (self = rnd_side(RND_SELF))) r->d = *self;
    else r->d = (decoder_t){.data = bytes, .file_size = len};
    r->d.song = song;
    r->d.path = o.name ? o.name : "song";
    bool ok = (bytes || self) && start(r);
    if (self) rnd_free(self);   // Nothing is read once the song is open
    r->d.iobuf = NULL;
    if (!ok) {
        if (o.why) *o.why = r->why;
        rnd_close(r);
        return NULL;
    }
    active = NULL;
    return r;
}

rnd_t *rnd_open(int kind, const uint8_t *bytes, size_t len, unsigned song, unsigned rate)
{
    return rnd_open_with(kind, bytes, len, song, rate, NULL);
}
const rnd_info_t *rnd_info(const rnd_t *r) { return r ? &r->info : NULL; }
void rnd_close(rnd_t *r)
{
    if (!r) return;
    active = r;
    if (r->d.priv) r->d.ops->close(&r->d);
    active = NULL;
    resize(&r->opt, r, sizeof(*r), 0);
}

// Render in fixed blocks so the caller's read sizes cannot change rounding.
static int fill(rnd_t *r, int keep)
{
    decoder_t *d = &r->d;
    int32_t *dst = r->buf[keep];
    int n;
    if (d->ops->read) n = d->ops->read(d, dst, BLOCK);
    else {
        n = d->ops->read16(d, r->narrow, BLOCK);
        for (int i = 0; i < n * d->channels; i++) dst[i] = r->narrow[i] * 65536;
    }
    if (d->channels == 1)
        for (int i = n - 1; i >= 0; i--) dst[2*i+1] = dst[2*i] = dst[i];
    if (n > 0) r->valid = n + keep;
    return n;
}

static int render(rnd_t *r, int32_t *out, int frames)
{
    if (r->info.frames && r->info.frames - r->pos < (unsigned)frames)
        frames = r->info.frames - r->pos;
    int done = 0;
    while (done < frames) {
        if (r->index >= r->valid) {
            int offset = r->index - r->valid;
            int n = fill(r, 0);
            if (n <= 0) return done ? done : n;
            r->index = offset;
            continue;
        }
        if (r->native == r->rate) {
            int n = r->valid - r->index;
            if (n > frames - done) n = frames - done;
            if (out) memcpy(out + done * 2, r->buf[r->index], n * 8);
            r->index += n;
            done += n;
            r->pos += n;
            continue;
        }
        if (r->index + 1 == r->valid) {
            memcpy(r->buf[0], r->buf[r->index], 8);
            r->index = 0;
            r->valid = 1;
            // Extend the last sample only at a clean end. A failed decoder must not keep
            // returning the same sample forever while the resampler waits for its neighbour.
            int next = fill(r, 1);
            if (next < 0) return done ? done : -1;
            if (!next) memcpy(r->buf[1], r->buf[0], 8);
        }
        if (out) for (int ch = 0; ch < 2; ch++) {
            int64_t a = r->buf[r->index][ch], b = r->buf[r->index + 1][ch];
            out[done * 2 + ch] = a + ((b - a) * (int32_t)((uint64_t)r->phase * r->part >> 14) >> 30);
        }
        r->phase += r->native;
        while (r->phase >= r->rate) { r->phase -= r->rate; r->index++; }
        done++;
        r->pos++;
    }
    return done;
}
static int program_failed(const rnd_t *r)
{
    return r->d.io_failed && (r->ops == &usf_ops || r->ops == &ssf_ops || r->ops == &dreamcast_ops ||
                              r->ops == &qsf_ops || r->ops == &psf2_ops);
}

int rnd_read(rnd_t *r, int32_t *stereo, int frames)
{
    if (!r || !stereo || frames < 0 || frames > INT32_MAX / 8 || !r->d.priv) return -1;
    active = r;
    int n = render(r, stereo, frames);
    if (program_failed(r)) n = -1;
    active = NULL;
    return n;
}
// The frame of the player that belongs to one of the song, and what is missing to it in the song.
static void land(rnd_t *r, uint64_t native)
{
    r->pos = (native * r->rate + r->native - 1) / r->native;
    r->phase = r->pos * r->native % r->rate;
    r->index = r->pos * r->native / r->rate - native;
    r->valid = 0;
}

int rnd_approach(rnd_t *r, uint64_t frame, int work)
{
    if (!r || !r->d.priv || frame > (uint64_t)r->rate * 86400) return -1;
    if (program_failed(r)) return -1;
    if (r->info.frames && frame > r->info.frames) frame = r->info.frames;
    active = r;
    patience = work;
    int result = 1;
    // Close before it: with sound, then nothing of it is lost.
    if (frame < r->pos || frame - r->pos > r->rate / 4) {
        uint64_t to = frame * r->native / r->rate, got = r->d.ops->seek(&r->d, to);
        if (r->d.io_failed || got > to) result = -1;
        else {
            land(r, got);
            if (frame - r->pos > r->rate / 4) result = 0;
        }
    }
    while (result == 1 && frame > r->pos) {
        int n = frame - r->pos > 4096 ? 4096 : (int)(frame - r->pos);
        if (render(r, NULL, n) != n) result = -1;
    }
    patience = -1;
    active = NULL;
    return result;
}
uint64_t rnd_place(const rnd_t *r) { return r ? r->pos : 0; }
int rnd_seek(rnd_t *r, uint64_t frame) { return rnd_approach(r, frame, -1) == 1 ? 0 : -1; }

decoder_t *rnd_side(const char *name)
{
    enum { AHEAD = 4096 };
    const rnd_options *o = &active->opt;
    uint32_t size = 0;
    if (!o->open || !o->read || !name || !*name) return NULL;
    int file = o->open(o->user, name, &size);
    if (file < 0 || !size || size > INT32_MAX) return NULL;
    decoder_t *side = rnd_malloc(sizeof(*side) + AHEAD);
    if (side) *side = (decoder_t){.file = file, .file_size = size, .capacity = AHEAD, .iobuf = (uint8_t *)(side + 1)};
    return side;
}
void rnd_blame(enum rnd_why why) { if (!active->why) active->why = why; }

bool rnd_fetch(int file, uint32_t at, void *to, uint32_t n)
{
    const rnd_options *o = &active->opt;
    return !n || o->read(o->user, file, at, to, n) == 0;
}

size_t rnd_fread(void *dst, size_t size, size_t count, decoder_t *side)
{
    return size && count <= SIZE_MAX / size ? dio_read(side, dst, size * count) / size : 0;
}
