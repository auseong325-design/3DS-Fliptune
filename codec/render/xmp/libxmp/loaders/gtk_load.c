/* SPDX-License-Identifier: MIT
 * Graoumf Tracker 1-4. Layout and effect reference: OpenMPT Load_gt2.cpp
 * (BSD-3-Clause, see LICENSE.openmpt). The GT2 chunk loader stays separate.
 */
#include "retro.h"

/* Logarithmic volume is a 4.8 binary exponent. Multiply only the eight
 * fractional powers during import, in Q24, without floating point on ARM. */
static unsigned linear(unsigned logvol)
{
    static const uint32 powers[8] = {16822704, 16868315, 16959908, 17144589, 17520007, 18295684, 19951585, 23726566};
    if (!logvol) return 0;
    uint32 factor = 1 << 24;
    for (int i = 0; i < 8; ++i)
        if (logvol & (1 << i)) factor = ((uint64)factor * powers[i] + (1 << 23)) >> 24;
    return ((factor + 256) >> 9) >> (15 - (logvol >> 8));
}

static void gtk_effect(struct xmp_event *e, int fx, int v, const struct xmp_sample *s, int *bpm)
{
    unsigned full = ((fx & 15) << 8) + v;
    int lo = MIN(v, 15), slide = MIN(v, 14);
    switch (fx >> 4) {
    case 2: e->vol = MIN(64u, full / 4) + 1; return;
    case 3: e->vol = MIN(64u, linear(full) / 4) + 1; return;
    case 4: e->fxt = FX_SETPAN; e->fxp = full >> 4; return;
    case 5: e->fxt = FX_GLOBALVOL; e->fxp = (full + 1) / 64; return;
    case 6: e->fxt = FX_GLOBALVOL; e->fxp = MIN(64u, linear(full) / 64); return;
    case 7: case 8:
        if (fx >= 128) e->vol = (v + 3) / 4 + 1;
        e->fxt = FX_MULTI_RETRIG;
        e->fxp = fx & 15;
        return;
    case 9:
        if (s && s->len) {
            if (s->flg & XMP_SAMPLE_16BIT) full /= 2;
            if ((s->flg & XMP_SAMPLE_LOOP) && full * 256 > (unsigned)s->len) full = (s->lps + 8) / 256;
            full = MIN(full, ((unsigned)s->len - 1) / 256);
        }
        if (full > 255) { e->f2t = FX_HIOFFSET; e->f2p = full >> 8; }
        if (full) { e->fxt = FX_OFFSET; e->fxp = full; }
        return;
    default: break;
    }
    switch (fx) {
    case 1: case 2: case 3: case 4: case 7: case 11: break;
    case 15: if (v >= 32) *bpm = v; break;
    case 5: case 6:
        e->f2t = fx == 5 ? FX_VIBRATO : FX_TONEPORTA;
        fx = fx == 5 ? FX_TONEPORTA : FX_VIBRATO;
        break;
    case 8: {
        int detune = (v >> 4) - (v & 15);
        CLAMP(detune, -8, 7);
        fx = FX_EXTENDED;
        v = 0x50 | (detune & 15);
        break;
    }
    case 9: fx = FX_EXTENDED; v = 0xd0 | lo; break;
    case 10: fx = FX_EXTENDED; v = 0xc0 | lo; break;
    case 12: case 14:
        if (v > 2) return;
        v |= fx == 12 ? 0x40 : 0x70;
        fx = FX_EXTENDED;
        break;
    case 13: fx = FX_IT_BREAK; break;
    case 16: fx = FX_ARPEGGIO; break;
    case 17: case 18: v = (fx - 16) * 16 + slide; fx = FX_EXTENDED; break;
    case 19: fx = FX_MULTI_RETRIG; break;
    case 20: case 21: case 24: case 25: case 28: case 29:
        v = fx & 1 ? slide : slide << 4;
        fx = fx <= 21 ? FX_VOLSLIDE : fx <= 25 ? FX_TONE_VSLIDE : FX_VIBRA_VSLIDE;
        break;
    case 0xa0: case 0xa1: case 0xa6: case 0xa7:
        if (!v) return;
        v = (v + 31) / 32;
        if (!(fx & 1)) v <<= 4;
        if (fx >= 0xa6) v |= fx & 1 ? 0xf0 : 0x0f;
        fx = FX_GVOL_SLIDE;
        break;
    case 0xa4: case 0xa5: v = (fx == 0xa4 ? 0xa0 : 0xb0) | slide; fx = FX_EXTENDED; break;
    case 0xa8: fx = FX_S3M_SPEED; break;
    case 0xa9: {
        /* Falcon fine-tempo units are pairs of samples at 49170 Hz. */
        int divisor = 122925 + (2 * v - 256) * *bpm;
        v = MIN(255, (122925 * *bpm + divisor / 2) / divisor);
        fx = FX_S3M_BPM;
        break;
    }
    case 0xaa: fx = FX_EXTENDED; v = 0xe0 | lo; break;
    case 0xac: case 0xad: v = (fx == 0xac ? 16 : 32) | lo; fx = FX_XF_PORTA; break;
    case 0xae: case 0xaf: v = (slide / 2) << (fx == 0xae ? 4 : 0); fx = FX_PANSLIDE; break;
    default: return;
    }
    e->fxt = fx;
    e->fxp = v;
}

