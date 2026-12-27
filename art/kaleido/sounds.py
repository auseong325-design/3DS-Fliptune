# SPDX-License-Identifier: MIT
"""Makes assets/kaleido.fts:   python art/kaleido/sounds.py      (the Python of tools/newtoy.sh; `newtoy.sh kaleido snd` runs it)
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, body, cut, mix, pitch, signal, soft

s = Sounds('kaleido')
ks = (1, 1.05, .95, 1.09, .92)
clear = lambda x, hz: signal.sosfilt(signal.butter(2, hz, 'hp', fs=RATE, output='sos'), x)           # the rumble of the room
brick = [clear(cut(398499, t, 20, 10), 500) for t in (1.21, 1.28, 2.42, 3.50, 4.585)]                # small plastic bricks
# an alarm clock is wound: only teeth that are one clean knock, a second one close behind it makes a rattle of the ring
tooth = [clear(cut(414260, t, 15, 9), 300) for t in (.336, .444, .492, 1.596, 3.436)]
glass = [cut(n, t, 60, 40) for n, t in ((427389, .088), (51038, .388), (51038, .72), (51038, 1.389), (427389, .088))]
s.add('PIECE', .5, *(soft(mix((pitch(h, 1.5), .4, 0), (body(45, (3900 * k, .5, 16), (5870 * k, .3, 10), (2310 * k, .35, 12)), .6, .3)), 7500)
                     for h, k in zip(brick, (1, 1.13, .91, 1.22, 1.06))))
# one piece on another: no brass in it, only two small bits of glass, higher and sooner over
s.add('PAIR', .4, *(soft(mix((pitch(h, 1.9 * k), .35, 0), (body(26, (5210 * k, .5, 9), (7340 * k, .35, 6), (3480 * k, .25, 7)), .55, .2)), 8200)
                    for h, k in zip(brick[::-1], (1, .9, 1.11, 1.2, .96))))
s.add('NOTCH', .3, *(soft(mix((pitch(h, .85 * k), .7, 0), (body(26, (1420 * k, 1, 7), (2530 * k, .6, 5), (3890 * k, .3, 4)), .45, .4)), 4800) for h, k in zip(tooth, ks)))
s.add('RIM', .45, *(soft(mix((pitch(h, .6 * k), .5, 0), (body(55, (640 * k, 1, 15), (1130 * k, .8, 12), (2140 * k, .4, 9)), .7, .4)), 3600) for h, k in zip(tooth[::-1], ks)))
s.add('TAP', .5, *(soft(mix((g, .7, 0), (body(60, (330 * k, 1, 20), (545 * k, .7, 15), (1270 * k, .3, 9)), .6, .4)), 4600) for g, k in zip(glass, ks)))
s.save()
