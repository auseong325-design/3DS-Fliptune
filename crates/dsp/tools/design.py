# SPDX-License-Identifier: MIT
"""Run with Python 3. --fit additionally requires numpy and scipy."""
import math
from pathlib import Path
import sys


def fit(hz, radius):
    import numpy as np
    from scipy.optimize import linprog

    # Finite even cosine series on [-radius, radius]. Its continuous transform
    # is a sum of sinc pairs. Penalize energy above Nyquist too: sampling a
    # shifted row folds those sidelobes into the base band with arbitrary phase.
    k = np.arange(radius + 4)
    f = np.r_[np.linspace(0, 15000, 1200), np.linspace(17700, hz, 3800),
              np.linspace(hz, 4*hz, 1600)]
    x = f[:, None] * 2 * radius / hz
    m = radius * (np.sinc(x+k) + np.sinc(x-k))
    d = (f <= 15000)*1.
    w = np.where(f <= 15000, 1., np.where(f >= hz, 6000., np.where(f >= hz*.52, 1800., 640.)))
    a = np.vstack([m, -m])
    # Minimize peak weighted error, with exact DC and zero end points.
    res = linprog(np.r_[np.zeros(len(k)), 1.], np.c_[a, -np.tile(1/w, 2)], np.r_[d, -d],
                  A_eq=[np.r_[(-1.)**k, 0], np.r_[m[0], 0]], b_eq=[0, 1],
                  bounds=(None, None), options={'primal_feasibility_tolerance': 1e-10,
                                               'dual_feasibility_tolerance': 1e-10})
    assert res.success, res.message
    return " ".join(format(v, ".16g") for v in res.x[:-1])


if "--fit" in sys.argv:
    with Path(__file__).with_name("weights.txt").open("w", encoding="utf-8", newline="\n") as output:
        for hz, radius in [(44100, 32), (48000, 36)]:
            print(fit(hz, radius), file=output)

NDSP = 16756991 / 512
CSND = 67027964 / 1408
RATES = [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100,
         48000, 88200, 96000, 176400, 192000]


def params(hz, out):
    ratio = out / hz
    if out == NDSP and hz >= 44100:
        n = 72 if hz == 48000 else 64 * hz / 44100
    elif hz < 44100:
        n = 104
    else:
        n = (48 if hz >= 47000 else 88) / min(1, ratio)
    n = math.ceil(n / 8) * 8
    for p in range(1, 2 * (6400 // n)):
        q = round(p / ratio)
        if q and abs(p-q*ratio) < p * .000115:
            return p, q, n
    raise ValueError(hz)


def misses(p, q, n, skew):
    # LRU proxy for 128 sets of four 32-byte lines. Sequential I/O, two
    # mirrored planes, compaction after 160 inputs. Addresses in words.
    sets = [[] for _ in range(128)]
    total = 0

    def touch(addr, size):
        nonlocal total
        for line in range(addr//8, (addr+size+7)//8):
            ways = sets[line % 128]
            if line in ways:
                ways.remove(line)
            else:
                total += 1
                if len(ways) == 4:
                    ways.pop()
            ways.insert(0, line)

    planes = (16384+skew, 16384+skew+1540)
    pos = phase = 0
    for i in range(2048):
        if pos >= 160 or i == 0:
            if i:
                pos -= 160
            for ch in planes:
                touch(ch+160, n)
                touch(ch+1536-n-160, n)
                touch(ch, n+160)
                touch(ch+1536-n-160, n+160)
            touch(100000+2*(i*q//p), 320)
        row = min(phase, p-phase)
        offset = pos if 2*phase <= p else 1536-pos-n
        touch(2+row*n, n)
        for ch in planes:
            touch(ch+offset, n)
        touch(200000+2*i, 2)
        phase += q
        pos += phase // p
        phase %= p
    return total / 2048


# DDI 0274H 4.8, 4.10-11. Per eight taps: four 4-lane FMACs (16),
# six 4-word FLDMs (12 transfer cycles) overlapping. Budget 6 extra
# cycles for scheduling and loop control, 66 for row start, reduction,
# stepping & block overhead, 16 per source frame for split/copy. Charge
# 30 cycles per line (also show 50), without credit for PLD. Estimates!
print("out in p/q taps bank-KiB MAC words misses cycles % cycles@50 set-kcycles")
for out in (NDSP, CSND):
    for hz in RATES:
        p, q, n = params(hz, out)
        rows = (p//2+1) * n
        miss = sum(misses(p, q, n, i) for i in (0, 60, 181, 729)) / 4
        base = n//8 * 22 + 66 + 16*q/p
        cycles = base + 30*miss
        # Cubic lookup: integer index, four loads, conversion, 3 MACs,
        # scale/store, one cold line. Allow 100 cycles/entry and 500/row.
        setup = rows*100 + 500*p + 8000
        print(round(out), hz, f"{p}/{q}", n, round(rows/256, 2), n*2, n*3,
              f"{miss:.2f} {cycles:.0f} {cycles*out/2680000:.2f} {base+50*miss:.0f} {setup/1000:.0f}")
