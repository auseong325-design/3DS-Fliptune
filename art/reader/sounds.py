# SPDX-License-Identifier: MIT
"""Makes assets/reader.fts:   python art/reader/sounds.py   (numpy, scipy)
Books in a quiet room: a page that goes over, a back that is pulled out between its neighbours, boards that close."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, hiss, mix, soft

s = Sounds('reader')
n = lambda ms: int(ms / 1000 * RATE)


def shape(x, *points):
    return x * np.interp(np.arange(len(x)) / len(x), *zip(*points))


def grain(x, seed, hz, deep):
    """Rough: it holds and slips, about `hz` times a second, never twice the same"""
    r = np.random.default_rng(seed)
    steps = np.cumsum(r.gamma(6, RATE / hz / 6, int(len(x) / RATE * hz * 1.6) + 4)).astype(int)
    return x * np.interp(np.arange(len(x)), steps, 1 - deep * r.random(len(steps)) ** .6)


def crackle(ms, seed, count):
    """Stiff paper that bends: small dull snaps, most of them where it stands upright"""
    r = np.random.default_rng(seed)
    x = np.zeros(n(ms))
    for at, g in zip((r.beta(3, 3, count) * n(ms * .8)).astype(int) + n(5), r.uniform(.2, 1, count)):
        x[at:at + n(5)] += g * hiss(5, int(at) + seed, 1300, 5200) * np.linspace(1, 0, n(5)) ** 3
    return x


desk = lambda k: body(80, (96 * k, 1, 22), (171 * k, .7, 16), (338 * k, .3, 9))
# the fingertip lifts the corner, the sheet stands in the air, it lies down on the others
s.add('TURN', .30, *(soft(mix(
    (shape(hiss(26, 10 + i, 900, 4200), (0, 0), (.3, 1), (1, 0)), .30, 0),
    (shape(grain(hiss(190 + 16 * i, 20 + i, 500, 3900), 20 + i, 70, .6), (0, 0), (.3, .75), (.55, .5), (.8, 1), (1, 0)), 1, 14),
    (crackle(190 + 16 * i, 30 + i, 6 + i), .8, 10),
    (shape(hiss(42, 40 + i, 260, 2000), (0, 1), (.25, .5), (1, 0)), .75, 176 + 15 * i)), 4600) for i in range(6)), ms=270, half=True)
# cloth on cloth
s.add('PULL', .26, *(soft(mix(
    (shape(grain(hiss(120 + 12 * i, 60 + i, 260, 2300), 60 + i, 120, .75), (0, 0), (.2, 1), (.7, .6), (1, 0)), 1, 0),
    (desk(1.7 + .1 * i), .30, 2)), 2800) for i in range(4)), ms=170, half=True)
# the front board opens, the first pages follow
s.add('OPEN', .40, *(soft(mix(
    (desk(1.5 + .1 * i), .5, 0), (shape(grain(hiss(210, 80 + i, 300, 3000), 80 + i, 60, .7), (0, 0), (.4, 1), (1, 0)), .8, 20),
    (crackle(200, 84 + i, 5), .5, 40), (desk(1.05 + .06 * i), .8, 190)), 3400) for i in range(2)), ms=290, half=True)
# the pages push the air out, then the boards meet
s.add('SHUT', .50, *(soft(mix(
    (shape(hiss(70, 90 + i, 250, 2200), (0, 0), (.8, 1), (1, 0)), .45, 0), (desk(.92 + .07 * i), 1, 58)), 2600) for i in range(2)), ms=170, half=True)
s.save()
