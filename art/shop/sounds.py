# SPDX-License-Identifier: MIT
"""Sounds of the theme Record Shop:   python art/shop/sounds.py

Nothing is recorded and nothing hums: a thing that is struck rings in a few damped modes, paper and cardboard are noise in many small
uneven grains. All of it is dry and close, a little dull like an old cassette.
"""
import sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, sosfilt

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / 'tools'))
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


def touch(s, lo, hi, fall):
    """The noise of two surfaces that meet"""
    t = np.arange(int(s * RATE)) / RATE
    return band(rng.standard_normal(len(t)), lo, hi) * np.exp(-t / fall) * (1 - np.exp(-t / .0003))


def rustle(s, lo, hi, grains, shape, each=.004):
    """Fibres that let go one after the other: `shape` says how likely that is from the beginning (0) to the end (1)."""
    n = int(s * RATE)
    k = np.linspace(0, 1, 400)
    p = np.maximum(shape(k), 0)
    env = np.zeros(n)
    for at in rng.choice(k, grains, p=p / p.sum()):
        i, d = int((at + rng.uniform(-.002, .002)) * n), each * rng.uniform(.4, 1.8)
        m = np.arange(int(d * 6 * RATE))
        g = np.exp(-m / (d * RATE)) * (1 - np.exp(-m / (.0004 * RATE))) * rng.exponential(1.)
        i = max(i, 0)
        env[i:i + len(g)] += g[:max(n - i, 0)][:len(env[i:i + len(g)])]
    slow = np.interp(np.linspace(0, 1, n), k, shape(k) / max(p.max(), 1e-9))
    return band(rng.standard_normal(n), lo, hi) * (env * .75 + slow * .25 * env.max(initial=1e-9)) / max(env.max(), 1e-9)


def mix(*parts):
    """(start in seconds, loudness, samples)..."""
    n = max(int(at * RATE) + len(x) for at, _, x in parts)
    out = np.zeros(n)
    for at, a, x in parts:
        i = int(at * RATE)
        out[i:i + len(x)] += a * x / max(np.abs(x).max(), 1e-9)
    return out


def finish(x, peak):
    """What years do to it: nothing above 8 kHz, no rumble, a trace of tape in the loud parts; then a soft end."""
    x = sosfilt(butter(2, (90, 8000), 'band', fs=RATE, output='sos'), np.concatenate([x, silence(.004)]))
    x = np.tanh(1.4 * x / np.abs(x).max())
    n = min(int(.018 * RATE), len(x) // 3)
    x[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    x[:16] *= np.linspace(0, 1, 16)
    x -= x.mean() * np.hanning(len(x)) * 2
    return x * peak / np.abs(x).max()


bell = lambda m, w: lambda k: np.exp(-((k - m) / w) ** 2)
pine = lambda f, a=1.: [(f, .024, a), (f * 1.19, .016, .5 * a), (f * 1.83, .015, .55 * a), (f * 2.71, .010, .34 * a), (f * 4.1, .006, .2 * a)]

SOUNDS = dict(
    # a divider is pushed over: cardboard along wood, and it leans against the next one
    TAB=(.34, lambda: mix((0, .5, rustle(.085, 900, 4200, 26, bell(.45, .3))), (.052, 1., struck(.13, pine(395), .0016)), (.052, .35, touch(.03, 500, 2600, .005)))),
    # a strip of paper is moved
    ROW=(.16, lambda: mix((0, 1., rustle(.052, 1800, 5600, 9, bell(.3, .25), .003)))),
    # a record comes up out of the box
    OPEN=(.30, lambda: mix((0, .8, rustle(.23, 700, 3600, 60, bell(.5, .28))), (0, .45, struck(.09, [(172, .02, 1), (318, .014, .5)], .002)), (.19, .3, rustle(.05, 2200, 6000, 8, bell(.4, .3), .003)))),
    # and goes down again, onto the bottom
    CLOSE=(.32, lambda: mix((0, .6, rustle(.15, 600, 3000, 40, bell(.4, .3))), (.125, 1., struck(.15, pine(248), .0022)), (.125, .3, touch(.04, 300, 1500, .008)))),
    # an aluminium button goes down to its stop: a spring, a felt washer
    PRESS=(.36, lambda: mix((0, .22, touch(.012, 1800, 5200, .002)), (.007, 1., struck(.085, [(186, .017, 1.), (437, .011, .55), (1130, .006, .3), (2380, .0045, .16)], .0009)))),
    RELEASE=(.20, lambda: mix((0, 1., struck(.055, [(322, .010, 1.), (764, .007, .6), (1870, .004, .35)], .0007)), (0, .4, touch(.014, 1500, 5000, .0025)))),
    # a lever of a switch
    ON=(.32, lambda: mix((0, .45, struck(.03, [(910, .005, 1.), (2140, .003, .5)], .0004)), (.021, 1., struck(.07, [(428, .013, 1.), (1015, .008, .6), (2460, .004, .3)], .0005)), (.021, .3, touch(.012, 1600, 5600, .002)))),
    OFF=(.28, lambda: mix((0, .4, struck(.03, [(735, .005, 1.), (1690, .003, .4)], .0005)), (.017, 1., struck(.075, [(296, .015, 1.), (702, .009, .55), (1720, .004, .22)], .0008)))),
    # a price tag is tied on: thread through card, a tap
    PUSH=(.30, lambda: mix((0, .8, rustle(.07, 1700, 5200, 15, bell(.35, .3), .0035)), (.058, 1., struck(.06, [(355, .012, 1.), (870, .007, .5)], .0014)), (.058, .5, touch(.03, 900, 3600, .005)))),
    UNPUSH=(.24, lambda: mix((0, .7, touch(.022, 1100, 3800, .004)), (.012, 1., rustle(.085, 1500, 4600, 17, bell(.35, .35), .0035)))),
    # a key of the label maker: plastic, and one tooth of the wheel
    KEY=(.26, lambda: mix((0, 1., struck(.045, [(530, .008, 1.), (1240, .006, .8), (2790, .003, .35)], .0005)), (0, .5, touch(.012, 1400, 5200, .002)), (.027, .28, struck(.016, [(1630, .003, 1.), (3350, .002, .5)], .0003)))),
    # a foil star is pressed on
    STAR=(.26, lambda: mix((0, .55, rustle(.075, 2600, 7000, 20, lambda k: k ** 1.5, .002)), (.078, 1., touch(.05, 420, 2100, .009)), (.078, .5, struck(.05, [(262, .012, 1.), (610, .006, .4)], .002)))),
    # one sleeve falls against the next
    FLIP=(.24, lambda: mix((0, .5, rustle(.03, 1200, 4600, 7, bell(.4, .3), .003)), (.016, 1., struck(.07, [(207, .013, 1.), (392, .010, .7), (815, .005, .35)], .0018)), (.016, .5, touch(.03, 600, 2700, .006)))),
    # knuckles on the counter
    STOP=(.26, lambda: mix((0, 1., struck(.13, pine(308), .0026)), (0, .4, touch(.02, 300, 1400, .005)))),
)

if __name__ == '__main__':
    p = sounds.Pack('shop')
    for name, (peak, make) in SOUNDS.items():
        p.add(name, finish(make(), peak), RATE)
    p.save()
