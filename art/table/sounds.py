# SPDX-License-Identifier: MIT
"""Makes assets/table.fts:   python art/table/sounds.py   (numpy, scipy, the recordings of NOTICE.md)
Quiet things on a desk: rubber, paper, a pencil. Nobody should notice them before they are missing."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell, tin

s = Sounds('table')
ks = (1, 1.06, .95, 1.11, .91, 1.03)
n = lambda ms: int(ms / 1000 * RATE)
long = lambda x: len(x) / RATE * 1000


def grain(x, seed, hz, deep):
    """Rough: it holds and slips, about `hz` times a second, never twice the same"""
    r = np.random.default_rng(seed)
    steps = np.cumsum(r.gamma(6, RATE / hz / 6, int(len(x) / RATE * hz * 1.6) + 4)).astype(int)
    return x * np.interp(np.arange(len(x)), steps, 1 - deep * r.random(len(steps)) ** .6)


def snaps(ms, seed, count):
    """Little folds of a sheet that jump over"""
    r = np.random.default_rng(seed)
    x = np.zeros(n(ms))
    for at, g in zip(r.integers(n(8), n(ms * .85), count), r.uniform(.25, 1, count)):
        x[at:at + n(5)] += g * hiss(5, int(at), 1800, 6500) * np.linspace(1, 0, n(5)) ** 3
    return x


def shape(x, *points):
    """Loudness along the way: (part of it, level)"""
    return x * np.interp(np.arange(len(x)) / len(x), *zip(*points))


# a block of rubber pressed on the mat: a soft knock without any ring, and the skin of the finger
desk = lambda k: body(60, (142 * k, 1, 17), (236 * k, .7, 13), (418 * k, .35, 8))
s.add('RUBBER', .5, *(soft(mix((desk(k), 1, 0), (hiss(9, i, 300, 2600), .34, 0), (swell(hiss(34, 20 + i, 500, 2400)), .10, 6)), 2600) for i, k in enumerate(ks[:5])), ms=70)
# a key of an organiser: the press of a real one without its click, on rubber, with the plate under it
press = [cut(432432, t, 46, 24) for t in (.266, .458, 1.097, 2.108, 2.402, 2.495)]
s.add('KEY', .36, *(soft(soft(mix((pitch(p, .9 * k), 1, 0), (plastic(.52 * k, 40), .35, .6), (desk(1.25 * k), .5, .8)), 3000), 4200) for p, k in zip(press, ks)), ms=64)
# a sheet laid down: air under it, then the edge
s.add('PAPER', .34, *(mix((shape(grain(hiss(150 + 14 * i, 40 + i, 700, 5200), 40 + i, 90, .7), (0, 0), (.25, .55), (.7, 1), (.86, .5), (1, 0)), 1, 0),
                          (snaps(150 + 14 * i, 70 + i, 7 + i), .9, 0), (shape(hiss(30, 50 + i, 350, 2600), (0, 1), (.3, .5), (1, 0)), .55, 128 + 12 * i)) for i in range(4)), ms=210, half=True)
# lead on paper, 0.18 s long like the circle that is drawn: fast in the middle, the grain of the paper in it
s.add('PENCIL', .24, *(soft(shape(grain(hiss(182, 60 + i, 1300, 5600), 60 + i, 210 + 25 * i, .8), (0, .2), (.12, .75), (.5, 1), (.82, .7), (1, 0)), 5200) for i in range(5)), ms=190, half=True)
# the date: the rubber wheels meet the paper, the spring lifts the handle again
s.add('STAMP', .55, *(mix((desk(.8 * k), 1, 0), (hiss(12, 80 + i, 300, 2200), .3, 0), (pitch(press[i], .8), .45, 1), (plastic(.8 * k, 40), .35, 92), (body(70, (3120 * k, 1, 20), (4470 * k, .5, 14)), .06, 92)) for i, k in enumerate(ks[:3])), ms=170)
# a strip from the roll: it tears along, then lies down
s.add('TAPE', .36, *(mix((shape(grain(hiss(150 + 16 * i, 90 + i, 1500, 7200), 90 + i, 130, .95), (0, .35), (.6, .8), (.93, 1), (1, 0)), 1, 0), (desk(1.5), .4, 172 + 16 * i)) for i in range(3)), ms=250, half=True)
# the clip bites: two lips of steel, dull from the paper between them
s.add('CLIP', .42, *(soft(mix((tin(.62 * k, long=.7), .5, 0), (plastic(.7 * k), .8, .4), (cut(252015, t, 24), .6, 0), (tin(.80 * k, long=.5), .22, 34), (desk(1.4 * k), .5, 34)), 5600) for t, k in zip((.355, .511, .74), ks)), ms=110)
s.save()
