# SPDX-License-Identifier: MIT
"""Makes assets/phone.fts:   bash tools/newtoy.sh phone snd
Knocks of lid, keys and beads are recordings (NOTICE.md), everything that comes out of its loudspeaker is made from numbers."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, plastic, soft, swell

s = Sounds('phone')
t = lambda ms: np.arange(int(ms / 1000 * RATE)) / RATE
tone = lambda ms, *f: sum(np.sin(2 * np.pi * h * t(ms)) * g for h, g in f)
SPEAKER = lambda x: band(x, 500, 6500)                  # as wide as the hole in the lid is


def fm(f, ms, index, ratio, fade):
    """The chip that rang in those years: one wave bends another"""
    e = 10 ** (-t(ms) / (fade / 1000))
    return np.sin(2 * np.pi * f * t(ms) + index * e * np.sin(2 * np.pi * f * ratio * t(ms))) * e * np.minimum(1, t(ms) * 700)


# ---- the case: one half falls against the other, the spring turns over, the lid stops
slam = cut(208700, .322, 95, 30)
small = [cut(208700, at, 48, 20) for at in (.055, .835, 1.20, 1.255)]
shell = body(75, (410, 1, 16), (690, .6, 12), (1180, .45, 9), (2350, .25, 6))
s.add('SHUT', .85, *(soft(mix((pitch(slam, k), .9, 0), (pitch(shell, j), .7, .8), (small[i], .28, 9)), 5200)
                     for k, j, i in ((1, 1, 0), (.95, 1.03, 1), (1.05, .97, 2), (.98, 1.06, 3), (1.08, 1, 1))))
s.add('OPEN', .6, *(soft(mix((pitch(small[i], k), .8, 0), (pitch(shell, 1.35 * k), .6, .6), (pitch(slam, 1.5), .22, 5)), 5600)
                    for i, k in ((1, 1.1), (0, 1.15), (2, 1), (3, 1.05), (1, 1.2))))
s.add('HINGE', .2, *(soft(pitch(small[i], k), 6000) for i, k in ((0, 1.7), (1, 1.6), (2, 1.75))), ms=40)
# ---- the keys: a dome of tin below a cap of soft plastic, down and up again
# (the first key of that recording is much duller than the others: only its way back is used)
down = [cut(378084, .098, 37), cut(378085, .098, 37)]
back = [cut(378083, .166, 29), cut(378084, .207, 32), cut(378085, .217, 32)]
rub = body(24, (820, 1, 7), (1500, .5, 5))
dome = lambda q, k, by, hz: soft(mix((pitch(q, k), .8, 0), (pitch(rub, k * .7), by, .4)), hz)
s.add('DOWN', .34, *(dome(down[i % 2], k, .5, 5200) for i, k in enumerate((1.45, 1.36, 1.38, 1.50, 1.53))), ms=40)
s.add('UP', .16, *(dome(back[i % 3], k, .25, 6000) for i, k in enumerate((1.7, 1.55, 1.62, 1.8, 1.65))), ms=34)
# ---- the aerial, the beads
s.add('SLIDE', .16, *(soft(mix((swell(hiss(120, n, 2200, 6000)), .5, 0), (small[3], .25, 70)), 6000) for n in (3, 8, 14)), ms=125)
s.add('SEAT', .30, *(soft(mix((pitch(small[i], k), .8, 0), (plastic(1.5), .5, .4)), 5600) for i, k in ((3, 1.3), (0, 1.4), (2, 1.25))), ms=50)
s.add('BEAD', .22, *(soft(mix((pitch(cut(398497, at, 34), k), .8, 0), (body(26, (3100, 1, 9), (5200, .5, 6)), .35, .3)), 6500)
                     for at, k in ((1.03, 1.35), (1.12, 1.5), (1.20, 1.62), (.12, 1.42), (1.03, 1.55))), ms=36)
# ---- what comes out of its loudspeaker
rows, cols = (697, 770, 852, 941), (1209, 1336, 1477)
s.add('DTMF', .30, *(SPEAKER(tone(115, (rows[i // 3], .8), (cols[i % 3], 1))) for i in range(12)), ms=115, half=True)
s.add('BEEP', .22, SPEAKER(tone(55, (2093, 1), (4186, .12))), ms=55, half=True)
tock = body(28, (2350, 1, 5), (3900, .6, 3), (1250, .5, 7))
s.add('TOCK', .34, *(soft(mix((pitch(down[i % 2], 1.2 * k), .6, 0), (pitch(tock, k), .8, .3)), 6500) for i, k in enumerate((1, 1.04, .97, 1.07, .94))), ms=34)
s.add('PIANO', .34, SPEAKER(fm(523.25, 300, 1.7, 1, 300) + .25 * fm(1046.5, 300, .8, 3, 140)), ms=290, half=True)
s.add('BELL', .30, SPEAKER(fm(1046.5, 300, 1.1, 3.5, 230)), ms=290, half=True)
kick = np.sin(2 * np.pi * (52 * t(120) + 6 * (1 - np.exp(-t(120) * 34)))) * np.exp(-t(120) * 26)
s.add('DRUM', .34, soft(kick, 2500), soft(mix((hiss(90, 21, 900, 6000) * np.exp(-t(90)[:len(hiss(90, 21))] * 45), .8, 0), (body(80, (190, 1, 40)), .7, 0)), 6500),
      band(hiss(50, 5, 5200, 7000), 5000, 7600) * np.exp(-t(50)[:len(hiss(50, 5))] * 90), ms=110)
ringing = SPEAKER(tone(520, (440, 1), (480, 1)))        # 440 and 480 Hz, one second in three: the exchange rings at the other end
s.add('FAR', .20, ringing, ms=515, half=True)
s.add('CUT', .20, SPEAKER(tone(250, (480, 1), (620, 1))), ms=250, half=True)
s.add('PIP', .20, SPEAKER(tone(80, (1000, 1))), ms=80, half=True)
s.add('LONG_PIP', .20, SPEAKER(tone(600, (1000, 1))), ms=600, half=True)
s.add('CHIME', .30, SPEAKER(mix((fm(1046.5, 260, 1.1, 3.5, 170), 1, 0), (fm(1568, 260, 1, 3.5, 200), .9, 95))), ms=350, half=True)
hum = cut(391557, .50, 320, 40)
s.add('HUM', .22, *(soft(hum[int(a * RATE):], 3600) for a in (0, .02, .035)), ms=270, half=True)
s.save()
