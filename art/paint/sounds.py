# SPDX-License-Identifier: MIT
"""Makes assets/paint.fts:   python art/paint/sounds.py   (numpy, scipy)
What the tools of the drawing pad leave in the ear: short grains that run into one another as long as the hand moves.
All of it is noise and tones made from numbers."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, hiss, mix, plastic, soft, tin

s = Sounds('paint')
ks = (1, 1.07, .94, 1.12, .9)


def grain(x, seed, hz, deep):
    """It holds and slips on the tooth of the paper, about `hz` times a second"""
    r = np.random.default_rng(seed)
    steps = np.cumsum(r.gamma(5, RATE / hz / 5, int(len(x) / RATE * hz * 1.7) + 4)).astype(int)
    return x * np.interp(np.arange(len(x)), steps, 1 - deep * r.random(len(steps)) ** .6)


def swell(x):
    """No beginning and no end, so that one goes over into the next"""
    t = np.linspace(0, np.pi, len(x))
    return x * np.sin(t) ** 1.4


def rub(ms, seed, low, high, hz, deep, top):
    return soft(swell(grain(hiss(ms, seed, low, high), seed, hz, deep)), top)


drop = lambda k, at: body(46, (at * k, 1, 16), (at * 1.52 * k, .35, 9))
s.add('LEAD', .20, *(rub(150, 100 + i, 1500, 5600, 230 + 20 * i, .8, 5000) for i in range(5)), ms=160, half=True)
s.add('WAX', .24, *(rub(160, 120 + i, 420, 3000, 120 + 14 * i, .95, 3000) for i in range(5)), ms=170, half=True)
s.add('WET', .17, *(rub(170, 140 + i, 260, 1700, 60, .3, 1800) for i in range(4)), ms=180, half=True)
s.add('RUB', .26, *(mix((rub(170, 160 + i, 180, 1500, 45 + 6 * i, .8, 1700), 1, 0), (swell(body(160, (118 * ks[i], 1, 90))), .12, 0)) for i in range(4)), ms=180, half=True)
s.add('HISS', .17, *(rub(170, 180 + i, 2400, 7000, 90, .25, 6800) for i in range(4)), ms=180, half=True)
# a tool is taken out of the tin tray: wood against the edge, and the tray answers
s.add('TOOL', .36, *(soft(mix((plastic(.95 * k, 40), .9, 0), (body(60, (690 * k, 1, 12), (1480 * k, .5, 7)), .55, 1), (tin(.5 * k, long=.5), .16, 3)), 4200) for k in ks[:4]), ms=90)
# two blades
s.add('SNIP', .30, *(soft(mix((swell(hiss(70, 200 + i, 1800, 6400)), .55, 0), (tin(1.3 * k, long=.35), .5, 58), (plastic(.8 * k), .4, 62)), 6000) for i, k in enumerate(ks[:3])), ms=150)
# paint out of the pot: it gulps twice
s.add('POUR', .34, *(mix((drop(k, 330), .9, 0), (drop(k * 1.18, 330), .7, 62), (swell(hiss(150, 220 + i, 240, 1300)), .35, 20)) for i, k in enumerate(ks[:3])), ms=190)
s.save()
