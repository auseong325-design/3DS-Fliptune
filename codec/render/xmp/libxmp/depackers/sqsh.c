/*
 * XPK-SQSH depacker
 * Algorithm from the portable decruncher by Bert Jahn (24.12.97)
 * Checksum added by Sipos Attila <h430827@stud.u-szeged.hu>
 * Rewritten for libxmp by Claudio Matsuoka
 *
 * Copyright (C) 2013-2026 Claudio Matsuoka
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

#include "../common.h"
#include "pack.h"
#include "decoder.h"

struct io {
	const uint8 *src;
	uint8 *dest;
	int offs;
	int srclen;
	int failed;
};

static const uint8 ctable[] = {
	2, 3, 4, 5, 6, 7, 8, 0,
	3, 2, 4, 5, 6, 7, 8, 0,
	4, 3, 5, 2, 6, 7, 8, 0,
	5, 4, 6, 2, 3, 7, 8, 0,
	6, 5, 7, 2, 3, 4, 8, 0,
	7, 6, 8, 2, 3, 4, 5, 0,
	8, 7, 6, 2, 3, 4, 5, 0
};

static int has_bits(struct io *io, int count)
{
	return (count <= io->srclen - io->offs);
}

/* Fliptune borrows the input. Never read into the padding or next chunk. */
static int peek(const struct io *io)
{
	int at = io->offs >> 3;
	int n = (io->srclen >> 3) - at;
	const uint8 *p = io->src + at;
	return n >= 3 ? (int)readmem24b(p) : (p[0] << 16) | (n == 2 ? p[1] << 8 : 0);
}

static int get_bits(struct io *io, int count)
{
	int r;

	if (!has_bits(io, count)) {
		io->failed = 1;
		return -1;
	}

	r = peek(io);

	r <<= io->offs % 8;
	r &= 0xffffff;
	r >>= 24 - count;
	io->offs += count;

	return r;
}

static int get_bits_final(struct io *io, int count)
{
	/* Note: has_bits check should be done separately since
	 * this can return negative values.
	 */
	int r = peek(io);

	r = XMP_ASL(r, (io->offs % 8) + 8);
	r >>= 32 - count;
	io->offs += count;

	return r;
}

static int copy_data(struct io *io, int d1, int *data, uint8 *dest_start, uint8 *dest_end)
{
	uint8 *copy_src;
	int r, dest_offset, count, copy_len;

	if (get_bits(io, 1) == 0) {
		copy_len = get_bits(io, 1) + 2;
	} else if (get_bits(io, 1) == 0) {
		copy_len = get_bits(io, 1) + 4;
	} else if (get_bits(io, 1) == 0) {
		copy_len = get_bits(io, 1) + 6;
	} else if (get_bits(io, 1) == 0) {
		copy_len = get_bits(io, 3) + 8;
	} else {
		copy_len = get_bits(io, 5) + 16;
	}

	r = get_bits(io, 1);
	if (copy_len < 0 || r < 0) {
		return -1;
	}
	if (r == 0) {
		r = get_bits(io, 1);
		if (r < 0) {
			return -1;
		}
		if (r == 0) {
			count = 8;
			dest_offset = 0;
		} else {
			count = 14;
			dest_offset = -0x1100;
		}
	} else {
		count = 12;
		dest_offset = -0x100;
	}

	copy_len -= 3;

	if (copy_len >= 0) {
		if (copy_len != 0) {
			d1--;
		}
		d1--;
		if (d1 < 0) {
			d1 = 0;
		}
	}

	copy_len += 2;

	r = get_bits(io, count);
	if (r < 0) {
		return -1;
	}
	if (io->failed || io->dest - dest_start < r + 1 - dest_offset ||
	    dest_end - io->dest <= copy_len) return -1;
	copy_src = io->dest - (r + 1 - dest_offset);

	/* Sanity check */
	if (copy_src < dest_start || copy_src + copy_len >= dest_end) {
		return -1;
	}

	do {
		*io->dest++ = *copy_src++;
	} while (copy_len--);

	*data = *(--copy_src);

	return d1;
}

