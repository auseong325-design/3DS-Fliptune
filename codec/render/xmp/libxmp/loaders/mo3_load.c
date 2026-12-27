/* SPDX-License-Identifier: MIT
 * Fliptune MO3 loader. Format reference: OpenMPT Load_mo3.cpp (NOTICES.md).
 * Expand only the control stream and one compressed sample at a time.
 */
#include "loader.h"
#include "compressed.h"
#include "../period.h"

typedef struct {
    HIO_HANDLE *in;
    long end;
    unsigned bits, mask;
    int failed;
} Bits;

static unsigned octet(Bits *b)
{
    if (hio_tell(b->in) >= b->end) {
        b->failed = 1;
        return 0;
    }
    return hio_read8(b->in);
}

static unsigned bit(Bits *b)
{
    if (!b->mask) {
        b->bits = octet(b);
        b->mask = 128;
    }
    unsigned v = !!(b->bits & b->mask);
    b->mask >>= 1;
    return v;
}

static unsigned number(Bits *b)
{
    unsigned v = 1;
    do {
        if (v > (1u << 22)) {
            b->failed = 1;
            return 0;
        }
        v = v * 2 + bit(b);
    } while (bit(b));
    return v;
}

static int unpack(Bits *b, uint8 *out, unsigned size)
{
    unsigned back = 0;
    out[0] = octet(b);
    for (unsigned i = 1; i < size;) {
        if (b->failed) return -1;
        if (!bit(b)) {
            out[i++] = octet(b);
            continue;
        }
        unsigned code = number(b), extra = 0;
        if (code >= 3) {
            if (code > 3 + size / 256) return -1;
            back = 1 + (code - 3) * 256 + octet(b);
            extra = 1 + (back > 1280) + (back > 32000);
        }
        if (!back || back > i) return -1;
        unsigned len = bit(b) * 2;
        len += bit(b);
        if (!len) len = number(b) + 2;
        len += extra;
        if (len > size - i) return -1;
        while (len--) {
            out[i] = out[i - back];
            i++;
        }
    }
    return b->failed ? -1 : 0;
}

static int deltas(Bits *b, uint8 *out, unsigned count, int wide, int predict)
{
    int prev = 0, next = 0, limit = wide ? 32768 : 128;
    unsigned width = wide ? 8 : 4;
    for (unsigned i = 0; i < count; i++) {
        unsigned v = 0, groups = 0;
        do {
            if (++groups > 16) return -1;
            v = v * 2 + bit(b);
            if (wide && width < 5) v = v * 2 + bit(b);
        } while (bit(b));
        for (unsigned j = 0; j < width; j++) v = v * 2 + bit(b);
        if (b->failed) return -1;
        v &= 2 * limit - 1;
        unsigned high = 1;
        while ((v >> high) > 1) high++;
        width = (width + high) / 2;
        int delta = (v & 1) ? (int)(v >> 1) : -1 - (int)(v >> 1);
        int s = next + delta;
        s = wide ? (int16)s : (int8)s;
        *out++ = s;
        if (wide) *out++ = s >> 8;
        next = predict ? 2 * s + (delta >> 1) - prev : s;
        if (next < -limit) next = -limit;
        if (next >= limit) next = limit - 1;
        prev = s;
    }
    return 0;
}

typedef struct { const uint8 *p, *end; } Span;

static const uint8 *take(Span *r, unsigned n)
{
    if (n > (unsigned)(r->end - r->p)) return NULL;
    r->p += n;
    return r->p - n;
}

static int text_field(Span *r, char *dest, unsigned size)
{
    const uint8 *zero = memchr(r->p, 0, r->end - r->p);
    if (!zero) return -1;
    if (dest) {
        unsigned n = zero - r->p;
        if (n >= size) n = size - 1;
        memcpy(dest, r->p, n);
        dest[n] = 0;
    }
    r->p = zero + 1;
    return 0;
}

