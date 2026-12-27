# SPDX-License-Identifier: MIT
"""The wooden drawer of three compartments: its shapes, and one sheet of 1024x512 points with its linings and its wood.

Centimetres, eleven points of the lower screen to each. x from the inner side of the left wall, y up from the middle of the floor,
z towards the eye. The linings are painted point for point: old paper with dots under the stationery, bare wood under what was made,
wallpaper that was left over under the toys, and on them the small things that gather in every drawer."""
import math
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter
from form import Mesh, R, T, shade
from paint import font, mix, noise

CM = 11.
ROOMS = (460, 330, 640)                     # points; between them a board of WALL
HIGH, WALL = 158, 11
W, H, DEEP, LOW = (sum(ROOMS) + 2 * WALL) / CM, HIGH / CM, 4.2, 3.7     # inside; the boards between are lower
SIDE, FRONT, UP = 1.1, 1.7, .7              # thickness of the sides and of the front, and how much higher the front is
S = 3
STARTS = (0, ROOMS[0] + WALL, ROOMS[0] + ROOMS[1] + 2 * WALL)
FLOORS = ((4, 176), (664, 4), (4, 4))       # where the linings are on the sheet
PLANK, END = (0, 344, 1024, 160), (472, 176, 256, 24)


def wood(w, h, seed, lines=.9, tone=(176, 126, 78)):
    """Planed beech, the grain along x, long arches in it"""
    y, x = np.mgrid[:h, :w].astype(float)
    bend = noise(w, h, 60, seed) * 26 + 6 * np.sin(x / w * 5 + seed)
    a = np.sin((y + bend) * .20 * lines * 2 * math.pi) * .5 + .5
    fine = gaussian_filter(np.random.default_rng(seed + 1).standard_normal((h, w)), (.55, 9), mode='wrap')
    pores = gaussian_filter(np.random.default_rng(seed + 2).standard_normal((h, w)), (.35, 3.2), mode='wrap')
    k = .90 + .11 * a ** 2 + .28 * fine / np.abs(fine).max() + .05 * noise(w, h, 24, seed + 3) - .10 * (pores / pores.std() > 2.3)
    return np.array(tone) * k[..., None] * (1 - .04 * a[..., None] * np.array((0, .5, 1)))


