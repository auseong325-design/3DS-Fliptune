/* SPDX-License-Identifier: MIT
 * OpenMPT project files in sample mode only. No paths, plugins or macros
 * are executed. Format reference: OpenMPT Load_itp.cpp (LICENSE.openmpt).
 */
#include "retro.h"
#include "it.h"

static int skip(HIO_HANDLE *f, unsigned n)
{
    return hio_error(f) || !retro_fits(f, hio_tell(f), n) || hio_seek(f, n, SEEK_CUR);
}

static int itp_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 header[8];
    if (retro_read(f, start, header, 8) || memcmp(header, "pti.", 4)) return -1;
    unsigned version = readmem32l(header + 4);
    return version < 0x100 || version > 0x103 ? -1 : 0;
}

static int itp_event(struct xmp_event *e, const uint8 *d, int c, uint8 *last, int modern)
{
    static const uint8 effects[] = {
        0, FX_S3M_ARPEGGIO, FX_PORTA_UP, FX_PORTA_DN, FX_TONEPORTA, FX_VIBRATO,
        FX_TONE_VSLIDE, FX_VIBRA_VSLIDE, FX_TREMOLO, FX_SETPAN, FX_OFFSET, FX_VOLSLIDE,
        FX_JUMP, FX_VOLSET, FX_IT_BREAK, FX_MULTI_RETRIG, FX_S3M_SPEED, FX_IT_BPM,
        FX_TREMOR, FX_EXTENDED, 19, FX_TRK_VOL, FX_TRK_VSLIDE, FX_GLOBALVOL,
        FX_GVOL_SLIDE, FX_KEYOFF, FX_FINE_VIBRATO, FX_PANBRELLO, FX_XF_PORTA,
        FX_IT_PANSLIDE, FX_ENVPOS
    };
    if (d[0] <= 120) e->note = d[0];
    else if (d[0] == 253) e->note = XMP_KEY_FADE;
    else if (d[0] == 254) e->note = XMP_KEY_CUT;
    else if (d[0] == 255) e->note = XMP_KEY_OFF;
    else return -1;
    e->ins = d[1];
    if (d[3] >= sizeof(effects)) return -1;
    if (d[3]) {
        e->fxt = effects[d[3]];
        e->fxp = d[5];
        if (d[3] == 20) libxmp_xlat_it_fx(c, e, last, modern);
    }
    unsigned v = d[4];
    static const uint8 porta[] = {0, 1, 4, 8, 16, 32, 64, 96, 128, 255};
    switch (d[2]) {
    case 0: return 0;
    case 1: e->vol = MIN(v, 64u) + 1; return 0;
    case 2: e->f2t = FX_SETPAN; v = MIN(v * 4, 255u); break;
    case 3: e->f2t = FX_VSLIDE_UP_2; break;
    case 4: e->f2t = FX_VSLIDE_DN_2; break;
    case 5: e->f2t = FX_F_VSLIDE_UP_2; break;
    case 6: e->f2t = FX_F_VSLIDE_DN_2; break;
    case 7: e->f2t = FX_VIBRATO; v = MIN(v, 15u) << 4; break;
    case 8: e->f2t = FX_VIBRATO; v = MIN(v, 15u); break;
    case 9: case 10:
        e->f2t = FX_IT_PANSLIDE;
        v = MIN(v, 15u) << (d[2] == 9 ? 4 : 0);
        break;
    case 11: e->f2t = FX_TONEPORTA; v = porta[MIN(v, 9u)]; break;
    case 12: case 13:
        e->f2t = d[2] == 12 ? FX_PORTA_UP : FX_PORTA_DN;
        v = MIN(v * 4, 255u);
        break;
    case 15: e->f2t = FX_HIOFFSET; v &= 15; break;
    default: return -1;
    }
    e->f2p = v;
    return 0;
}