static int patterns(struct xmp_module *mod, Span *r, HIO_HANDLE *f, int tracks, int offset)
{
    const uint8 *map = take(r, 2 * mod->trk), *rows = take(r, 2 * mod->pat);
    Span *table = hio_scratch(f, tracks * sizeof(Span));
    if (!map || !rows || !table || libxmp_init_pattern(mod) < 0) return -1;
    for (int j = 0; j < tracks; j++) {
        const uint8 *size = take(r, 4);
        if (!size || !(table[j].p = take(r, readmem32l(size)))) return -1;
        table[j].end = r->p;
    }
    unsigned budget = 512 * 1024;
    for (int i = 0; i < mod->pat; i++) {
        int n = readmem16l(rows + i * 2);
        if (!n || n > 256 || n * mod->chn > budget || libxmp_alloc_pattern_tracks(mod, i, n) < 0) return -1;
        budget -= n * mod->chn;
        for (int ch = 0; ch < mod->chn; ch++, map += 2) {
            int id = readmem16l(map);
            if (id >= tracks) continue;
            Span t = table[id];
            for (int row = 0; row < n && t.p < t.end;) {
                unsigned head = *t.p++, rep = head >> 4;
                if (!head) break;
                if (!rep || rep > n - row) return -1;
                struct xmp_event e = {0};
                for (int k = 0; k < (head & 15); k++) {
                    const uint8 *pair = take(&t, 2);
                    if (!pair) return -1;
                    int cmd = pair[0], v = pair[1], fx = -1;
                    if (cmd == 1) e.note = v < 120 ? (v + offset <= 120 ? v + offset : 0) :
                        v == 255 ? XMP_KEY_OFF : v == 254 ? XMP_KEY_CUT : XMP_KEY_FADE;
                    else if (cmd == 2) e.ins = v + 1;
                    else if (cmd == 15 && v <= 64) e.vol = v + 1;
                    else if (cmd >= 3 && cmd <= 18) fx = cmd - 3;
                    else if (cmd >= 19 && cmd <= 45) {
                        static const int effects[] = {FX_TREMOR,10,-1,FX_GLOBALVOL,17,20,21,25,-1,27,33,33,-1,-1,
                            FX_S3M_SPEED,10,2,1,FX_TREMOR,FX_MULTI_RETRIG,FX_FINE_VIBRATO,FX_TRK_VOL,
                            FX_TRK_VSLIDE,FX_PANSLIDE,-1,FX_S3M_BPM,17};
                        fx = effects[cmd - 19];
                        if (cmd == 29 || cmd == 30) v = (cmd - 28) * 16 + (v & 15);
                    }
                    if (fx >= 0) {
                        e.f2t = e.fxt; e.f2p = e.fxp;
                        e.fxt = fx; e.fxp = v;
                    }
                }
                for (; rep; rep--, row++) mod->xxt[mod->xxp[i]->index[ch]]->event[row] = e;
            }
        }
    }
    return 0;
}

static void envelope(struct xmp_envelope *env, const uint8 *p)
{
    if (!(p[0] & 1) || !p[1] || p[1] > 25) return;
    env->npt = p[1];
    env->sus = p[2];
    env->lps = p[4];
    env->lpe = p[5];
    for (int i = 0; i < env->npt; i++) {
        int x = readmem16l(p + 6 + 4 * i), y = readmem16l(p + 8 + 4 * i);
        if (x > 32767 || y > 64 || (i && x <= env->data[2 * i - 2])) return;
        env->data[2 * i] = x;
        env->data[2 * i + 1] = y;
    }
    env->flg = 1;
    if (env->sus < env->npt) env->flg |= p[0] & 2;
    if (env->lps < env->lpe && env->lpe < env->npt) env->flg |= p[0] & 4;
}

