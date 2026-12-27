# SPDX-License-Identifier: GPL-3.0-only
"""The wire of a pad that is bound at its top, a paper clip, the clamp of a clipboard and a wooden stamp. Light from the upper left."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools'))
import pack
S = 8
rng = np.random.default_rng(3207)


def yx(w, h):
    y, x = np.mgrid[0:h * S, 0:w * S]
    return (y + .5) / S, (x + .5) / S


def small(a):
    h, w, c = a.shape
    a = a.copy()
    a[..., :3] *= a[..., 3:]
    a = a.reshape(h // S, S, w // S, S, c).mean((1, 3))
    a[..., :3] /= np.maximum(a[..., 3:], 1e-4)
    return np.clip(a, 0, 1)


def over(under, colour, alpha):
    """colour (h, w, 3) or three numbers on top of what is there"""
    c = np.broadcast_to(np.asarray(colour, float), under.shape[:2] + (3,))
    a, b = alpha[..., None], under[..., 3:]
    out = a + b * (1 - a)
    under[..., :3] = (c * a + under[..., :3] * b * (1 - a)) / np.maximum(out, 1e-5)
    under[..., 3:] = out


def wire(im, y, x, points, r, dark, lit):
    """A round wire along points: bright where it looks to the lamp"""
    best = np.full(y.shape, 1e9)
    side = np.zeros(y.shape)
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        dx, dy = x1 - x0, y1 - y0
        n = max(dx * dx + dy * dy, 1e-9)
        t = np.clip(((x - x0) * dx + (y - y0) * dy) / n, 0, 1)
        ex, ey = x - x0 - t * dx, y - y0 - t * dy
        d = np.hypot(ex, ey)
        near = d < best
        best = np.where(near, d, best)
        side = np.where(near, (-ex * .62 - ey * .78) / r, side)
    tone = np.clip(.42 + .5 * side, 0, 1)[..., None]
    shine = np.exp(-((side - .42) / .2) ** 2)[..., None]
    c = np.asarray(dark) * (1 - tone) + np.asarray(lit) * tone + shine * .35
    over(im, np.clip(c, 0, 1), np.clip((r - best) * S / 1.5 + .5, 0, 1))


def bow(cx, cy, rx, ry, a, b, n=26):
    return [(cx + rx * np.cos(t), cy + ry * np.sin(t)) for t in np.linspace(a, b, n)]


g = pack.Group('note')

# One pair of the double wire: out of its square hole, up and over the edge of the leaves. The edge lies at y = 12.
w, h = 16, 28
y, x = yx(w, h)
im = np.zeros(y.shape + (4,))
hole = np.clip((np.minimum(4.6 - abs(x - 8), 3.1 - abs(y - 20.5)) + .5) * 2, 0, 1)
over(im, (1, .99, .93), .75 * np.clip((np.minimum(4.9 - abs(x - 8.4), 3.3 - abs(y - 21.1)) + .5) * 2, 0, 1))
over(im, (.21, .17, .13), hole)
over(im, (.10, .08, .06), hole * np.clip((19.6 - y) / 1.6, 0, 1))
for k in (-2.1, 2.1):
    path = [(8 + k, 21), (8 + k, 9)] + bow(8 + k + 1.0, 8, 1.4, 5.6, np.pi, 1.5 * np.pi, 14)
    wire(im, y + 0, x - .9, [(a, b + .8) for a, b in path], 1.35, (.1, .08, .05), (.1, .08, .05))
    im[..., 3] = np.where(im[..., 3] > 0, im[..., 3], 0)
im2 = np.zeros_like(im)
for k in (-2.1, 2.1):
    path = [(8 + k, 21.4), (8 + k, 8)] + bow(8 + k + 1.4, 8, 1.4, 5.8, np.pi, 1.5 * np.pi, 14)
    wire(im2, y, x, path, 1.05, (.27, .29, .32), (.84, .85, .86))
im[..., 3] *= np.where(hole > .3, 1, np.where(im[..., :3].sum(2) < .6, .45, 1))
over(im, im2[..., :3], im2[..., 3])
g.sprite('LOOP', small(im))

# A paper clip, two bows
w, h = 16, 42
y, x = yx(w, h)
im = np.zeros(y.shape + (4,))
path = [(4.6, 12)] + [(4.6, 30.5)] + bow(7.6, 30.5, 3, 3, np.pi, 0)[1:] + [(10.6, 8)] + \
    bow(7, 8, 3.6, 4, 0, -np.pi)[1:] + [(3.4 - .9, 33)] + bow(8, 33, 5.5, 5.4, np.pi, 0)[1:] + [(13.5, 13)]
shade = np.zeros_like(im)
wire(shade, y - 1.1, x - .8, path, 1.2, (0, 0, 0), (0, 0, 0))
over(im, (.12, .09, .05), shade[..., 3] * .3)
wire(im, y, x, path, .85, (.38, .42, .47), (.86, .89, .92))
g.sprite('PIN', small(im))

# The clamp of a clipboard: a pressed plate with a rolled lip, a spring rod and two rivets
w, h = 132, 34
y, x = yx(w, h)
im = np.zeros(y.shape + (4,))


def slab(x0, y0, x1, y1, r):
    dx = np.maximum(np.maximum(x0 + r - x, x - x1 + r), 0)
    dy = np.maximum(np.maximum(y0 + r - y, y - y1 + r), 0)
    return np.clip((r - np.hypot(dx, dy)) * S / 1.5 + .5, 0, 1)


soft = np.asarray(Image.fromarray((slab(5, 6, 129, 32, 5) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.6 * S))) / 255
over(im, (.08, .06, .03), soft * .5)
brush = rng.normal(0, .012, (h * S, 1)) + rng.normal(0, .006, (h * S, w * S))
plate = .66 + .13 * np.exp(-((y - 9) / 3.0) ** 2) - .10 * np.clip((y - 12) / 16, 0, 1) - .06 * x / w + brush
over(im, np.stack([plate * .985, plate, plate * 1.015], 2), slab(4, 4, 126, 29, 5))
lip = np.clip((y - 22.5) / 6.5, 0, 1)
c = .52 + .42 * np.exp(-((lip - .32) / .17) ** 2) - .22 * np.clip((lip - .55) / .45, 0, 1) + brush
over(im, np.stack([c * .985, c, c * 1.015], 2), slab(4, 22.5, 126, 29.4, 2.4))
over(im, (.32, .33, .35), slab(4, 21.9, 126, 22.6, .2) * .8)
over(im, (1, 1, 1), slab(7, 4.3, 122, 5.0, .3) * .75)
over(im, (.24, .25, .27), slab(47, 9.6, 83, 16.6, 3.2))
over(im, (.10, .10, .11), slab(48, 10.2, 83, 13.2, 1.5))
rod = np.clip(1 - abs(y - 13.4) / 2.2, 0, 1)
rod = .42 + .5 * np.exp(-((y - 12.6) / .7) ** 2)
over(im, np.stack([rod] * 3, 2), slab(49, 11.5, 81, 15.3, 1.6))
for cx in (21, 109):
    r = np.hypot(x - cx, y - 13)
    over(im, (.25, .25, .26), np.clip((4.7 - np.hypot(x - cx - .5, y - 13.7)) * 3, 0, 1) * .7)
    lit = .62 + .30 * np.clip(((cx - x) * .6 + (13 - y) * .8) / 4, -1, 1)
    over(im, np.stack([lit, lit, lit * 1.01], 2), np.clip((4.2 - r) * 3, 0, 1))
g.sprite('CLAMP', small(im))

# The stamp from above: a block of maple, and its turned knob standing towards us
w, h = 72, 56
y, x = yx(w, h)
im = np.zeros(y.shape + (4,))
line = np.zeros((h * S, w * S))
for k in range(9):
    line += np.sin((y * (1.1 + .37 * k) + 1.6 * np.sin(x * .055 + k) + k * 2.3) * 1.7) * .012
wood = np.stack([.80 + line, .60 + line * 1.2, .385 + line * 1.2], 2)
over(im, wood * .62, slab(3, 6, 69, 53, 5))
over(im, wood, slab(3, 4, 69, 49.5, 5))
over(im, (1, .93, .78), (slab(3, 4, 69, 49.5, 5) - slab(4.1, 5.1, 69.5, 50, 4.4)).clip(0, 1) * .75)
cx, cy = 36, 26.5
soft = np.clip((22.5 - np.hypot(x - cx - 3.4, y - cy - 5)) / 7, 0, 1)
over(im, (.20, .10, .03), soft * .55 * slab(3, 4, 69, 49.5, 5))
r = np.hypot(x - cx, y - cy) / 17.5
over(im, wood * .45, np.clip((1.07 - np.hypot(x - cx - .3, y - cy - .9) / 17.5) * 40, 0, 1))
nz = np.sqrt(np.clip(1 - np.minimum(r, 1) ** 2 * .86, 0, 1))
nx, ny = (x - cx) / 17.5 * .93, (y - cy) / 17.5 * .93
lamp = np.clip(-nx * .42 - ny * .52 + nz * .74, 0, 1)
ring = np.sin(r * 17) * .012
knob = np.stack([.70 + ring, .335 + ring, .165 + ring], 2) * (.42 + .78 * lamp[..., None]) + \
    np.exp(-(((x - cx + 6.2) / 4.6) ** 2 + ((y - cy + 7.4) / 3.4) ** 2))[..., None] * .5
over(im, np.clip(knob, 0, 1), np.clip((1 - r) * 60, 0, 1))
g.sprite('STAMP', small(im))
g.save()
