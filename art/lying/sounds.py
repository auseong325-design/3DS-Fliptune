# SPDX-License-Identifier: MIT
"""Makes assets/lying.fts:   bash tools/newtoy.sh lying snd
Knocks of lid, keys and catch are recordings (NOTICE.md); the bell, the exchange and the paper plane are made from numbers."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, soft, swell

s = Sounds('lying')
t = lambda ms: np.arange(int(ms / 1000 * RATE)) / RATE
tone = lambda ms, *f: sum(np.sin(2 * np.pi * h * t(ms)) * g for h, g in f)
SPEAKER = lambda x: band(x, 500, 6500)                  # as wide as the holes in the lid are
fades = lambda x, ms: x * np.exp(-np.arange(len(x)) / RATE * 1000 / ms)


def fm(f, ms, index, ratio, fade):
    """The chip that rang in those years: one wave bends another"""
    e = 10 ** (-t(ms) / (fade / 1000))
    return np.sin(2 * np.pi * f * t(ms) + index * e * np.sin(2 * np.pi * f * ratio * t(ms))) * e * np.minimum(1, t(ms) * 700)


# ---- the case: thicker and heavier than a folding one, so a little deeper
slam = cut(208700, .322, 95, 30)
small = [cut(208700, at, 48, 20) for at in (.055, .835, 1.20, 1.255)]
shell = body(75, (360, 1, 18), (610, .6, 13), (1050, .45, 9), (2100, .25, 6))
s.add('SHUT', .85, *(soft(mix((pitch(slam, k), .9, 0), (pitch(shell, j), .7, .8), (small[i], .28, 9)), 5000)
                     for k, j, i in ((.94, 1, 0), (.89, 1.03, 1), (.99, .97, 2), (.92, 1.06, 3))))
s.add('OPEN', .6, *(soft(mix((pitch(small[i], k), .8, 0), (pitch(shell, 1.3 * k), .6, .6), (pitch(slam, 1.4), .22, 5)), 5400)
                    for i, k in ((1, 1.0), (0, 1.05), (2, .92), (3, .97), (1, 1.1))))
s.add('HINGE', .2, *(soft(pitch(small[i], k), 6000) for i, k in ((0, 1.6), (1, 1.5), (2, 1.65))), ms=40)
# ---- the keys: a dome of tin below a cap of hard plastic, down and up again
# (the first key of that recording is much duller than the others: only its way back is used)
down = [cut(378084, .098, 37), cut(378085, .098, 37)]
back = [cut(378083, .166, 29), cut(378084, .207, 32), cut(378085, .217, 32)]
rub = body(24, (940, 1, 6), (1750, .5, 4))
dome = lambda q, k, by, hz: soft(mix((pitch(q, k), .8, 0), (pitch(rub, k * .7), by, .4)), hz)
s.add('DOWN', .34, *(dome(down[i % 2], k, .5, 5600) for i, k in enumerate((1.55, 1.46, 1.48, 1.60, 1.63))), ms=40)
s.add('UP', .16, *(dome(back[i % 3], k, .25, 6200) for i, k in enumerate((1.8, 1.65, 1.72, 1.9, 1.75))), ms=34)
# ---- the head turns in grease over a cam, then the catch holds it
def turning(i, k):
    x = hiss(135, 80 + i, 500 * k, 2600 * k)
    n = np.arange(len(x)) / RATE
    return swell(x) * (1 + .35 * np.sin(2 * np.pi * 95 * k * n))


s.add('TURN', .15, *(soft(turning(i, k), 4200) for i, k in enumerate((1, 1.12, .92))), ms=135, half=True)
latch = body(60, (620, 1, 14), (1040, .7, 10), (1900, .45, 7), (3100, .2, 5))
s.add('CATCH', .55, *(soft(mix((pitch(slam, k), .9, 0), (pitch(latch, k * .66), .6, .6), (small[i], .4, 9)), 5600)
                      for i, k in ((0, 1.5), (1, 1.62), (2, 1.4), (3, 1.55), (1, 1.47))), ms=75)
# ---- the paper plane: air over a wing, a wing against a wall
crisp = lambda ms, n, share: band(hiss(ms, n, 2200, 7000) * (np.random.default_rng(n).random(len(hiss(ms, n, 2200, 7000))) < share) * 3, 1800, 7000)
s.add('FLAP', .24, *(soft(mix((swell(hiss(95, 90 + i, 420 * k, 1900 * k)), 1, 0), (fades(crisp(40, 60 + i, .02), 12), .30, 6)), 5200)
                     for i, k in enumerate((1, 1.12, .9, 1.06, .96))), ms=95, half=True)
s.add('CRASH', .42, *(soft(mix((fades(crisp(170, 40 + i, .05), 40), .9, 4), (body(80, (210 * k, 1, 28), (390 * k, .5, 18)), .7, 0),
                               (fades(hiss(120, 50 + i, 700, 3600), 26), .8, 0)), 5600) for i, k in enumerate((1, 1.1, .92))), ms=170, half=True)
# ---- what comes out of its loudspeaker
s.add('BELL', .30, SPEAKER(fm(1046.5, 300, 1.1, 3.5, 230)), ms=290, half=True)
s.add('RINGS', .18, SPEAKER(tone(520, (440, 1), (480, 1))), ms=515, half=True)      # the exchange rings at the other end
rows, cols = (697, 770, 852, 941), (1209, 1336, 1477)
s.add('DTMF', .30, *(SPEAKER(tone(76, (rows[i // 3], .8), (cols[i % 3], 1))) for i in range(12)), ms=76, half=True)     # a digit on the line: two tones
s.save()
