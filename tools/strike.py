# SPDX-License-Identifier: MIT
"""How things sound: struck, touched, rustled. For `art/<group>/sounds.py`; nothing is recorded, nothing hums, nothing beeps.

    mix((0, .4, touch(.012, 1800, 5200, .002)), (.007, 1., struck(.085, [(186, .017, 1.), (437, .011, .55)], .0009)))
    pack('matte', dict(PRESS=(.30, lambda: mix(...)), ...))     # (loudness, a function that makes it)

What things do: a wooden knock rings at 300 to 900 Hz for 20 to 60 ms; hard plastic at 500 to 3000 Hz for 4 to 12 ms; metal has many modes
that are no multiples of each other and ring for 80 ms and more; rubber hardly rings: 90 to 250 Hz, 8 to 15 ms, soft touch; glass 2 to 6 kHz,
30 to 120 ms, quiet; paper is noise at 1.5 to 6 kHz in some ten uneven grains; a drop slides from 600 up to 1400 Hz in 40 ms (`slide`).
"""
import sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, sosfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sounds

RATE = 32728
rng = np.random.default_rng(1978)


def silence(s):
    return np.zeros(int(s * RATE))


def band(x, lo, hi, order=2):
    return sosfilt(butter(order, (lo, hi), 'band', fs=RATE, output='sos'), x)


def struck(s, modes, soft=.0008):
    """`modes`: (Hz, seconds until it has fallen to a third, loudness). `soft`: how long the touch lasts; longer is duller."""
    t = np.arange(int(s * RATE)) / RATE
    x = sum(a * np.exp(-t / d) * np.sin(2 * np.pi * f * t + p) for (f, d, a), p in zip(modes, rng.uniform(0, .5, len(modes))))
    return x * (1 - np.exp(-t / soft))


def slide(s, f0, f1, fall, soft=.001):
    """A tone that goes from f0 to f1: a drop, a spring, a small motor"""
    t = np.arange(int(s * RATE)) / RATE
    f = f1 + (f0 - f1) * np.exp(-t / (s / 3))
    return np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t / fall) * (1 - np.exp(-t / soft))


def touch(s, lo, hi, fall):
    """The noise of two surfaces that meet"""
    t = np.arange(int(s * RATE)) / RATE
    return band(rng.standard_normal(len(t)), lo, hi) * np.exp(-t / fall) * (1 - np.exp(-t / .0003))


def rustle(s, lo, hi, grains, shape, each=.004):
    """Many small touches one after the other: `shape` says how likely that is from the beginning (0) to the end (1)."""
    n = int(s * RATE)
    k = np.linspace(0, 1, 400)
    p = np.maximum(shape(k), 0)
    env = np.zeros(n)
    for at in rng.choice(k, grains, p=p / p.sum()):
        i, d = max(int((at + rng.uniform(-.002, .002)) * n), 0), each * rng.uniform(.4, 1.8)
        m = np.arange(int(d * 6 * RATE))
        g = np.exp(-m / (d * RATE)) * (1 - np.exp(-m / (.0004 * RATE))) * rng.exponential(1.)
        env[i:i + len(g)] += g[:max(n - i, 0)][:len(env[i:i + len(g)])]
    slow = np.interp(np.linspace(0, 1, n), k, shape(k) / max(p.max(), 1e-9))
    return band(rng.standard_normal(n), lo, hi) * (env * .75 + slow * .25 * env.max(initial=1e-9)) / max(env.max(), 1e-9)


def bell(middle, wide):
    """A shape for `rustle`"""
    return lambda k: np.exp(-((k - middle) / wide) ** 2)


def mix(*parts):
    """(start in seconds, loudness, samples)..."""
    out = np.zeros(max(int(at * RATE) + len(x) for at, _, x in parts))
    for at, a, x in parts:
        i = int(at * RATE)
        out[i:i + len(x)] += a * x / max(np.abs(x).max(), 1e-9)
    return out


def finish(x, peak, lo=90, hi=8000, warm=1.4):
    """No rumble, nothing shrill, a trace of tape in the loud parts; then a soft end."""
    x = sosfilt(butter(2, (lo, hi), 'band', fs=RATE, output='sos'), np.concatenate([x, silence(.004)]))
    x = np.tanh(warm * x / np.abs(x).max())
    n = min(int(.018 * RATE), len(x) // 3)
    x[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    x[:16] *= np.linspace(0, 1, 16)
    x -= x.mean() * np.hanning(len(x)) * 2
    return x * peak / np.abs(x).max()


# all that a theme has to have (`skin::Touch`)
NAMES = 'TAB ROW OPEN CLOSE PRESS RELEASE ON OFF PUSH UNPUSH KEY STAR FLIP STOP'.split()


def pack(group, table, **how):
    missing = [n for n in NAMES if n not in table]
    if missing:
        sys.exit(f'no sound for {" ".join(missing)}')
    p = sounds.Pack(group)
    for name in NAMES:
        peak, make = table[name]
        p.add(name, finish(make(), peak, **how), RATE)
    p.save()