static int gtk_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[206];
    if (retro_read(f, start, h, sizeof(h)) || memcmp(h, "GTK", 3) || !h[3] || h[3] > 4) return -1;
    int count = readmem16b(h + 196), rows = readmem16b(h + 198), ch = readmem16b(h + 200);
    int len = readmem16b(h + 202), restart = readmem16b(h + 204);
    if (!count || count > 255 || !rows || rows > 256 || !ch || ch > 32 || len > 256 || restart >= len)
        return -1;
    if (title) libxmp_copy_adjust(title, h + 4, 32);
    return 0;
}

static int gtk_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    struct xmp_module *mod = &m->mod;
    uint8 h[206];
    if (gtk_test(f, NULL, start) || retro_read(f, start, h, sizeof(h))) return -1;
    libxmp_copy_adjust(mod->name, h + 4, 32);
    int version = h[3], instruments = readmem16b(h + 196), rows = readmem16b(h + 198);
    int channels = readmem16b(h + 200), pats = 0;
    mod->len = readmem16b(h + 202);
    mod->rst = readmem16b(h + 204);
    unsigned shlen = version < 3 ? 48 : 64, stride = version < 4 ? 4 : 5;
    unsigned order = start + 206 + shlen * instruments, events = order + 512;
    if (!retro_fits(f, order, 512) || hio_seek(f, order, SEEK_SET)) return -1;
    for (int i = 0; i < mod->len; ++i) {
        int p = hio_read16b(f);
        if (p >= MAX_PATTERNS) return -1;
        mod->xxo[i] = p;
        pats = MAX(pats, p + 1);
    }
    unsigned data = events + stride * pats * rows * channels;
    m->c4rate = C4_NTSC_RATE;
    m->quirk |= QUIRK_FINEFX;
    if (!retro_fits(f, data, 0) || retro_grid(m, channels, pats, rows, instruments)) return -1;
    for (int i = 0; i < instruments; ++i) {
        uint8 sh[64];
        if (retro_read(f, start + 206 + shlen * i, sh, shlen)) return -1;
        const uint8 *p = sh + shlen - 16;
        unsigned n = readmem32b(p), loop = readmem32b(p + 4), span = readmem32b(p + 8);
        if (!n) continue;
        int bytes = version == 1 ? 1 : readmem16b(p - 4);
        int hz = version == 1 ? C4_NTSC_RATE : readmem16b(p - 2);
        int fine = (int16)readmem16b(p + 14);
        if ((bytes != 1 && bytes != 2) || span > n || loop > n - span || fine < -8 || fine > 7) return -1;
        libxmp_instrument_name(mod, i, sh, version == 1 ? 32 : 28);
        if (retro_sample(m, f, i, data, n, loop / bytes, span && (loop || span > 2) ? (loop + span) / bytes : 0,
                         hz, (readmem16b(p + 12) + 2) / 4, bytes == 2 ? XMP_SAMPLE_16BIT : 0,
                         SAMPLE_FLAG_BIGEND)) return -1;
        struct xmp_subinstrument *sub = mod->xxi[i].sub;
        sub->fin += fine * 16;
        if (version >= 3) {
            int pan = (int16)readmem16b(sh + 42);
            if (pan >= 0) sub->pan = MIN(pan / 16, 255);
        }
        data += n;
    }
    if (hio_seek(f, events, SEEK_SET)) return -1;
    int bpm = 125;
    for (int p = 0; p < pats; ++p) {
        uint8 last[32] = {0};
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < rows; ++r) for (int c = 0; c < channels; ++c) {
            uint8 d[5] = {0};
            struct xmp_event *e = &EVENT(p, c, r);
            if (hio_read(d, 1, stride, f) != stride) return -1;
            if (d[0] >= 24 && d[0] < 84) e->note = d[0] + 13;
            if (d[1]) e->ins = last[c] = d[1];
            const struct xmp_sample *s = last[c] && last[c] <= mod->smp ? mod->xxs + last[c] - 1 : NULL;
            gtk_effect(e, d[2], d[3], s, &bpm);
            if (d[4]) e->vol = (d[4] + 1) / 4 + 1;
        }
    }
    return 0;
}

const struct format_loader libxmp_loader_gtk = {"Graoumf Tracker", gtk_test, gtk_load};
