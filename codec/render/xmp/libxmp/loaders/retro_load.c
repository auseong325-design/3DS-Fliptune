/* SPDX-License-Identifier: MIT
 * CBA / EasyTrax / Game Music Creator / Astroidea XMF.
 * File layout and effect references: OpenMPT Load_{cba,etx,gmc,xmf}.cpp
 * (BSD-3-Clause, see LICENSE.openmpt). No runtime plugin or sidecar lookup.
 */
#include "retro.h"

static int cba_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[45];
    if (retro_read(f, start, h, sizeof(h)) || memcmp(h, "CBA\xf9", 4) || h[36] != 26 ||
        !h[39] || h[39] > 32 || !h[41] || !h[42] || !h[43] || h[44] < 32) return -1;
    if (title) libxmp_copy_adjust(title, h + 4, 32);
    return 0;
}

static int cba_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 h[332];
    struct xmp_module *mod = &m->mod;
    if (cba_test(f, NULL, start) || retro_read(f, start, h, sizeof(h))) return -1;
    unsigned at = start + 332 + 48 * h[42], data = at + 320u * h[39] * (h[40] + 1);
    m->c4rate = C4_NTSC_RATE;
    m->read_event_type = READ_EVENT_ST3;
    m->quirk |= QUIRKS_ST3;
    if (!retro_fits(f, data, readmem16l(h + 37)) ||
        retro_grid(m, h[39], h[40] + 1, 64, h[42]) || retro_orders(mod, h + 77, h[41], 1)) return -1;
    mod->spd = h[43];
    mod->bpm = h[44];
    libxmp_copy_adjust(mod->name, h + 4, 32);
    for (int c = 0; c < mod->chn; ++c) mod->xxc[c].pan = MIN(255, h[45 + c] * 2);
    for (int i = 0; i < mod->ins; ++i) {
        uint8 sh[48];
        if (retro_read(f, start + 332 + 48 * i, sh, sizeof(sh))) return -1;
        unsigned n = readmem32l(sh + 36);
        libxmp_instrument_name(mod, i, sh, 32);
        if (retro_sample(m, f, i, data, n, readmem32l(sh + 40), sh[32] & 8 ? readmem32l(sh + 44) : 0,
                         readmem16l(sh + 34), sh[33], 0, SAMPLE_FLAG_DIFF)) return -1;
        data += n;
    }
    if (!retro_fits(f, data, readmem16l(h + 37)) || hio_seek(f, at, SEEK_SET)) return -1;
    for (int p = 0; p < mod->pat; ++p) {
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < 64; ++r) for (int c = 0; c < mod->chn; ++c) {
            struct xmp_event *e = &EVENT(p, c, r);
            uint8 d[5];
            if (hio_read(d, 1, 5, f) != 5) return -1;
            e->ins = d[0];
            if (d[1] == 255) e->note = XMP_KEY_OFF;
            else if (d[1] && d[1] <= 96) e->note = d[1] + 12;
            e->vol = MIN(d[2], 65);
            unsigned cmd = d[3], x = d[4];
            if (cmd && cmd < 15) e->fxt = cmd - 1;
            else if (cmd == 0x18) e->fxt = FX_MULTI_RETRIG;
            else if (cmd >= 0x10 && cmd <= 0x1e) {
                e->fxt = FX_EXTENDED;
                x = ((cmd - 15) << 4) | MIN(x, 15u);
            } else if (cmd == 0x1f) e->fxt = FX_S3M_SPEED;
            else if (cmd == 0x20) e->fxt = FX_S3M_BPM;
            else continue; /* No audio action for the demo sync marker. */
            e->fxp = x;
        }
    }
    return 0;
}

static int etx_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[32];
    if (retro_read(f, start, h, sizeof(h)) || memcmp(h, "EASYTRAX 1.0\x01", 14) ||
        h[14] < 32 || h[15] >= 128) return -1;
    for (int i = 16; i < 32; i += 4)
        if (readmem32l(h + i) < 32 || readmem32l(h + i) >= 8388608) return -1;
    return 0;
}

