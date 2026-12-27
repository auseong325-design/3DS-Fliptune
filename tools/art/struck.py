# SPDX-License-Identifier: MIT
"""Sounds of things: short pieces of the free recordings, cut at the moment of contact, on top of struck bodies made from numbers.
art/new-toy/sounds.py shows how it is used, assets/<id>.fts is what comes out. Times in ms, levels 0..1."""
import sys
import wave
from pathlib import Path
import numpy as np
from scipy import signal
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools'))
import sounds
RATE = 32728
# Recording IDs, authors and licences for <number>.wav are in licenses/Inputs.md.
FROM = ROOT.parents[1] / "inputs/audio/fsd"
if not FROM.is_dir():
    FROM = next((p / 'toys-070/touch/sources/fsd' for p in ROOT.parents if (p / 'toys-070').exists()), Path('.'))


def unit(x):
    return x / (np.abs(x).max() + 1e-9)


def cut(number, at, ms, out=14):
    """From `at` seconds on, `ms` long, the last `out` of them fading"""
    with wave.open(str(FROM / f'{number}.wav')) as w:
        wide, rate, ch = w.getsampwidth(), w.getframerate(), w.getnchannels()
        w.setpos(max(0, int((at - .002) * rate)))
        raw = np.frombuffer(w.readframes(int((ms / 1000 + .004) * rate)), np.uint8).reshape(-1, wide)
    x = np.zeros(len(raw), np.int64)
    for i in range(wide):
        x |= raw[:, i].astype(np.int64) << 8 * i
    x = (x ^ 1 << 8 * wide - 1) - (1 << 8 * wide - 1) if wide > 1 else x - 128
    x = signal.resample_poly(x.reshape(-1, ch).mean(1), RATE, rate)
    n, m = int(.0008 * RATE), int(out / 1000 * RATE)
    x = x - x.mean()
    x[:n] *= np.linspace(0, 1, n)
    x[-m:] *= np.linspace(1, 0, m) ** 2
    return x


def pitch(x, k):
    """Higher and shorter by `k`, as from a smaller thing"""
    return signal.resample(x, max(8, int(len(x) / k)))


def band(x, lo, hi):
    return signal.sosfilt(signal.butter(2, (lo, hi), 'bp', fs=RATE, output='sos'), x)


def soft(x, hz):
    """Duller: nothing above about `hz`"""
    return signal.sosfilt(signal.butter(2, hz, 'lp', fs=RATE, output='sos'), x)


def body(ms, *tones):
    """A struck body: (Hz, level, ms until a tenth of it is left) for each of its tones. Not in simple ratios, and short."""
    t = np.arange(int(ms / 1000 * RATE)) / RATE
    return sum(g * np.sin(2 * np.pi * f * t + .3) * 10 ** (-t / (d / 1000)) for f, g, d in tones)


def plastic(k=1., ms=60):
    """Two thin halves: dull, no single tone. `k` larger: a smaller thing"""
    return body(ms, *((f * k, g, d) for f, g, d in ((1130, 1, 9), (1690, .8, 7), (2380, .6, 6), (3650, .35, 4), (520, .5, 12))))


def tin(k=1., ms=70, long=1.):
    """A thin bent sheet of metal"""
    return body(ms, *((f * k, g, d * long) for f, g, d in ((2350, .45, 13), (3480, 1, 11), (4910, .8, 9), (6630, .55, 7), (8420, .3, 5))))


def hiss(ms, seed, lo=900, hi=6000):
    return band(np.random.default_rng(seed).standard_normal(int(ms / 1000 * RATE)), lo, hi)


def swell(x):
    """Comes and goes: a rub, not a knock"""
    return x * np.hanning(len(x))


def mix(*parts):
    """(sound, level, ms later)"""
    out = np.zeros(max(int(t / 1000 * RATE) + len(x) for x, _, t in parts))
    for x, g, t in parts:
        i = int(t / 1000 * RATE)
        out[i:i + len(x)] += unit(x) * g
    return out


class Sounds:
    def __init__(self, name):
        self.id, self.pack, self.lists = name, sounds.Pack(name), []

    def add(self, name, level, *takes, ms=120, half=False):
        """`level`: beside the other sounds of this toy as it is in the hand; at least five takes of what is heard often.
        `half`: nothing in it lies above 7 kHz, so half the samples are enough. → `NAME: [u16; n]` for `Voice::takes`"""
        for i, x in enumerate(takes):
            x = signal.sosfilt(signal.butter(1, 90, 'hp', fs=RATE, output='sos'), x[:int(ms / 1000 * RATE)])
            x = signal.resample_poly(x, 1, 2) if half else x
            x = unit(x - x.mean())
            x[:12] *= np.linspace(0, 1, 12)
            m = min(len(x) // 3, int(.02 * RATE / (1 + half)))
            x[-m:] *= np.linspace(1, 0, m) ** 2
            self.pack.add(f'{name}{i}', x * level, RATE // (1 + half))
        self.lists.append((name, len(takes)))

    def save(self):
        self.pack.save()
        rs = self.pack.home / f'{self.id}_snd.rs'
        more = ''.join(f'pub const {n}: [u16; {k}] = [{", ".join(f"{n}{i}" for i in range(k))}];\n' for n, k in self.lists)
        rs.write_text(rs.read_text(encoding='utf-8') + '\n' + more, encoding='utf-8', newline='\n')
