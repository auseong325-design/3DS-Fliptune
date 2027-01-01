/* SPDX-License-Identifier: MIT
 * Digital Symphony. Format and adaptive coding references: OpenMPT
 * Load_dsym.cpp (BSD-3-Clause, LICENSE.openmpt). No external sample files.
 */
#include "retro.h"

struct dsym_bits {
    HIO_HANDLE *f;
    unsigned start, bits, count;
};

static int take(struct dsym_bits *b, unsigned n)
{
    while (b->count < n) {
        if (hio_eof(b->f)) return -1;
        b->bits |= (unsigned)hio_read8(b->f) << b->count;
        b->count += 8;
    }
    int value = b->bits & ((1u << n) - 1);
    b->bits >>= n;
    b->count -= n;
    return value;
}

static int finish(struct dsym_bits *b)
{
    unsigned bytes = hio_tell(b->f) - b->start;
    unsigned end = b->start + ((bytes + 3) & ~3u);
    return hio_error(b->f) || !retro_fits(b->f, end, 0) || hio_seek(b->f, end, SEEK_SET);
}

struct dsym_codes {
    uint16 link[8192];
    uint8 tail[8192];
    uint8 reverse[8192];
};

/* The first free index after a reset is 257, an unusable dummy entry
 * shared with the terminator. An exact final match doesn't widen the code. */
static int lzw(HIO_HANDLE *f, struct dsym_codes *book, uint8 *out, unsigned n)
{
    struct dsym_bits b = {f, (unsigned)hio_tell(f), 0, 0};
    int next = 257, prev = 0, width = 9;
    for (unsigned step = 0;; ++step) {
        if (!(step & 4095) && rnd_cancelled()) return -1;
        int code = take(&b, width);
        if (code == 257) return n || finish(&b) ? -1 : 0;
        if (code < 0 || code > next || !n) return -1;
        if (code == 256) {
            next = 257;
            prev = 0;
            width = 9;
            continue;
        }
        int v = code == next ? prev : code;
        unsigned count = 0;
        while (v > 255) {
            if (v < 258 || v >= next || count >= 8192 || book->link[v] >= v) return -1;
            book->reverse[count++] = book->tail[v];
            v = book->link[v];
        }
        unsigned wrote = count + 1 + (code == next);
        if (wrote > n) return -1;
        n -= wrote;
        *out++ = v;
        while (count) *out++ = book->reverse[--count];
        if (code == next) *out++ = v;
        if (next < 8192 && n) {
            book->link[next] = prev;
            book->tail[next++] = v;
            if (next == (1 << width) && width < 13) ++width;
        }
        prev = code;
    }
}

static int sigma(HIO_HANDLE *f, uint8 *out, unsigned n)
{
    int run = hio_read8(f);
    if (!run) run = 1;
    struct dsym_bits b = {f, (unsigned)hio_tell(f), 0, 0};
    unsigned width = 8;
    int left = run, acc = take(&b, 8);
    if (acc < 0 || !n || n > 8u * ((unsigned)hio_size(f) - b.start)) return -1;
    *out++ = acc;
    while (--n) {
        if (!(n & 4095) && rnd_cancelled()) return -1;
        int value;
        while ((value = take(&b, width)) == 0) {
            if (width >= 9) return -1;
            ++width;
            left = run;
        }
        if (value < 0) return -1;
        acc = (acc + ((value & 1) ? -(value >> 1) : (value >> 1))) & 255;
        *out++ = acc;
        if (value >> (width - 1)) left = run;
        else if (!--left) {
            if (width > 1) --width;
            left = run;
        }
    }
    return finish(&b);
}

static int chunk(HIO_HANDLE *f, struct dsym_codes *book, uint8 *out, unsigned n)
{
    int code = hio_read8(f);
    if (code == 1) return lzw(f, book, out, n);
    return code || hio_read(out, 1, n, f) != n ? -1 : 0;
}

static int dsym_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[17];
    if (retro_read(f, start, h, sizeof(h)) || memcmp(h, "\x02\x01\x13\x13\x14\x12\x01\x0b", 8) ||
        h[8] > 1 || !h[9] || h[9] > 8 || !readmem16l(h + 10) || readmem16l(h + 10) > 256 ||
        !readmem16l(h + 12) || readmem16l(h + 12) > 4096) return -1;
    return 0;
}

