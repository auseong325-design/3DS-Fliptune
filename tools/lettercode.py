# SPDX-License-Identifier: MIT
"""Bitmaps and blocks shared by the screen fonts and the reader."""
import numpy as np


def steps(a, pen):
    """The yes-no questions that describe a letter: [(place in the table of odds, answer)]. text.rs asks the same ones."""
    h, w = a.shape
    out = []
    if not pen:
        p = np.pad(a, 3)
        near = [(0, -1), (0, -2), (0, -3), (-1, 2), (-1, 1), (-1, 0), (-1, -1), (-1, -2), (-2, 1), (-2, 0), (-2, -1), (-3, 0)]
        ctx = sum(p[3 + dy:3 + dy + h, 3 + dx:3 + dx + w] << i for i, (dy, dx) in enumerate(near))
        return list(zip(ctx.ravel().tolist(), a.ravel().tolist()))
    p = np.pad(np.array([0] + [1] * 9 + [2] * 5 + [3])[a], 1)
    ctx = p[:-2, 2:] | p[:-2, 1:-1] << 2 | p[:-2, :-2] << 4 | p[1:-1, :-2] << 6
    for c, v in zip((ctx.ravel() << 4).tolist(), a.ravel().tolist()):
        out.append((c, int(v > 0)))
        if v:
            out.append((c + 8, int(v == 15)))
            if v < 15:                                      # 1..14, highest bit first; the last one only if it is open
                out += [(c + 1, v >> 3), (c + 2 + (v >> 3), v >> 2 & 1), (c + 4 + (v >> 2), v >> 1 & 1)]
                if 1 < v < 14:
                    out.append((c + 8 + (v >> 1), v & 1))
    return out


def squeeze(asked, odds):
    """Range coder: every answer takes its share of a range of 32 bits, `odds` / 256 of it for a no. Zeros at the end are dropped."""
    low, size, bits = 0, 0xFFFFFFFF, 32
    for c, yes in asked:
        no = (size >> 8) * odds[c]
        if yes:
            low, size = low + no, size - no
        else:
            size = no
        while size < 1 << 24:
            low, size, bits = low << 8, size << 8, bits + 8
    for k in range(bits, -1, -1):
        v = (low + (1 << k) - 1) >> k << k
        if v < low + size:
            return v.to_bytes(bits // 8, 'big').rstrip(b'\0')


def tables(codes):
    """For every upper byte: its bits, and how many letters come before each word"""
    for high in sorted({c >> 8 for c in codes}):
        bits = [0] * 8
        for c in codes:
            if c >> 8 == high:
                bits[c >> 5 & 7] |= 1 << (c & 31)
        yield high, bits, [sum(b.bit_count() for b in bits[:i]) for i in range(9)]
