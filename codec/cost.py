"""What a decoder takes on ARM11: python3 cost.py [--top] [--level N] FILE.fpk...   (tools/songs makes the files, test.sh the program)

A line for each: heap and touched stack for the whole file, and millions of instructions for a second of music, counted with QEMU
between two numbers of packets. An instruction takes about 2.4 cycles there (MP3: 12.5 million counted, 11 % of 268 MHz
measured on the consoles), so the shares of both clocks are estimated.

DSD is decoded in Rust: other files than .fpk go through an ARM build of tools/songs. Its path is in FT_SONGS."""
import os
import struct
import subprocess as sp
import sys
from collections import Counter
from contextlib import suppress
from pathlib import Path
from verify import QEMU, ROOT, run

CYCLES = 2.4
# TTA, WavPack, APE, TAK, WMA Lossless: arm.sh has changed two of them
LOSSLESS = {9, 10, 11, 14, 27}
EXE = ROOT / "arm/test"


def count(cmd, packet):
    """Instructions of each function: profile.py in C, for programs that run for seconds"""
    with sp.Popen(QEMU + ["-d", "in_asm,exec,nochain", *cmd], stdin=sp.PIPE, stderr=sp.PIPE, stdout=sp.DEVNULL) as run:
        with sp.Popen([ROOT / "count"], stdin=run.stderr, stdout=sp.PIPE, text=True) as reader:
            # It stops reading when it has enough packets.
            with suppress(BrokenPipeError):
                run.stdin.write(packet)
            with suppress(BrokenPipeError):
                run.stdin.close()
            lines = reader.stdout.read().splitlines()
        assert run.wait() == 0 and reader.returncode == 0
    return Counter({name: int(n) for n, name in (l.split(" ", 1) for l in lines)})


def show(c, scale, top):
    million = sum(c.values()) * scale
    if top:
        for name, k in c.most_common(8):
            print(f"    {k * scale:7.2f}  {name}")
    return million


def rust(file, top):
    def go(n):
        cmd = [os.environ["FT_SONGS"], "run", file, str(n)]
        words = sp.check_output(QEMU + cmd, text=True).split()
        return count(cmd, b""), int(words[0]), int(words[3])

    (a, first, _), (b, last, rate) = go(10), go(60)
    b.subtract(a)
    return "-", "-", show(b, rate / (last - first) / 1e6, top)


def cost(p, top):
    codec, rate, _, packets, _, _, _ = struct.unpack("<7I", p[4:32])
    p = p[:20] + b"\0" * 4 + p[24:]
    pcm, heap, stack = run(QEMU + [EXE], p)
    if codec in LOSSLESS:
        assert pcm == run([ROOT / "host/test"], p)[0], "not the sound of the PC"

    def frames(n):
        pcm = sp.run(QEMU + [EXE], input=p[:16] + struct.pack("<II", n, 0) + p[24:], stdout=sp.PIPE, check=True).stdout
        return len(pcm) // 8

    # from the second packet on, for at least a third of a second
    a, b = min(2, packets - 1), 0
    first = frames(a)
    for b in range(a + 1, packets + 1):
        if (n := frames(b) - first) >= rate // 3:
            break
    c = count([EXE], p[:16] + struct.pack("<II", b, 0) + p[24:])
    c.subtract(count([EXE], p[:16] + struct.pack("<II", a, 0) + p[24:]))
    return heap, stack, show(c, rate / n / 1e6, top)


if __name__ == "__main__":
    args = sys.argv[1:]
    top = "--top" in args
    level = int(args.pop(args.index("--level") + 1)) if "--level" in args else 0
    sp.run(["gcc", "-O2", "count.c", "-o", ROOT / "count"], check=True)
    print("file | heap | stack | million a second | % of 268 MHz | % of 804 MHz")
    for file in [a for a in args if not a.startswith("--")]:
        if not file.endswith(".fpk"):
            heap, stack, m = rust(file, top)
        else:
            p = Path(file).read_bytes()
            if level:
                # The same bits with the filters of another strength of APE: no music, but as much work
                p = p[:46] + struct.pack("<H", level) + p[48:]
            heap, stack, m = cost(p, top)
        print(f"{Path(file).stem} | {heap} | {stack} | {m:.1f} | {m * CYCLES / 2.68:.0f} | {m * CYCLES / 8.04:.0f}", flush=True)
