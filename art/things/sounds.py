# SPDX-License-Identifier: MIT
"""Makes assets/things.fts:   python art/things/sounds.py   (numpy, scipy)
What one hears of a wooden drawer in which paper and small things lie. Numbers only, no recordings."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, hiss, mix, plastic, soft, swell, tin

s = Sounds('things')
ks = (1, 1.07, .94, 1.12, .9)
n = lambda ms: int(ms / 1000 * RATE)


def wood(k=1.):
    """The floor of a drawer: a thin board, fastened all round, with things on it"""
    return body(110, (171 * k, 1, 24), (298 * k, .75, 17), (467 * k, .4, 11), (812 * k, .16, 6))


def rustle(ms, seed, lo=700, hi=4800):
    """A sheet that is moved: it swells and holds, never evenly"""
    r = np.random.default_rng(seed)
    x = hiss(ms, seed, lo, hi)
    steps = np.linspace(0, len(x), max(4, int(ms / 11)))
    return swell(x * np.interp(np.arange(len(x)), steps, .25 + .75 * r.random(len(steps)) ** 1.6))


def knocks(k, seed, *at):
    """Something hard that comes to rest on more than one of its corners"""
    r = np.random.default_rng(seed)
    parts = []
    for i, t in enumerate(at):
        g = .55 ** i
        parts += [(wood(k * r.uniform(.96, 1.05)), g, t), (plastic(.62 * k * r.uniform(.95, 1.06), 34), .34 * g, t)]
    return mix(*parts)


# paper: it is drawn from the heap, it is laid on it
s.add('TAKE', .30, *(soft(rustle(118 + 9 * i, 10 + i), 4600) for i in range(5)), ms=170, half=True)
s.add('LAY', .40, *(soft(mix((rustle(84 + 7 * i, 30 + i, 500, 3600), .5, 0), (wood(1.25 * k), .8, 58 + 5 * i), (hiss(16, 50 + i, 300, 2200), .22, 58 + 5 * i)), 4200) for i, k in enumerate(ks)), ms=190, half=True)
# a thing of plastic, wood or metal: it leaves the board, it comes down on it
s.add('GRIP', .34, *(soft(mix((plastic(.7 * k, 30), .5, 0), (wood(1.1 * k), .5, 1), (rustle(60, 70 + i, 400, 2400), .16, 6)), 3600) for i, k in enumerate(ks)), ms=100, half=True)
s.add('SET', .52, *(soft(knocks(k, 90 + i, 0, 27 + 3 * i), 3400) for i, k in enumerate(ks)), ms=140, half=True)
# a finger goes from one to the next
s.add('STIR', .20, *(soft(mix((wood(1.5 * k), .5, 0), (rustle(42, 110 + i, 600, 3000), .5, 0)), 3000) for i, k in enumerate(ks)), ms=70, half=True)
# into the tin: the edge of the paper, the bottom, the thin side that goes on for a moment
s.add('TIN', .40, *(soft(mix((rustle(70, 130 + i, 900, 5200), .35, 0), (body(150, (612 * k, 1, 30), (1015 * k, .7, 24), (1730 * k, .45, 17), (2960 * k, .25, 11)), .8, 46 + 6 * i), (tin(.55 * k, 60), .16, 47 + 6 * i), (hiss(20, 150 + i, 400, 2600), .3, 46 + 6 * i)), 5000) for i, k in enumerate(ks[:4])), ms=230, half=True)
s.save()
