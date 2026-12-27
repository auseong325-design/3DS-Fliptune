# SPDX-License-Identifier: GPL-3.0-only
"""The cover of the exercise book, without its words (the page writes them in the language of the screens), and two small prints
beside the headings. The same book as `diary` in art/things/paperware.py: yellow stripes, a blue spine, a house on a hill."""
import math, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools'))
import pack
S = 6
W, H = 188, 218
rng = np.random.default_rng(302)
CREAM, ORANGE = (252, 243, 218), (222, 116, 52)


class Plate:
    """Things are drawn in points, each a little unlike a ruler would do it"""
    def __init__(self, w, h, ground):
        self.im = Image.new('RGBA', (w * S, h * S), ground)
        self.d = ImageDraw.Draw(self.im)

    def box(self, x, y, w, h, c, r=0., line=None, wide=1.):
        self.d.rounded_rectangle([x * S, y * S, (x + w) * S - 1, (y + h) * S - 1], r * S, c, line, round(wide * S))

    def poly(self, pts, c):
        self.d.polygon([(x * S, y * S) for x, y in pts], c)

    def blob(self, x, y, rx, ry, c, seed=0., rough=.05, turn=0.):
        pts = []
        for i in range(48):
            a = i * math.tau / 48
            r = 1 + rough * math.sin(3 * a + seed) + rough * .6 * math.sin(5 * a + seed * 2.1)
            u, v = rx * r * math.cos(a), ry * r * math.sin(a)
            pts.append((x + u * math.cos(turn) - v * math.sin(turn), y + u * math.sin(turn) + v * math.cos(turn)))
        self.poly(pts, c)

    def line(self, pts, c, wide):
        q = [(x * S, y * S) for x, y in pts]
        self.d.line(q, c, round(wide * S), 'curve')
        for x, y in (q[0], q[-1]):
            r = wide * S / 2
            self.d.ellipse([x - r, y - r, x + r, y + r], c)

    def small(self):
        w, h = self.im.width // S, self.im.height // S
        a = np.asarray(self.im).astype(float) / 255
        a[..., :3] *= a[..., 3:]
        a = a.reshape(h, S, w, S, 4).mean((1, 3))
        a[..., :3] /= np.maximum(a[..., 3:], 1e-4)
        return a


def tulip(p, x, y, high, c, lean=0.):
    p.line([(x, y), (x + lean * .4, y - high * .6), (x + lean, y - high)], (46, 122, 70), 1.3)
    p.blob(x + lean * .3 + 2.6, y - high * .36, 3.1, 1.2, (62, 146, 82), turn=-.8)
    p.blob(x + lean * .2 - 2.6, y - high * .3, 3.1, 1.2, (62, 146, 82), turn=.8 + math.pi)
    t, u = x + lean, y - high
    p.poly([(t - 3.6, u - 5.6), (t - 1.6, u - 3), (t, u - 6.4), (t + 1.6, u - 3), (t + 3.6, u - 5.6), (t + 3.1, u), (t, u + 1.9),
            (t - 3.1, u)], c)


def child(p, x, y, hair, shirt, skirt=None):
    """As somebody of eight sees somebody of eight: mostly head"""
    skin, line = (250, 214, 178), (74, 52, 44)
    p.line([(x - 2, y + 15), (x - 2.4, y + 21)], skin, 2.)
    p.line([(x + 2, y + 15), (x + 2.4, y + 21)], skin, 2.)
    p.line([(x - 3.4, y + 21.6), (x - 2., y + 21.6)], (178, 58, 48), 2.2)
    p.line([(x + 2., y + 21.6), (x + 3.4, y + 21.6)], (178, 58, 48), 2.2)
    if skirt:
        p.poly([(x - 3, y + 9), (x + 3, y + 9), (x + 6.4, y + 17.4), (x - 6.4, y + 17.4)], skirt)
    else:
        p.box(x - 3.9, y + 12, 7.8, 5, (58, 84, 138), 1)
    p.box(x - 3.7, y + 6, 7.4, 7.6, shirt, 1.6)
    p.line([(x + 3, y + 8), (x + 8, y + 4)], shirt, 2.2)
    p.line([(x - 3, y + 8), (x - 7.4, y + 11)], shirt, 2.2)
    p.blob(x + 8.6, y + 3.4, 1.5, 1.5, skin)
    p.blob(x - 7.9, y + 11.6, 1.5, 1.5, skin)
    p.blob(x, y - 1, 7., 6.9, hair)
    p.blob(x, y + .9, 6., 5.3, skin)
    p.poly([(x - 6.2, y - 1), (x - 5, y - 5), (x + 5, y - 5), (x + 6.2, y - 1), (x + 2, y - 2.2), (x - 1, y - 1), (x - 3, y - 2)], hair)
    if skirt:
        p.blob(x - 7.4, y + 1.8, 2.2, 3.3, hair, turn=.4)
        p.blob(x + 7.4, y + 1.8, 2.2, 3.3, hair, turn=-.4)
    for e in (-2.4, 2.4):
        p.blob(x + e, y + 1.2, .75, 1.05, line)
        p.blob(x + e * 1.65, y + 3.2, 1.1, .8, (242, 160, 140))
    p.line([(x - 1.5, y + 3.7), (x, y + 4.4), (x + 1.5, y + 3.7)], (188, 72, 62), .7)


