#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""One short label and one description for every system language.
smdh.py icon-48.png icon-24.png version out.smdh"""
import struct
import sys
from PIL import Image

# Localisation and the version live inside the app. System software may read any of the 16 records.
NAMES = ("3DS Fliptune", "3DS Fliptune Music Player", "Fliptune")

# The last one counts the hours in the activity log and lets the HOME menu keep the icon for its next start. Only the installed
# version is asked for them.
VISIBLE, DEPTH, RECORDED = 1, 4, 0x100


def title(short, long, author):
    parts = zip((short, long, author), (0x80, 0x100, 0x80))
    return b"".join(t.encode("utf-16-le")[: n - 2].ljust(n, b"\0") for t, n in parts)


def icon(path, side):
    """RGB565 in tiles of 8x8, the points of a tile in Z order. What is transparent becomes white, as the HOME menu shows it."""
    im = Image.open(path).convert("RGBA")
    if im.size != (side, side):
        print(f"{path}: {im.size}, wanted {side}x{side}")
        im = im.resize((side, side))
    im = Image.alpha_composite(Image.new("RGBA", im.size, "white"), im).load()
    out = bytearray()
    for ty in range(0, side, 8):
        for tx in range(0, side, 8):
            for i in range(64):
                x = (i & 1) | (i >> 1 & 2) | (i >> 2 & 4)
                y = (i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4)
                r, g, b, _ = im[tx + x, ty + y]
                out += struct.pack("<H", r >> 3 << 11 | g >> 2 << 5 | b >> 3)
    return bytes(out)


large, small, _version, out = sys.argv[1:]
data = struct.pack("<4sHH", b"SMDH", 0, 0)
data += title(*NAMES) * 16
# no age limits, every region, no network ids, flags, no contract, still banner, no StreetPass
data += bytes(16) + struct.pack("<IIQIHHfI", 0x7FFFFFFF, 0, 0, VISIBLE | DEPTH | RECORDED, 0, 0, 0.0, 0) + bytes(8)
data += icon(small, 24) + icon(large, 48)
assert len(data) == 0x36C0
open(out, "wb").write(data)
