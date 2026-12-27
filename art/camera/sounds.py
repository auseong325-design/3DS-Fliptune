# SPDX-License-Identifier: MIT
"""Makes assets/camera.fts:   bash tools/newtoy.sh camera snd
Every recording that is used here stands in NOTICE.md. A thin case in a paper sleeve: everything in it sounds small, dry and hollow."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell, tin, unit

s = Sounds('camera')
ks = (1, 1.06, .95, 1.1, .92)
TICK = [cut(414260, a - .002, 32, 12) for a in (.325, .381, .428, .474, .527)]
RATCHET = [cut(252015, a, 34, 14) for a in (.281, .355, .511, .621, .74)]
BRICK = [cut(398499, a, 35, 15) for a in (1.21, 1.28, 2.42, .21, 1.28)]
LID = [cut(208700, a, ms, 20) for a, ms in ((.835, 65), (1.255, 55), (1.165, 40), (.322, 98), (.835, 65))]
KEYS = [(cut(n, a, 34), cut(n, c, 29)) for n, a, c in ((378083, .036, .166), (378084, .098, .207), (378085, .098, .217), (378084, .098, .207), (378083, .036, .166))]
hollow = lambda k, ms=44: body(ms, (310 * k, 1, 15), (560 * k, .7, 11), (1080 * k, .4, 8))
leaf = lambda k: body(30, (3300 * k, .6, 8), (5200 * k, 1, 6), (7900 * k, .5, 4), (1900 * k, .4, 9))

s.add('RATCHET', .5, *(soft(mix((pitch(r, .92), 1, 0), (pitch(t, .8), .35, .6), (plastic(k, 26), .5, .4)), 6500) for r, t, k in zip(RATCHET, TICK, ks)), ms=38)
# the frame is full: the wheel meets its stop
s.add('LOCK', .75, *(soft(mix((pitch(l, 1.15), .7, 0), (pitch(r, .66), .8, 3), (plastic(k * .8, 34), .8, .5), (hollow(k), .5, .8)), 5200) for l, r, k in zip(LID, RATCHET, ks)), ms=70)
s.add('BLOCKED', .5, *(soft(mix((band(pitch(h, .7), 300, 3000), .6, 0), (hollow(k), 1, .4)), 2600) for h, k in zip(BRICK, ks)), ms=50)
s.add('PRESS', .5, *(soft(mix((pitch(p, .8), .8, 0), (plastic(k * .9), .5, 1)), 3600) for (p, _), k in zip(KEYS, ks)), ms=50)
s.add('RELEASE', .4, *(soft(mix((pitch(u, .9), .8, 0), (plastic(k * 1.1), .4, 1)), 4800) for (_, u), k in zip(KEYS, ks)), ms=45)
# a spring lets a leaf of thin metal go; it opens, and is back after 1/140 s
s.add('SHUTTER', .8, *(soft(mix((pitch(t, 1.12), .8, 0), (leaf(k), .7, .2), (leaf(k * .94), .4, 7.1), (hollow(k * .9), .55, 1), (pitch(r, 1), .35, 7.4)), 9000) for t, r, k in zip(TICK, RATCHET, ks)), ms=60)
# the tube: air struck by the light


def puff(k, seed):
    n = np.arange(int(.044 * RATE)) / RATE
    air = soft(np.random.default_rng(seed).standard_normal(len(n)), 5200) * 10 ** (-n / .010)
    return mix((unit(air), 1, 0), (np.sin(2 * np.pi * 150 * k * n) * 10 ** (-n / .018), .8, 0), (TICK[seed % 5], .4, 0))


s.add('FLASH', .8, *(puff(k, q) for q, k in enumerate(ks, 40)), ms=50)
s.add('STRAP', .3, *(soft(mix((band(pitch(h, 1.1), 700, 5000), .7, 0), (plastic(k * 1.4, 30), .4, 0)), 4200) for h, k in zip(BRICK, ks)), ms=32)
rub = [unit(band(cut(272065, a, 90, 40), 200, 2600)) for a in (.258, .505, .597, .258, .505)]
s.add('PAPER', .5, *(soft(mix((swell(hiss(150, 60 + i, 900, 5200)) ** 1, .5, 0), (pitch(t, .8 * k), .5, 95)), 4600) for i, (t, k) in enumerate(zip(rub, ks))), ms=210)

# One and a half volts become three hundred: a small coil sings, higher and higher, and ever more quietly
n = np.arange(int(1.05 * RATE)) / RATE
hz = 2500 + 3900 * (1 - np.exp(-n / .34))
coil = np.sin(2 * np.pi * np.cumsum(hz) / RATE) + .22 * np.sin(4 * np.pi * np.cumsum(hz * .5003) / RATE)
coil = coil * np.minimum(1, n / .03) * np.exp(-n / .5) * np.minimum(1, (1.05 - n) / .15)
s.add('CHARGE', .3, mix((unit(coil), .8, 0), (soft(hiss(1000, 9, 1500, 5000), 5000) * np.linspace(1, 0, int(1.0 * RATE)) ** 2, .10, 0)), ms=1050)

# A motor of the size of a thimble pulls 27 pictures back into their can: 3.5 s, a little faster towards the end
LONG = 3.6
n = np.arange(int(LONG * RATE)) / RATE
fast = np.minimum(1, n / .12) * (1 + .10 * n / LONG) * (1 + .012 * np.sin(2 * np.pi * 5.1 * n))
turn = np.cumsum(fast) / RATE
hum = sum(g * np.sin(2 * np.pi * f * turn + p) for f, g, p in ((187, .5, 0), (374, .35, .4), (1122, .22, 1), (2244, .10, 2)))
gears, g = np.zeros(len(n) + 2000), np.random.default_rng(5)
at = np.searchsorted(turn, np.arange(0, turn[-1], 1 / 124))
for i in at:
    c = pitch(RATCHET[g.integers(5)], g.uniform(1.15, 1.4))[:int(.012 * RATE)]
    c = c * np.linspace(1, 0, len(c))
    i = max(0, i + int(g.uniform(-40, 40)))
    gears[i:i + len(c)] += c * g.uniform(.7, 1)
film = band(g.standard_normal(len(n)), 1900, 4600)
whirr = (unit(gears[:len(n)]) * .75 + hum * .34 + unit(film) * .20) * np.minimum(1, n / .05) * np.minimum(1, (LONG - n) / .08)
s.add('REWIND', .5, soft(whirr, 6000), ms=3600, half=True)
s.save()
