#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""What takes how much room: sizes.py app.elf romfs-folder"""
import collections
import os
import re
import subprocess
import sys


def lines(*cmd):
    return subprocess.run(cmd, capture_output=True, text=True, check=True).stdout.splitlines()


elf, rom = sys.argv[1:]
total = collections.defaultdict(lambda: [0, 0, 0])
for line in lines("arm-none-eabi-nm", "-S", "-C", "-l", elf):
    m = re.match(r"[0-9a-f]+ ([0-9a-f]+) (\w) (.*)", line)
    if not m:
        continue
    size, kind, name = int(m[1], 16), m[2].lower(), m[3].split("\t")
    column = {"t": 0, "w": 0, "r": 1, "v": 1, "d": 2, "b": 2}.get(kind)
    if column is None:
        continue
    rust = re.match(r"[<&*]*(?:dyn )?(?:mut )?(ft_\w+|fliptune_app|core|alloc|libm|compiler_builtins)\b", name[0])
    if not rust and " as ft_" in name[0]:
        rust = re.search(r"(ft_\w+)", name[0])
    if rust:
        who = rust[1]
    elif "/ffmpeg" in name[-1] or re.match(r"(ff_|av|avpriv_)", name[0]):
        who = "FFmpeg"
    elif "/opus" in name[-1] or re.match(r"(opus|silk|celt)_", name[0]):
        who = "Opus"
    elif re.search(r"opendsp|ndsp", name[0] + name[-1]):
        who = "OpenDSP"
    else:
        who = "C: the rest"
    total[who][column] += size
print(f"{'':20}{'code':>10}{'numbers':>10}{'memory':>10}")
for who, n in sorted(total.items(), key=lambda t: -sum(t[1])):
    print(f"{who:20}" + "".join(f"{v / 1024:9.1f}K" for v in n))
files = [os.path.join(d, f) for d, _, fs in os.walk(rom) for f in fs]
print("files inside the app:")
for f in sorted(files, key=lambda f: -os.path.getsize(f)):
    print(f"  {os.path.getsize(f) / 1024:9.1f}K  {os.path.relpath(f, rom)}")
print(f"  {sum(map(os.path.getsize, files)) / 1024:9.1f}K  together")
