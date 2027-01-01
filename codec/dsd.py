# SPDX-License-Identifier: MIT
"""The two filters of codec/rs/src/dsd.rs:  python3 codec/dsd.py

First by 16 (DSD64) up to 128 (DSD512) down to 176.4 kHz. Only what would fold onto 0 to 20 kHz has to go there, so the filter is
short: least squares with weight on those bands alone. Then a half band filter down to 88.2 kHz."""
import numpy as np

RATE = 176400
PASS = 20000


def least(length, bands):
    """Symmetric, bands: (from, to, wanted, weight) in cycles per sample"""
    t = np.arange(length // 2) + (0.5 if length % 2 == 0 else 1)
    rows, want = [], []
    for a, b, d, w in bands:
        f = np.linspace(a, b, 400)
        c = 2 * np.cos(2 * np.pi * np.outer(f, t))
        if length % 2:
            c = np.hstack([np.ones((len(f), 1)), c])
        rows.append(c * w)
        want.append(np.full(len(f), d * w))
    x = np.linalg.lstsq(np.vstack(rows), np.concatenate(want), rcond=None)[0]
    return np.concatenate([x[:0:-1], x]) if length % 2 else np.concatenate([x[::-1], x])


def response(h, f):
    n = np.arange(len(h)) - (len(h) - 1) / 2
    return np.cos(2 * np.pi * np.outer(f, n)) @ h


def first(by, length, weight):
    fs = RATE * by
    bands = [(0, PASS / fs, 1, 1)]
    bands += [((k * RATE - PASS) / fs, min((k * RATE + PASS) / fs, 0.5), 0, weight) for k in range(1, by // 2 + 1)]
    return least(length, bands), bands


def half(length):
    """Every second tap is zero but for the middle one."""
    edge = PASS / RATE
    n = np.arange(1, length // 2 + 1, 2)
    f = np.linspace(0, edge, 400)
    x = np.linalg.lstsq(2 * np.cos(2 * np.pi * np.outer(f, n)), np.full(len(f), 0.5), rcond=None)[0]
    h = np.zeros(length)
    mid = length // 2
    h[mid] = 0.5
    h[mid - n] = h[mid + n] = x
    return h


def say(name, h, bands):
    db = lambda x: 20 * np.log10(np.abs(x).max() + 1e-12)
    worst = [db(response(h, np.linspace(a, b, 4000)) - d) for a, b, d, _ in bands]
    print(f"// {name}: {len(h)} taps, 0 to 20 kHz within {worst[0]:.0f} dB, folding bands below {max(worst[1:]):.0f} dB, "
          f"sum of sizes {np.abs(h).sum():.3f}")


def rust(name, h, bits):
    x = np.round(h * 2.0 ** bits).astype(np.int64)
    print(f"const {name}: [i32; {len(x)}] = [")
    line = "   "
    for v in x:
        if len(line) + len(str(v)) + 2 > 120:
            print(line)
            line = "   "
        line += f" {v},"
    print(line + "\n];")


if __name__ == "__main__":
    for name, by, length, weight in (("BY16", 16, 96, 30), ("BY32", 32, 192, 30), ("BY64", 64, 384, 30), ("BY128", 128, 768, 30)):
        h, bands = first(by, length, weight)
        say(name, h, bands)
        rust(name, h[:length // 2], 29)
    h = half(23)
    say("HALF", h, [(0, PASS / RATE, 1, 1), (0.5 - PASS / RATE, 0.5, 0, 1)])
    rust("HALF", h[0:11:2], 32)
