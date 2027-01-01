/* SPDX-License-Identifier: MIT
 * PumaTracker. File layout reference: OpenMPT Load_puma.cpp; the oscillators
 * have their own BSD notice in puma_waves.h. No player code from the module
 * is executed. Forward references and instantaneous script cycles are invalid.
 */
#include "retro.h"
#include "../puma_extras.h"
#include "puma_waves.h"

static int puma_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[80], magic[4];
    if (retro_read(f, start, h, sizeof(h))) return -1;
    for (int i = 0; i < 12; ++i)
        if (h[i] && (h[i] < 32 || h[i] >= 128)) return -1;
    unsigned orders = 1 + readmem16b(h + 12), patterns = readmem16b(h + 14), ins = readmem16b(h + 16);
    if (orders > 256 || !patterns || patterns > 128 || !ins || ins > 32 || readmem16b(h + 18)) return -1;
    unsigned min = 80 + 14 * orders + 8 * patterns + 16 * ins + 8;
    if (!retro_fits(f, start, min) || retro_read(f, start + 80 + orders * 14, magic, 4) ||
        memcmp(magic, "patt", 4)) return -1;
    for (int i = 0; i < 10; ++i) {
        unsigned off = readmem32b(h + 20 + 4 * i), bytes = 2 * readmem16b(h + 60 + 2 * i);
        if (off > 1048576 || ((bytes || off) && off < min) || !retro_fits(f, start + off, bytes)) return -1;
    }
    if (title) libxmp_copy_adjust(title, h, 12);
    return 0;
}

static int script(HIO_HANDLE *f, struct puma_program *s, int pitch)
{
    for (unsigned i = 0; i < 64; ++i) {
        uint8 *op = s->op[i];
        if (hio_read(op, 1, 4, f) != 4 || (!i && !pitch && op[0] != 0xc0)) return -1;
        ++s->count;
        switch (op[0]) {
        case 0xa0:
            if (!pitch) { op[1] = MIN(64, op[1]); op[2] = MIN(64, op[2]); }
            break;
        case 0xb0: {
            if ((op[1] & 3) || op[1] / 4 >= i) return -1;
            /* Every loop has to consume at least one tick. */
            for (unsigned j = op[1] / 4; j < i; ++j)
                if (s->op[j][0] == 0xa0 || s->op[j][0] == 0xd0) return 0;
            return -1;
        }
        case 0xc0:
            if (pitch || op[1] >= 52 || (op[1] >= 10 && op[1] + op[3] >= 52)) return -1;
            break;
        case 0xd0:
            if (!pitch || (op[1] & 1)) return -1;
            break;
        case 0xe0: return 0;
        default:
            if (!pitch || !i || memcmp(op, "inst", 4)) return -1;
            --s->count;
            return hio_seek(f, -4, SEEK_CUR);
        }
    }
    return -1;
}

