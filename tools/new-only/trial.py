# SPDX-License-Identifier: GPL-3.0-only
"""Run one generated case. Pipe the QEMU trace straight to tools/count."""
from pathlib import Path
from struct import pack, unpack
import os
import subprocess as sp
import sys
from tempfile import TemporaryFile

ROOT = Path(os.environ["CARGO_TARGET_DIR"]) / "trial"


def saturn(events):
    # Reset stack, reset vector. MOVE.W #value,abs.l for each register.
    code = bytearray(pack(">II", 0x7fff0, 8))
    for event in events:
        if event is None:
            # Four passes of MOVE.W #65535,D0 / DBRA D0,here.
            code += pack(">HHHH", 0x303c, 65535, 0x51c8, 0xfffe) * 4
        else:
            addr, value = event
            code += pack(">HHI", 0x33fc, value, 0x100000 + addr)
    return code + pack(">H", 0x60fe)


def dreamcast(events):
    # R0 points at the list. Load address and data, store to AICA.
    # Address zero means SUBS/BNE delay, then read the next pair.
    code = [0xe28f001c, 0xe8b00006, 0xe3510000, 0x15812000, 0x1afffffb,
            0xe2522001, 0x1afffffd, 0xeafffff8, 0xeafffffe]
    for event in events:
        if event is None:
            code.extend((0, 350000))
        else:
            addr, value = event
            code.extend((0x800000 + addr, value))
    code.extend((0, 0x10000000))
    return pack("<%dI" % len(code), *code)


def song(dc, case):
    # Unpacked SSF/DSF program at address zero. No console software.
    voices = (8, 16, 32)[case]
    events = [(0x2800 if dc else 0x400, 15)]
    stride = 128 if dc else 32
    for i in range(voices):
        regs = ([(4, 0x6000), (12, 256), (16, 31), (36, 0xf00),
                 (40, 0x20), (0, 0xc200)] if dc else
                [(2, 0x6000), (6, 256), (8, 31), (22, 0xe000), (0, 0x1820)])
        events.extend((i * stride + a, v) for a, v in regs)
    for step in range(12):
        for i in range(voices):
            pitch = (i * 37 + step * (43 + case * 36)) % 1024
            events.append((i * stride + (24 if dc else 16), pitch))
        events.append(None)
    code = dreamcast(events) if dc else saturn(events)
    assert len(code) < 0x6000
    wave = [(128 - 2 * abs(128 - i)) * 6 for i in range(256)]
    samples = pack(("<" if dc else ">") + "256h", *wave)
    rom = code.ljust(0x6000, b"\0") + samples
    return pack("<II", 2 if dc else 1, 0) + rom.ljust(32764, b"\0")


def run(exe, data, trace):
    cmd = ["qemu-arm", "-cpu", "arm11mpcore"]
    if not trace:
        return sp.check_output(cmd + [ROOT / exe], input=data, timeout=20), []
    reader, writer = os.pipe()
    # Per-function counts can exceed pipe capacity on a long clip.
    with TemporaryFile(dir=ROOT) as summary, sp.Popen(
        [ROOT / "count", ROOT / (exe + ".sym")], stdin=reader, stdout=summary
    ) as counter:
        os.close(reader)
        try:
            cmd += ["-d", "in_asm,exec,nochain", "-D", f"/dev/fd/{writer}", ROOT / exe]
            out = sp.check_output(cmd, input=data, pass_fds=(writer,), timeout=480)
        finally:
            os.close(writer)
        if counter.wait(timeout=10):
            raise sp.CalledProcessError(counter.returncode, counter.args)
        summary.seek(0)
        log = summary.read()
    counts = []
    for line in log.splitlines():
        if line.startswith(b"step 4 "):
            n, misses = map(int, line.split()[3:5])
            assert n > 0 and misses > 0
            counts.append((n, misses, (n * 2.5 + misses * 45) / 8040000))
    return out, counts


def main(kind, case, trace=True):
    out, counts = run("sega", song(kind == "dsf", case), trace)
    assert len(out) == 352800 and (not trace or len(counts) == 2)
    for sec in range(2):
        pcm = unpack("<88200h", out[sec*176400:(sec+1)*176400])
        assert min(pcm) < 0 < max(pcm)
        assert all(any(pcm[i:i+8820]) for i in range(0, len(pcm), 8820))
        print(kind, case, sec, min(pcm), max(pcm), counts[sec] if trace else "", flush=True)


if __name__ == "__main__":
    kind, case, *options = sys.argv[1:]
    assert kind in ("ssf", "dsf") and case in ("0", "1", "2")
    main(kind, int(case), "--check" not in options)