static int sample(struct module_data *m, HIO_HANDLE *f, int sid, const uint8 *p)
{
    struct xmp_sample *s = &m->mod.xxs[sid];
    unsigned flags = readmem16l(p + 20), packed = readmem32l(p + 35);
    unsigned length = readmem32l(p + 8), kind = flags >> 12;
    if (!length && !packed) return 0;
    if (!length || length > 4194304 || packed > hio_size(f) - hio_tell(f)) return -1;
    int wide = flags & 1, stereo = !!(flags & 1024);
    s->len = length;
    s->flg = (wide ? XMP_SAMPLE_16BIT : 0) | (stereo ? XMP_SAMPLE_STEREO : 0);
    if ((flags & 16) && readmem32l(p + 16) <= length && readmem32l(p + 12) < readmem32l(p + 16)) {
        s->lps = readmem32l(p + 12);
        s->lpe = readmem32l(p + 16);
        s->flg |= XMP_SAMPLE_LOOP | (flags & 32 ? XMP_SAMPLE_LOOP_BIDIR : 0);
    }
    unsigned count = length << stereo, bytes = count << wide;
    if (!kind && !packed && bytes <= hio_size(f) - hio_tell(f))
        return libxmp_load_sample(m, f, 0, s, NULL);
    if ((kind == 1 || kind == 3) && packed && packed <= 4194304 && count <= 2097152) {
        uint8 *raw = malloc(packed);
        int16 *pcm = malloc(count * 2);
        int rc = -1;
        if (raw && pcm && hio_read(raw, 1, packed, f) == packed &&
            compressed_read(raw, packed, pcm, length, stereo + 1, kind == 1,
                            kind == 1 ? readmem16l(p + 39) / (2 * (stereo + 1)) : 0)) {
            s->flg |= XMP_SAMPLE_16BIT;
            rc = libxmp_load_sample(m, f, SAMPLE_FLAG_NOLOAD, s, (uint8 *)pcm);
        }
        free(pcm);
        free(raw);
        return rc;
    }
    if ((kind != 2 && kind != 4) || !packed || count > packed * (uint64)3) return -1;
    uint8 *buf = malloc(bytes);
    if (!buf) return -1;
    Bits bits = {f, hio_tell(f) + packed};
    int rc = deltas(&bits, buf, count, wide, kind == 4);
    if (!rc) rc = libxmp_load_sample(m, f, SAMPLE_FLAG_NOLOAD, s, buf);
    free(buf);
    return rc < 0 || hio_seek(f, bits.end, SEEK_SET) ? -1 : 0;
}

static int mo3_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 magic[4];
    return hio_read(magic, 1, 4, f) == 4 && !memcmp(magic, "MO3", 3) && magic[3] <= 5 ? 0 : -1;
}

