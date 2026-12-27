# SPDX-License-Identifier: MIT
"""A plain wooden box, a wall and labels, to look at the records without a theme."""
import numpy as np
from PIL import Image, ImageDraw, ImageFilter


def wood(w, h, base, seed, planks=(), grain=1.):
    """Boards lying across; `planks`: heights where one ends"""
    g = np.random.default_rng(seed)
    y, x = np.mgrid[:h, :w].astype(float)
    long = lambda n, m: np.asarray(Image.fromarray(g.random((n, m)).astype(np.float32)).resize((w, h), Image.BICUBIC))
    bend = y + 5 * long(5, 4) + 2 * long(9, 9)
    ring = np.sin(bend * .9 + 7 * long(7, 3)) * .5 + np.sin(bend * 2.3 + 5 * long(11, 4)) * .3
    a = 1 + grain * (.055 * ring + .10 * (long(h // 2, 5) - .5) + .06 * (long(h, 14) - .5))
    rgb = np.array(base, float) * a[..., None] * (1 + .03 * np.stack([a - 1, 0 * a, 1 - a], -1))
    edge = [0, *planks, h]
    for i, (t, b) in enumerate(zip(edge, edge[1:])):
        rgb[t:b] *= 1 + .07 * (((i * 7 + seed) % 5) / 4 - .5)
        if t:
            rgb[t - 1:t] *= .55
            rgb[t:t + 1] *= 1.14
    return np.clip(rgb, 0, 255)


def room(w=412, h=240):
    """A wall of boards with light from the left above, and a table of lighter boards that comes forward"""
    foot = 120                                              # here the back of a box stands on the table
    wall = wood(w, foot, (142, 98, 70), 9, (32, 71, 110))
    # the table as the eye of scene/crates.rs sees it: 5.55 away, looking down by 0.48 at a height of 0.55
    y, x = np.mgrid[:(h - foot) * 3, :w * 3] + .5
    y, x = (y / 3 + foot - h / 2) / 663.6, (x / 3 - w / 2) / 663.6
    c, s = np.cos(.48), np.sin(.48)
    # y * -far = -.55 c - s z,  far = .55 s - c z + 5.55
    z = (y * (.55 * s + 5.55) - .55 * c) / (y * c + s)
    far = .55 * s - c * z + 5.55
    board = wood(1536, 512, (206, 158, 112), 4, tuple(range(64, 512, 64)), .8)
    u, v = (x * far + 1.6) / 3.2 * 1535, (z + 1.3) / 2.6 * 511
    t = board[np.clip(v, 0, 511).astype(int), np.clip(u, 0, 1535).astype(int)]
    t = t.reshape(h - foot, 3, w, 3, 3).mean((1, 3))
    a = np.concatenate([wall, t])
    y, x = np.mgrid[:h, :w]
    a *= (1.12 - .30 * np.clip(np.hypot((x - w * .42) / w, (y - 60) / h * .8), 0, 1))[..., None]
    a[foot - 8:foot] *= np.linspace(1, .72, 8)[:, None, None]
    a[foot:foot + 10] *= np.linspace(.74, 1, 10)[:, None, None]
    out = np.zeros((256, 512, 3))
    out[:h, :w] = a
    out[h:, :w] = a[-1]
    out[:, w:] = out[:, w - 1:w]
    return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8))


class Boards:
    def __init__(self):
        self.corners, self.numbers, self.rims = [], [], []

    def board(self, lo, hi, tone, at, along, shade, skip=''):
        """A closed board. `at`: place of its grain in the texture, `along`: axis of the grain, `shade(p, n)`: 0 to 1"""
        lo, hi = np.array(lo, float), np.array(hi, float)
        for axis in range(3):
            for side in (-1, 1):
                if 'xyz'[axis] + '-+'[side > 0] in skip:
                    continue
                a, b = (axis + 1) % 3, (axis + 2) % 3
                n = np.zeros(3)
                n[axis] = side
                p = []
                for i, j in ((0, 0), (1, 0), (1, 1), (0, 1))[::side]:
                    q = np.zeros(3)
                    q[axis] = hi[axis] if side > 0 else lo[axis]
                    q[a], q[b] = (lo, hi)[i][a], (lo, hi)[j][b]
                    p.append(q)
                first = len(self.corners)
                for q in p:
                    rest = [i for i in range(3) if i != along]
                    v = q[rest[0]] + q[rest[1]]
                    s = np.array(tone) / 255 * shade(q, n)
                    self.corners.append((*q, *n, at[0] + q[along] / 2, at[1] + v / 2, *np.clip(s, 0, 1), 0))
                self.numbers += [first, first + 1, first + 2, first, first + 2, first + 3]


    def rim(self, p, q, away, up, tone, at, along):
        """A strip one point wide that fades: the slanting edge from p to q has no steps. `away`: where it ends"""
        n = np.array(up, float)
        first = len(self.corners)
        for c, a in ((p, 1), (q, 1), (np.add(q, away), 0), (np.add(p, away), 0)):
            rest = [i for i in range(3) if i != along]
            v = c[rest[0]] + c[rest[1]]
            self.corners.append((*c, *n, at[0] + c[along] / 2, at[1] + v / 2, *(np.array(tone) / 255), a))
        self.rims += [first, first + 1, first + 2, first, first + 2, first + 3]


def crate():
    b = Boards()
    pine, end = (255, 250, 240), (240, 226, 206)

    def shade(p, n):
        inside = abs(p[0]) < .57 and -1.0 < p[2] < .75
        s = 1.
        if inside or n[1] > .5 and p[1] < .1:
            s = .30 + .62 * np.clip(p[1] / .55, 0, 1)       # dark at the bottom
        elif n[1] == 0:
            s = .74 + .26 * np.clip(p[1] / .5, 0, 1)
        return s
    X, F, B, H = .61, .79, -1.05, .50
    # the nearest first: what they hide is not drawn at all
    b.board((-X + .005, 0, F - .05), (X - .005, .24, F), pine, (.4, .25), 0, shade, 'y-')
    b.board((-X + .005, .26, F - .05), (X - .005, H, F), pine, (0, .65), 0, shade, '')
    for x in (-X + .05, X - .11):                           # posts in the corners
        b.board((x, .02, F - .11), (x + .06, H - .04, F - .05), end, (.3, .1), 1, shade, 'y- z+')
    for x0, x1 in ((-X, -X + .05), (X - .05, X)):
        b.board((x0, 0, B + .02), (x1, H, F - .02), end, (.1, .3 + x0), 2, shade, 'y-')
        for x, way in ((x0, -.009), (x1, .009)):
            b.rim((x, H, B + .02), (x, H, F - .05), (way, 0, 0), (0, 1, 0), end, (.1, .3 + x0), 2)
    for x in (-X + .05, X - .11):
        b.board((x, .02, B + .05), (x + .06, .74, B + .11), end, (.7, .1), 1, shade, 'y- z-')
    b.board((-X + .005, 0, B), (X - .005, .40, B + .05), pine, (.2, .5), 0, shade, 'y-')
    b.board((-X + .005, .42, B), (X - .005, .78, B + .05), pine, (.6, .8), 0, shade, '')
    b.board((-X + .04, 0, B + .04), (X - .04, .02, F - .04), pine, (0, .1), 0, shade, 'y- x- x+ z- z+')
    return b


def page():
    """256x64: label (0, 0, 64, 56), tag (72, 0, 24, 24), soft spot (128, 0, 64, 64)"""
    k = 6
    im = Image.new('RGBA', (256 * k, 64 * k), (0, 0, 0, 0))

    def card(x, y, w, h, r):
        s = Image.new('L', im.size, 0)
        ImageDraw.Draw(s).rounded_rectangle([(x + 2.5) * k, (y + 3.5) * k, (x + w - 2) * k, (y + h - 1.5) * k], r * k, fill=130)
        im.paste((20, 12, 8, 255), (0, 0), s.filter(ImageFilter.GaussianBlur(1.3 * k)))
        d = ImageDraw.Draw(im)
        d.rounded_rectangle([(x + 1) * k, (y + 1) * k, (x + w - 3) * k, (y + h - 4) * k], r * k, fill=(214, 200, 168, 255))
        d.rounded_rectangle([(x + 1) * k, (y + 1) * k, (x + w - 3) * k, (y + h - 5) * k], r * k, fill=(250, 244, 226, 255))
    card(0, 0, 64, 56, 2.4)
    card(72, 0, 24, 24, 1.6)
    out = im.resize((256, 64), Image.LANCZOS)
    a = np.asarray(out).copy()
    y, x = np.mgrid[:64, :64]
    d = np.hypot(x - 31.5, y - 31.5) / 31
    a[:, 128:192, :3] = 0
    a[:, 128:192, 3] = np.clip(1 - d, 0, 1) ** 1.6 * 255
    return Image.fromarray(a)


def add(g):
    g.texture('WALL', room(), fmt='etc1')
    g.texture('WOOD', Image.fromarray(wood(256, 256, (214, 168, 112), 5).astype(np.uint8)), fmt='etc1', wrap='xy', mips=True)
    g.texture('PAGE', page(), fmt='rgba8')
    c = crate()
    g.mesh('CRATE', c.corners, c.numbers, c.rims)
