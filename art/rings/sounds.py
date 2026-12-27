# SPDX-License-Identifier: MIT
"""Makes assets/rings.fts:   python art/rings/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh rings snd` runs it)
All of it is heard through water and a thin wall: dull, and gone within some hundredths of a second. The recording is in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, soft

s = Sounds('rings')


def drop(mm, ms=34, rise=.10, d=13):
    """A bubble of that radius rings (Minnaert: 3.26 / radius), a little higher as it comes up"""
    t = np.arange(int(ms / 1000 * RATE)) / RATE
    f = 3260 / mm * (1 + rise * t * 1000 / ms)
    return np.sin(2 * np.pi * np.cumsum(f) / RATE) * 10 ** (-t / (d / 1000)) * np.minimum(1, t / .0012)


def glug(ms, seed, r0, r1, n):
    """Many of them, as they come out of a nozzle"""
    r = np.random.default_rng(seed)
    x = np.zeros(int(ms / 1000 * RATE))
    for _ in range(n):
        q = drop(r.uniform(r0, r1), 30, r.uniform(.05, .3), r.uniform(7, 14)) * r.uniform(.25, 1)
        a = int(r.uniform(0, len(x) - len(q)))
        x[a:a + len(q)] += q
    return x


def squelch(ms, seed, f0, f1):
    """Soft vinyl pushes water through a narrow hole: the bump of the wall, and the water"""
    n = int(ms / 1000 * RATE)
    t = np.linspace(0, 1, n)
    e = np.minimum(1, t * 7) * (1 - t) ** 1.2
    f = np.cumsum(f0 * (f1 / f0) ** t) / RATE
    bump = np.sin(2 * np.pi * f + 1.3 * np.sin(2 * np.pi * f * .37)) * e
    return bump, hiss(ms, seed, 420, 2300)[:n] * e * (.55 + .45 * np.sin(2 * np.pi * np.cumsum(38 + 40 * t) / RATE + seed))


def press(i, f0, f1, ms):
    bump, wet = squelch(ms, i, f0, f1)
    return soft(mix((bump, .8, 0), (wet, .32, 4), (glug(ms * .8, i + 20, 1.6, 4.2, 7), .5, 12), (body(40, (128, 1, 26), (212, .5, 16)), .7, 0)), 3600)


def suck(i, f0, f1, ms):
    bump, wet = squelch(ms, i, f0, f1)
    return soft(mix((bump[::-1], .34, 0), (wet[::-1], .55, 0), (glug(ms * .9, i + 40, 1.1, 2.6, 9), .55, 6)), 4600)


def dull(k, scrape, *tones):
    """Something light against something light, under water"""
    return soft(mix((body(24, *((f * k, g, d) for f, g, d in tones)), 1, 0), (hiss(6, int(k * 100), 700, 3000) * np.linspace(1, 0, int(.006 * RATE)) ** 2, scrape, 0)), 4200)


s.add('PRESS', .8, *(press(*a) for a in ((1, 330, 190, 88), (2, 300, 170, 82), (3, 360, 215, 90), (4, 315, 205, 78), (5, 342, 182, 85))), half=True)
s.add('SUCK', .5, *(suck(*a) for a in ((11, 640, 330, 80), (12, 580, 360, 74), (13, 700, 380, 77), (14, 610, 300, 82), (15, 660, 345, 79))), half=True)
s.add('BUBBLE', .5, *(mix((drop(a), 1, 0), (drop(c, 24), .5, at)) for a, c, at in ((3.4, 2.1, 10), (2.9, 1.8, 12), (3.9, 2.6, 8), (3.1, 1.9, 13), (3.6, 2.4, 11))), half=True)
s.add('WALL', .48, *(dull(k, .5, (1240, 1, 7), (2060, .6, 5), (3150, .3, 3), (420, .5, 9)) for k in (1, 1.08, .93, 1.15, .97)), half=True)
s.add('PEG', .52, *(dull(k, .4, (1720, 1, 6), (2840, .5, 4), (640, .6, 8)) for k in (1, 1.09, .94, 1.04, .98)), half=True)
s.add('RING', .38, *(dull(k, .6, (2310, 1, 5), (3480, .5, 3), (980, .4, 6)) for k in (1, 1.07, .92, 1.12, .96)), half=True)
# a ring falls over a peg: it knocks twice, on the peg and on what lies below
s.add('ON', .64, *(mix((dull(k, .4, (1650, 1, 8), (930, .8, 10), (2700, .4, 4)), 1, 0), (dull(k, .4, (1980, 1, 6), (1100, .5, 8)), .55, g))
                   for k, g in ((1, 31), (1.06, 26), (.94, 36), (1.1, 29), (.97, 33))), half=True)
# a knuckle on the pane, with the water behind it
s.add('TAP', .7, *(soft(mix((body(48, (540 * k, 1, 15), (890 * k, .6, 10), (1620 * k, .35, 6)), 1, 0), (hiss(5, int(k * 77), 700, 3000) * np.linspace(1, 0, int(.005 * RATE)) ** 2, .35, 0)), 3800)
                   for k in (1, 1.06, .94, 1.11, .97)), half=True)
s.add('SLOSH', .8, *(band(cut(386426, a, (z - a) * 1000, 90), 200, 7000) for a, z in ((.238, .46), (3.58, 3.80), (5.974, 6.20), (7.032, 7.25))), ms=240)
s.save()
