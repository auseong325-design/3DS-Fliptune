# SPDX-License-Identifier: MIT
"""Makes assets/musicbox.fts:   bash tools/newtoy.sh musicbox snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, hiss, mix, pitch, soft, tin, unit

s = Sounds('musicbox')
ks = (1, 1.05, .96, 1.08, .93)

# The comb, every second tooth; the one above it is the same a little higher (`TUNED`). A real tooth, its partials followed one by one, so that the hiss of the room stays behind
x = cut(157263, .036, 2500, 50)
win = np.hanning(int(RATE))
f0 = max(np.arange(655, 680, .25), key=lambda f: abs(np.exp(-2j * np.pi * f * np.arange(len(win)) / RATE) @ (x[:len(win)] * win)))
n = 16384
S, fr = np.abs(np.fft.rfft(x[:n] * np.hanning(n))), np.fft.rfftfreq(n, 1 / RATE)
partials = []
for i in [i for i in range(3, len(S) - 3) if S[i] == S[i - 3:i + 4].max() and S[i] > S.max() * .004 and fr[i] < 14000][:24]:
    at = lambda a, m=1536: abs(np.exp(-2j * np.pi * fr[i] * np.arange(m) / RATE) @ (x[a:a + m] * np.hanning(m))) / m * 4
    e0, e1 = at(0), at(3700)
    partials.append((fr[i], e0, float(np.clip(3700 / RATE * 1000 / max(.02, np.log10(e0 / (e1 + 1e-9))), 25, 2400))))
pick = band(cut(157263, .034, 16, 10), 2500, 12000)
NOTES = (-5, -3, -1, 0, 2, 4, 5, 7, 8, 9, 11, 12, 14, 15, 16, 17, 18, 19)     # half steps from c''
teeth = []
for t in NOTES[::2]:
    k = 523.25 * 2 ** (t / 12) / f0
    ms = 800 * 2 ** (-(t + 5) / 26)
    q = np.arange(int(ms / 1000 * RATE)) / RATE
    o = np.zeros(len(q))
    for f, e, d in partials:
        if f * k < 7600:
            o += e * np.sin(2 * np.pi * f * k * q) * 10 ** (-q / (d / 1000 / k ** .35)) * (1 - np.exp(-q * 1800))
    o = unit(o)
    b = body(140, (186, 1, 60), (311, .8, 40), (452, .5, 30))               # the box answers
    o[:len(b)] += unit(b) * .07
    o[:len(pick)] += unit(pick) * .10
    m = int(len(o) * .6)
    o[-m:] *= np.linspace(1, 0, m) ** 1.5
    teeth.append(o)
s.add('TEETH', .7, *teeth, ms=830, half=True)

# a pin against a tooth that still swings, and backwards: the pin snaps past it
s.add('DAMP', .22, *(soft(mix((cut(157263, .034, 14, 8), .5, 0), (body(26, (900 * k, 1, 6), (2300 * k, .6, 4)), .6, 0)), 5200) for k in ks), ms=30)
s.add('CLACK', .35, *(mix((tin(.9 * k, 34, .4), .7, 0), (cut(414260, a, 20, 9), .5, .3)) for k, a in zip(ks, (.638, .752, .895, 1.317, 1.63))), ms=40)
s.add('WIND', .6, *(soft(mix((cut(336608, a, 48, 26), 1, 0), (cut(414260, b, 30, 14), .30, 1), (body(50, (330 * k, 1, 14), (610 * k, .6, 10)), .5, .4)), 6500)
                    for a, b, k in zip((.168, .408, 3.758, 3.878, 4.058), (.321, .432, .475, .533, .643), ks)))
wood = lambda k, ms: body(ms, (172 * k, 1, 40), (318 * k, .75, 28), (540 * k, .45, 18), (905 * k, .28, 11))
fall = ((272065, .258), (272065, .505), (272065, .597), (248046, .475), (272065, .258))
s.add('SHUT', .95, *(soft(mix((pitch(cut(*a, 70, 40), .8), .7, 0), (wood(k, 120), 1, .4)), 5000) for a, k in zip(fall, ks)))
s.add('OPEN', .45, *(soft(mix((cut(*a, 50, 24), .6, 0), (wood(1.35 * k, 80), .8, .4)), 5600) for a, k in zip(fall, ks)), ms=90)
# card against brass, and the sheet of brass that springs from its roll
slip = lambda i, ms, lo, hi: hiss(ms, 40 + i, lo, hi) * np.sin(np.linspace(0, np.pi, int(ms / 1000 * RATE))) ** 1.5
fit = lambda x, ms: np.pad(x, (0, max(0, int(ms / 1000 * RATE) - len(x))))[:int(ms / 1000 * RATE)]
s.add('SLIP', .4, *(mix((slip(i, 90, 1200, 5200), .5, 0), (cut(414260, a, 20, 8), .5, 70)) for i, a in enumerate((.638, .752, .895, 1.317, 1.63))), ms=110)
s.add('SHEET', .5, *(soft(mix((tin(.5 * k, 110, .8), .5, 0), (slip(9 + i, 110, 700, 4200), .7, 0)), 5200) for i, k in enumerate(ks[:3])), ms=125)
# the papers: a pencil that is put down, and the rubber that goes over the sheet four times
lead = lambda i, k: mix((hiss(9, 70 + i, 2600, 7000) * np.linspace(1, 0, int(.009 * RATE)) ** 2, .6, 0), (body(34, (740 * k, 1, 7), (1490 * k, .4, 4)), .5, 0))
s.add('PENCIL', .3, *(soft(lead(i, k), 6000) for i, k in enumerate(ks)), ms=36)
s.add('RUB', .5, *(soft(mix(*((slip(20 + 4 * i + j, 58 + 5 * j, 500 + 70 * i, 2600), v, 62 * j) for j, v in enumerate((.6, .8, .7, .45)))), 4200) for i in range(3)), ms=250)
s.save()
high = [2 ** ((t - NOTES[i // 2 * 2]) / 12) * (1 + ((i * 7 % 5) - 2) * .0009) for i, t in enumerate(NOTES)]      # filed by hand
rs = s.pack.home / 'musicbox_snd.rs'
rs.write_text(rs.read_text(encoding='utf-8') + '/// How much higher than its recording each tooth of the comb is; two share one of `TEETH`.\npub const TUNED: [f32; 18] = [%s];\n'
              % ', '.join(f'{v:.5f}' for v in high), encoding='utf-8', newline='\n')
