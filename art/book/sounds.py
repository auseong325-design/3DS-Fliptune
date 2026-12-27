# SPDX-License-Identifier: MIT
"""Sounds of paper. A sheet that bends does not hiss: it gives way in many small steps, a few of them much stronger than the
rest, and each one rings through the sheet for a moment. So every sound is a rain of single cracks whose number follows the
hand, sent through the few tones the piece of paper has of its own."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools'))
import sounds  # noqa: E402

RATE = 32728


def curve(points, n):
    """Straight lines through (second, value)"""
    t, v = zip(*points)
    return np.interp(np.arange(n) / RATE, t, v)


def cracks(rng, n, often, strength=1.6, dry=0.0006):
    """`often`: cracks a second at every moment. Few are strong, most are weak; each is over in under a millisecond."""
    out = np.zeros(n + 256)
    at = np.flatnonzero(rng.random(n) < np.asarray(often) / RATE)
    for i in at:
        size = min((1 - rng.random()) ** (-1 / strength), 9.0) * rng.choice([-1, 1])
        long = max(4, int(RATE * dry * rng.uniform(0.5, 2.0)))
        k = np.arange(long)
        out[i:i + long] += size * np.exp(-k * 5.0 / long) * np.cos(k * rng.uniform(0.5, 1.9))
    return out[:n]


def tone(x, f, long):
    """`x` through something that rings at `f` for `long` seconds"""
    r = np.exp(-1 / (RATE * long))
    a, b, g = 2 * r * np.cos(2 * np.pi * f / RATE), -r * r, 1 - r
    y1 = y2 = 0.0
    out = np.empty_like(x)
    for i, v in enumerate(x):
        y = g * v + a * y1 + b * y2
        out[i], y2, y1 = y, y1, y
    return out * 2


def body(x, tones, dry=0.35):
    return dry * x + sum(g * tone(x, f, long) for f, long, g in tones)


def knock(n, at, f, long, strength):
    """Something with weight comes to rest on the table."""
    t = np.arange(n) / RATE - at
    k = np.where(t < 0, 0, np.exp(-np.maximum(t, 0) / long) * np.sin(2 * np.pi * f * np.maximum(t, 0) * (1 + 0.25 * np.exp(-np.maximum(t, 0) / 0.006))))
    return strength * k


def low(x, f):
    """Without the hardest edge"""
    a, y = 1 - np.exp(-2 * np.pi * f / RATE), 0.0
    out = np.empty_like(x)
    for i, v in enumerate(x):
        y += a * (v - y)
        out[i] = y
    return out


def even(x, most=4.5):
    """The rare hardest cracks of a sheet bent back: alone they would be ticks, not paper"""
    most *= np.sqrt((x ** 2).mean())
    return most * np.tanh(x / most)


def done(x, peak):
    n = len(x)
    x = x - low(x, 40.0)
    x *= np.minimum(1, np.arange(n) / 24) * np.minimum(1, (n - 1 - np.arange(n)) / (RATE * 0.012))
    x -= x.mean() * np.hanning(n) * 2
    return x * peak / np.abs(x).max()


SHEET = [(780, 0.004, 1.2), (1450, 0.003, 1.0), (2600, 0.002, 0.8)]
BOARD = [(410, 0.007, 1.8), (930, 0.004, 1.0), (1900, 0.002, 0.5)]
CLOTH = [(520, 0.003, 1.4), (1100, 0.002, 0.7)]


def make():
    p = sounds.Pack('book')

    def add(name, long, peak, f):
        n = int(RATE * long)
        p.add(name, done(f(np.random.default_rng(sum(map(ord, name)) * 77), n), peak))

    def page(rng, n):
        # Lifted at its corner, carried over, laid down
        lift = cracks(rng, n, curve([(0, 900), (0.03, 2600), (0.08, 500), (0.12, 0)], n))
        over = cracks(rng, n, curve([(0.04, 0), (0.14, 9000), (0.21, 7000), (0.26, 0)], n), 3.0, 0.0010)
        down = cracks(rng, n, curve([(0.23, 0), (0.25, 7000), (0.27, 1500), (0.34, 0)], n), 1.8)
        air = low(over, 2200) * curve([(0, 0), (0.15, 1.6), (0.26, 0.3), (0.4, 0)], n)
        return even(body(low(0.8 * lift + 1.1 * down, 7000), SHEET) + air) + knock(n, 0.250, 150, 0.018, 1.6)

    def tap(rng, n):
        return body(low(cracks(rng, n, curve([(0, 9000), (0.006, 1200), (0.03, 0)], n)), 5000), BOARD) + knock(n, 0.001, 240, 0.009, 1.3)

    def unfold(rng, n):
        # Three folds spring open, the last one widest
        x = np.zeros(n)
        for at, k in [(0.0, 0.6), (0.075, 0.8), (0.16, 1.1)]:
            x += k * cracks(rng, n, curve([(at, 0), (at + 0.008, 8000), (at + 0.04, 1500), (at + 0.075, 0)], n))
        return even(body(low(x, 7500), SHEET)) + knock(n, 0.165, 210, 0.012, 0.9)

    def fold(rng, n):
        # Closed, and a nail along the fold
        x = cracks(rng, n, curve([(0, 6000), (0.05, 1600), (0.09, 0)], n))
        nail = cracks(rng, n, curve([(0.09, 0), (0.10, 5200), (0.17, 6400), (0.19, 0)], n), 4.0, 0.0008)
        return even(body(low(x + 0.7 * nail, 6000), SHEET)) + knock(n, 0.075, 190, 0.012, 1.2)

    def press(rng, n):
        # A patch of felt goes down, its thread holds
        x = cracks(rng, n, curve([(0, 5000), (0.012, 2000), (0.04, 0)], n), 2.5, 0.0014)
        return body(low(x, 2600), CLOTH) + knock(n, 0.002, 170, 0.013, 2.0)

    def lift(rng, n):
        x = cracks(rng, n, curve([(0, 3500), (0.015, 1500), (0.04, 0)], n), 2.5, 0.0012)
        return body(low(x, 3600), CLOTH) + knock(n, 0.001, 290, 0.008, 0.9)

    def ring(rng, n):
        # A ring of card is put over a peg
        x = cracks(rng, n, curve([(0, 7000), (0.005, 800), (0.030, 600), (0.032, 9000), (0.038, 700), (0.08, 0)], n))
        t = np.arange(n) / RATE
        hollow = sum(g * np.sin(2 * np.pi * f * np.maximum(t - 0.032, 0)) * np.exp(-np.maximum(t - 0.032, 0) / d)
                     for f, d, g in [(1130, 0.011, 1.0), (1790, 0.007, 0.5), (2870, 0.004, 0.3)])
        return body(low(x, 7000), BOARD) + 1.2 * hollow + knock(n, 0.032, 260, 0.010, 1.0)

    def unring(rng, n):
        x = cracks(rng, n, curve([(0, 6000), (0.006, 1800), (0.05, 0)], n))
        t = np.arange(n) / RATE
        return body(low(x, 6000), BOARD) + 0.8 * np.sin(2 * np.pi * 870 * t) * np.exp(-t / 0.009) + knock(n, 0.001, 210, 0.009, 0.8)

    def ribbon(rng, n):
        # Woven cloth between two sheets: thread after thread, faster and faster
        step = curve([(0, 260), (0.10, 620), (0.15, 420)], n) * (1 + 0.12 * np.interp(np.arange(n), np.arange(0, n + 200, 200), rng.standard_normal(n // 200 + 2)))
        beat = np.diff(np.floor(np.cumsum(step) / RATE), prepend=0) * rng.uniform(0.4, 1.0, n)
        x = np.convolve(beat, np.exp(-np.arange(60) / 14.0) * np.cos(np.arange(60) * 0.7))[:n] * 3 + 0.5 * cracks(rng, n, 2500, 3.0)
        return body(low(x * curve([(0, 0.2), (0.05, 1), (0.13, 0.7), (0.17, 0)], n), 4200), CLOTH) + knock(n, 0.140, 230, 0.009, 0.8)

    def snip(rng, n):
        # Two blades slide through paper and meet
        slide = cracks(rng, n, curve([(0, 1500), (0.07, 9000), (0.085, 0)], n), 2.6, 0.0004)
        x = body(slide, [(3900, 0.0012, 0.8), (6400, 0.0008, 0.6)])
        t = np.maximum(np.arange(n) / RATE - 0.086, 0)
        meet = sum(g * np.sin(2 * np.pi * f * t) * np.exp(-t / d) for f, d, g in [(2350, 0.006, 1.0), (4180, 0.004, 0.8), (6900, 0.0025, 0.5)])
        return 0.6 * x + 2.2 * meet + knock(n, 0.086, 330, 0.006, 1.0)

    def flip(rng, n):
        # One sleeve falls against the next
        x = cracks(rng, n, curve([(0, 2500), (0.012, 9000), (0.020, 1200), (0.045, 0)], n))
        return body(low(x, 5200), BOARD) + knock(n, 0.013, 200, 0.009, 1.5)

    def edge(rng, n):
        return body(low(cracks(rng, n, curve([(0, 5000), (0.010, 600), (0.04, 0)], n)), 2400), BOARD) + knock(n, 0.001, 125, 0.016, 2.2)

    add('PAGE', 0.34, 0.32, page)
    add('TAP', 0.045, 0.30, tap)
    add('UNFOLD', 0.25, 0.28, unfold)
    add('FOLD', 0.21, 0.28, fold)
    add('PRESS', 0.060, 0.36, press)
    add('LIFT', 0.050, 0.24, lift)
    add('RING', 0.085, 0.34, ring)
    add('UNRING', 0.060, 0.28, unring)
    add('RIBBON', 0.175, 0.32, ribbon)
    add('SNIP', 0.125, 0.34, snip)
    add('FLIP', 0.050, 0.28, flip)
    add('EDGE', 0.075, 0.36, edge)
    p.save()


if __name__ == '__main__':
    make()