class Sheet:
    """Things drawn on a lining in points from its upper left corner, each with its own soft shadow to the lower right"""
    def __init__(self, a):
        self.a, (self.h, self.w) = a, a.shape[:2]

    def lay(self, draw, high=1.3, dark=.5):
        im = Image.new('RGBA', (self.w * S, self.h * S), (0, 0, 0, 0))
        d = ImageDraw.Draw(im)
        draw(d, lambda x, y: (x * S, y * S))
        b = np.asarray(im).astype(float)
        o = b[..., 3:] / 255
        small = lambda v: v.reshape(self.h, S, self.w, S, -1).mean((1, 3))
        cover = small(o)
        c = small(b[..., :3] * o) / np.maximum(cover, 1e-6)
        s = np.roll(gaussian_filter(cover[..., 0], max(.6, high * .55)), (round(high * .5), round(high * .7)), (0, 1))
        self.a = self.a * (1 - dark * s[..., None])
        self.a = self.a * (1 - cover) + c * cover

    def clip(self, x0, y0, a, ink, f=1.):
        """A paper clip"""
        c, sn, f = math.cos(a), -math.sin(a), f * CM
        q = lambda x, y: ((x0 + (x * c + y * sn) * f) * S, (y0 + (x * sn - y * c) * f) * S)
        path = [(-.55, -.36)] + [(1.15 + .36 * math.sin(t), -.36 * math.cos(t)) for t in np.linspace(0, math.pi, 9)] \
            + [(-1.15 - .30 * math.sin(t), .06 + .30 * math.cos(t)) for t in np.linspace(0, math.pi, 9)] \
            + [(.75 + .22 * math.sin(t), -.02 - .22 * math.cos(t)) for t in np.linspace(0, math.pi, 7)] + [(-.55, .20)]
        def go(d, p):
            pts = [q(*v) for v in path]
            d.line(pts, fill=tuple(int(v * .62) for v in ink) + (255,), width=round(1.5 * S), joint='curve')
            d.line([(x - .25 * S, y - .35 * S) for x, y in pts], fill=ink + (255,), width=round(.8 * S), joint='curve')
        self.lay(go, .7)

    def band(self, x0, y0, r, ink=(206, 158, 104), a=0.):
        """A rubber band"""
        def go(d, p):
            t = np.linspace(0, 2 * math.pi, 90)
            k = (1.55 + .20 * np.sin(2 * t + .6) + .12 * np.sin(3 * t + 2)) * r
            pts = [p(x0 + u, y0 + v) for u, v in zip(k * np.cos(t + a) * .82, k * np.sin(t + a) * 1.2)]
            d.line(pts + pts[:2], fill=tuple(int(v * .7) for v in ink) + (255,), width=round(1.8 * S), joint='curve')
            d.line([(x - .3 * S, y - .4 * S) for x, y in pts + pts[:2]], fill=ink + (255,), width=round(.9 * S), joint='curve')
        self.lay(go, .8)

    def round(self, x0, y0, r, base, light, holes=0):
        """A coin, or a button"""
        def go(d, p):
            x, y = p(x0, y0)
            u = CM * S
            e = lambda dx, dy, r, c: d.ellipse((x + (dx - r) * u, y + (dy - r) * u, x + (dx + r) * u, y + (dy + r) * u), fill=c + (255,))
            dark = lambda f: tuple(int(v * f) for v in base)
            e(0, 0, r, dark(.66)), e(-.02, -.02, r * .95, light), e(0, 0, r * .86, base)
            if holes:
                e(.02, .02, r * .60, dark(.9))
                for a in range(4):
                    e(.17 * math.cos(a * math.pi / 2 + .5), .17 * math.sin(a * math.pi / 2 + .5), .065, (92, 82, 70))
            else:                                           # the relief: a wreath, worn flat
                for a in range(26):
                    v = a / 26 * 2 * math.pi
                    e(r * .70 * math.cos(v), r * .70 * math.sin(v), .055, light if a % 2 else dark(.8))
                e(0, 0, r * .42, dark(.93)), e(-.03, -.03, r * .36, base)
        self.lay(go, 1.1)

    def ticket(self, x0, y0, a):
        """A bus ticket of thin board, 57 x 25 mm"""
        im = Image.new('RGBA', (76, 34), (226, 170, 120, 255))
        d = ImageDraw.Draw(im)
        d.fontmode = '1'
        d.line((0, 6, 76, 6), fill=(188, 92, 66, 255), width=2)
        d.line((56, 0, 56, 34), fill=(188, 110, 80, 255))
        d.text((10, 11), '승차권', font=font('Galmuri11', 12), fill=(120, 48, 40, 255))
        d.ellipse((61, 13, 69, 21), fill=(0, 0, 0, 0))
        im = im.resize((round(76 * S * .72), round(34 * S * .72)), Image.LANCZOS).rotate(math.degrees(a), Image.BICUBIC, expand=True)
        self.lay(lambda d, p: d._image.alpha_composite(im, (round(x0 * S - im.width / 2), round(y0 * S - im.height / 2))), .6, .4)

    def ruler(self, x0, y0, a):
        """A ruler of 15 cm"""
        w, h = 520, 48
        im = Image.new('RGBA', (w, h), (222, 186, 122, 255))
        d = ImageDraw.Draw(im)
        for i in range(0, 151):
            x = 8 + (w - 16) * i / 150
            d.line((x, 0, x, 20 if i % 10 == 0 else 14 if i % 5 == 0 else 9), fill=(70, 46, 30, 255), width=1)
        for i in range(1, 15):
            d.text((8 + (w - 16) * i / 15, 32), str(i), font=font('Galmuri9', 20), fill=(70, 46, 30, 255), anchor='mm')
        d.line((0, h - 2, w, h - 2), fill=(176, 138, 84, 255), width=3)
        im = im.rotate(math.degrees(a), Image.BICUBIC, expand=True)
        self.lay(lambda d, p: d._image.alpha_composite(im, (round(x0 * S - im.width / 2), round(y0 * S - im.height / 2))), 2.2)

    def done(self, warm=1.):
        """With the shade in the folds along the walls, deeper where they keep the light off"""
        y, x = np.mgrid[:self.h, :self.w]
        d = np.minimum(np.minimum(x + .5, self.w - x - .5), np.minimum(y + .5, self.h - y - .5)) / CM
        left_up = np.minimum(x + .5, y + .5) / CM
        return self.a * (1 - .42 * np.exp(-d / .55) - .30 * np.exp(-left_up / 1.6))[..., None]