static int puma_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 h[80];
    if (puma_test(f, NULL, start) || retro_read(f, start, h, sizeof(h))) return -1;
    unsigned orders = 1 + readmem16b(h + 12), patterns = readmem16b(h + 14), ins = readmem16b(h + 16);
    struct xmp_module *mod = &m->mod;
    struct puma_module *song = calloc(1, sizeof(*song));
    if (!song) return -1;
    m->extra = song;
    song->magic = PUMA_EXTRAS_MAGIC;
    m->quirk |= QUIRK_PBALL;
    if (retro_grid(m, 4, orders, 32, ins) || libxmp_realloc_samples(m, 52)) return -1;
    mod->len = orders;
    mod->bpm = 125;
    mod->spd = 6;
    libxmp_copy_adjust(mod->name, h, 12);
    uint8 *sequence = hio_scratch(f, orders * 14), *cells = hio_scratch(f, patterns * 96);
    if (!sequence || !cells || hio_read(sequence, 1, orders * 14, f) != orders * 14) return -1;
    for (unsigned i = 0; i < patterns; ++i) {
        if (hio_read32b(f) != MAGIC4('p','a','t','t')) return -1;
        unsigned row = 0;
        while (row < 32) {
            uint8 d[4];
            if (hio_read(d, 1, 4, f) != 4 || (d[0] & 1) || !d[3] || d[3] > 32 - row) return -1;
            memcpy(cells + i * 96 + row * 3, d, 3);
            row += d[3];
        }
    }
    if (hio_read32b(f) != MAGIC4('p','a','t','t')) return -1;
    for (unsigned i = 0; i < orders; ++i) {
        const uint8 *ord = sequence + i * 14;
        if (rnd_cancelled() || ord[12] > 15 || ord[13]) return -1;
        mod->xxo[i] = i;
        for (int c = 0; c < 4; ++c) {
            unsigned track = ord[3 * c];
            int instrument_shift = (int8)ord[3 * c + 1], shift = (int8)ord[3 * c + 2];
            if (track >= 128 || shift < -48 || shift > 48 || (shift & 1)) return -1;
            if (track >= patterns) continue;
            int slide = 0, rate = 0;
            for (int r = 0; r < 32; ++r) {
                const uint8 *d = cells + track * 96 + 3 * r;
                struct xmp_event *e = &EVENT(i, c, r);
                if (d[0]) {
                    int note = 12 + (d[0] + shift) / 2;
                    if (note < 1 || note > XMP_MAX_KEYS) return -1;
                    e->note = note;
                    slide = 0;
                }
                if (d[1] & 31) e->ins = ((d[1] & 31) + instrument_shift) & 31;
                if (e->ins > ins) return -1;
                if (!e->ins && e->note) e->note = XMP_KEY_OFF;
                switch (d[1] >> 5) {
                case 1: e->vol = MIN(d[2], 64) + 1; break;
                case 2: case 3:
                    slide = !d[2] ? 0 : (d[1] >> 5) == 2 ? FX_PORTA_DN : FX_PORTA_UP;
                    rate = d[2];
                    break;
                }
                if (slide) { e->fxt = slide; e->fxp = rate; }
            }
        }
        if (ord[12]) { EVENT(i, 0, 0).f2t = FX_S3M_SPEED; EVENT(i, 0, 0).f2p = ord[12]; }
    }
    for (unsigned i = 0; i < ins; ++i) {
        if (hio_read32b(f) != MAGIC4('i','n','s','t') || script(f, &song->program[i][0], 0) ||
            hio_read32b(f) != MAGIC4('i','n','s','f') || script(f, &song->program[i][1], 1) ||
            libxmp_alloc_subinstrument(mod, i, 1)) return -1;
        struct xmp_subinstrument *sub = mod->xxi[i].sub;
        mod->xxi[i].nsm = 1;
        sub->sid = song->program[i][0].op[0][1];
        sub->pan = XMP_INST_NO_DEFAULT_PAN;
        sub->vol = 64;
    }
    if (hio_read32b(f) != MAGIC4('i','n','s','t')) return -1;
    unsigned base = hio_tell(f);
    for (int i = 0; i < 52; ++i) {
        struct xmp_sample *s = &mod->xxs[i];
        if (i < 10) {
            unsigned pos = start + readmem32b(h + 20 + i * 4);
            s->len = 2 * readmem16b(h + 60 + i * 2);
            if (!s->len) continue;
            if (pos < base || hio_seek(f, pos, SEEK_SET) || libxmp_load_sample(m, f, 0, s, NULL)) return -1;
        } else {
            s->flg = XMP_SAMPLE_LOOP;
            s->len = s->lpe = 32;
            if (libxmp_load_sample(m, NULL, SAMPLE_FLAG_NOLOAD, s, puma_waves[i - 10])) return -1;
        }
    }
    return 0;
}

const struct format_loader libxmp_loader_puma = {"PumaTracker", puma_test, puma_load};
