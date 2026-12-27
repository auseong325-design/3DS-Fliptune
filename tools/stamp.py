#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Gives a finished program its name: the first eight digits of the SHA-256 of all that is loaded of it go to FT_BUILD
(app/src/os.rs). Every line in the logs of a console begins with them, so it is known which .elf has the places it speaks of. The
same program always gets the same name, whoever builds it and whatever its debugger's records say."""
import hashlib
import struct
import sys
from pathlib import Path

PLACE, EMPTY = b"FT_BUILD", b"--------"


def stamp(elf):
    if elf[:6] != b"\x7fELF\x01\x01":
        raise ValueError("expected a little-endian ELF32")
    segments, sections = struct.unpack_from("<2I", elf, 28)
    segment, segment_n, section, section_n = struct.unpack_from("<4H", elf, 42)
    heads = [struct.unpack_from("<10I", elf, sections + i * section) for i in range(section_n)]
    found = []
    for _, kind, _, _, at, size, link, *_ in heads:
        if kind != 2:                                   # the table of names
            continue
        names = heads[link][4]
        for name, value, length, _, _, home in struct.iter_unpack("<3I2BH", elf[at:at + size]):
            if elf[names + name:elf.index(0, names + name)] == PLACE:
                found.append((heads[home][4] + value - heads[home][3], length))
    if len(found) != 1 or found[0][1] != len(EMPTY):
        raise ValueError(f"{PLACE.decode()} stands there {len(found)} times")
    place = found[0][0]
    elf[place:place + 8] = EMPTY
    h = hashlib.sha256()
    for i in range(segment_n):
        kind, at, address, _, size, *_ = struct.unpack_from("<8I", elf, segments + i * segment)
        if kind == 1:                                   # loaded
            h.update(struct.pack("<2I", address, size) + elf[at:at + size])
    name = h.hexdigest()[:8].encode()
    elf[place:place + 8] = name
    return name.decode()


if __name__ == "__main__":
    path = Path(sys.argv[1])
    data = bytearray(path.read_bytes())
    print("build", stamp(data))
    path.write_bytes(data)
