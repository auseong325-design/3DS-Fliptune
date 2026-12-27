# SPDX-License-Identifier: MIT
"""Makes assets/keys.fts:   python art/keys/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh keys snd` runs it)
Each contact of a stroke is a sound of its own, so a slow finger hears them one by one. Every recording stands in NOTICE.md."""
import json
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import FROM, RATE, Sounds, cut, mix, pitch, plastic, soft

s = Sounds('keys')
PACKS = {c: next(iter((FROM.parent / 'mech').glob(f'*{c}-pbt.wav')), Path(c)).with_suffix('') for c in ('black', 'brown', 'blue')}
KEYS = ('KeyF', 'KeyG', 'KeyH', 'KeyJ', 'KeyD')


# of the clicking ones each contact lies elsewhere: click, bottom, click on the way back, stop above
BLUE = dict(KeyF=(.014, .028, .140, .150), KeyG=(.022, .030, .136, .154), KeyH=(.031, .040, .146, .158), KeyJ=(.028, .036, .130, .142), KeyD=(.012, .022, .124, .144))


def at(pack, key, lo, hi):
    """Where the loudest moment between two times after a key went down is, in seconds of the recording"""
    d = json.loads(PACKS[pack].with_suffix('.json').read_text(encoding='utf-8'))
    t = (d.get('definitions') or d['defines'])[key]['timing'][0][0] / 1000
    return t + lo + np.abs(cut(PACKS[pack], t + lo, (hi - lo) * 1000, 1)).argmax() / RATE - .002


def contact(pack, key, lo, hi, ms, out):
    return cut(PACKS[pack], at(pack, key, lo, hi), ms, out)


def blue(key, which, ms, out):
    t = BLUE[key][which]
    return contact('blue', key, t - .003, t + .003, ms, out)


STROKES = dict(LINEAR=('black', (.015, .045), (.115, .16), 4200, 1.00), TACTILE=('brown', (.012, .05), (.14, .19), 5200, 1.04),
               CLICKY=('blue', None, None, 6000, 1.00))
for name, (pack, down, up, dull, high) in STROKES.items():
    low = [contact(pack, k, *down, 70, 26) if down else blue(k, 1, 66, 26) for k in KEYS]
    top = [contact(pack, k, *up, 45, 20) if up else blue(k, 3, 45, 20) for k in KEYS]
    s.add(name + '_DOWN', .85, *(soft(mix((pitch(x, high * v), .75, 0), (plastic(v * .8), .5, .4)), dull)
                                 for x, v in zip(low, (1, .98, 1.02, .97, 1.03))), half=True)
    s.add(name + '_UP', .5, *(soft(pitch(x, high * v), dull) for x, v in zip(top, (1, 1.02, .98, 1.03, .97))), half=True)
clicks = [blue(k, 0, 6, 4) for k in KEYS]
backs = [blue(k, 2, 6, 4) for k in KEYS]
s.add('SNAP', .75, *(soft(x, 7500) for x in clicks))
s.add('BACK', .35, *(soft(x, 7000) for x in backs))
# the bar is a stiffer spring: lower, and as loud on its way back
s.add('BAR', .9, *(soft(pitch(x, k), 6500) for x, k in zip(clicks, (.84, .86, .82, .85, .83))))
s.add('BAR_BACK', .7, *(soft(pitch(x, k), 6500) for x, k in zip(clicks, (.92, .90, .94, .91, .93))))
s.add('TOUCH', .16, *(contact('black', k, .002, .014, 14, 6) for k in KEYS))
s.add('SLIDE', .6, *(soft(mix((pitch(x, .62), .7, 0), (plastic(1.7, 30), .6, .4)), 4800) for x in clicks))
s.add('STOP', .3, *(soft(mix((pitch(x, .5), .4, 0), (plastic(1.3, 30), .8, .3)), 2600) for x in clicks))
# a switch is pulled out of its place, against two catches, and another one snaps in
s.add('PULL', .5, *(soft(mix((pitch(x, .74 * v), .5, 0), (pitch(y, .9 * v), .5, 26), (plastic(1.1 * v, 24), .35, .4)), 3800)
                    for x, y, v in zip(clicks, backs, (1, 1.04, .97, 1.02, .95))), half=True)
s.add('SEAT', .75, *(soft(mix((plastic(.9 * v, 34), .8, 0), (pitch(x, .55 * v), .5, 3), (pitch(x, .8 * v), .3, 14)), 4400)
                     for x, v in zip(clicks, (1, .96, 1.03, .98, 1.05))), half=True)
s.add('RING', .5, *(cut(248036, t, 190, 110) for t in (.908, 1.345, 1.412, 1.548, 1.688)), ms=200)
# at a stop the key hits the case: heard in that moment, no swelling
s.add('KNOCK', .6, *(soft(mix((cut(248036, t, 90, 50), .8, 0), (plastic(v, 40), .5, .4)), 6500)
                     for t, v in ((1.485, 1.2), (1.585, 1.3), (1.737, 1.15), (2.615, 1.25), (2.764, 1.35))), half=True)
s.save()
