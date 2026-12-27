# SPDX-License-Identifier: MIT
"""Makes assets/spring.fts:   bash tools/newtoy.sh spring snd
Flat turns of plastic that fall on each other, the end that comes down on the mat or on a board, and a finger that takes hold.
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import Sounds, band, body, cut, mix, pitch, soft

s = Sounds('spring')
brick = [cut(398499, t, 30) for t in (1.21, 1.28, 2.42, .21)] + [cut(398497, t, 30) for t in (1.03, 1.12, 1.20)]        # small plastic bricks
ratchet = [cut(252015, t, 30) for t in (.281, .355, .511, .621, .74)]
thud = [cut(272065, t, 80) for t in (.258, .505, .597)]


def coil(k, dull=0):
    """Two bands of plastic meet: short, bright, with a little body"""
    return body(26, (2380 * k, 1, 6 - dull), (3710 * k, .62, 4.5 - dull), (5240 * k, .3 / (1 + dull), 3), (1190 * k, .5, 9), (690 * k, .32, 12))


def clack(i, k, gap):                                   # always two, the second a few thousandths later
    return soft(mix((band(pitch(brick[i % 7], 1.15 * k), 900, 9000), .55, 0), (coil(k), 1, .3), (band(pitch(ratchet[i % 5], 1.3 * k), 1200, 9000), .4, gap), (coil(k * 1.04), .75, gap)), 6500)


def land(i, k, deep):
    return soft(mix((body(80, (deep * k, 1, 34), (deep * 2.3 * k, .55, 20), (deep * 4.6 * k, .25, 10)), 1, 0), (soft(pitch(thud[i % 3], k), 2600), .6, 0), (coil(k * .9), .55, 1), (coil(k), .35, 7)), 6000)


s.add('CLACK', .5, *(clack(i, k, g) for i, (k, g) in enumerate(((1, 3.1), (1.06, 4.2), (.95, 2.4), (1.11, 3.7), (.9, 4.8), (1.03, 2.8), (.98, 5.3), (1.15, 3.4)))))
s.add('FALL', .6, *(land(i, k, 168) for i, k in enumerate((1, 1.07, .94, 1.03, .97))))
s.add('STEP', .6, *(land(i, k, 262) for i, k in enumerate((1, 1.06, .93, 1.10, .97))))
s.add('TAP', .4, *(soft(mix((band(pitch(brick[(i + 3) % 7], k), 700, 6000), .4, 0), (coil(k, 2), 1, .2), (coil(k * 1.05, 2), .5, 11)), 5000) for i, k in enumerate((1, 1.08, .93, 1.13, .97))))
# coils that only lay themselves down: one touch, dull, and a little of the plastic that slides
s.add('TICK', .25, *(soft(mix((coil(k * .82, 2), .8, 0), (band(pitch(brick[(i + 2) % 7], .8 * k), 500, 3600), .35, .4)), 3800) for i, k in enumerate((1, 1.07, .94, 1.12, .9, 1.03))))
s.save()
