/*
 * Based on the public domain version by Olivier Lapicque
 * Rewritten for libxmp by Claudio Matsuoka
 *
 * Copyright (C) 2012-2024 Claudio Matsuoka
 *
 * Permission is hereby granted, free of charge, to any person obtaining a
 * copy of this software and associated documentation files (the "Software"),
 * to deal in the Software without restriction, including without limitation
 * the rights to use, copy, modify, merge, publish, distribute, sublicense,
 * and/or sell copies of the Software, and to permit persons to whom the
 * Software is furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 * THE SOFTWARE.
 */

/* Fliptune: command tables from libxmp. Decode within each block's own
 * byte window, directly to the final spans. See LICENSE and README.retro.md.
 */
#include "pack.h"
#include "decoder.h"

#define MMCMP_COMP	0x0001
#define MMCMP_DELTA	0x0002
#define MMCMP_16BIT	0x0004
#define MMCMP_STEREO	0x0100
#define MMCMP_ABS16	0x0200
#define MMCMP_ENDIAN	0x0400

static const uint32 cmd_8bits[8] = {
	0x01, 0x03, 0x07, 0x0f, 0x1e, 0x3c, 0x78, 0xf8
};

static const uint32 fetch_8bit[8] = {
	3, 3, 3, 3, 2, 1, 0, 0
};

static const uint32 cmd_16bit[16] = {
	0x0001, 0x0003, 0x0007, 0x000f, 0x001e, 0x003c, 0x0078, 0x00f0,
	0x01f0, 0x03f0, 0x07f0, 0x0ff0, 0x1ff0, 0x3ff0, 0x7ff0, 0xfff0
};

static const uint32 fetch_16bit[16] = {
	4, 4, 4, 4, 3, 2, 1, 0,
	0, 0, 0, 0, 0, 0, 0, 0
};

struct bits {
    const uint8 *next, *end;
    uint32 value, count;
    int bad;
};

static uint32 take(struct bits *b, unsigned width)
{
    while (b->count < width) {
        if (b->next == b->end) {
            b->bad = 1;
            return 0;
        }
        b->value |= (uint32)*b->next++ << b->count;
        b->count += 8;
    }
    uint32 word = b->value & ((1u << width) - 1);
    b->value >>= width;
    b->count -= width;
    return word;
}

static int decode(const uint8 *block, unsigned left, uint8 *out, unsigned size,
                  unsigned *pending, unsigned *input)
{
    if (left < 20) return -1;
    unsigned raw = readmem32l(block), packed = readmem32l(block + 4);
    unsigned parts = readmem16l(block + 12), flags = readmem16l(block + 14);
    unsigned entries = readmem16l(block + 16), width = readmem16l(block + 18);
    unsigned header = 20 + parts * 8, wide = (flags & MMCMP_16BIT) != 0;
    if (!parts || !raw || raw > *pending || header > left || !packed || packed > left - header ||
        packed + header > *input || entries > 256 || entries >= packed) return -1;
    *pending -= raw;
    *input -= packed + header;
    if ((flags & MMCMP_COMP) ? width >= (wide ? 16 : 8) : packed != raw) return -1;
    const uint8 *data = block + header;
    struct bits b = {data + entries, data + packed, 0, 0, 0};
    uint32 prev = 0;
    unsigned steps = 0;
    for (unsigned j = 0; j < parts; ++j) {
        const uint8 *sub = block + 20 + 8 * j;
        unsigned pos = readmem32l(sub), bytes = readmem32l(sub + 4);
        if (!bytes || pos >= size || bytes > size - pos || bytes > raw) return -1;
        raw -= bytes;
        if (!(flags & MMCMP_COMP)) {
            memcpy(out + pos, data, bytes);
            data += bytes;
            continue;
        }
        if (wide && (bytes & 1)) return -1;
        while (bytes) {
            if (!(++steps & 16383) && rnd_cancelled()) return -1;
            unsigned v = take(&b, width + 1);
            unsigned command = wide ? cmd_16bit[width] : cmd_8bits[width];
            if (v >= command) {
                unsigned fetch = wide ? fetch_16bit[width] : fetch_8bit[width];
                unsigned next = take(&b, fetch) + ((v - command) << fetch);
                if (b.bad) return -1;
                if (next != width) {
                    width = next & (wide ? 15 : 7);
                    continue;
                }
                unsigned tail = take(&b, wide ? 4 : 3);
                if (tail == (wide ? 15u : 7u) && take(&b, 1)) return -1;
                v = (wide ? 0xfff0u : 0xf8u) + tail;
            }
            if (b.bad) return -1;
            if (wide) {
                v = (v >> 1) ^ (0u - (v & 1));
                if (flags & MMCMP_DELTA) v = prev = prev + v;
                else if (!(flags & MMCMP_ABS16)) v ^= 0x8000;
                unsigned swap = !!(flags & MMCMP_ENDIAN);
                out[pos + swap] = v;
                out[pos + 1 - swap] = v >> 8;
                pos += 2;
                bytes -= 2;
            } else {
                if (v >= entries) return -1;
                v = data[v];
                if (flags & MMCMP_DELTA) v = prev = prev + v;
                out[pos++] = v;
                --bytes;
            }
        }
    }
    return raw ? -1 : 0;
}

int ft_mmcmp(const uint8 *p, unsigned bytes, uint8 *out, unsigned size)
{
    if (bytes < 24 || readmem16l(p + 8) != 14) return -1;
    unsigned count = readmem16l(p + 12), table = readmem32l(p + 18);
    if (!count || table < 24 || table > bytes || count * 4 > bytes - table) return -1;
    /* Bound total work even if the same block is named repeatedly. Sparse
     * files can omit zero-filled ranges. The caller supplies a cleared buffer. */
    unsigned pending = size, input = bytes;
    for (unsigned i = 0; i < count; ++i) {
        unsigned at = readmem32l(p + table + i * 4);
        if (at < 24 || at >= bytes || rnd_cancelled() ||
            decode(p + at, bytes - at, out, size, &pending, &input)) return -1;
    }
    return 0;
}
