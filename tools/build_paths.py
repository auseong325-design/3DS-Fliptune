#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Remove build-machine prefixes from diagnostic strings in the staged ARM ELF.

The prebuilt newlib assertion strings and the SDK's debug records predate
the application's prefix maps. Preserve every address, offset and filename.
"""
import re
import struct
import sys
from pathlib import Path


# Only known source roots. Unknown paths belong in the release check.
PREFIX = re.compile(rb"/(?:home|Users)/[^/\0\r\n]{1,128}/(?=projects/devkitpro/|ctr/codec/)")


def clean(data):
    if data[:6] != b"\x7fELF\x01\x01" or struct.unpack_from("<H", data, 18)[0] != 40:
        raise ValueError("expected a little-endian ARM ELF32")
    first = struct.unpack_from("<I", data, 32)[0]
    size, count, index = struct.unpack_from("<HHH", data, 46)
    if size != 40 or index >= count or first + count * size > len(data):
        raise ValueError("bad section table")
    headers = list(struct.iter_unpack("<10I", data[first:first + count * size]))
    start, length = headers[index][4:6]
    names = data[start:start + length]
    fixed = 0
    for offset, kind, flags, _, pos, length, *_ in headers:
        name = names[offset:names.index(0, offset)]
        if name not in (b".rodata", b".debug_line", b".debug_str", b".debug_line_str"):
            continue
        if kind != 1 or flags & 5 or pos + length > len(data):
            raise ValueError("unexpected section flags or extent")
        for hit in PREFIX.finditer(data, pos, pos + length):
            if name == b".rodata":
                # Only whole, zero-terminated assertion filenames, never instructions or arbitrary blobs.
                if hit.start() > pos and data[hit.start() - 1] != 0:
                    continue
                if not re.match(rb"[\w./+-]+\.[ch]\0", data[hit.end():min(pos + length, hit.end() + 512)]):
                    continue
            data[hit.start():hit.end()] = b"src" + b"_" * (len(hit[0]) - 4) + b"/"
            fixed += 1
    return fixed


if __name__ == "__main__":
    path = Path(sys.argv[1])
    elf = bytearray(path.read_bytes())
    n = clean(elf)
    if n:
        path.write_bytes(elf)
        print(f"ELF: remapped {n} build path prefixes")