static void dsym_event(struct xmp_event *e, const uint8 *d, const uint8 *mask, int p)
{
    int cmd = (d[1] >> 6) | ((d[2] & 15) << 2);
    int full = (d[2] >> 4) | (d[3] << 4), x = full & 255, top = full >> 8;
    if (d[0] & 63) e->note = 48 + (d[0] & 63);
    e->ins = (d[0] >> 6) | ((d[1] & 15) << 2);
    if (!(mask[cmd >> 3] & (1 << (cmd & 7)))) return;
    switch (cmd) {
    case 0: case 1: case 2: case 0x20: case 0x21: case 0x22:
        if (top) { e->f2t = FX_VOLSLIDE; e->f2p = cmd & 32 ? top : top << 4; }
        cmd &= 15;
        break;
    case 3: case 4: case 5: case 6: case 7: case 12: break;
    case 9:
        x = full >> 1;
        if (x > 255) { e->f2t = FX_HIOFFSET; e->f2p = x >> 8; }
        break;
    case 10: case 0x2a:
        if (top) { e->f2t = FX_EXTENDED; e->f2p = (cmd == 10 ? 16 : 32) + top; }
        cmd = FX_VOLSLIDE;
        break;
    case 11: case 15:
        cmd = cmd == 11 ? FX_JUMP : FX_S3M_SPEED;
        x = MIN(255, full);
        break;
    case 13: cmd = FX_IT_BREAK; if (x > 63) x = 0; break;
    case 0x10: case 0x13: case 0x14: case 0x15: case 0x17: case 0x1f:
        x = ((cmd & 15) << 4) | (x & 15);
        cmd = FX_EXTENDED;
        break;
    case 0x16: case 0x19: case 0x1c: case 0x1d: case 0x1e:
        x = ((cmd & 15) << 4) | MIN(full, 15);
        cmd = FX_EXTENDED;
        break;
    case 0x11: case 0x12: case 0x1a: case 0x1b:
        if (top) { e->f2t = FX_EXTENDED; e->f2p = (cmd >= 0x1a ? 0xb0 : 0xa0) | top; }
        if (!x) return;
        x = (cmd == 0x11 || cmd == 0x1a ? 16 : 32) | (x & 15);
        cmd = FX_EXTENDED;
        break;
    case 0x2f:
        if (!full) return;
        cmd = FX_S3M_BPM;
        x = MAX(32, MIN(255, (full + 4) / 8));
        break;
    case 0x2b:
        cmd = FX_IT_BREAK;
        e->f2t = FX_JUMP;
        e->f2p = p;
        break;
    case 0x30: {
        static const uint8 pan[] = {0, 0, 43, 86, 128, 170, 212, 255};
        if (full & 7) x = pan[full & 7];
        else if ((full >> 4) == 128) return;
        else x = full >> 4 < 128 ? 128 + (full >> 4) : 255 - (full >> 4);
        cmd = FX_SETPAN;
        break;
    }
    case 0x32:
        if (!e->note) e->note = XMP_KEY_OFF;
        else e->fxt = FX_KEYOFF;
        return;
    default: return;
    }
    e->fxt = cmd;
    e->fxp = x;
}

/* Expand in reverse, so a single temporary buffer handles both depths. */
static void unlog(uint8 *data, unsigned n, unsigned method)
{
    while (n--) {
        unsigned v = data[n];
        if (method == 0) v = ((v & 1) << 7) | ((v ^ 255) >> 1);
        else if (v & 128) v ^= 127;
        v ^= 255;
        int sample = ((132 + 8 * (v & 15)) << ((v >> 4) & 7)) - 132;
        if (v & 128) sample = -sample;
        data[2 * n] = sample;
        data[2 * n + 1] = (uint16)sample >> 8;
    }
}