def cover():
    p = Plate(W, H, (238, 194, 78, 255))
    for x in range(20, W, 11):
        p.box(x, 0, 5, H, (246, 211, 112))
    # the window with the picture
    x0, y0, x1, y1 = 27, 62, 175, 164
    p.box(x0 - 4, y0 - 4, x1 - x0 + 8, y1 - y0 + 8, CREAM, 3, ORANGE, 1.3)
    q = Plate(W, H, (170, 217, 232, 255))
    for cx, cy, k in ((60, 78, 1.), (128, 72, .8), (160, 88, .62)):
        for dx, dy, r in ((-9, 1, 5), (-2, -2, 7), (7, 0, 6), (0, 3, 6)):
            q.blob(cx + dx * k, cy + dy * k, r * 1.25 * k, r * k, (250, 252, 250), dx)
    for a in range(12):
        c, s = math.cos(a * math.tau / 12 + .2), math.sin(a * math.tau / 12 + .2)
        r = 17.5 if a % 2 else 15.5
        q.line([(44 + 12.4 * c, 91 + 12.4 * s), (44 + r * c, 91 + r * s)], (232, 98, 54), 1.9)
    q.blob(44, 91, 10, 10, (236, 104, 58), 1, .03)
    q.blob(40.6, 92.6, 1.7, 1.1, (246, 160, 112))
    q.blob(47.6, 92.6, 1.7, 1.1, (246, 160, 112))
    for e in (-2.7, 2.7):
        q.blob(44 + e, 90, .8, 1.1, (110, 44, 30))
    q.line([(42, 93.4), (44, 94.6), (46, 93.4)], (110, 44, 30), .9)
    q.blob(150, 152, 66, 32, (130, 190, 104), 2, .02)
    q.blob(66, 166, 78, 36, (108, 172, 88), .4, .02)
    q.line([(136, 164), (131, 150), (138, 141), (134, 134)], (232, 208, 150), 6)
    # house
    q.box(119, 113, 31, 23, (250, 238, 210))
    q.box(143, 95, 6, 12, (150, 92, 66))
    q.poly([(113, 115), (134.5, 96), (156, 115)], (206, 78, 60))
    for i in range(1, 4):
        q.line([(113 + i * 5.4, 115 - i * 4.75 + 3.4), (156 - i * 5.4, 115 - i * 4.75 + 3.4)], (188, 64, 50), .7)
    q.box(130, 122, 8, 14, (142, 88, 54), 1)
    q.blob(136, 129.6, .8, .8, (244, 206, 96))
    for wx in (122, 141):
        q.box(wx, 119, 6, 6, (134, 194, 220), 0, (250, 250, 244), .8)
        q.line([(wx + 3, 119.6), (wx + 3, 124.4)], (250, 250, 244), .7)
    for i, (sx, sy) in enumerate(((147, 88), (151, 82), (157, 77))):
        q.blob(sx, sy, 2.4 + i, 1.8 + i * .7, (232, 240, 240), i)
    # a tree
    q.box(163, 118, 3.4, 18, (134, 88, 54))
    for tx, ty, r in ((160, 114, 8), (169, 113, 8), (164.6, 107, 8.6)):
        q.blob(tx, ty, r, r * .95, (74, 150, 84), tx)
    for tx, ty in ((160, 111), (167, 116), (168, 106), (162, 104)):
        q.blob(tx, ty, 1.4, 1.4, (222, 76, 60))
    child(q, 68, 127, (58, 42, 40), (236, 96, 88), (78, 134, 190))
    child(q, 96, 130, (74, 50, 40), (246, 200, 76))
    q.line([(76.8, 130), (81, 117), (79, 106)], (120, 92, 80), .5)
    q.blob(79, 100, 5.4, 6.6, (120, 98, 178), 1, .02)
    q.blob(77, 97.4, 1.2, 1.8, (190, 176, 224))
    for i, (tx, ty) in enumerate(((34, 163), (43, 160), (52, 164), (112, 163), (121, 160), (159, 162), (168, 159))):
        tulip(q, tx, ty, 9 + i % 3 * 2, ((226, 72, 82), (246, 190, 62), (238, 128, 160))[i % 3], (i % 3 - 1) * 1.2)
    mask = Image.new('L', q.im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([x0 * S, y0 * S, x1 * S, y1 * S], 2 * S, 255)
    p.im.paste(q.im, (0, 0), mask)
    # the panel for the title, with a rule of dots, and the one for the name
    p.box(27, 13, 148, 36, (206, 120, 48), 5)
    p.box(25.5, 11.5, 148, 36, CREAM, 5, ORANGE, 1.6)
    p.box(28.6, 14.6, 141.8, 29.8, None, 3, (240, 184, 118), .7)
    p.box(27, 174, 148, 31, CREAM, 3, ORANGE, 1.3)
    p.line([(68, 197.4), (168, 197.4)], (196, 160, 110), .7)
    # the blue cloth that holds the back together
    p.box(0, 0, 13, H, (48, 108, 154))
    p.box(12.4, 0, 1., H, (30, 70, 106))
    a = p.small()
    y, x = np.mgrid[0:H, 0:W].astype(float)
    # printed on rough card: the ink takes a little unevenly, and the cloth has threads
    grain = np.asarray(Image.fromarray(rng.integers(0, 255, (H, W), np.uint8)).filter(ImageFilter.GaussianBlur(.7))).astype(float)
    a[..., :3] *= (1 + (grain - grain.mean())[..., None] / 255 * .11)
    a[..., :3] += np.where(x < 13, .025 * np.sin(x * 2.1) + .025 * np.sin(y * 2.1), 0)[..., None]
    # rounder at the spine, and worn where hands have it: at the outer edge and in both corners
    a[..., :3] *= (1 - .30 * np.exp(-((x - 14.5) / 1.5) ** 2) + .14 * np.exp(-((x - 5) / 3) ** 2))[..., None]
    worn = np.clip(1.3 - np.minimum(np.minimum(W - 1 - x, (W - 1 - x) * .7 + y * .7), (W - 1 - x) * .7 + (H - 1 - y) * .7) / 5, 0, 1)
    worn = worn * np.clip(grain / 255 * 3 - 1.05, 0, 1)
    a[..., :3] = a[..., :3] * (1 - worn[..., None] * .7) + np.array([.97, .93, .82]) * worn[..., None] * .7
    # light from the upper left
    a[..., :3] *= (1.03 - .10 * (x / W + y / H) / 2)[..., None]
    a[0], a[:, 0] = np.clip(a[0] * 1.14, 0, 1), np.clip(a[:, 0] * 1.14, 0, 1)
    a[-1, :, :3] *= .74
    a[:, -1, :3] *= .80
    a[..., 3] = 1
    return np.clip(a, 0, 1)


def snail():
    p = Plate(26, 18, (0, 0, 0, 0))
    teal, light = (57, 126, 120, 255), (150, 200, 186, 255)
    p.poly([(2, 15.6), (6, 13.6), (17, 13.2), (20.4, 8), (23.6, 8.4), (23, 13), (20, 16.4), (3, 16.6)], light)
    p.line([(21.4, 8), (20.4, 4)], teal, .9)
    p.line([(23, 8.2), (24.6, 4.6)], teal, .9)
    p.blob(11, 9, 6.6, 6.4, (238, 158, 92, 255), 1, .03)
    spiral = [(11 + (6 - i * .2) * math.cos(i * .5 + .6), 9 + (5.8 - i * .2) * math.sin(i * .5 + .6)) for i in range(27)]
    p.line(spiral, (196, 92, 48, 255), 1.)
    p.line([(2, 16), (19.4, 16), (22.6, 13), (23.4, 9)], teal, 1.)
    p.blob(22.4, 10.2, .6, .7, teal)
    return p.small()


def flowers():
    p = Plate(26, 18, (0, 0, 0, 0))
    teal = (57, 126, 120, 255)
    for x, y, r, c in ((8, 6.4, 1., (224, 92, 74, 255)), (18.6, 8.4, .8, (240, 172, 60, 255))):
        p.line([(x, y), (x + .5, 17)], teal, 1.)
        for i in range(5):
            a = i * math.tau / 5 - 1.4
            p.blob(x + 3.3 * r * math.cos(a), y + 3.3 * r * math.sin(a), 2.4 * r, 2.4 * r, c, i)
        p.blob(x, y, 1.9 * r, 1.9 * r, (252, 238, 190, 255))
    for x, t in ((10.8, -.7), (5.8, .7 + math.pi), (21, -.7), (16.6, .7 + math.pi)):
        p.blob(x, 13.6, 2.6, 1.1, teal, turn=t)
    p.line([(1, 17), (25, 17)], teal, .8)
    return p.small()


g = pack.Group('diary')
g.sprite('COVER', cover(), fmt='rgb565', page='cover')
g.sprite('SNAIL', snail())
g.sprite('FLOWERS', flowers())
if len(sys.argv) > 1:
    Image.fromarray((cover() * 255).astype(np.uint8)).convert('RGB').resize((W * 3, H * 3), 0).save(sys.argv[1])
g.save()