static int etx_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 h[32];
    struct xmp_module *mod = &m->mod;
    if (etx_test(f, NULL, start) || retro_read(f, start, h, sizeof(h))) return -1;
    unsigned orders = start + readmem32l(h + 16), pattern = start + readmem32l(h + 20);
    unsigned heads = start + readmem32l(h + 24), data = start + readmem32l(h + 28);
    uint8 *order = hio_scratch(f, 1024);
    m->c4rate = C4_NTSC_RATE;
    m->read_event_type = READ_EVENT_ST3;
    m->quirk |= QUIRK_VSALL;
    if (!order || retro_read(f, orders, order, 1024) || !retro_fits(f, pattern, 1024 * (h[15] + 1)) ||
        !retro_fits(f, heads, 4096) || !retro_fits(f, data, 0) ||
        retro_grid(m, 4, h[15] + 1, 64, 128) || retro_orders(mod, order, 1024, 0)) return -1;
    mod->bpm = h[14];
    mod->spd = 6;
    for (int i = 0; i < 128; ++i) {
        uint8 sh[32];
        if (retro_read(f, heads + i * 32, sh, 32)) return -1;
        unsigned n = readmem32l(sh + 17), offset = readmem32l(sh + 13), loop = readmem32l(sh + 21);
        if (!n) continue;
        libxmp_instrument_name(mod, i, sh, 13);
        if (offset > (unsigned)hio_size(f) - data ||
            retro_sample(m, f, i, data + offset, n, loop, loop == 0xffffffffu ? 0 : n,
                         readmem32l(sh + 25), 64, 0, SAMPLE_FLAG_UNS)) return -1;
        struct xmp_subinstrument *sub = mod->xxi[i].sub;
        sub->xpo += 12 + (int8)sh[29]; /* keep all 96 ETX notes inside the key map */
        sub->fin += (int8)sh[30] * 128 / 100;
        sub->xpo += sub->fin / 128;
        sub->fin %= 128;
    }
    if (hio_seek(f, pattern, SEEK_SET)) return -1;
    for (int p = 0; p < mod->pat; ++p) {
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < 64; ++r) for (int c = 0; c < 4; ++c) {
            struct xmp_event *e = &EVENT(p, c, r);
            uint8 d[4];
            if (hio_read(d, 1, 4, f) != 4) return -1;
            if (d[0] == 0xff && !c) {
                EVENT(p, 0, r ? r - 1 : 0).f2t = FX_BREAK;
            } else if (d[0] == 0xfe) {
                /* ETX measures a fade in 600 ms units. Quantize to the
                 * mixer's 64 volume steps after rounding to tick duration. */
                unsigned ticks = d[1] ? MAX(1, (6 * mod->bpm + 12 * d[1]) / (25 * d[1])) : 0;
                e->fxt = FX_PER_VSLD_DN;
                e->fxp = ticks ? MAX(1u, (64 + ticks / 2) / ticks) : 0;
            } else if (d[0] && d[0] <= 96) {
                if (d[2] >= 128) return -1;
                e->note = 25 + d[0];
                e->ins = 1 + d[2];
                e->vol = (MIN(d[1], 127) + 1) / 2 + 1;
                e->fxt = FX_PER_VSLD_DN;
            }
        }
    }
    return 0;
}

/* No magic. Require the complete header, an integral order table and
 * enough room for all referenced patterns and all the sample bytes. */
static int gmc_header(HIO_HANDLE *f, int start, uint8 *h)
{
    if (retro_read(f, start, h, 444) || readmem24b(h + 240) || !h[243] || h[243] > 100) return -1;
    unsigned bytes = 0, pats = 0;
    int uses63 = 0;
    for (int i = 0; i < 15; ++i) {
        const uint8 *s = h + 16 * i;
        unsigned len = readmem16b(s + 4), loop = readmem16b(s + 12);
        if ((readmem32b(s) | readmem32b(s + 8)) & ~0x1ffffeu || (readmem16b(s + 14) & 0x8001) ||
            len >= 32768 || s[6] || s[7] > 64 || (loop > 2 && loop > len)) return -1;
        bytes += 2 * len;
    }
    for (int i = 0; i < 100; ++i) {
        unsigned order = readmem16b(h + 244 + i * 2);
        if (order & 1023) return -1;
        if (i >= h[243]) continue;
        if (order == 63 * 1024) uses63 = 1;
        else pats = MAX(pats, order / 1024 + 1);
    }
    if (uses63 && retro_fits(f, start + 444, bytes + 65536)) pats = 64;
    if (!bytes || !pats || !retro_fits(f, start + 444, bytes + pats * 1024)) return -1;
    return (int)pats;
}