def aged(a, seed, folds=()):
    """Paper that has lain in a drawer for years: yellowed in patches, creased where it was folded"""
    h, w = a.shape[:2]
    a = a * (1 + .015 * noise(w, h, .8, seed) + .03 * noise(w, h, 30, seed + 1))[..., None]
    a = mix(a, a * np.array((.98, .90, .74)), np.clip(noise(w, h, 50, seed + 2) * .6 + .15, 0, .6))
    for at in folds:
        a[:, at] *= .93
        a[:, at + 1] *= 1.05
    return a


def dots():
    w, h = ROOMS[0], HIGH
    im = Image.new('RGB', (w * S, h * S), (118, 142, 136))
    d = ImageDraw.Draw(im)
    for j in range(-1, 17):
        for i in range(-1, 40):
            x, y = ((i + (j & 1) / 2) * 13.2 + 3) * S, (j * 11.4 + 4) * S
            d.ellipse((x - 1.5 * S, y - 1.5 * S, x + 1.5 * S, y + 1.5 * S), fill=(190, 202, 186))
    return aged(np.asarray(im.resize((w, h), Image.BOX)).astype(float), 150, (153, 307))


def sprigs():
    """Wallpaper that was left over: small sprigs in two greens"""
    w, h = ROOMS[2], HIGH
    im = Image.new('RGB', (w * S, h * S), (229, 219, 196))
    d = ImageDraw.Draw(im)
    step = 23 * S
    for j in range(-1, 12):
        for i in range(-1, 30):
            x, y = (i + (j & 1) / 2) * step, j * step * .72
            q = 1 if (i + j) % 2 else -1
            r = 2.7 * S
            d.line((x - q * r * 1.1, y + r * 1.4, x + q * r * .3, y - r * .7), fill=(168, 178, 146), width=round(.9 * S))
            for a, b, e in ((-.75, .2, .75), (.7, -.1, .8), (.2, -1.1, .7)):
                d.ellipse((x + q * r * a - r * e * .75, y + r * b - r * e * .5, x + q * r * a + r * e * .75, y + r * b + r * e * .5),
                          fill=(176, 188, 156) if e < .8 else (208, 160, 142))
    a = np.asarray(im.resize((w, h), Image.BOX)).astype(float)
    return aged(a, 50, (160, 320, 480))


def bare():
    a = wood(ROOMS[1], HIGH, 210, .55, (178, 132, 88))
    a = mix(a, a.mean((0, 1)), np.full(a.shape[:2], .45))
    y, x = np.mgrid[:HIGH, :ROOMS[1]]
    r = np.hypot(x - 262, y - 112)                          # where a cup stood
    a *= (1 - .16 * np.exp(-((r - 27) / 1.6) ** 2) * (.55 + .45 * np.sin(np.arctan2(y - 112, x - 262) * 1.5 + 1)))[..., None]
    for k in (52, 105):                                     # three boards
        a[k] *= .62
        a[k + 1] *= 1.08
    return a


def linings():
    s = Sheet(dots())
    BITS[0](s)
    b = Sheet(bare())
    BITS[1](b)
    t = Sheet(sprigs())
    BITS[2](t)
    return s.done(), b.done(), t.done()


STEEL, COPPER, NICKEL = (206, 210, 214), ((182, 128, 84), (226, 178, 128)), ((176, 178, 180), (222, 224, 226))


def _stationery(s):
    s.ruler(330, 12, .01)
    s.clip(446, 60, 1.35, STEEL), s.clip(438, 74, .35, STEEL), s.clip(12, 146, 2.7, (214, 92, 76))
    s.band(446, 138, 7.)


def _made(s):
    s.clip(12, 30, 1.2, (90, 134, 170))


def _toys(s):
    s.round(12, 148, 1.0, *COPPER), s.round(629, 12, .82, *NICKEL)
    s.round(626, 146, .55, (222, 214, 196), (250, 246, 234), 4)


BITS = [_stationery, _made, _toys]


def paint():
    pass