static int mo3_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    struct xmp_module *mod = &m->mod;
    if (mo3_test(f, NULL, start)) return -1;
    int version = hio_seek(f, start + 3, SEEK_SET) ? -1 : hio_read8(f);
    unsigned size = hio_read32l(f);
    if (version < 0 || size < 424 || size > 4 * 1024 * 1024) return -1;
    unsigned packed = version == 5 ? hio_read32l(f) : hio_size(f) - hio_tell(f);
    if (hio_error(f) || !packed || packed > hio_size(f) - hio_tell(f)) return -1;
    Bits b = {f, hio_tell(f) + packed};
    uint8 *music = hio_scratch(f, size);
    if (!music || unpack(&b, music, size) || (version == 5 && hio_seek(f, b.end, SEEK_SET))) return -1;
    Span r = {music, music + size};
    if (text_field(&r, mod->name, sizeof(mod->name)) || text_field(&r, NULL, 0)) return -1;
    const uint8 *p = take(&r, 422);
    if (!p) return -1;
    unsigned flags = readmem32l(p + 15);
    int xm = !(flags & 0x18a), it = !!(flags & 256);
    int instruments = readmem16l(p + 9), mapped = xm || (flags & 512);
    mod->chn = p[0];
    mod->len = readmem16l(p + 1);
    mod->rst = readmem16l(p + 3);
    mod->pat = readmem16l(p + 5);
    mod->trk = mod->pat * mod->chn;
    mod->smp = readmem16l(p + 11);
    mod->ins = mapped ? instruments : mod->smp;
    mod->spd = p[13] ? p[13] : 6;
    mod->bpm = p[14] >= 32 ? p[14] : 125;
    if (!mod->chn || mod->chn > 64 || !mod->len || mod->len > 256 || !mod->pat || mod->pat > 256 ||
        !mod->ins || instruments > 255 || !mod->smp || mod->smp > 255 || mod->rst > mod->len) return -1;
    const uint8 *orders = take(&r, mod->len);
    if (!orders) return -1;
    memcpy(mod->xxo, orders, mod->len);
    m->c4rate = C4_NTSC_RATE;
    libxmp_set_type(m, "MO3 v%d", version);
    if (xm) {
        m->quirk |= QUIRKS_FT2 | QUIRK_FT2ENV;
        m->read_event_type = READ_EVENT_FT2;
    }
    if (flags & 1) m->period_type = PERIOD_LINEAR;
    for (int c = 0; c < mod->chn; c++)
        mod->xxc[c].pan = xm ? 128 : p[86 + c];
    if (patterns(mod, &r, f, readmem16l(p + 7), it ? 1 : (flags & 0x18a) == 8 ? 14 : 13)) return -1;
    if (libxmp_init_instrument(m) < 0) return -1;
    const uint8 **headers = hio_scratch(f, mod->smp * sizeof(*headers));
    if (!headers) return -1;
    for (int i = 0; i < instruments; i++) {
        struct xmp_instrument *ins = mapped ? &mod->xxi[i] : NULL;
        if (text_field(&r, mapped ? ins->name : NULL, sizeof(ins->name)) ||
            (version == 5 && text_field(&r, NULL, 0))) return -1;
        const uint8 *a = take(&r, 826);
        if (!a) return -1;
        if (!mapped) continue;
        envelope(&ins->aei, a + 484);
        envelope(&ins->pei, a + 590);
        ins->rls = readmem16l(a + 806);
        uint8 ids[120];
        int count = 0;
        for (int k = 0; k < 120; k++) {
            ins->map[k].ins = 255;
            if (xm && (k < 12 || k >= 108)) continue;
            unsigned sid = readmem16l(a + 6 + 4 * (xm ? k - 12 : k));
            if (sid >= mod->smp) continue;
            int n = 0;
            while (n < count && ids[n] != sid) n++;
            if (n == count) ids[count++] = sid;
            ins->map[k].ins = n;
        }
        if (count && libxmp_alloc_subinstrument(mod, i, count) < 0) return -1;
        ins->nsm = count;
        for (int j = 0; j < count; j++) ins->sub[j].sid = ids[j];
    }
    for (int s = 0; s < mod->smp; s++) {
        if (text_field(&r, mod->xxs[s].name, sizeof(mod->xxs[s].name)) ||
            (version == 5 && text_field(&r, NULL, 0))) return -1;
        if (!(headers[s] = take(&r, 41)) || sample(m, f, s, headers[s])) return -1;
    }
    for (int i = 0; i < mod->ins; i++) {
        struct xmp_instrument *ins = &mod->xxi[i];
        if (!mapped) {
            if (libxmp_alloc_subinstrument(mod, i, 1) < 0) return -1;
            ins->nsm = 1;
            ins->sub->sid = i;
        }
        for (int j = 0; j < ins->nsm; j++) {
            struct xmp_subinstrument *sub = ins->sub + j;
            const uint8 *s = headers[sub->sid];
            sub->vol = s[5] > 64 ? 64 : s[5];
            int pan = readmem16l(s + 6);
            sub->pan = pan > 256 ? XMP_INST_NO_DEFAULT_PAN : pan == 256 ? 255 : pan;
            if (flags & 258) {
                unsigned hz = readmem32l(s);
                if (hz > 1000000 || (!hz && mod->xxs[sub->sid].len)) return -1;
                if (hz) libxmp_c2spd_to_note(hz, &sub->xpo, &sub->fin);
            } else {
                sub->xpo = (int8)s[4];
                sub->fin = (int8)(s[0] - ((flags & 0x18a) == 8 ? 0 : 128));
            }
        }
    }
    return 0;
}

const struct format_loader libxmp_loader_mo3 = {"MO3", mo3_test, mo3_load};