static int itp_sample(struct module_data *m, HIO_HANDLE *f, uint8 *tmp)
{
    unsigned slot = hio_read32l(f);
    uint8 h[80];
    if (!slot || slot > (unsigned)m->mod.smp || hio_read(h, 1, 80, f) != 80 ||
        memcmp(h, "IMPS", 4) || !(h[18] & IT_SMP_SAMPLE)) return -1;
    int i = slot - 1, flags = h[18], cvt = h[46];
    unsigned len = readmem32l(h + 48), loop = readmem32l(h + 52), end = readmem32l(h + 56);
    unsigned hz = readmem32l(h + 60), sus = readmem32l(h + 64), sue = readmem32l(h + 68);
    unsigned packed = hio_read32l(f), pos = hio_tell(f);
    int wide = !!(flags & IT_SMP_16BIT), channels = flags & IT_SMP_STEREO ? 2 : 1;
    int fmt = (wide ? XMP_SAMPLE_16BIT : 0) | (channels == 2 ? XMP_SAMPLE_STEREO : 0);
    int load = cvt & IT_CVT_SIGNED ? 0 : SAMPLE_FLAG_UNS;
    if (flags & IT_SMP_BLOOP) fmt |= XMP_SAMPLE_LOOP_BIDIR;
    if (!(flags & IT_SMP_LOOP)) end = 0;
    if (m->mod.xxi[i].sub || len < 2 || len > 8388608u / (channels << wide) || cvt & ~7 ||
        !packed || hio_error(f) || !retro_fits(f, pos, packed)) return -1;
    unsigned bytes = len * channels << wide;
    if (flags & IT_SMP_COMP) {
        /* Sample pointers in IMPS don't apply to project files. Limit each
         * IT214/IT215 block reader to its embedded payload, including stereo. */
        HIO_HANDLE part = {.file = f->file, .base = f->base + pos, .size = packed};
        if (!f->file) part.mem = f->mem + pos;
        if (packed < (len * channels) / 8 || (cvt & IT_CVT_BIGEND)) return -1;
        uint8 *raw = calloc(bytes, 1);
        if (!raw) return -1;
        int rc = 0;
        for (int c = 0; c < channels && !rc; ++c) {
            if (rnd_cancelled()) { rc = -1; break; }
            if (wide) rc = itsex_decompress16(&part, (int16 *)raw + c * len, len, tmp, 65536, cvt & IT_CVT_DIFF);
            else rc = itsex_decompress8(&part, raw + c * len, len, tmp, 65536, cvt & IT_CVT_DIFF);
        }
        HIO_HANDLE pcm = {.mem = raw, .size = bytes};
        if (!rc) rc = retro_sample(m, &pcm, i, 0, bytes, loop, end, hz, h[19], fmt, load);
        free(raw);
        if (rc || hio_error(&part)) return -1;
    } else {
        if (packed < bytes) return -1;
        if (cvt & IT_CVT_BIGEND) load |= SAMPLE_FLAG_BIGEND;
        if (cvt & IT_CVT_DIFF) load |= SAMPLE_FLAG_DIFF;
        if (retro_sample(m, f, i, pos, bytes, loop, end, hz, h[19], fmt, load)) return -1;
    }
    struct xmp_subinstrument *sub = m->mod.xxi[i].sub;
    m->mod.xxi[i].vol = 64;
    libxmp_instrument_name(&m->mod, i, h + 20, 26);
    sub->gvl = MIN(h[17], 64);
    sub->vra = h[76];
    sub->vde = h[77] * 2;
    sub->vsw = (255 - h[78]) >> 1;
    sub->vwf = h[79] & 3;
    if (h[47] & 128) sub->pan = MIN(255, (h[47] & 127) * 4);
    if (flags & IT_SMP_SLOOP) {
        if (sus >= sue || sue > len) return -1;
        m->xtra[i].sus = sus;
        m->xtra[i].sue = sue;
        m->mod.xxs[i].flg |= XMP_SAMPLE_SLOOP;
        if (flags & IT_SMP_BSLOOP) m->mod.xxs[i].flg |= XMP_SAMPLE_SLOOP_BIDIR;
    }
    return hio_seek(f, pos + packed, SEEK_SET);
}

