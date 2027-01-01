/* SPDX-License-Identifier: MIT
 * Shared validation and PCM setup for the small vintage tracker importers.
 */
#ifndef FLIPTUNE_TRACKER_FIELDS_H
#define FLIPTUNE_TRACKER_FIELDS_H
#include "loader.h"
#include "../period.h"
#include "decoder.h"

static inline int retro_fits(HIO_HANDLE *f, unsigned pos, unsigned bytes)
{
    long n = hio_size(f);
    return n >= 0 && pos <= (unsigned)n && bytes <= (unsigned)n - pos;
}

static inline int retro_read(HIO_HANDLE *f, unsigned pos, void *out, unsigned bytes)
{
    return !retro_fits(f, pos, bytes) || hio_seek(f, pos, SEEK_SET) || hio_read(out, 1, bytes, f) != bytes;
}

static inline int retro_grid(struct module_data *m, unsigned channels, unsigned pats,
                             unsigned rows, unsigned instruments)
{
    struct xmp_module *mod = &m->mod;
    if (!channels || channels > XMP_MAX_CHANNELS || !pats || pats > MAX_PATTERNS ||
        !instruments || instruments > MAX_INSTRUMENTS || rows > 1024 ||
        channels * pats * rows > 524288) return -1;
    mod->ins = mod->smp = instruments;
    mod->pat = pats;
    mod->chn = channels;
    mod->trk = channels * pats;
    if (libxmp_init_instrument(m) || libxmp_init_pattern(mod)) return -1;
    if (rows) {
        for (unsigned i = 0; i < pats; ++i)
            if (rnd_cancelled() || libxmp_alloc_pattern_tracks(mod, i, rows)) return -1;
    }
    return 0;
}

/* Position and size are bytes. Loop points are indices of decoded frames. */
static inline int retro_sample(struct module_data *m, HIO_HANDLE *f, int i, unsigned pos,
                               unsigned bytes, unsigned loop, unsigned end, unsigned hz,
                               int vol, int fmt, int flags)
{
    struct xmp_module *mod = &m->mod;
    struct xmp_sample *s = &mod->xxs[i];
    unsigned width = (1 + !!(fmt & XMP_SAMPLE_16BIT)) * (1 + !!(fmt & XMP_SAMPLE_STEREO));
    if (!bytes) return 0;
    if (bytes > 8388608 || bytes % width || hz < 16 || hz > 384000 || rnd_cancelled() ||
        !retro_fits(f, pos, bytes) || hio_seek(f, pos, SEEK_SET) ||
        libxmp_alloc_subinstrument(mod, i, 1)) return -1;
    struct xmp_subinstrument *sub = mod->xxi[i].sub;
    mod->xxi[i].nsm = 1;
    sub->sid = i;
    sub->pan = XMP_INST_NO_DEFAULT_PAN;
    sub->vol = MIN(vol, 64);
    libxmp_c2spd_to_note(hz, &sub->xpo, &sub->fin);
    s->flg = fmt;
    s->len = bytes / width;
    if (end) {
        if (loop >= end || end > (unsigned)s->len) return -1;
        s->lps = loop;
        s->lpe = end;
        s->flg |= XMP_SAMPLE_LOOP;
    }
    return libxmp_load_sample(m, f, flags, s, NULL);
}

static inline int retro_orders(struct xmp_module *mod, const uint8 *orders, unsigned n, int markers)
{
    unsigned count = 0;
    for (unsigned i = 0; i < n && orders[i] != 0xff; ++i) {
        if (i >= XMP_MAX_MOD_LENGTH) return -1;
        if (markers && orders[i] == 0xfe) { mod->xxo[i] = 0xfe; continue; }
        if (orders[i] >= mod->pat) return -1;
        mod->xxo[i] = orders[i];
        mod->len = i + 1;
        ++count;
    }
    return count ? 0 : -1;
}

#endif