static int dsym_sample(struct module_data *m, HIO_HANDLE *f, int i, unsigned n,
                       struct dsym_codes *book, int volume)
{
    unsigned method = hio_read8(f);
    int wide = method == 0 || method == 3 || method == 5;
    unsigned size = n << wide;
    if (method > 5 || size > 8388608 || hio_error(f) || rnd_cancelled()) return -1;
    int fmt = wide ? XMP_SAMPLE_16BIT : 0;
    if (method == 2 || method == 3)
        return retro_sample(m, f, i, hio_tell(f), size, 0, 0, C4_NTSC_RATE, volume, fmt, 0);
    uint8 *bytes = malloc(size);
    if (!bytes) return -1;
    int rc;
    if (method == 0) rc = hio_read(bytes, 1, n, f) != n;
    else if (method == 1) rc = lzw(f, book, bytes, n);
    else rc = sigma(f, bytes, n);
    if (!rc) {
        if (wide) unlog(bytes, n, method);
        HIO_HANDLE view = {.mem = bytes, .size = size};
        int flags = method == 1 ? SAMPLE_FLAG_DIFF : method == 4 ? SAMPLE_FLAG_UNS : 0;
        rc = retro_sample(m, &view, i, 0, size, 0, 0, C4_NTSC_RATE, volume, fmt, flags);
    }
    free(bytes);
    return rc;
}

static int dsym_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    struct xmp_module *mod = &m->mod;
    uint8 h[17], names[63], mask[8], name[256];
    unsigned lengths[63] = {0};
    if (dsym_test(f, NULL, start) || retro_read(f, start, h, sizeof(h))) return -1;
    unsigned channels = h[9], pats = readmem16l(h + 10), tracks = readmem16l(h + 12);
    unsigned info = readmem24l(h + 14);
    for (int i = 0; i < 63; ++i) {
        names[i] = hio_read8(f);
        if (!(names[i] & 128)) lengths[i] = 2 * hio_read24l(f);
    }
    unsigned title = hio_read8(f);
    if (hio_error(f) || hio_read(name, 1, title, f) != title || hio_read(mask, 1, 8, f) != 8 ||
        retro_grid(m, channels, pats, 64, 63)) return -1;
    if (title) libxmp_copy_adjust(mod->name, name, MIN((unsigned)XMP_NAME_SIZE - 1, title));
    mod->len = pats;
    mod->bpm = 125;
    mod->spd = 6;
    for (unsigned i = 0; i < pats; ++i) mod->xxo[i] = i;
    for (unsigned c = 0; c < channels; ++c) mod->xxc[c].pan = ((c + 1) & 2) ? 64 : 192;
    unsigned bytes = pats * channels * 2;
    struct dsym_codes *book = hio_scratch(f, sizeof(*book));
    uint8 *sequence = hio_scratch(f, bytes);
    uint8 *block = hio_scratch(f, MIN(2000u, tracks) * 256);
    if (!book || !sequence || !block || chunk(f, book, sequence, bytes)) return -1;
    for (unsigned first = 0; first < tracks; first += 2000) {
        unsigned count = MIN(tracks - first, 2000u);
        if (chunk(f, book, block, count * 256)) return -1;
        for (unsigned p = 0; p < pats; ++p) {
            if (rnd_cancelled()) return -1;
            for (unsigned c = 0; c < channels; ++c) {
                unsigned index = readmem16l(sequence + 2 * (p * channels + c));
                if (index < first || index - first >= count) continue;
                const uint8 *row = block + (index - first) * 256;
                for (int r = 0; r < 64; ++r)
                    dsym_event(&EVENT(p, c, r), row + r * 4, mask, p);
            }
        }
    }
    for (int i = 0; i < 63; ++i) {
        unsigned len = names[i] & 63;
        if (hio_read(name, 1, len, f) != len) return -1;
        if (len) libxmp_instrument_name(mod, i, name, len);
        if (names[i] & 128) continue;
        unsigned start_loop = 2 * hio_read24l(f), span = 2 * hio_read24l(f);
        int volume = hio_read8(f), fine = hio_read8(f) & 15;
        if (hio_error(f)) return -1;
        if (!lengths[i]) continue;
        if (dsym_sample(m, f, i, lengths[i], book, volume)) return -1;
        mod->xxi[i].sub->fin = (fine >= 8 ? fine - 16 : fine) * 16;
        if (span > 2) {
            if (span > lengths[i] || start_loop > lengths[i] - span) return -1;
            m->xtra[i].sus = start_loop;
            m->xtra[i].sue = start_loop + span;
            mod->xxs[i].flg |= XMP_SAMPLE_SLOOP;
        }
    }
    if (info) {
        if (info > 1048576) return -1;
        uint8 *msg = hio_scratch(f, info);
        if (!msg || chunk(f, book, msg, info)) return -1;
    }
    return 0;
}

const struct format_loader libxmp_loader_dsym = {"Digital Symphony", dsym_test, dsym_load};
