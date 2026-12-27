# SPDX-License-Identifier: GPL-3.0-only
"""The chart of the month: numbers 1 to 5 painted with a broad pen, a star behind the first one, a line under the month. Makes
assets/chart.ftg and crates/table/src/art/chart.rs.
    python art/chart/make.py [look]        look: shots/chart/things.png"""
import sys
from pathlib import Path
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / d) for d in ('tools', 'tools/art')]
import pack
from brush import Canvas, image, noise

# strokes of the pen in a box of 42 x 54
NUMBERS = (
    [[(9, 15), (16, 10), (23, 5), (22, 25), (22, 49)]],
    [[(8, 15), (13, 6), (23, 5), (31, 11), (29, 22), (19, 34), (8, 47)], [(8, 47), (21, 45), (35, 47)]],
    [[(8, 9), (18, 5), (29, 8), (30, 17), (17, 24)], [(17, 24), (31, 27), (34, 38), (24, 48), (7, 45)]],
    [[(23, 5), (16, 20), (6, 34), (20, 33), (37, 33)], [(28, 20), (27, 34), (27, 50)]],
    [[(33, 6), (22, 6), (12, 7)], [(12, 7), (10, 23), (24, 21), (34, 31), (28, 45), (17, 49), (7, 44)]],
)


def bend(p, n=9):
    """A smooth line through these places"""
    p = np.array([p[0], *p, p[-1]], float)
    t = np.linspace(0, 1, n, endpoint=False)[:, None]
    out = [.5 * ((2 * b) + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3) for a, b, c, d in zip(p, p[1:], p[2:], p[3:])]
    return np.concatenate([*out, p[-1:]])


def painted(w, h, strokes, wide, seed):
    """A felt pen with a slanted tip: broad down, narrower across, and a little dry where it was quick"""
    c = Canvas(w, h)
    d = np.full(c.x.shape, 1e9, np.float32)
    for s in strokes:
        q = bend(s)
        for (x0, y0), (x1, y1) in zip(q, q[1:]):
            slant = abs(np.cos(np.arctan2(y1 - y0, x1 - x0) - .75))
            d = np.minimum(d, c.line(x0, y0, x1, y1, wide * (1 - .38 * slant)))
    d = d + .55 * noise(h * 4, w * 4, 9, seed)
    m = c.cover(d) * (.93 + .07 * np.clip(noise(h * 4, w * 4, 5, seed + 1) * 2, -1, 1))
    dry = np.clip(noise(h * 4, w * 4, 3, seed + 2) * 1.5 - .75, 0, 1)
    c.paint(0xFFFFFF, np.clip(m - dry, 0, 1))
    return c.done()[..., 3:] * np.array([[[1., 1, 1, 1]]], np.float32)


def alpha(a):
    return np.concatenate([np.ones_like(a[..., :3]), a[..., 3:]], 2)


def star(w=92, n=13):
    """Cut out with scissors in one go: no two points alike"""
    r = np.random.default_rng(5)
    c = Canvas(w, w)
    a = np.arange(2 * n) * np.pi / n + r.uniform(-.05, .05, 2 * n)
    far = np.where(np.arange(2 * n) % 2 == 0, w * .47, w * .355) * r.uniform(.94, 1.03, 2 * n)
    d = c.poly(np.stack([w / 2 + np.cos(a) * far, w / 2 + np.sin(a) * far], 1))
    c.shadow(d, 2.5, .45, 0x1C1408, 1, 1.5)
    c.paint(c.fade(0xF7D257, 0xEDB933, 0, w), d)
    c.rim(d, .8, .45, 0xFFF3B8)
    c.light(0xFFFFFF, np.clip(noise(w * 4, w * 4, 10, 6), 0, 1), .10)
    return c.done()


g = pack.Group('chart')
numbers = [alpha(painted(42, 54, s, 4.3, 10 * i)) for i, s in enumerate(NUMBERS)]
line = alpha(painted(150, 16, [[(4, 9), (30, 6), (60, 9), (95, 6), (146, 8)], [(146, 8), (100, 11), (60, 13)]], 1.9, 77))
for i, a in enumerate(numbers):
    g.sprite(f'NO{i + 1}', a, fmt='a8')
g.sprite('LINE', line, fmt='a8')
g.sprite('STAR', star(), fmt='rgba8')
g.save()
if 'look' in sys.argv:
    from brush import over
    under = np.ones((150, 420, 3), np.float32) * .95
    for i, a in enumerate(numbers):
        over(under, a, 4 + 46 * i, 6, tint=0xBE3A2C)
    over(under, line, 8, 80, tint=0x2B4A86)
    over(under, star(), 300, 10)
    out = ROOT / 'shots' / 'chart'
    out.mkdir(parents=True, exist_ok=True)
    image(under).resize((1260, 450), 0).save(out / 'things.png')
