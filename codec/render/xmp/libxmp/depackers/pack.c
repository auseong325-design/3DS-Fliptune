/* SPDX-License-Identifier: MIT
 * One bounded module wrapper. PowerPacker format reference: the public
 * domain ppdepack.c by Stuart Caie / Heikki Orsila in libxmp.
 */
#include "pack.h"
#include "ice_unpack.h"
#include "decoder.h"

const char *ft_pack_name(const uint8 *p, unsigned size)
{
    if (!p || size < 12) return NULL;
    if (!memcmp(p, "ziRCONia", 8)) return "MMCMP";
    if (!memcmp(p, "PP20", 4)) return "PP20";
    if (!memcmp(p, "XPKF", 4)) return "XPK";
    if ((!memcmp(p, "Ice!", 4) || !memcmp(p, "ICE!", 4)) && readmem32b(p + 4) == size)
        return "Pack-Ice";
    return NULL;
}

/* PP20 is read backwards, low bits first inside each byte, with the first
 * bit of a field becoming its most significant bit. */
struct back {
    const uint8 *begin, *pos;
    unsigned mask;
    int short_read;
};

static unsigned field(struct back *b, unsigned width)
{
    unsigned value = 0;
    for (unsigned i = 0; i < width; ++i) {
        if (!b->mask) {
            if (b->pos == b->begin) { b->short_read = 1; return 0; }
            --b->pos;
            b->mask = 1;
        }
        value = (value << 1) | !!(*b->pos & b->mask);
        b->mask = (b->mask << 1) & 255;
    }
    return value;
}

static int pp20(const uint8 *p, unsigned size, uint8 *out, unsigned n)
{
    if (size < 16 || (size & 3) || p[size - 1] >= 32) return -1;
    for (int i = 4; i < 8; ++i) if (p[i] < 9 || p[i] > 15) return -1;
    struct back bits = {p + 8, p + size - 4, 0, 0};
    field(&bits, p[size - 1]);
    unsigned at = n;
    while (at && !bits.short_read) {
        if (rnd_cancelled()) return -1;
        if (!field(&bits, 1)) {
            unsigned count = 1, part;
            do {
                if (!(count & 16383) && rnd_cancelled()) return -1;
                part = field(&bits, 2);
                count += part;
                if (count > at) return -1;
            } while (part == 3);
            if (count > (unsigned)(bits.pos - bits.begin) + 1) return -1;
            for (unsigned i = 0; i < count; ++i) {
                if (!(i & 16383) && rnd_cancelled()) return -1;
                out[--at] = field(&bits, 8);
            }
            if (!at || bits.short_read) break;
        }
        unsigned k = field(&bits, 2);
        unsigned width = k == 3 && !field(&bits, 1) ? 7 : p[4 + k];
        unsigned offset = field(&bits, width), count = k + 2;
        if (k == 3) {
            unsigned part;
            do {
                if (!(count & 16383) && rnd_cancelled()) return -1;
                part = field(&bits, 3);
                count += part;
                if (count > at) return -1;
            } while (part == 7);
        }
        if (bits.short_read || count > at || offset >= n - at) return -1;
        while (count--) {
            if (!(count & 16383) && rnd_cancelled()) return -1;
            --at;
            out[at] = out[at + offset + 1];
        }
    }
    return at || bits.short_read ? -1 : 0;
}

static size_t ice_read(void *dst, size_t n, void *in)
{
    return rnd_cancelled() ? 0 : hio_read(dst, 1, n, in);
}

static int ice_seek(void *in, ice_int64 pos, int whence)
{
    if (pos < LONG_MIN || pos > LONG_MAX) return -1;
    return hio_seek(in, (long)pos, whence);
}

uint8 *ft_unpack_module(const uint8 *p, unsigned bytes, unsigned limit, uint32 *size)
{
    if (!ft_pack_name(p, bytes)) return NULL;
    unsigned n;
    switch (p[0]) {
    case 'z':
        if (bytes < 24) return NULL;
        n = readmem32l(p + 14);
        break;
    case 'P':
        n = readmem24b(p + bytes - 4);
        break;
    case 'X':
        if (bytes < 44 || memcmp(p + 8, "SQSH", 4)) return NULL;
        n = readmem32b(p + 12);
        break;
    default:
        n = readmem32b(p + 8);
        if (n > ice_uncompressed_bound(bytes)) return NULL;
        break;
    }
    if (n < 16 || n > limit || rnd_cancelled()) return NULL;
    uint8 *raw = p[0] == 'z' ? calloc(1, n) : malloc(n);
    if (!raw) return NULL;
    int rc;
    HIO_HANDLE in = {.mem = p, .size = bytes};
    switch (p[0]) {
    case 'z': rc = ft_mmcmp(p, bytes, raw, n); break;
    case 'P': rc = pp20(p, bytes, raw, n); break;
    case 'X': rc = ft_sqsh(p, bytes, raw, n); break;
    default: rc = ice2_unpack(raw, n, ice_read, ice_seek, &in, bytes); break;
    }
    if (rc || ft_pack_name(raw, n) || (raw[0] == 0x1f && raw[1] == 0x8b)) {
        free(raw);
        return NULL;
    }
    *size = n;
    return raw;
}