static int gmc_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[444];
    return gmc_header(f, start, h) < 0 ? -1 : 0;
}

static int gmc_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 h[444];
    int pats = gmc_header(f, start, h);
    struct xmp_module *mod = &m->mod;
    if (pats < 0 || retro_grid(m, 4, pats, 64, 15)) return -1;
    mod->len = h[243];
    mod->bpm = 125;
    mod->spd = 6;
    m->quirk |= QUIRK_NOBPM | QUIRK_PBALL;
    m->period_type = PERIOD_MODRNG;
    for (int i = 0; i < mod->len; ++i) {
        unsigned pat = readmem16b(h + 244 + 2 * i) / 1024;
        /* Broken exporters leave 63 as a skip marker. */
        mod->xxo[i] = pat >= (unsigned)pats ? 0xfe : pat;
        if (mod->xxo[i] == 0xfe) m->quirk |= QUIRK_MARKER;
    }
    for (int p = 0; p < pats; ++p) {
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < 64; ++r) for (int c = 0; c < 4; ++c) {
            uint8 d[4];
            if (hio_read(d, 1, 4, f) != 4) return -1;
            struct xmp_event *e = &EVENT(p, c, r);
            int cut = readmem16b(d) == 0xfffe;
            if (cut) d[0] = d[1] = 0;
            else if (d[0] & 0xf0) return -1;
            int cmd = d[2] & 15, x = d[3];
            d[2] &= 0xf0;
            d[3] = 0;
            libxmp_decode_protracker_event(e, d);
            if (cut) e->note = XMP_KEY_OFF;
            switch (cmd) {
            case 1: e->fxt = FX_PER_PORTA_UP; break;
            case 2: e->fxt = FX_PER_PORTA_DN; break;
            case 3: e->fxt = FX_VOLSET; x = MIN(64, x & 127); break;
            case 4: if (x > 0x63) return -1; e->fxt = FX_BREAK; break;
            case 5: if (x > mod->len + 1) return -1; e->fxt = FX_JUMP; break;
            case 6: case 7: e->fxt = FX_EXTENDED; x = cmd - 6; break;
            case 8: e->fxt = FX_S3M_SPEED; break;
            default: continue;
            }
            e->fxp = x;
        }
    }
    unsigned pos = start + 444 + 1024 * pats;
    for (int i = 0; i < 15; ++i) {
        const uint8 *s = h + 16 * i;
        unsigned n = 2 * readmem16b(s + 4), loop = 2 * readmem16b(s + 12);
        if (retro_sample(m, f, i, pos, n, loop > 4 ? n - loop : 0, loop > 4 ? n : 0,
                         C4_NTSC_RATE, s[7], 0, 0)) return -1;
        pos += n;
    }
    return 0;
}

static int xmf_header(HIO_HANDLE *f, int start, uint8 *h)
{
    if (retro_read(f, start, h, 1) || h[0] < 2 || h[0] > 4 || retro_read(f, start, h, 4355)) return -1;
    unsigned count = 0, bytes = 0;
    for (int i = 0; i < 256; ++i) {
        const uint8 *s = h + 1 + i * 16;
        unsigned flags = s[13], hz = readmem16l(s + 14);
        unsigned a = readmem24l(s), b = readmem24l(s + 3);
        unsigned n = readmem24l(s + 9) - readmem24l(s + 6);
        if (n > 8388608 || (flags & ~0x1c) || ((flags & 24) == 16) || ((flags & 4) && (n & 1)) ||
            ((flags & 8) && !b) || a > b || (b && (a >= b || b >= n)) ||
            (n && (h[0] == 2 ? hz >= 32768 : hz < 100))) return -1;
        if (n) count = i + 1;
        bytes += n;
    }
    unsigned channels = h[4353] + 1, pats = h[4354] + 1;
    if (!count || count > MAX_INSTRUMENTS || channels > 32 ||
        !retro_fits(f, start + 4355 + channels + 384 * channels * pats, bytes)) return -1;
    return count;
}