def sheet():
    a = np.zeros((512, 1024, 3)) + np.array((150, 104, 62))
    for (x, y), im in zip(FLOORS, linings()):
        h, w = im.shape[:2]
        im = np.pad(im, ((4, 4), (4, 4), (0, 0)), 'edge')
        a[y - 4:y + h + 4, x - 4:x + w + 4] = im
    x, y, w, h = PLANK
    a[y - 4:y + h + 4] = np.pad(wood(w, h, 60), ((4, 4), (0, 0), (0, 0)), 'edge')
    x, y, w, h = END
    a[y:y + h, x:x + w] = wood(w, h, 70, 1.6, (150, 104, 62)) * .92
    return np.clip(a, 0, 255) / 255


def uv(x, y):
    return x / 1024, y / 512


def board(m, c, at, long, wide, row=0, n=None, rgb=(1, 1, 1), gloss=.35):
    """A piece of wood: `at` cm along its plank, `long` and `wide` in cm; c: its corners, the first two along the lower edge"""
    x0, y0, w, h = PLANK
    v = y0 + 2 + row * 23 % max(1, h - 4 - round(wide * CM))
    u = []
    for t in (at, at + long):                               # to and fro on the plank
        t = t * CM % (2 * w - 4)
        u.append(x0 + 1 + (t if t < w - 2 else 2 * w - 4 - t))
    m.face(c, [uv(u[0], v + wide * CM), uv(u[1], v + wide * CM), uv(u[1], v), uv(u[0], v)], n, rgb, gloss)


def floor():
    m = Mesh()
    for start, wide, (u, v) in zip(STARTS, ROOMS, FLOORS):
        n = wide // 80
        for i in range(n):
            a, b = wide * i / n, wide * (i + 1) / n
            m.face([((start + x) / CM, y, 0) for x, y in ((a, -H / 2), (b, -H / 2), (b, H / 2), (a, H / 2))],
                   [uv(u + a, v + HIGH), uv(u + b, v + HIGH), uv(u + b, v), uv(u + a, v)], (0, 0, 1), gloss=.06)
    return m


def cuts(a, b, step=9.3):
    return np.linspace(a, b, max(1, round((b - a) / step)) + 1)


def wall(a, b, high, thick, front=False, row=0):
    """Along x from a to b, its inner side at y = 0 looks to +y, the rest lies below 0; the upper edges are rounded by hands"""
    m, e = Mesh(), .14
    for p, q in zip(cuts(a, b), cuts(a, b)[1:]):
        for z0, z1 in ((0, 1.4), (1.4, high - e)):
            board(m, [(q, 0, z0), (p, 0, z0), (p, 0, z1), (q, 0, z1)], q, p - q, z1 - z0, row + 2 * (z0 > 0), (0, 1, 0))
        top = [(0, high - e), (-e, high), (e - thick, high), (-thick, high - e), (-thick, -.8 if front else 0)]
        for i, (n, r, g) in enumerate((((0, 1, 1), 5, .5), (None, 5, .4), ((0, -1, 1), 5, .5), (None, 2, .45))):
            (y1, z1), (y0, z0) = top[i], top[i + 1]
            board(m, [(p, y0, z0), (q, y0, z0), (q, y1, z1), (p, y1, z1)], p, q - p, math.hypot(y1 - y0, z1 - z0), r + row, n, gloss=g)
    return m


def walls():
    """All that stands around the floors. Its corners are darkened by what stands near."""
    h = H / 2
    m = wall(-SIDE, W + SIDE, DEEP + UP, FRONT, True).at(T(0, -h))
    m += wall(-W - SIDE, SIDE, DEEP, SIDE, row=1).at(T(0, h) @ R('z', 180))
    m += wall(-h, h, DEEP, SIDE, row=2).at(T(0, 0) @ R('z', -90))
    m += wall(-h, h, DEEP, SIDE, row=3).at(T(W, 0) @ R('z', 90))
    for s in STARTS[1:]:                                    # a board between, seen from both sides
        x = s / CM
        b = wall(-h, h, LOW, WALL / CM / 2, row=4).at(T(x, 0) @ R('z', -90)) + wall(-h, h, LOW, WALL / CM / 2, row=4).at(T(x - WALL / CM, 0) @ R('z', 90))
        m += b
    return shade(m, [m, floor()], 3.2, 40, .60, only=lambda c: c[:, 2] < LOW - .3)


def into(g):
    import form
    a = sheet()
    g.texture('WOOD', a, 'etc1', '', mips=False, dither=False)
    form.into(g, 'FLOOR', floor())
    form.into(g, 'WALLS', walls())
    return a
