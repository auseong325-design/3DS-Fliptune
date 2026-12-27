# SPDX-License-Identifier: MIT
"""Makes assets/flip.fts:   python art/flip/sounds.py   (numpy, scipy)
A pad of thin card under the thumb: every leaf that slips off it ticks, and the air goes out from under it. Numbers only, no recordings."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, hiss, mix, soft, swell

s = Sounds('flip')


def leaf(i, k):
    """The edge of a leaf leaves the thumb, and the leaf claps on the ones before it"""
    tick = hiss(7 + i % 3, 100 + i, 1500, 6200)
    card = body(26, (410 * k, 1, 6), (760 * k, .6, 4), (1330 * k, .3, 3))
    air = swell(hiss(30 + 3 * i, 200 + i, 500, 2600))
    return mix((tick, .75, 0), (card, .5, 1), (air, .3, 3))


def turned(i, k):
    """One leaf by itself: it is lifted, bends, and comes to lie"""
    r = np.random.default_rng(300 + i)
    x = hiss(150 + 8 * i, 320 + i, 600, 4200)
    steps = np.linspace(0, len(x), 13)
    rub = swell(x * np.interp(np.arange(len(x)), steps, .3 + .7 * r.random(13)))
    return mix((rub, .42, 0), (body(40, (230 * k, 1, 9), (520 * k, .4, 6)), .5, 128 + 6 * i), (hiss(14, 340 + i, 500, 3000), .4, 127 + 6 * i))


ks = (1, 1.09, .93, 1.15, .97, 1.05, .89, 1.12)
s.add('LEAF', .30, *(soft(leaf(i, k), 5200) for i, k in enumerate(ks)), ms=48, half=True)
s.add('TURN', .34, *(soft(turned(i, k), 4400) for i, k in enumerate(ks[:5])), ms=210, half=True)
s.save()