static int itp_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    struct xmp_module *mod = &m->mod;
    if (itp_test(f, NULL, start) || hio_seek(f, start + 4, SEEK_SET)) return -1;
    uint32 version = hio_read32l(f), title = hio_read32l(f);
    uint8 name[XMP_NAME_SIZE];
    unsigned n = MIN(title, sizeof(name) - 1);
    if (hio_read(name, 1, n, f) != n || skip(f, title - n) || skip(f, hio_read32l(f))) return -1;
    if (n) libxmp_copy_adjust(mod->name, name, n);
    uint32 flags = hio_read32l(f), volume = hio_read32l(f), preamp = hio_read32l(f);
    uint32 speed = hio_read32l(f), tempo = hio_read32l(f), channels = hio_read32l(f), label = hio_read32l(f);
    if (!(flags & 0x20000) || !speed || speed > 255 || tempo < 32 || tempo > 255 || volume > 256 ||
        preamp > 128 || !channels || channels > XMP_MAX_CHANNELS || label > 4096) return -1;
    mod->spd = speed;
    mod->bpm = tempo;
    m->c4rate = C4_NTSC_RATE;
    m->gvolbase = 128;
    m->gvol = volume / 2;
    m->mvolbase = 48;
    m->mvol = preamp;
    m->read_event_type = READ_EVENT_IT;
    m->quirk |= QUIRKS_IT | QUIRK_ARPMEM | QUIRK_INSVOL;
    m->quirk &= ~(QUIRK_VIRTUAL | QUIRK_RSTCHN);
    m->quirk |= flags & 8 ? QUIRK_PRENV : QUIRK_UNISLD;
    if (flags & 4) m->quirk = (m->quirk & ~QUIRK_VIBALL) | QUIRK_ITOLDFX;
    else m->quirk |= QUIRK_VIBHALF | QUIRK_VIBINV;
    if (flags & 16) m->period_type = PERIOD_LINEAR;
    for (unsigned c = 0; c < channels; ++c) {
        unsigned pan = hio_read32l(f), state = hio_read32l(f), vol = hio_read32l(f);
        if (skip(f, label)) return -1;
        mod->xxc[c].pan = MIN(255u, pan);
        mod->xxc[c].vol = MIN(64u, vol);
        if (state & 256) mod->xxc[c].flg |= XMP_CHANNEL_MUTE;
        if (state & 2048) mod->xxc[c].flg |= XMP_CHANNEL_SURROUND;
    }
    /* A mix plugin or a separate instrument bank cannot be reconstructed
     * from an embedded list of orphan samples. Stop before any path fields. */
    if (hio_read32l(f) || skip(f, hio_read32l(f)) || hio_read32l(f)) return -1;
    if (version <= 0x102) hio_read32l(f);
    unsigned orders = hio_read32l(f);
    if (!orders || orders > XMP_MAX_MOD_LENGTH || hio_read(mod->xxo, 1, orders, f) != orders) return -1;
    mod->len = orders;
    unsigned patterns = hio_read32l(f), named = hio_read32l(f), name_size = hio_read32l(f);
    if (!patterns || patterns > MAX_PATTERNS || named > patterns || name_size > 4096 ||
        skip(f, named * name_size) || hio_read32l(f) != 6) return -1;
    for (unsigned i = 0; i < orders; ++i)
        if (mod->xxo[i] < 254 && mod->xxo[i] >= patterns) return -1;
    unsigned patpos = hio_tell(f), budget = 524288;
    for (unsigned i = 0; i < patterns; ++i) {
        unsigned rows = hio_read32l(f);
        if (rows > 1024 || rows * channels > budget || skip(f, rows * channels * 6)) return -1;
        budget -= rows * channels;
    }
    unsigned samples = hio_read32l(f), embedded = hio_read32l(f);
    if (!embedded || embedded > samples || samples > MAX_INSTRUMENTS ||
        retro_grid(m, channels, patterns, 0, samples)) return -1;
    uint8 *tmp = hio_scratch(f, 65536);
    if (!tmp) return -1;
    for (unsigned i = 0; i < embedded; ++i)
        if (itp_sample(m, f, tmp)) return -1;
    if (hio_seek(f, patpos, SEEK_SET)) return -1;
    uint8 last[XMP_MAX_CHANNELS] = {0};
    for (unsigned i = 0; i < patterns; ++i) {
        unsigned rows = hio_read32l(f);
        if (rnd_cancelled() || rows > 1024 || libxmp_alloc_pattern_tracks(mod, i, rows ? rows : 64)) return -1;
        for (unsigned r = 0; r < rows; ++r) for (unsigned c = 0; c < channels; ++c) {
            uint8 d[6];
            if (hio_read(d, 1, 6, f) != 6 || d[1] > samples || (d[1] && !mod->xxi[d[1] - 1].nsm) ||
                itp_event(&EVENT(i, c, r), d, c, last, !(flags & 4))) return -1;
        }
    }
    return 0;
}

const struct format_loader libxmp_loader_itp = {"Impulse Tracker Project", itp_test, itp_load};