static int xmf_test(HIO_HANDLE *f, char *title, const int start)
{
    if (hio_size(f) < 4356) return -1;
    int type = hio_read8(f);
    if (type < 2 || type > 4) return -1;
    uint8 *h = hio_scratch(f, 4355);
    return !h || xmf_header(f, start, h) < 0 ? -1 : 0;
}

static int xmf_fx(uint8 *fx, uint8 *arg, unsigned cmd, unsigned x, int version)
{
    if (cmd > 18) return -1;
    if (cmd == 18) return 0;
    if (cmd == 11 && x < 255) ++x;
    if (cmd == 16 || cmd == 17) { x = (cmd - 8) * 16 + (x & 15); cmd = FX_EXTENDED; }
    if (cmd == FX_VOLSET) x = (x + 3) / 4;
    if (version < 4) {
        if (cmd == FX_TONEPORTA) cmd = FX_ULT_TPORTA;
        if (cmd == FX_SPEED && x == 32) cmd = FX_S3M_SPEED;
    }
    *fx = cmd;
    *arg = x;
    return 0;
}

static int xmf_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 *h = hio_scratch(f, 4355);
    int instruments = h ? xmf_header(f, start, h) : -1;
    struct xmp_module *mod = &m->mod;
    m->c4rate = C4_NTSC_RATE;
    if (instruments < 0 || retro_grid(m, h[4353] + 1, h[4354] + 1, 64, instruments) ||
        retro_orders(mod, h + 4097, 256, 0)) return -1;
    for (int c = 0; c < mod->chn; ++c) {
        int pan = hio_read8(f);
        if (pan > 15) return -1;
        mod->xxc[c].pan = pan * 17;
    }
    for (int p = 0; p < mod->pat; ++p) {
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < 64; ++r) for (int c = 0; c < mod->chn; ++c) {
            struct xmp_event *e = &EVENT(p, c, r);
            uint8 d[6];
            if (hio_read(d, 1, 6, f) != 6 || xmf_fx(&e->fxt, &e->fxp, d[2], d[5], h[0]) ||
                xmf_fx(&e->f2t, &e->f2p, d[3], d[4], h[0])) return -1;
            if (d[0] && d[0] <= 77) e->note = d[0] + 36;
            e->ins = d[1];
        }
    }
    unsigned data = hio_tell(f);
    for (int i = 0; i < instruments; ++i) {
        const uint8 *s = h + 1 + i * 16;
        unsigned n = readmem24l(s + 9) - readmem24l(s + 6), flags = s[13];
        unsigned end = flags & 8 ? readmem24l(s + 3) + 1 : 0;
        int fmt = (flags & 4 ? XMP_SAMPLE_16BIT : 0) | (flags & 16 ? XMP_SAMPLE_LOOP_BIDIR : 0);
        if (retro_sample(m, f, i, data, n, readmem24l(s) + 1, end, h[0] == 2 ? C4_NTSC_RATE : readmem16l(s + 14),
                         (s[12] + 3) / 4, fmt, 0)) return -1;
        data += n;
    }
    return 0;
}

const struct format_loader libxmp_loader_gmc = {"Game Music Creator", gmc_test, gmc_load};
const struct format_loader libxmp_loader_etx = {"EasyTrax", etx_test, etx_load};
const struct format_loader libxmp_loader_xmf = {"Astroidea XMF", xmf_test, xmf_load};
const struct format_loader libxmp_loader_cba = {"Chuck Biscuits / Black Artist", cba_test, cba_load};
