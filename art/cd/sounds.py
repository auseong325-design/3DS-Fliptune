# SPDX-License-Identifier: MIT
"""Makes assets/cd.fts:   python art/cd/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh cd snd` runs it)
The case is polystyrene, brittle and bright; the disc polycarbonate, 15 g and dull: it bends at 210, 290, 510 and 770 Hz.
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, cut, hiss, mix, pitch, soft, unit

s = Sounds('cd')
hit = [cut(398499, t, 35) for t in (1.28, 2.42, 3.50, 4.585, 1.21)]                 # small plastic bricks
click = [cut(252015, t, 30) for t in (.281, .355, .511, .621)]                      # a ratchet of plastic
latch = cut(208700, .322, 95, 30)                                                   # the lid of a telephone
drop = [cut(272065, t, 90, 40) for t in (.258, .505, .597)]                         # something thrown down
KS = (1, 1.06, .95, 1.1, .91)
case = lambda k, d=1.: body(80, (412 * k, .55, 22 * d), (690 * k, .7, 18 * d), (1180 * k, 1, 14 * d), (1930 * k, .8, 10 * d), (2870 * k, .5, 8 * d), (4120 * k, .3, 6 * d))
dish = lambda k, d=1.: body(100, (212 * k, 1, 30 * d), (285 * k, .8, 26 * d), (505 * k, .7, 20 * d), (773 * k, .5, 15 * d), (1240 * k, .3, 10 * d))


def crack(ms, seed, lo=2200, hi=8000):
    x = hiss(ms, seed, lo, hi)
    return x * np.exp(-np.arange(len(x)) / RATE * 1000 / (ms * .16))


# its nose jumps out of the notch
s.add('OPEN', .5, *(soft(mix((crack(7, 10 + i), .5, 0), (pitch(click[i % 4], 1.1 * k), .8, .4), (case(1.25 * k, .7), .6, .8)), 6500) for i, k in enumerate(KS)))
# it falls on three edges, never on all at once
s.add('SHUT', .8, *(soft(mix((pitch(hit[i], .92 * k), .9, 0), (case(k), 1, .4), (pitch(hit[(i + 2) % 5], 1.05), .5, 6 + i), (case(1.07 * k, .7), .4, 6.5 + i), (pitch(latch, 1.1 * k), .4, 10)), 6000) for i, k in enumerate(KS)))


def creak(seed, k):
    """Two pins of polystyrene that stick and slip in their holes, faster and faster, and stop"""
    rng, x, at, step = np.random.default_rng(seed), [], 0., 9.5 / k
    while at < 62:
        x.append((case((1.5 + .1 * rng.random()) * k, .22), (.5 + .5 * rng.random()) * np.sin(np.pi * (at + 6) / 74), at))
        step *= .93
        at += step * (.85 + .3 * rng.random())
    return mix(*x)


# the hinge in a hand
s.add('CREAK', .4, *(soft(creak(90 + i, k), 5200) for i, k in enumerate(KS)), half=True)
s.add('STOP', .5, *(soft(mix((case(.86 * k), 1, 0), (pitch(hit[i], .85), .6, 0)), 5000) for i, k in enumerate(KS)), half=True)
# all petals let go at once, and the disc springs back
s.add('FREE', .7, *(soft(mix((crack(5, 40 + i, 2600, 9000), .7, 0), (pitch(click[i % 4], .92 * k), .9, .8), (case(1.18 * k, .8), .7, 1), (dish(1.05 * k), .8, 3.6)), 6500) for i, k in enumerate(KS)))
# first the disc on its ring, then the petals over its edge
s.add('SEAT', .75, *(soft(mix((dish(k), .8, 0), (pitch(hit[i], .9 * k), .5, .2), (crack(5, 60 + i, 2600, 9000), .5, 19 + 2 * i), (pitch(click[(i + 1) % 4], 1.02 * k), .9, 19.5 + 2 * i), (case(1.05 * k), .7, 20 + 2 * i)), 6000) for i, k in enumerate(KS)))
# on rubber: nothing hard
s.add('CONE', .45, *(soft(mix((dish(.9 * k, .5), 1, 0), (drop[i % 3], .35, 0)), 1500) for i, k in enumerate(KS)), half=True)
s.add('FLICK', .45, *(soft(mix((dish(1.15 * k, .6), .9, 3), (pitch(hit[i], 1.3), .35, 2.6)), 4200) for i, k in enumerate(KS)), half=True)


def whirr(seed):
    """Air between the turning disc and the tray, which comes and goes with the turns and dies away"""
    t = np.arange(int(1.1 * RATE)) / RATE
    air = unit(hiss(1100, seed, 260, 1500)) + .35 * unit(hiss(1100, seed + 1, 2200, 5200))
    turns = 1 + .4 * np.sin(2 * np.pi * (7 * t - 1.1 * t * t) + seed)
    return air * turns * np.minimum(1, t / .06) * np.exp(-t / .42) * np.clip((1.1 - t) / .35, 0, 1)


s.add('WHIRR', .35, *(whirr(80 + 5 * i) for i in range(2)), ms=1100, half=True)
s.save()
