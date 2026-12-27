# SPDX-License-Identifier: MIT
"""Sounds of the theme Lagoon CD:   python art/lagoon/sounds.py

A drop is what is heard of one: hardly any splash, then the small bubble it leaves under the water, a pure tone that rises while the
bubble comes up to the surface. Gel is the same tone much lower and falling. A case is thin hard plastic, struck once. Nothing here is
recorded, nothing plays a tune, and every sound is one piece.
"""
import sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, sosfilt

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
import sounds

RATE = 32728
rng = np.random.default_rng(2004)


def clock(s):
    return np.arange(int(s * RATE)) / RATE


def fade(x):
    """The last two fifths go down to nothing, so that no tail is cut"""
    n = 2 * len(x) // 5
    return x * np.concatenate([np.ones(len(x) - n), np.cos(np.linspace(0, np.pi / 2, n)) ** 2])


def noise(s, lo, hi, fall, soft=.0004):
    t = clock(s)
    x = sosfilt(butter(2, (lo, hi), 'band', fs=RATE, output='sos'), rng.standard_normal(len(t)))
    return fade(x * np.exp(-t / fall) * (1 - np.exp(-t / soft)))


def tone(lo, hi, s, fall, soft=.0015, bend=1.6, second=.05):
    """From `lo` to `hi` Hz in `s` seconds, fallen to a third after `fall`. `bend`: how late the pitch moves"""
    t = clock(s)
    f = lo * (hi / lo) ** ((t / s) ** bend)
    p = 2 * np.pi * np.cumsum(f) / RATE
    body = np.sin(p) + second * np.sin(2 * p + .4) * np.exp(-t / (fall * .4))
    return fade(body * np.exp(-t / fall) * (1 - np.exp(-t / soft)))


def drop(lo, hi, s, fall, splash=.16, wait=.009):
    """The splash first, then the bubble, and very quietly a smaller one it has thrown off"""
    small = .5 * s
    return mix((0, splash, noise(.014, 1600, 5200, .0028)), (wait, 1., tone(lo, hi, s, fall)),
               (wait + .55 * s, .10, tone(hi * 1.12, hi * 1.35, small, fall * .45)))


def plastic(modes, soft=.0003):
    """`modes`: (Hz, seconds until it has fallen to a third, loudness). Two thin walls are never quite the same."""
    t = clock(max(d for _, d, _ in modes) * 6)
    x = sum(a * np.exp(-t / d) * (np.sin(2 * np.pi * f * t + p) + .5 * np.sin(2 * np.pi * f * 1.031 * t)) for (f, d, a), p in zip(modes, rng.uniform(0, .5, len(modes))))
    return x * (1 - np.exp(-t / soft))


def mix(*parts):
    """(start in seconds, loudness, samples)..."""
    out = np.zeros(max(int(at * RATE) + len(x) for at, _, x in parts))
    for at, a, x in parts:
        i = int(at * RATE)
        out[i:i + len(x)] += a * x / max(np.abs(x).max(), 1e-9)
    return out


def finish(x, peak):
    """No rumble, nothing sharp, a little of the room above the water, and an end that has faded by itself."""
    x = np.concatenate([x, np.zeros(int(.045 * RATE))])
    wet = sosfilt(butter(1, (500, 3200), 'band', fs=RATE, output='sos'), x)
    for ms, a in ((11.3, .10), (18.9, .07), (29.7, .045)):
        n = int(ms * RATE / 1000)
        x[n:] += a * wet[:-n]
    x = sosfilt(butter(2, (110, 7000), 'band', fs=RATE, output='sos'), x)
    n = len(x) // 3
    x[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    x[:16] *= np.linspace(0, 1, 16)
    x -= x.mean() * np.hanning(len(x)) * 2
    return x * peak / np.abs(x).max()


SOUNDS = dict(
    # one drop into still water
    TAB=(.26, lambda: drop(1010, 1420, .085, .026)),
    # a much smaller one
    ROW=(.13, lambda: drop(1720, 2140, .045, .013, splash=.08, wait=.004)),
    # the lid of a case lets go of its two dents
    OPEN=(.24, lambda: mix((0, .55, plastic([(1980, .0035, 1.), (3420, .0025, .7), (5150, .0015, .4)])), (.017, 1., plastic([(760, .009, 1.), (1610, .006, .7), (2870, .004, .45)], .0006)), (.012, .22, noise(.05, 900, 3400, .014, .006)))),
    # and is pressed shut
    CLOSE=(.27, lambda: mix((0, .25, noise(.02, 700, 2600, .006, .003)), (.012, 1., plastic([(515, .011, 1.), (1180, .007, .75), (2360, .004, .4), (3900, .002, .2)], .0005)))),
    # gel gives way under a finger, and comes back
    PRESS=(.32, lambda: mix((0, 1., tone(415, 268, .085, .024, .0032, .6, .12)), (0, .10, noise(.02, 700, 2400, .005, .001)))),
    RELEASE=(.19, lambda: mix((0, 1., tone(455, 640, .06, .016, .0028, .8, .10)), (0, .08, noise(.014, 900, 2800, .004, .001)))),
    # up, down
    ON=(.24, lambda: drop(1180, 1850, .080, .024, splash=.12, wait=.006)),
    OFF=(.23, lambda: drop(980, 860, .070, .019, splash=.12, wait=.006)),
    # a drop that stays hanging where it was put: the deepest and longest
    PUSH=(.27, lambda: drop(900, 1560, .090, .032, splash=.20, wait=.011)),
    # it lets go
    UNPUSH=(.21, lambda: mix((0, 1., tone(1240, 905, .060, .017, .0022, .9)), (.004, .10, noise(.02, 1300, 4200, .004, .001)))),
    # a small gel key
    KEY=(.21, lambda: mix((0, 1., tone(690, 560, .042, .0105, .0016, .7, .16)), (0, .16, noise(.010, 1400, 4600, .0022)))),
    # light on the water: the highest drop, with a trace of glass
    STAR=(.21, lambda: mix((0, 1., drop(1660, 2200, .090, .030, splash=.10, wait=.005)), (.006, .14, plastic([(4310, .016, 1.), (5890, .010, .5)], .001)))),
    # one case falls against the next
    FLIP=(.17, lambda: mix((0, 1., plastic([(1130, .0050, 1.), (2240, .0036, .7), (3720, .0020, .35)], .0005)), (0, .30, tone(330, 300, .03, .008, .001)))),
    # the wall of the basin
    STOP=(.25, lambda: mix((0, 1., tone(262, 196, .085, .021, .0035, .6, .18)), (0, .08, noise(.02, 400, 1500, .006, .002)))),
)

if __name__ == '__main__':
    p = sounds.Pack('lagoon')
    for name, (peak, make) in SOUNDS.items():
        p.add(name, finish(make(), peak), RATE)
    p.save()
