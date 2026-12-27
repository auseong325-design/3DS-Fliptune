# SPDX-License-Identifier: MIT
"""The three sounds of the savers, made here: a leaf that falls on its stop, a drop, the last drop. python art/savers/sounds.py

Leaf: thin plastic, a slap of 1 to 4 kHz that is gone after 15 ms, the shell answers at 300 to 700 Hz, one small second touch.
Drop: hardly any slap; the air bubble under the surface rings, 700 to 1500 Hz, rising a little while it dies (Minnaert)."""
import sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, sosfiltfilt
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
import sounds

R = 32728
rng = np.random.default_rng(7)


def time(ms):
    return np.arange(int(R * ms / 1000)) / R


def band(x, lo, hi):
    return sosfiltfilt(butter(2, [lo, hi], 'band', fs=R, output='sos'), x)


def mode(t, f, decay, phase=0.):
    return np.sin(2 * np.pi * f * t + phase) * np.exp(-t / decay)


def at(x, ms, y, k=1.):
    i = int(R * ms / 1000)
    n = min(len(y), len(x) - i)
    x[i:i + n] += y[:n] * k


def end(x, peak, fade=25):
    x = x - np.linspace(0, 1, len(x)) * 0 - x.mean()
    n = int(R * fade / 1000)
    x[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    m = int(R * .0008)
    x[:m] *= np.linspace(0, 1, m)
    return x / np.abs(x).max() * peak


def flap():
    t = time(170)
    x = np.zeros(len(t))
    rush = band(rng.standard_normal(len(t)), 700, 2600) * np.exp(-((t - .030) / .014) ** 2)      # air under the leaf
    x += rush * .05
    hit = band(rng.standard_normal(len(t)), 1100, 4200) * np.exp(-t / .0042) * 1.0
    hit += mode(t, 1420, .0065) * .55 + mode(t, 2230, .0045, .7) * .35
    hit += mode(t, 330, .020) * .42 + mode(t, 545, .015, 1.1) * .34 + mode(t, 760, .010, .4) * .2
    at(x, 42, hit)
    again = band(rng.standard_normal(len(t)), 1300, 3600) * np.exp(-t / .003) + mode(t, 1510, .005) * .5 + mode(t, 360, .012) * .4
    at(x, 100, again, .22)
    return end(x, .42)


def bubble(ms, f, rise, decay, slap):
    t = time(ms)
    x = np.zeros(len(t))
    at(x, 0, band(rng.standard_normal(len(t)), 1800, 5200) * np.exp(-t / .0016) * slap)
    phase = 2 * np.pi * np.cumsum(f * (1 + rise * (1 - np.exp(-t / .03)))) / R
    on = 1 - np.exp(-t / .0035)
    at(x, 9, np.sin(phase) * on * np.exp(-t / decay))
    return x


def drop():
    x = bubble(190, 860, .42, .030, .16)
    y = bubble(190, 1370, .30, .014, 0)                      # a smaller bubble right after
    at(x, 21, y, .22)
    return end(x, .30)


def last():
    x = bubble(590, 610, .30, .070, .10)
    at(x, 26, bubble(560, 980, .22, .034, 0), .20)
    dry = x.copy()
    for ms, k in ((31, .20), (53, .15), (79, .12), (113, .09), (151, .065), (199, .045), (257, .03)):      # the room, soft
        at(x, ms, band(dry, 200, 1500), k)
    return end(x, .34, 180)


if __name__ == '__main__':
    p = sounds.Pack('savers')
    p.add('FLAP', flap(), R)
    p.add('DROP', drop(), R)
    p.add('LAST', last(), R)
    p.save()
