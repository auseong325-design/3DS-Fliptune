# SPDX-License-Identifier: MIT
"""Makes assets/capsule.fts:   bash tools/newtoy.sh capsule snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, tin

s = Sounds('capsule')
ks = (1, 1.05, .95, 1.09, .92)
rat = [cut(252015, a, 34, 14) for a in (.281, .355, .511, .621, .74)]               # a plastic ratchet
clock = [cut(414260, a, 34, 14) for a in (.323, .379, .426, .472, .525)]            # an alarm clock is wound
brick = [cut(398499, a, 35, 15) for a in (1.21, 1.28, 2.42, .21, 3.50)]             # small plastic bricks
thud = [cut(272065, a, 90, 45) for a in (.258, .505, .597, .258, .505)]             # something heavy is put down
cover = [cut(208700, a, n, 20) for a, n in ((.322, 98), (.835, 65), (1.165, 40), (1.255, 55), (.322, 80))]     # the lid of a telephone
jing = [cut(248036, a, 120, 60) for a in (.97, 1.31, 1.42, 1.62, .97)]              # keys
hollow = lambda k, ms=40: body(ms, (930 * k, .7, 13), (1540 * k, 1, 12), (2420 * k, .6, 9), (3480 * k, .3, 6))  # an empty capsule

s.add('TOOTH', .34, *(soft(mix((pitch(c, .62), .7, 0), (pitch(r, .72), .8, .8), (tin(k, 45, .5), .4, .6)), 5600) for c, r, k in zip(clock, rat, ks)), ms=70, half=True)
# the turn is done: the pawl falls into its deep notch, and the sheet metal answers
s.add('CLUNK', .62, *(soft(mix((pitch(l, .8), .7, 0), (tin(.8 * k, 100, .8), .7, 1), (pitch(t, .8), .8, 3)), 4200) for l, t, k in zip(cover, thud, ks)), ms=120, half=True)
s.add('BALL', .40, *(soft(mix((band(pitch(h, .95), 700, 7000), .6, 0), (hollow(k), 1, .4)), 4600) for h, k in zip(brick, ks)), ms=60, half=True)
s.add('COIN', .42, *(soft(mix((band(j, 2200, 11000), .45, 0), (body(110, (4800 * k, .35, 40), (8100 * k, .35, 46), (2300 * k, .4, 14), (1250 * k, .4, 16)), .7, 0), (tin(1.2 * k, 60, .5), .4, 46)), 8200)
                     for j, k in zip(jing, (1, .97, 1.02, .985, 1.01))), ms=125)
s.add('FLAP', .36, *(soft(mix((pitch(l, 1.25), .8, 0), (plastic(1.3 * k, 45), .7, .5), (pitch(h, 1.1), .3, 2)), 4600) for l, h, k in zip(cover, brick, ks)), ms=70, half=True)
s.add('CREAK', .22, *(soft(mix(*((pitch(rat[(i + j) % 5], 1.7 * k), .4 + .15 * j, 8.5 * j * k) for j in range(4))), 4200) for i, k in enumerate(ks)), ms=70, half=True)


def pop(k, l):
    """The air that was shut in"""
    n = int(.05 * RATE)
    t = np.arange(n) / RATE
    p = np.sin(2 * np.pi * np.cumsum(np.linspace(300, 640, n) * k) / RATE) * 10 ** (-t / .021)
    return soft(mix((pitch(l, 1.1), .7, 0), (hollow(.8 * k), .7, 0), (p, .8, 3)), 5200)


def rustle(q):
    """Paper is a multitude of small breaks."""
    r = np.random.default_rng(q)
    n = int(.110 * RATE)
    x = np.zeros(n)
    for t in r.uniform(0, n * .9, 60):
        x[int(t)] += r.choice((-1, 1)) * min(r.pareto(1.6), 6) * .2
    e = np.interp(np.arange(n), np.linspace(0, n, 7), np.r_[.15, r.uniform(.4, 1, 4), .4, 0])
    return soft(band(np.clip(x, -2, 2), 1300, 7000) * e, 6000)


s.add('POP', .60, *(pop(k, l) for k, l in zip(ks, cover)), ms=90, half=True)
s.add('PAPER', .26, *(rustle(q) for q in (11, 12, 13, 14, 15)), ms=115, half=True)
s.add('BITS', .32, *(soft(mix((pitch(h, 1.3 * k), .8, 0), (plastic(1.7 * k, 40), .6, .4)), 6000) for h, k in zip(brick, ks)), ms=50)
s.add('CASE', .50, *(soft(mix((t, .7, 0), (tin(.62 * k, 100, .7), .5, .4), (hollow(.9 * k), .3, 9)), 3200) for t, k in zip(thud, ks)), ms=120, half=True)
s.save()
