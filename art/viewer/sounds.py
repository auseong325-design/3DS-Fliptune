# SPDX-License-Identifier: MIT
"""Makes assets/viewer.fts:   bash tools/newtoy.sh viewer snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import Sounds, body, cut, hiss, mix, pitch, plastic, soft, swell, tin

s = Sounds('viewer')
hit = [cut(398499, t, 35) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]                 # small plastic bricks
click = [cut(252015, t, 30) for t in (.281, .355, .511, .621, .74)]                 # teeth of a ratchet
down = [cut(272065, t, 90, 40) for t in (.258, .505, .597)]
ks = (1, 1.05, .96, 1.09, .92)
case = lambda k: plastic(k * .62, 80)                                               # a hollow body as large as two hands
card = lambda k, i: mix((hiss(9, 20 + i, 700, 4200), .8, 0), (body(30, (410 * k, 1, 9), (760 * k, .6, 7)), .7, .3))
spring = lambda k: body(110, (3120 * k, 1, 34), (4470 * k, .6, 26), (2380 * k, .5, 30))
# the claw drops into the card; the lever at its lower end, with the disc behind it; and up again, the spring still trembling
s.add('CLAW', .45, *(soft(mix((pitch(c, .9 * k), .8, 0), (card(1.2 * k, i), .5, .4)), 6000) for i, (c, k) in enumerate(zip(click, ks))))
s.add('LEVER', 1, *(soft(mix((pitch(h, .78), .8, 0), (case(k), 1, .4), (tin(.62 * k, long=.7), .28, .6), (card(.9 * k, 9 + i), .35, 5)), 6500) for i, (h, k) in enumerate(zip(hit, ks))))
s.add('RETURN', .7, *(soft(mix((pitch(h, .95), .7, 0), (case(1.18 * k), 1, .4), (spring(k), .16, .8)), 7000) for h, k in zip(hit, ks)), ms=125)
s.add('DETENT', .5, *(soft(mix((pitch(c, .75 * k), .6, 0), (card(k, 30 + i), 1, .3), (case(1.3 * k), .3, .5)), 5000) for i, (c, k) in enumerate(zip(click, ks))), half=True)
s.add('SLIDE', .45, *(swell(hiss(108 + 10 * i, 50 + i, 900, 4600)) for i in range(4)), ms=140, half=True)
s.add('DROP', .75, *(soft(mix((card(.8 * k, 40 + i), 1, 0), (case(.9 * k), .9, .5), (pitch(h, .7), .35, 1), (card(k, 60 + i), .25, 46)), 5200) for i, (h, k) in enumerate(zip(hit, ks))), half=True)
s.add('HAND', .35, *(soft(mix((swell(hiss(34 + 5 * i, 70 + i, 400, 2600)), .6, 0), (case(1.1 * k), .7, 9)), 3200) for i, k in enumerate(ks)), half=True)
s.add('DOWN', .9, *(soft(mix((d, 1, 0), (case(.8), .8, .6), (pitch(h, .8), .3, 21)), 5200) for d, h in zip(down, hit)), half=True)
s.add('RATTLE', .5, *(soft(mix((card(1.1 * k, 80 + i), 1, 0), (case(1.4 * k), .6, .4), (card(.95 * k, 90 + i), .5, 31 + 3 * i)), 5200) for i, k in enumerate(ks)), half=True)
s.save()
