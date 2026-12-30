#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Takes the finished .cia apart again and holds it against what it was made from: the numbers it tells the console, the program,
the icon, the banner and every file inside.   check.py app.cia <build folder> <version>"""
import filecmp
import hashlib
import os
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import banner
import boot
import rsf
import title_version

TITLE = 0x000400000FBEA700
# makerom 0.19.0 Homebrew, the ExeFS logo shipped in 1.0.0 through 1.1.0.
HOME_LOGO = "62a5a1f9091aefb46b52e31fbeca2fdba9a99fe2473237e21e35b8d2e5659dff"


def need(ok, what):
    if not ok:
        sys.exit(f"check.py: {what}")


def program(elf):
    """The parts of the ELF that are loaded, as (address, bytes)"""
    d = elf.read_bytes()
    first, size, count = struct.unpack_from("<I", d, 28)[0], *struct.unpack_from("<HH", d, 42)
    for i in range(count):
        kind, at, address, _, length = struct.unpack_from("<5I", d, first + i * size)
        if kind == 1 and length:
            yield address, d[at:at + length]


def exheader(d, build):
    """What the PM of the console reads before it starts the program"""
    calls, services = rsf.calls(build / "app.elf"), rsf.services(build / "app.elf")
    at = lambda form, o: struct.unpack_from("<" + form, d, o)[0]    # noqa: E731
    need(d[:8] == b"Fliptune" and at("B", 0x0D) & 2, "name of the process, or not made for the card")
    need(at("I", 0x1C) == 0x1000, "size of the first stack")
    wanted = [rsf.title(m) for m in rsf.modules(services)]
    need(sorted(filter(None, struct.unpack_from("<48Q", d, 0x40))) == sorted(wanted), "modules")
    need(at("Q", 0x200) == TITLE, "title in the access list")
    # 1: fast clock and L2 only on demand; 124 MB on New consoles; 64 MB on old ones, first core, rank of the main thread
    need(tuple(d[0x20C:0x210]) == (0, 1, 1 << 2, 0x30), "clock, memory, cores or rank")
    need(at("H", 0x210) == 0xD9, "share of the second core")
    need(at("I", 0x248) & 0x80, "no way to the card")
    given = [s.rstrip(b"\0").decode() for s in struct.unpack_from("8s" * 34, d, 0x250)]
    need(sorted(filter(None, given)) == services, "services")
    allowed, other = set(), {}
    for word in struct.unpack_from("<28I", d, 0x370):
        if word >> 27 == 0b11110:
            allowed |= {(word >> 24 & 7) * 24 + i for i in range(24) if word >> i & 1}
        elif word >> 25 == 0b1111110:
            other["version"] = word & 0xFFFF
        elif word >> 24 == 0b11111110:
            other["handles"] = word & 0x3FF
        elif word >> 23 == 0b111111110:
            other["flags"] = word & 0x7FFFFF
        elif word != 0xFFFFFFFF:
            other.setdefault("memory", []).append(word)
    need(allowed == set(calls), "kernel calls")
    need(other["version"] == 0x022C and other["handles"] == 0x200, "version of the kernel or size of the handle table")
    need(other["flags"] & 0x2F80 == 0x2100, "kind of memory, third core, or running while the console sleeps")
    need(other["memory"] == [0xFF81FF00, 0xFF81FF80, 0xFF91F000, 0xFF91F600], "memory of the DSP and of the picture chip")
    return len(calls), len(services)


def same_files(a, b):
    here = {p.relative_to(a) for p in a.rglob("*") if p.is_file()}
    need(here == {p.relative_to(b) for p in b.rglob("*") if p.is_file()}, "other files than in the build folder")
    for p in here:
        need(filecmp.cmp(a / p, b / p, shallow=False), f"{p} differs")
    return len(here)


def launch_logo(cia, exefs):
    """HOME looks up the launch logo before main. Direct emulator launches skip this step."""
    with cia.open("rb") as f:
        sizes = struct.unpack("<I4xIII", f.read(20))  # header, certificates, ticket, TMD
        f.seek(sum((n + 63) & ~63 for n in sizes))
        header = f.read(512)
    need(header[0x100:0x104] == b"NCCH", "missing first content")
    need(struct.unpack_from("<II", header, 0x198) == (0, 0), "unexpected NCCH launch logo")
    logo = exefs / "logo.bin"
    need(logo.is_file(), "missing ExeFS launch logo (Logo: Homebrew and -exefslogo required)")
    need(logo.stat().st_size == 0x2000 and hashlib.sha256(logo.read_bytes()).hexdigest() == HOME_LOGO,
         "unexpected ExeFS launch logo (expected makerom 0.19.0 Homebrew)")


def main():
    cia, build, version = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        told = subprocess.run(["ctrtool", "-y", f"--exheader={t}/exheader", f"--exefsdir={t}/exefs", "--decompresscode",
                               f"--romfsdir={t}/romfs", str(cia)], capture_output=True, text=True, errors="replace").stdout
        # Nobody but the maker of the console can sign ticket, list and access list; everything else must hold.
        bad = [line for line in told.splitlines() if "FAIL" in line and "ignature" not in line]
        need(not bad, f"hashes are wrong: {bad}")
        need(told.count("GOOD") >= 25 and len(re.findall("(?:FAIL)", told)) == 3, "ctrtool has not read all of it")
        number = title_version.number(version)
        need(re.findall(r"T(?:itle|icket)Version: +\S+ \((\d+)\)", told) == [str(number)] * 2, f"version is not {version}")
        need(set(re.findall(r"(?:TitleId|Title id|Program id|Jump id): +([0-9a-f]{16})", told)) == {f"{TITLE:016x}"}, "title")
        need("Encrypted:   NO" in told and "Crypto Key           None" in told, "encrypted")
        launch_logo(cia, t / "exefs")
        calls, services = exheader((t / "exheader").read_bytes(), build)
        boot.installed(boot.inspect(build / "app.elf"), (t / "exheader").read_bytes())
        code = (t / "exefs/code.bin").read_bytes()
        for address, data in program(build / "app.elf"):
            need(code[address - 0x100000:][:len(data)] == data, f"program differs in the part at {address:#x}")
        need(filecmp.cmp(t / "exefs/icon.bin", build / "app.smdh", shallow=False), "icon and names")
        need(filecmp.cmp(t / "exefs/banner.bin", build / "app.bnr", shallow=False), "banner")
        boot.card((t / "exefs/icon.bin").read_bytes())
        banner.installed((t / "exefs/banner.bin").read_bytes())
        files = same_files(t / "romfs", build / "romfs")
    print(f"{cia.name}: title {TITLE:016X}, version {version} ({number}), {calls} kernel calls, {services} services, "
          f"Homebrew logo in ExeFS, {files} files, {os.path.getsize(cia) / 1e6:.1f} MB: as it was made")


if __name__ == "__main__":
    main()
