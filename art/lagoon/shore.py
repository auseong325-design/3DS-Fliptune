# SPDX-License-Identifier: MIT
"""The ground of the lower screen: sky, clouds, the lagoon behind two green hills, the blue bar for the tabs."""
import numpy as np
from scipy.ndimage import gaussian_filter
from brush import Canvas, noise, rgb, step

BAR = 28                                                            # height of the tabs


def cloud(c, x, y, size, seed, a):
    """Heaped balls: white above, the blue of the sky below"""
    r = np.random.default_rng(seed)
    d = np.full(c.x.shape, 1e9, np.float32)
    lit = np.zeros(c.x.shape, np.float32)
    for i in range(16):
        t = r.uniform(-1, 1)
        s = size * (.42 - .26 * abs(t)) * r.uniform(.75, 1.15)
        bx, by = x + t * size * 1.25, y - s * r.uniform(.2, 1.0) * (1.15 - abs(t))
        b = np.hypot(c.x - bx, (c.y - by) * 1.12) - s
        lit = np.where(b < d, np.clip((by - c.y) / s * .5 + .55 + (bx - c.x) / s * .16, 0, 1), lit)
        d = np.minimum(d, b)
    m = step(.9, -.9, d + noise(*d.shape, 14, seed) * 1.6) * step(y + 1.5, y - size * .10, c.y + noise(*d.shape, 40, seed + 1) * 1.5)
    lit = gaussian_filter(lit, 4)
    c.paint(c.ramp([(0, 0xB7E3F3), (.45, 0xDDF4FB), (.8, 0xFFFFFF)], lit), m, a)


def hill(c, top, light, dark, seed, blades):
    """A meadow under a line: painted along the slope, a bright crest, some grass standing up against what is behind"""
    k = c.k
    y0 = top(c.x)
    n = gaussian_filter(np.random.default_rng(seed).standard_normal(c.x.shape), (3.2, 26))
    n /= np.abs(n).max()
    depth = np.clip((c.y - y0) / 46, 0, 1)
    colour = rgb(light) * (1 - depth[..., None]) + rgb(dark) * depth[..., None]
    colour = colour * (1 + n[..., None] * np.float32((.16, .10, .10)))
    r = np.random.default_rng(seed + 1)
    d = (y0 - c.y)
    for _ in range(blades):
        x = r.uniform(-4, c.w + 4)
        h, lean = r.uniform(1.2, 3.6), r.uniform(-1.3, 1.6)
        y = float(top(np.float32(x)))
        i0, i1, j0, j1 = int(max(0, (y - h - 2) * k)), int((y + 2) * k), int(max(0, (x - 4) * k)), int(max(0, (x + 5) * k))
        s = np.s_[i0:i1, j0:j1]
        t = np.clip((y + .6 - c.y[s]) / h, 0, 1)
        d[s] = np.minimum(d[s], np.abs(c.x[s] - x - lean * t ** 1.5) - .55 * (1 - t) + 1e3 * (c.y[s] < y - h))
    m = c.cover(d)
    c.paint(np.clip(colour, 0, 1), m)
    c.paint(0xEAFB9C, m * np.exp(-np.square((c.y - y0 - .9) / 1.1)) * step(-.2, .8, noise(*d.shape, 60, seed + 2)), .75)
    c.paint(0xEAFB9C, m * np.exp(-np.clip(c.y - y0, 0, None) / 7), .22)


def flower(c, x, y, s, petal=0xFFFFFF):
    for i in range(5):
        t = i * 2 * np.pi / 5 + x
        c.paint(petal, c.ball(x + np.cos(t) * s, y + np.sin(t) * s * .8, s * .72, s * .62))
    c.paint(0xFFC93A, c.ball(x, y, s * .52))


def shore():
    c = Canvas(320, 240)
    sky = c.ramp([(0, 0xCDF3FC), (.28, 0xB9EAF8), (.62, 0xC9F0FA), (.8, 0xF2FCFE), (1, 0xF2FCFE)], (c.y - BAR) / 146)
    c.c[...] = 1
    c.paint(sky, np.ones_like(c.x))
    glow = np.exp(-np.square(np.hypot((c.x - 262) / 130, (c.y - 64) / 60)))
    c.paint(0xFFFFFF, glow, .55)
    streak = gaussian_filter(np.random.default_rng(8).standard_normal(c.x.shape), (5, 70))
    c.paint(0xFFFFFF, np.clip(streak / np.abs(streak).max(), 0, 1) * step(120, 40, c.y), .55)
    cloud(c, 26, 172, 40, 3, .95)
    cloud(c, 100, 171, 17, 5, .8)
    cloud(c, 218, 171, 22, 12, .8)
    cloud(c, 296, 172, 44, 9, .95)
    # the lagoon: horizon at 170, a far shore, light on the water
    sea = c.ramp([(0, 0xA6E9F2), (.12, 0x5CCDE2), (.5, 0x2FB4D4), (1, 0x57D3D6)], (c.y - 170) / 26)
    c.paint(sea, step(169.6, 170.2, c.y))
    far = 170 - 2.6 * np.exp(-np.square((c.x - 214) / 17)) - 1.5 * np.exp(-np.square((c.x - 236) / 22)) - 2.0 * np.exp(-np.square((c.x - 108) / 20))
    c.paint(c.fade(0x8FCFC0, 0x6DBFB4, 166, 170), c.cover(far - c.y) * step(170.3, 169.9, c.y) * step(1.0, 1.3, 170.6 - far), .9)
    r = np.random.default_rng(4)
    for _ in range(130):
        y = 171 + 20 * r.random() ** 1.5
        w = (1.2 + (y - 170) * .30) * r.uniform(.5, 1.6)
        x = r.uniform(0, 320)
        c.paint(0xFFFFFF, c.ball(x, y, w, .30 + (y - 170) * .012), r.uniform(.25, .95) * (.45 + .55 * np.exp(-((x - 236) / 70) ** 2)))
    back = lambda x: 189.5 + 7.5 * np.sin(x * .0165 + .75) + 1.6 * np.sin(x * .041 + 1)
    front = lambda x: 209.5 + 6 * np.sin(x * .0205 + 3.1) + 1.3 * np.sin(x * .052)
    hill(c, back, 0xA6E04A, 0x7CC63C, 21, 150)
    # a shade at the foot, where the front hill begins
    c.shadow(front(c.x) - c.y, 7, .30, 0x2E7A26, 0, -3, ends=False)
    hill(c, front, 0x86D03E, 0x4FA62E, 31, 190)
    for x, y, s in ((13, 201, 1.25), (22, 205, .95), (301, 196, 1.2), (309, 200.5, .95), (164, 199.5, 1.0), (239, 190.5, .85)):
        flower(c, x, y, s)
    # the bar: gel over deep water
    d = c.y - BAR
    c.shadow(d, 5, .34, 0x064A6C, 0, 1, ends=False)
    c.paint(c.ramp([(0, 0x3FB2D2), (.42, 0x2394BA), (.47, 0x1583AB), (.86, 0x0F7098), (1, 0x2392B4)], c.y / BAR), d)
    c.paint(0xFFFFFF, step(1.6, .2, c.y), .45)
    c.paint(0x06425F, np.exp(-np.square((c.y - BAR + .5) / .5)), .55)
    return c.done()[..., :3]
