# SPDX-License-Identifier: GPL-3.0-only
"""Check the ARM11 load map that both startup paths will actually use."""
from dataclasses import dataclass
from pathlib import Path
import struct
import subprocess
import sys


def need(ok, message):
    if not ok:
        raise ValueError("boot layout: " + message)


def pages(n):
    return (n + 4095) // 4096


@dataclass(frozen=True)
class Segment:
    start: int
    size: int               # bytes from the executable
    memory: int             # bytes mapped, including zero-fill
    offset: int
    flags: int


def layout(parts, start, end):
    need(len(parts) == 3, "expected .text, .rodata, .data")
    cursor = 0x100000
    for seg, flags in zip(parts, (5, 4, 6)):
        need(seg.start == cursor and seg.start % 4096 == 0, "overlap, hole or unaligned segment")
        need(seg.flags == flags and 0 < seg.size <= seg.memory, "access flags or size")
        if flags != 6:
            need(seg.memory == seg.size, "an immutable segment has a zero-fill tail")
        cursor += pages(seg.memory) * 4096
    data = parts[-1]
    need(start == data.start + data.size, "BSS overlaps initialized data or leaves a gap")
    need(start % 4 == 0 and end % 4 == 0, "startup ClearMem rounds up to a whole word")
    need(start < end == data.start + data.memory, "BSS clear extends outside the writable segment")
    # Old/2DS has the smaller budget. Reserve the initial stack and the
    # application stack, and make sure the 22 MiB chip allocation still fits
    # the branch used by __wrap___system_allocateHeaps.
    footprint = cursor - 0x100000
    need((64 << 20) - footprint - 4096 - (128 << 10) > (44 << 20), "old-model memory budget")
    return footprint


def inspect(elf):
    data = elf.read_bytes()
    need(data[:6] == b"\x7fELF\x01\x01" and struct.unpack_from("<HH", data, 16) == (2, 40), "ARM ELF32")
    entry, table = struct.unpack_from("<II", data, 24)
    step, count = struct.unpack_from("<HH", data, 42)
    need(entry == 0x100000 and step == 32 and table + step * count <= len(data), "ELF entry or table")
    parts = []
    for i in range(count):
        kind, at, start, phys, size, mem, flags, align = struct.unpack_from("<8I", data, table + step * i)
        if kind != 1:
            continue
        need(at + size <= len(data) and start == phys and align == 4096 and at % align == 0, "mapped ELF section")
        parts.append(Segment(start, size, mem, at, flags))
    lines = subprocess.check_output(["arm-none-eabi-nm", "--defined-only", str(elf)], text=True)
    wanted = {"_start", "ClearMem", "__stacksize__", "__bss_start__", "__bss_end__", "__end__",
              "__wrap___system_allocateHeaps", "__tls_end", "main"}
    symbols = {}
    for line in lines.splitlines():
        fields = line.split()
        if len(fields) == 3 and fields[2] in wanted:
            symbols[fields[2]] = int(fields[0], 16)
    need(set(symbols) == wanted, "missing startup symbols")
    bss, end = symbols["__bss_start__"], symbols["__bss_end__"]
    size = layout(parts, bss, end)
    need(entry == symbols["_start"] and end == symbols["__end__"] == symbols["__tls_end"], "entry or TLS boundary")
    for name in ("ClearMem", "main", "__wrap___system_allocateHeaps"):
        need(entry <= symbols[name] < entry + parts[0].size, "start code outside text: " + name)
    stack = symbols["__stacksize__"]
    need(parts[2].start <= stack <= bss - 4, "stack size must be initialized data")
    at = parts[2].offset + stack - parts[2].start
    need(struct.unpack_from("<I", data, at)[0] == 128 << 10, "main stack size")
    print(f"boot: entry {entry:#x}, BSS [{bss:#x}, {end:#x}), {end-bss} bytes; "
          f"{size} bytes in mapped pages, 128 KiB main stack")
    return parts


def card(icon):
    """Read every name in the actual binary, including unused and Korean slots."""
    need(len(icon) == 0x36C0 and icon[:8] == b"SMDH\0\0\0\0", "launcher metadata")
    fields = ("3DS Fliptune", "3DS Fliptune Music Player", "Fliptune")
    record = b"".join(t.encode("utf-16-le").ljust(size, b"\0") for t, size in zip(fields, (128, 256, 128)))
    for slot in range(16):
        pos = 8 + slot * 512
        need(icon[pos:pos + 512] == record, f"launcher title {slot}")


def launcher(parts, data, icon):
    need(len(data) >= 68, "truncated 3DSX")
    magic, header, width, version, flags, code, ro, rw, bss, meta, length, rom = struct.unpack_from("<4s2H9I", data)
    need((magic, header, width, version, flags) == (b"3DSX", 44, 8, 0, 0), "3DSX header")
    need([code, ro, rw] == [s.memory for s in parts] and rw - bss == parts[-1].size, "3DSX segment or BSS size")
    tables = struct.unpack_from("<6I", data, header)
    content = header + width * 3
    need(data[content+4:content+8] == b"_prm", "Homebrew Launcher startup parameters")
    at = content + sum(s.size for s in parts)
    need(at + sum(tables) * 4 == meta and meta + length == rom < len(data), "relocation, SMDH or RomFS offset")
    need(len(icon) == length and data[meta:rom] == icon, "3DSX icon")
    for i, entries in enumerate(tables):
        cursor = 0
        for skip, patch in struct.iter_unpack("<HH", memoryview(data)[at:at + 4 * entries]):
            cursor += (skip + patch) * 4
            need(cursor <= parts[i // 2].size, "relocation past initialized segment")
        at += 4 * entries
    print(f"3DSX: {sum(tables)} relocation runs, zero-fill and resource offsets agree")


def installed(parts, exheader):
    need(len(exheader) >= 64, "truncated exheader")
    for i, s in enumerate(parts):
        fields = struct.unpack_from("<III", exheader, 16 + 16 * i)
        need(fields == (s.start, pages(s.size), s.size), f"CIA segment {i} address, size or page count")
    bss = struct.unpack_from("<I", exheader, 60)[0]
    need(bss == parts[2].memory - parts[2].size, "CIA BSS size")
    print("CIA: text, rodata, data and BSS agree with the ELF")


if __name__ == "__main__":
    elf, app, icon = map(Path, sys.argv[1:])
    card(icon.read_bytes())
    launcher(inspect(elf), app.read_bytes(), icon.read_bytes())
