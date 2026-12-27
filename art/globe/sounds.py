# SPDX-License-Identifier: MIT
"""Makes assets/globe.fts:   bash tools/newtoy.sh globe snd
Every recording that is used here stands in NOTICE.md."""
import sys
from pathlib import Path
import numpy as np
from scipy import signal
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from struck import RATE, Sounds, band, body, cut, mix, pitch, soft, unit

s = Sounds('globe')
ks = (1, 1.05, .96, 1.08, .93)
s.add('SLOSH', .5, *(soft(band(cut(n, a, 470, 160), 220, 7000), 5200) * np.minimum(1, np.arange(len(cut(n, a, 470, 160))) / 900)
                     for n, a in ((386432, .46), (386432, .78), (386427, .42), (386427, 1.80), (386427, 2.92))), ms=470, half=True)
s.add('TAP', .6, *(soft(mix((cut(n, a, 150, 80), 1, 0), (body(110, (1460 * k, 1, 34), (2710 * k, .5, 20), (610 * k, .5, 16)), .30, .4)), 7000)
                   for (n, a), k in zip(((427389, .088), (51038, .388), (51038, .72), (51038, 1.389), (427389, .088)), ks)), ms=150)
# the pawl falls into the next tooth: a dull steel click with the wood of the foot around it
s.add('WIND', .6, *(soft(mix((cut(336608, a, 48, 26), 1, 0), (cut(414260, b, 30, 14), .30, 1), (body(50, (410 * k, 1, 12), (760 * k, .6, 9)), .45, .4)), 6500)
                    for a, b, k in zip((.168, .408, 3.758, 3.878, 4.058), (.321, .432, .475, .533, .643), ks)))
s.add('DOWN', .9, *(soft(mix((cut(248046, a, 60, 30), .7, 0), (body(110, (172 * k, 1, 26), (318 * k, .7, 18), (690 * k, .4, 12)), 1, .4)), 4200)
                    for a, k in ((.475, 1), (.525, 1.05), (.475, .94), (.525, .98), (.475, 1.02))))

# The comb: one tooth of a real one, its partials followed one by one, so that the hiss of the room stays behind
x = cut(157263, .036, 2500, 50)
win = np.hanning(int(RATE))
f0 = max(np.arange(655, 680, .25), key=lambda f: abs(np.exp(-2j * np.pi * f * np.arange(len(win)) / RATE) @ (x[:len(win)] * win)))
n = 16384
S, fr = np.abs(np.fft.rfft(x[:n] * np.hanning(n))), np.fft.rfftfreq(n, 1 / RATE)
peaks = [i for i in range(3, len(S) - 3) if S[i] == S[i - 3:i + 4].max() and S[i] > S.max() * .004 and fr[i] < 14000][:24]
partials = []
for i in peaks:
    at = lambda a, m=1536: abs(np.exp(-2j * np.pi * fr[i] * np.arange(m) / RATE) @ (x[a:a + m] * np.hanning(m))) / m * 4
    e0, e1 = at(0), at(3700)
    partials.append((fr[i], e0, float(np.clip(3700 / RATE * 1000 / max(.02, np.log10(e0 / (e1 + 1e-9))), 25, 2400))))
pick = band(cut(157263, .034, 16, 10), 2500, 12000)
TONES = (-12, -7, -5, -1, 0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17)
takes = []
for i, t in enumerate(TONES):
    k = 523.25 * 2 ** (t / 12) / f0 * (1 + ((i * 7 % 5) - 2) * .0009)       # filed by hand: never quite in tune
    ms = 600 * 2 ** (-(t + 12) / 30)
    q = np.arange(int(ms / 1000 * RATE)) / RATE
    o = np.zeros(len(q))
    for f, e, d in partials:
        if f * k < 7600:
            o += e * np.sin(2 * np.pi * f * k * q) * 10 ** (-q / (d / 1000 / k ** .35)) * (1 - np.exp(-q * 1800))
    o = unit(o)
    o[:len(pick)] += unit(pick) * .10
    m = len(o) // 2
    o[-m:] *= np.linspace(1, 0, m) ** 1.5
    takes.append(o)
s.add('COMB', .7, *takes, ms=830, half=True)
s.save()
rs = s.pack.home / 'globe_snd.rs'
rs.write_text(rs.read_text(encoding='utf-8') + f'/// The tone of each tooth of `COMB`, half steps from c\'\'\npub const TONES: [i8; {len(TONES)}] = {list(TONES)};\n', encoding='utf-8', newline='\n')
