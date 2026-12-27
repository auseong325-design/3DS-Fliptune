# SPDX-License-Identifier: GPL-3.0-only
"""The flipbook: the cut edges of its leaves, its cloth back and its cardboard. Makes assets/flip.ftg and crates/table/src/art/flip.rs.
    python art/flip/make.py"""
import sys
from pathlib import Path
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / d) for d in ('tools', 'tools/art')]
import pack


def edges():
    """Leaves seen from the side, 4 points each: the light on the cut, then the gap to the next one. Repeats both ways."""
    r = np.random.default_rng(7)
    a = np.zeros((64, 64, 3))
    along = np.cumsum(r.normal(0, 1, (64, 16)), 0)
    along -= np.linspace(0, 1, 64)[:, None] * along[-1]          # it meets its own beginning
    for i in range(16):
        tone = 1 + r.uniform(-.018, .018) + .0035 * along[:, i]
        for x, v in enumerate((.975, .965, .89, .76)):
            a[:, i * 4 + x] = (np.array([1., .985, .945]) * v)[None] * tone[:, None]
    return a.clip(0, 1)


def cloth():
    """Book linen, slate: the back of the pad"""
    r = np.random.default_rng(11)
    y, x = np.mgrid[:32, :32]
    weave = np.where((x + y) % 2 == 0, 1.07, .93) * (1 + .05 * r.standard_normal((32, 1)) + .05 * r.standard_normal((1, 32)))
    return (np.array([0x46, 0x54, 0x66]) / 255 * weave[..., None]).clip(0, 1)


def dots(every):
    """What a pen with a pattern leaves, point by point as crates/table/src/flip/pad.rs does it; white, to be tinted"""
    y, x = np.mgrid[:16, :22]
    on = (x + y) % 2 == 0 if every == 2 else (y % 2 == 0) & ((x + y // 2) % 2 == 0)
    a = np.ones((16, 22, 4))
    a[..., 3] = on
    return a


if __name__ == '__main__':
    p = pack.Group('flip')
    p.texture('EDGES', edges(), 'rgb565', wrap='xy', mips=True)
    p.texture('CLOTH', cloth(), 'rgb565', wrap='xy')
    p.sprite('HALF', dots(2), smooth=False)
    p.sprite('LIGHT', dots(4), smooth=False)
    p.save()
