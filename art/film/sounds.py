# SPDX-License-Identifier: GPL-3.0-only
"""The sounds of the films: a tape goes into the recorder and comes out, tapes knock on each other, rubber keys. Everything is made
here from filtered noise and short ringing.
    python art/film/sounds.py"""
import sys
from pathlib import Path
import numpy as np
from scipy.signal import butter, sosfilt
sys.path[:0] = [str(Path(__file__).resolve().parents[2] / 'tools')]
import sounds

LOW, HIGH = 16364, 32728
dice = np.random.default_rng(1987)


def band(x, rate, a, b):
    return sosfilt(butter(2, [a, min(b, rate * .47)], 'band', fs=rate, output='sos'), x)


def knock(rate, ms, tones, soft=.3):
    """Plastic that is hit: a few tones that die away at once, and the noise of the touch"""
    n = int(rate * ms / 1000)
    t = np.arange(n) / rate
    x = sum(a * np.sin(2 * np.pi * f * dice.uniform(.96, 1.04) * t + dice.uniform(0, 6)) * np.exp(-t * d) for f, a, d in tones)
    x = x + soft * band(dice.normal(size=n), rate, 900, 7000) * np.exp(-t * 420)
    return x * np.minimum(1, t * 3000) * np.minimum(1, (n - np.arange(n)) / (rate * .004))


def put(to, x, at, rate, a=1.):
    i = int(at * rate)
    n = min(len(x), len(to) - i)
    to[i:i + n] += a * x[:n]


def level(x, top):
    return x / np.abs(x).max() * top


BODY = [(310, .9, 60), (740, .5, 90), (1530, .25, 140)]
METAL = [(420, .8, 45), (1180, .5, 60), (2650, .25, 80), (4100, .12, 120)]


def goes_in(k):
    x = np.zeros(int(LOW * .98))
    n = int(LOW * (.30 + .03 * k))
    slide = band(dice.normal(size=n), LOW, 500, 3200) * np.sin(np.linspace(0, np.pi, n)) ** .7 * (1 + .5 * np.sin(np.arange(n) * .011))
    put(x, slide, .01, LOW, .16)
    put(x, knock(LOW, 90, BODY), .02 + .01 * k, LOW, .35)                  # the flap
    put(x, knock(LOW, 160, METAL), .33 + .03 * k, LOW, .9)                 # it sits
    put(x, knock(LOW, 120, BODY), .47 + .02 * k, LOW, .7)
    t = np.arange(len(x)) / LOW
    motor = (np.sin(2 * np.pi * 118 * t) + .5 * np.sin(2 * np.pi * 237 * t + 1) + .7 * band(dice.normal(size=len(x)), LOW, 200, 900))
    x += .05 * motor * np.clip((t - .45) * 6, 0, 1) * np.clip((.97 - t) * 4, 0, 1)
    return level(x, .8)


def comes_out(k):
    x = np.zeros(int(LOW * .62))
    put(x, knock(LOW, 140, METAL), .01, LOW, .8)
    n = int(LOW * .26)
    put(x, band(dice.normal(size=n), LOW, 500, 3000) * np.sin(np.linspace(0, np.pi, n)), .10, LOW, .14)
    put(x, knock(LOW, 110, BODY), .36 + .02 * k, LOW, .6)
    return level(x, .7)


s = sounds.Pack('film')
for i in range(3):
    s.add(f'IN{i}', goes_in(i), LOW)
for i in range(2):
    s.add(f'OUT{i}', comes_out(i), LOW)
for i in range(5):
    s.add(f'TAPE{i}', level(knock(HIGH, 85, BODY, .5), .55), HIGH)
for i in range(5):
    s.add(f'KEY{i}', level(knock(HIGH, 45, [(190, .8, 130), (520, .4, 190)], .14), .5), HIGH)
s.save()
