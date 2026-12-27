# SPDX-License-Identifier: MIT
"""Makes assets/top.fts:   python art/top/sounds.py   (numpy, scipy, the recordings of art/table/NOTICE.md)
What the things on the long desk say: small clockwork, a printer the size of a matchbox, a page on its rings."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell, tin

s = Sounds('top')
ks = (1, 1.06, .95, 1.11, .91, 1.03)
n = lambda ms: int(ms / 1000 * RATE)
desk = lambda k: body(60, (142 * k, 1, 17), (236 * k, .7, 13), (418 * k, .35, 8))


def shape(x, *points):
    """Loudness along the way: (part of it, level)"""
    return x * np.interp(np.arange(len(x)) / len(x), *zip(*points))


def dots(i, count, gap):
    """A little needle printer: strokes of a pin on paper, never quite even"""
    r = np.random.default_rng(400 + i)
    return [(soft(mix((hiss(5, 500 + 16 * i + j, 900, 5200), 1, 0), (plastic(1.5, 12), .25, 0)), 4200), r.uniform(.6, 1), 1 + j * gap + r.uniform(-1.2, 1.2)) for j in range(count)]


# a pawl falls into the next tooth inside a tin case
s.add('CLICK', .30, *(soft(mix((tin(1.5 * k, 22, .3), .5, 0), (cut(252015, t, 14), .5, 0), (plastic(.95 * k, 26), .7, .4), (desk(1.9 * k), .28, .6)), 5200) for t, k in zip((.355, .511, .74, .355, .511, .74), ks)), ms=44)
# a button on a spring, down as far as it goes: the stem in its sleeve, then the lever under it
s.add('PUSH', .46, *(soft(mix((desk(1.1 * k), .9, 0), (tin(.9 * k, 40, .5), .35, 5), (cut(432432, t, 40, 20), .7, 3), (plastic(.6 * k, 36), .5, 5)), 4600) for t, k in zip((.266, .458, 1.097, 2.108, 2.402), ks)), ms=90)
# two lines on the strip of paper
s.add('PRINT', .22, *(mix(*dots(i, 11 + i % 3, 9.5), (shape(hiss(120, 520 + i, 500, 2600), (0, 0), (.1, .3), (.8, .3), (1, 0)), .35, 0)) for i in range(4)), ms=150, half=True)
# torn off along the teeth of the slot
s.add('TEAR', .36, *(mix((shape(hiss(150 + 18 * i, 540 + i, 1400, 7000) * (.55 + .45 * np.sign(np.sin(np.arange(n(150 + 18 * i)) / RATE * 2 * np.pi * (95 + 9 * i)))), (0, .2), (.5, .8), (.92, 1), (1, 0)), 1, 0), (desk(1.6), .25, 150)) for i in range(3)), ms=240, half=True)
# a page goes over the rings: air, the wire, and it falls against the others
s.add('PAGE', .32, *(mix((shape(hiss(330, 560 + i, 500, 4600), (0, .05), (.2, .4), (.45, .25), (.8, .9), (.9, .35), (1, 0)), 1, 0), (tin(1.8 * k, 30, .4), .06, 70), (tin(1.9 * k, 30, .4), .05, 96 + 8 * i), (desk(1.3 * k), .55, 268), (hiss(26, 580 + i, 300, 2400), .4, 266)) for i, k in enumerate(ks[:4])), ms=360, half=True)
# the magnet lets go, the slip sails down
s.add('FALL', .24, *(mix((plastic(.9 * k, 30), .5, 0), (shape(hiss(240, 600 + i, 600, 3800), (0, .1), (.3, .6), (.6, .3), (.9, .5), (1, 0)), .8, 24), (hiss(14, 620 + i, 400, 3000), .35, 250)) for i, k in enumerate(ks[:4])), ms=280, half=True)
s.save()