static int unsqsh_block(struct io *io, uint8 *dest_start, uint8 *dest_end)
{
	int r, d1, d2, data, unpack_len, count, old_count;

	d1 = d2 = data = old_count = 0;
	io->offs = 0;

	data = *(io->src++);
	io->srclen -= 8;
	*(io->dest++) = data;
	if (io->dest == dest_end) return 0;

	do {
		r = get_bits(io, 1);
		if (r < 0)
			return -1;

		if (d1 < 8) {
			if (r) {
				d1 = copy_data(io, d1, &data, dest_start, dest_end);
				if (d1 < 0)
					return -1;
				d2 -= d2 >> 3;
				continue;
			}
			unpack_len = 0;
			count = 8;
		} else {
			if (r) {
				count = 8;
				if (count == old_count) {
					if (d2 >= 20) {
						unpack_len = 1;
						d2 += 8;
					} else {
						unpack_len = 0;
					}
				} else {
					count = old_count;
					unpack_len = 4;
					d2 += 8;
				}
			} else {
				r = get_bits(io, 1);
				if (r < 0)
					return -1;

				if (r == 0) {
					d1 = copy_data(io, d1, &data, dest_start, dest_end);
					if (d1 < 0)
						return -1;
					d2 -= d2 >> 3;
					continue;
				}

				r = get_bits(io, 1);
				if (r < 0)
					return -1;

				if (r == 0) {
					count = 2;
				} else {
					r = get_bits(io, 1);
					if (r < 0)
						return -1;

					if (r) {
						io->offs--;
						count = get_bits(io, 3);
						if (count < 0)
							return -1;
					} else {
						count = 3;
					}
				}

				int idx = 8 * old_count + count - 17;
				if (idx < 0 || idx >= (int)sizeof(ctable)) return -1;
				count = ctable[idx];
				if (count != 8) {
					unpack_len = 4;
					d2 += 8;
				} else {
					if (d2 >= 20) {
						unpack_len = 1;
						d2 += 8;
					} else {
						unpack_len = 0;
					}
				}
			}
		}

		if (!count || !has_bits(io, count * (unpack_len + 1)) ||
		    unpack_len >= dest_end - io->dest) {
			return -1;
		}

		do {
			data -= get_bits_final(io, count);
			*io->dest++ = data;
		} while (unpack_len--);

		if (d1 != 31) {
			d1++;
		}

		old_count = count;

		d2 -= d2 >> 3;

	} while (io->dest < dest_end);

	return 0;
}

static int bad_header(const uint8 *head, int n)
{
    uint8 checksum = 0;
    for (int i = 0; i < n; ++i) checksum ^= head[i];
    return checksum != 0;
}

/* XPK short chunk headers. For a last odd byte the checksum pads with zero. */
int ft_sqsh(const uint8 *p, unsigned bytes, uint8 *out, unsigned size)
{
    unsigned at = 36, written = 0;
    if (bytes < 44 || readmem32b(p + 4) != bytes - 8 || p[32] != 0 || bad_header(p, 36)) return -1;
    while (written < size && !rnd_cancelled()) {
        if (at > bytes - 8) return -1;
        const uint8 *head = p + at;
        unsigned type = head[0], n = readmem16b(head + 4), count = readmem16b(head + 6);
        at += 8;
        if (bad_header(head, 8) || !n || n > bytes - at || !count || count > size - written) return -1;
        const uint8 *payload = p + at;
        uint16 sum = 0;
        for (unsigned i = 0; i < n; ++i) sum ^= payload[i] << (i % 2 ? 0 : 8);
        if (sum != readmem16b(head + 2)) return -1;
        if (type == 0 && n == count) {
            memcpy(out + written, payload, n);
        } else if (type == 1 && n >= 3 && readmem16b(payload) == count) {
            struct io io = {payload + 2, out + written, 0, (n - 2) * 8, 0};
            if (unsqsh_block(&io, out, out + written + count) || io.failed) return -1;
        } else return -1;
        written += count;
        at += (n + 3) & ~3u;
    }
    if (written != size || at > bytes || memcmp(p + 16, out, 16)) return -1;
    if (at == bytes) return 0;
    return bytes - at == 8 && p[at] == 15 && !bad_header(p + at, 8) && !readmem32b(p + at + 4) ? 0 : -1;
}
