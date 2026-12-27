# SPDX-License-Identifier: MIT
"""Makes assets/floppy.fts:   bash tools/newtoy.sh floppy snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell, tin

s = Sounds('floppy')
hit = [cut(398499, t, 35) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]                 # small plastic bricks
click = [cut(252015, t, 30) for t in (.281, .355, .511, .621, .74)]                 # teeth of a ratchet
down = [cut(272065, t, 90, 40) for t in (.258, .505, .597)]
latch = cut(208700, .322, 230, 60)
ks = (1, 1.05, .96, 1.09, .92)
case = lambda k: plastic(k * .78)
spring = lambda k: body(120, (5230 * k, 1, 42), (7110 * k, .6, 30), (3890 * k, .4, 36))
# the sheet runs home in some 15 ms, hits the plastic and rings for a moment
s.add('SHUT', .8, *(mix((hiss(16, i, 2600, 9000) * np.linspace(.3, 1, int(.016 * 32728)), .22, 0), (pitch(hit[i], 1.05), .75, 15), (tin(k), 1, 15.2),
                        (case(k), .6, 15.5), (spring(k), .16, 15.5)) for i, k in enumerate(ks)), ms=170)
s.add('STOP', .6, *(mix((pitch(hit[i], .85), .7, 0), (case(k * .92), 1, .3), (tin(k * .8, long=.6), .4, .4)) for i, k in enumerate(ks)))
s.add('TIN', .5, *(mix((tin(k * 1.12, long=.55), 1, 0), (hit[i], .35, 0), (spring(k), .12, 1)) for i, k in enumerate(ks)))
s.add('RUSTLE', .5, *(mix((swell(hiss(52 + 7 * i, 40 + i, 380, 3400)) * (1 + .6 * np.sin(np.arange(int((52 + 7 * i) / 1000 * 32728)) * (.009 + .001 * i))), 1, 0), (case(.8), .16, 12)) for i in range(5)))
s.add('PAPER', .4, *(swell(hiss(56 + 9 * i, 60 + i, 1500, 6200)) for i in range(4)))
s.add('LOCK', .6, *(mix((pitch(c, k), 1, 0), (plastic(1.5 * k, 30), .5, .4)) for c, k in zip(click, ks)))
s.add('DOWN', .7, *(soft(mix((d, 1, 0), (case(.82), .7, .6), (tin(.9, long=.5), .12, 3)), 7000) for d in down))
# the carriage falls on the spindle, the button jumps out
s.add('IN', 1, *(mix((pitch(latch, k), .9, 0), (plastic(.5 * k), 1, 4), (tin(.6 * k, long=.8), .3, 5), (pitch(hit[i], .7), .7, 45), (body(60, (190, 1, 16), (330, .6, 12)), .6, 45)) for i, k in enumerate((.85, .9, .8))), ms=240)
s.add('OUT', 1, *(mix((pitch(click[i], .8), .5, 0), (plastic(.45 * k), 1, 18), (tin(.55 * k, long=1.2), .55, 18.5), (spring(.7 * k), .25, 19), (pitch(hit[i], .75), .7, 52)) for i, k in enumerate((1, 1.05, .96))), ms=200)
# the head: one step, and quick runs of 3 ms a step
knock = lambda k, i=0: mix((body(28, (212 * k, 1, 9), (468 * k, .8, 7), (905 * k, .7, 5), (1840 * k, .4, 3.5), (3120 * k, .2, 2)), 1, 0), (hiss(6, 80 + i, 900, 5200), .25, 0))
s.add('STEP', .7, *(knock(k, i) for i, k in enumerate(ks)))
s.add('SEEK', .8, *(mix(*((knock(1 + .02 * ((j * 7) % 5 - 2), j), .8 + .2 * (j % 2), j * 3) for j in range(n))) for n in (8, 14, 22, 32)), ms=150)
s.save()
