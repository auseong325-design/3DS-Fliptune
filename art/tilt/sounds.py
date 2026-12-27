# SPDX-License-Identifier: MIT
"""Makes assets/tilt.fts:   bash tools/newtoy.sh tilt snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import Sounds, cut, hiss, mix, pitch, plastic, soft, swell

s = Sounds('tilt')
hit = [cut(398499, t, 35) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]                 # small plastic bricks
click = [cut(252015, t, 30) for t in (.281, .355, .511, .621, .74)]                 # teeth of a ratchet
ks = (1, 1.06, .95, 1.10, .91)
# three ribs under a nail: three short scrapes that run into each other, and the hollow sheet below
def rub(i, k):
    z = hiss(34, 20 + i, 1300, 5200)
    t = np.arange(len(z)) / len(z)
    return swell(z * (.35 + .65 * np.abs(np.sin(t * 3 * np.pi)) ** 2))
s.add('RIBS', .3, *(soft(mix((rub(i, k), 1, 0), (pitch(c, 1.15 * k), .35, 6), (plastic(1.5 * k), .12, 6)), 5200) for i, (c, k) in enumerate(zip(click, ks))), half=True)
# the edge of a thin stiff sheet falls on a cutting mat that swallows most of it; the pen knocks along
s.add('EDGE', .7, *(soft(mix((pitch(h, .92 * k), .6, 0), (plastic(1.18 * k), .8, .4), (hiss(16, 40 + i, 700, 4200) * np.linspace(1, 0, int(.016 * 32728)), .3, 0),
                             (plastic(.62 * k), .3, 5)), 4300) for i, (h, k) in enumerate(zip(hit, ks))))
s.save()
