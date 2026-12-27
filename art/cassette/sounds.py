# SPDX-License-Identifier: MIT
"""Makes assets/cassette.fts:  python art/cassette/sounds.py <folder with the recordings of NOTICE.md>
Recordings cut at the moment of contact, on top of a struck shell of thin plastic that is made from numbers."""
import sys
import wave
from pathlib import Path
import numpy as np
from scipy import signal
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / 'tools'))
from sounds import Pack

RATE = 32728
FROM = Path(sys.argv[1])
unit = lambda x: x / (np.abs(x).max() + 1e-9)


def cut(number, t0, long, out=.014):
    with wave.open(str(FROM / f'{number}.wav')) as w:
        wide, rate, ch = w.getsampwidth(), w.getframerate(), w.getnchannels()
        w.setpos(max(0, int((t0 - .002) * rate)))
        raw = np.frombuffer(w.readframes(int((long + .004) * rate)), np.uint8).reshape(-1, wide)
    x = np.zeros(len(raw), np.int64)
    for i in range(wide):
        x |= raw[:, i].astype(np.int64) << 8 * i
    x = (x ^ 1 << 8 * wide - 1) - (1 << 8 * wide - 1) if wide > 1 else x - 128
    x = signal.resample_poly(x.reshape(-1, ch).mean(1), RATE, rate)
    n, m = int(.0008 * RATE), int(out * RATE)
    x = x - x.mean()
    x[:n] *= np.linspace(0, 1, n)
    x[-m:] *= np.linspace(1, 0, m) ** 2
    return x


def pitch(x, k):
    return signal.resample(x, max(8, int(len(x) / k)))


def band(x, lo, hi):
    return signal.sosfilt(signal.butter(2, (lo, hi), 'bp', fs=RATE, output='sos'), x)


def soft(x, hz):
    return signal.sosfilt(signal.butter(2, hz, 'lp', fs=RATE, output='sos'), x)


def shell(k=1., ms=60):
    """The two halves with tape and reels between them: short, dull, no single tone"""
    t = np.arange(int(ms / 1000 * RATE)) / RATE
    hit = np.sin(np.minimum(t / .0005, 1) * np.pi / 2) ** 2     # plastic gives way for half a millisecond: a step would be a click
    return hit * sum(g * np.sin(2 * np.pi * f * k * t + .3) * 10 ** (-t / (d / 1000)) for f, g, d in
               ((1130, 1, 9), (1690, .8, 7), (2380, .6, 6), (3650, .35, 4), (520, .5, 12)))


def noise(ms, seed):
    return np.random.default_rng(seed).standard_normal(int(ms / 1000 * RATE))


def peel(ms=110):
    """Glue that lets go in little tears, no two alike and none in time with another; faster towards the end"""
    g = np.random.default_rng(8)
    n = int(ms / 1000 * RATE)
    x, at = np.zeros(n), .004
    while at < ms / 1000 - .012:
        k = int(g.uniform(.0008, .0032) * RATE)
        tear = g.standard_normal(k) * np.exp(-np.arange(k) / k * 4) * np.minimum(np.arange(k) / 6, 1)
        i = int(at * RATE)
        x[i:i + k] += tear * g.uniform(.25, 1) * np.interp(at * 1000 / ms, (0, .5, 1), (.5, 1, .6))
        at += g.gamma(2.2, np.interp(at * 1000 / ms, (0, 1), (.0038, .0016)))
    paper = g.standard_normal(n) * np.interp(np.arange(n) / n, (0, .2, .7, 1), (0, .10, .14, 0))
    return band(x + paper, 1300, 6500)


def mix(*parts):
    """(sound, level, seconds later)"""
    out = np.zeros(max(int(t * RATE) + len(x) for x, _, t in parts))
    for x, g, t in parts:
        i = int(t * RATE)
        out[i:i + len(x)] += unit(x) * g
    return out


def done(x, level, long=.12):
    """At most an eighth of a second, silent at both ends"""
    x = x[:int(long * RATE)]
    x = unit(signal.sosfilt(signal.butter(1, 90, 'hp', fs=RATE, output='sos'), x))
    x[:12] *= np.linspace(0, 1, 12)
    m = min(len(x) // 3, int(.02 * RATE))
    x[-m:] *= np.linspace(1, 0, m) ** 2
    return x * level


hit = [cut(398499, a, .035) for a in (1.21, 1.28, 2.42, .21)] + [cut(236294, a, .030, .012) for a in (.10, .87)]
tooth = [cut(252015, a, .030) for a in (.281, .355, .511, .621, .74)]
drop = [cut(272065, a, .09, .04) for a in (.258, .505, .597)]
lid = cut(208700, .322, .098, .03)
p = Pack('cassette')
# loudness as it is in the hand: a tooth is a tenth of a cassette put down
for i, (t, k) in enumerate(zip(tooth, (1.15, 1.30, 1.22, 1.40, 1.10))):
    p.add(f'TICK{i}', done(soft(mix((pitch(t, k), 1, 0), (shell(1.2 + .04 * i), .25, .0005)), 6500), .5), RATE)
for i, (h, k) in enumerate(zip(hit, (1, 1.06, .94, 1.12, .9, 1.02))):
    p.add(f'RATTLE{i}', done(mix((band(pitch(h, .9), 700, 6500), .75, 0), (shell(k), 1, .0004)), .6), RATE)
p.add('POKE', done(mix((soft(pitch(tooth[1], .75), 5200), .8, 0), (shell(.86), .8, .001), (soft(pitch(tooth[3], .9), 4000), .5, .034)), .6), RATE)
p.add('DOWN', done(soft(mix((drop[1], 1, 0), (shell(.62, 90), .8, .0006), (band(hit[2], 600, 5000), .25, .021)), 7000), .75), RATE)
p.add('UP', done(soft(mix((band(hit[4], 500, 4200), .5, 0), (shell(.8), .8, .0006), (band(noise(60, 4), 900, 4200) * np.hanning(int(.06 * RATE)), .18, .01)), 5000), .5), RATE)
p.add('TAP', done(soft(mix((band(pitch(hit[1], .8), 500, 4200), .5, 0), (shell(.92), 1, .0004)), 3600), .5), RATE)
p.add('SCREW', done(soft(mix((pitch(tooth[2], 1.7), .9, 0), (pitch(tooth[4], 1.9), .6, .042), (band(noise(50, 6), 2500, 7500) * np.hanning(int(.05 * RATE)), .10, 0)), 7000), .5), RATE)
p.add('TAB', done(soft(mix((pitch(lid, 1.5), .8, 0), (shell(1.5, 30), .5, .0004)), 7000), .5, .07), RATE)
p.add('PEEL', done(peel(), .4), RATE)
p.add('FELT', done(soft(mix((noise(45, 9) * np.linspace(1, 0, int(.045 * RATE)) ** 3, 1, 0), (shell(.5, 40), .35, .001)), 1100), .5), RATE)
p.save()
names = lambda k, n: ', '.join(f'{k}{i}' for i in range(n))
rs = HERE.parents[1] / 'crates/view/src/art/cassette_snd.rs'
rs.write_text(rs.read_text(encoding='utf-8') + f'\npub const TICKS: [u16; 5] = [{names("TICK", 5)}];\npub const RATTLES: [u16; 6] = [{names("RATTLE", 6)}];\n', encoding='utf-8', newline='\n')
