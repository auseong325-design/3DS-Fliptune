# SPDX-License-Identifier: MIT
"""The wooden drawer: its shapes and colours. Paper lies on the floor, and what gathers at the edges of every drawer: a ruler, a
rubber, a battery, clips, a rubber band, a bus ticket, a button, a coin. The middle is free for the toys.
Centimetres; the origin is the middle of the floor, z up, the front with the knob to -y."""
import math
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter
from form import Mesh, R, T, block, leaks, plate, rounded, shade, turned, wall
from paint import font, mix, noise

W, H, DEEP = 26.1, 14.4, 4.2                # inside
SIDE, FRONT, UP = 1.1, 1.7, .7              # thickness of the sides and of the front, and how much higher the front is
K, S = 512 / W, 3                           # points to the centimetre of the paper
# places in the texture of 512 x 512
WOOD, END, RULER, RUBBER, CELL = (0, 288, 512, 128), (0, 420, 256, 24), (0, 448, 300, 28), (300, 420, 96, 28), (400, 420, 100, 28)
PLAIN = (304, 456, 16, 16)
# where they lie on the floor: middle, size, turned by, height, how dark their shade is
RULER_AT = (3.3, 5.75, 15.2, 1.45, math.radians(-3.8), .22, .42)
RUBBER_AT = (-9.6, 5.35, 4.2, 1.9, math.radians(14), 1.05, .42)
CELL_AT = (12.15, -2.1, 1.3, 5.0, math.radians(-2), .9, .42)


def wood(w, h, seed, lines=.9, tone=(176, 126, 78)):
    """Planed beech, the grain along x, long arches in it"""
    y, x = np.mgrid[:h, :w].astype(float)
    bend = noise(w, h, 60, seed) * 26 + 6 * np.sin(x / w * 5 + seed)
    ring = (y + bend) * .20 * lines
    a = np.sin(ring * 2 * math.pi) * .5 + .5
    fine = gaussian_filter(np.random.default_rng(seed + 1).standard_normal((h, w)), (.55, 9), mode='wrap')
    pores = gaussian_filter(np.random.default_rng(seed + 2).standard_normal((h, w)), (.35, 3.2), mode='wrap')
    k = .90 + .11 * a ** 2 + .28 * fine / np.abs(fine).max() + .05 * noise(w, h, 24, seed + 3) - .10 * (pores / pores.std() > 2.3)
    return np.array(tone) * k[..., None] * (1 - .04 * a[..., None] * np.array((0, .5, 1)))


class Sheet:
    """Things drawn on the lining in centimetres from its middle, each with its own soft shadow to the lower right"""
    def __init__(self, a):
        self.a, (self.h, self.w) = a, a.shape[:2]

    def lay(self, draw, high=.12, dark=.5):
        """draw(d, p) paints with p: (x, y) in cm → points of the large picture"""
        im = Image.new('RGBA', (self.w * S, self.h * S), (0, 0, 0, 0))
        k = K * S
        draw(ImageDraw.Draw(im), lambda x, y: (self.w * S / 2 + x * k, self.h * S / 2 - y * k))
        b = np.asarray(im).astype(float)
        o = b[..., 3:] / 255
        small = lambda v: v.reshape(self.h, S, self.w, S, -1).mean((1, 3))
        cover = small(o)
        c = small(b[..., :3] * o) / np.maximum(cover, 1e-6)
        d = high * K
        s = np.roll(gaussian_filter(cover[..., 0], max(.6, d * .55)), (round(d * .5), round(d * .7)), (0, 1))
        self.a = self.a * (1 - dark * s[..., None])
        self.a = self.a * (1 - cover) + c * cover

    def under(self, x0, y0, w, h, turn, high, dark):
        """The shade of something that stands on the lining, `w` by `h` cm: close below its edges, and long to the lower right"""
        y, x = np.mgrid[:self.h, :self.w] + .5
        for away, soft, k in ((0, .10, .55), (high * .5, .12 + high * .3, 1.)):
            dx, dy = (x - self.w / 2) / K - x0 - away * .8, (self.h / 2 - y) / K - y0 + away * .6
            c, s = math.cos(turn), math.sin(turn)
            q = np.maximum(np.abs(dx * c + dy * s) - w / 2, np.abs(dy * c - dx * s) - h / 2)
            self.a = self.a * (1 - dark * k * np.clip(.5 - q / soft / 2, 0, 1) ** 1.5)[..., None]


def lining():
    """Wallpaper that was left over: small sprigs in two greens, yellowed where the light comes in, a crease"""
    w, h = 512, 283
    im = Image.new('RGB', (w * S, h * S), (229, 219, 196))
    d = ImageDraw.Draw(im)
    step = 1.18 * K * S
    for j in range(-1, 16):
        for i in range(-1, 26):
            x, y = (i + (j & 1) / 2) * step, j * step * .72
            q = 1 if (i + j) % 2 else -1
            r = 2.7 * S
            d.line((x - q * r * 1.1, y + r * 1.4, x + q * r * .3, y - r * .7), fill=(168, 178, 146), width=round(.9 * S))
            for a, b, e in ((-.75, .2, .75), (.7, -.1, .8), (.2, -1.1, .7)):
                d.ellipse((x + q * r * a - r * e * .75, y + r * b - r * e * .5, x + q * r * a + r * e * .75, y + r * b + r * e * .5),
                          fill=(176, 188, 156) if e < .8 else (208, 160, 142))
    a = np.asarray(im.resize((w, h), Image.BOX)).astype(float)
    y, x = np.mgrid[:h, :w]
    a = a * (1 + .015 * noise(w, h, .8, 50) + .03 * noise(w, h, 30, 51))[..., None]
    a = mix(a, (214, 190, 146), np.clip(noise(w, h, 50, 52) * .5 + .12, 0, .5))
    for at in (171, 342):                                   # it lay folded
        a[:, at] *= .93
        a[:, at + 1] *= 1.05
    s = Sheet(a)
    for at in (RULER_AT, RUBBER_AT, CELL_AT):
        s.under(*at)
    # the ticket: 57 x 25 mm of thin board, punched once
    def ticket(d, p):
        c, sn = math.cos(.21), math.sin(.21)
        q = lambda x, y: p(9.0 + x * c - y * sn, -5.15 + x * sn + y * c)
        d.polygon([q(-2.5, -1.2), q(2.5, -1.2), q(2.5, 1.2), q(-2.5, 1.2)], fill=(226, 170, 120, 255))
        d.line([q(-2.5, .55), q(2.5, .55)], fill=(188, 92, 66, 255), width=S)
        d.line([q(1.2, -1.2), q(1.2, 1.2)], fill=(188, 110, 80, 255), width=S)
        x, y = q(1.85, -.35)
        d.ellipse((x - .24 * K * S, y - .24 * K * S, x + .24 * K * S, y + .24 * K * S), fill=(0, 0, 0, 0))
        im = Image.new('RGBA', (74, 46), (0, 0, 0, 0))
        ink = (120, 48, 40, 255)
        e = ImageDraw.Draw(im)
        e.fontmode = '1'
        # what is printed small is a row of dots at this size
        for x in (18, 24, 32, 37, 45, 53):
            e.rectangle((x, 6, x + (3 if x % 2 else 4), 8), fill=(150, 78, 60, 255))
        # a bus and a number: the same in every language
        e.rounded_rectangle((15, 18, 38, 30), 3, fill=ink)
        for x in (18, 24, 30):
            e.rectangle((x, 20, x + 4, 24), fill=(226, 170, 120, 255))
        for x in (19, 30):
            e.ellipse((x - 1, 27, x + 5, 33), fill=(226, 170, 120, 255))
            e.ellipse((x, 28, x + 4, 32), fill=ink)
        e.text((42, 17), '27', font=font('Galmuri14', 15), fill=ink)
        im = im.resize((im.width * S, im.height * S), Image.NEAREST).rotate(math.degrees(.21), Image.BICUBIC, expand=True)
        x, y = q(-.55, 0)
        d._image.alpha_composite(im, (round(x - im.width / 2 - 12 * S), round(y - im.height / 2)))
    s.lay(ticket, .05, .4)
    def clip(x0, y0, a, ink, f=1.):
        def go(d, p):
            c, sn = math.cos(a), math.sin(a)
            q = lambda x, y: p(x0 + (x * c - y * sn) * f, y0 + (x * sn + y * c) * f)
            path = [(-.55, -.36)] + [(1.15 + .36 * math.sin(t), -.36 * math.cos(t)) for t in np.linspace(0, math.pi, 9)] \
                + [(-1.15 - .30 * math.sin(t), .06 + .30 * math.cos(t)) for t in np.linspace(0, math.pi, 9)] \
                + [(.75 + .22 * math.sin(t), -.02 - .22 * math.cos(t)) for t in np.linspace(0, math.pi, 7)] + [(-.55, .20)]
            pts = [q(*v) for v in path]
            d.line(pts, fill=tuple(int(v * .62) for v in ink) + (255,), width=round(2.2 * S), joint='curve')
            d.line([(x - .35 * S, y - .5 * S) for x, y in pts], fill=ink + (255,), width=round(1.1 * S), joint='curve')
        return go
    s.lay(clip(-11.3, 1.6, 1.35, (206, 210, 214)), .06)
    s.lay(clip(-10.35, .35, .35, (206, 210, 214)), .06)
    s.lay(clip(-11.6, -1.35, 2.3, (214, 92, 76)), .06)
    def band(d, p):
        t = np.linspace(0, 2 * math.pi, 90)
        r = 1.55 + .20 * np.sin(2 * t + .6) + .12 * np.sin(3 * t + 2)
        pts = [p(10.9 + a * 1.0, 1.4 + b * 1.25) for a, b in zip(r * np.cos(t) * .82, r * np.sin(t))]
        d.line(pts + pts[:2], fill=(150, 104, 62, 255), width=round(2.6 * S), joint='curve')
        d.line([(x - .4 * S, y - .5 * S) for x, y in pts + pts[:2]], fill=(206, 158, 104, 255), width=round(1.3 * S), joint='curve')
    s.lay(band, .07)
    def round_(x0, y0, r, base, light, holes=0):
        def go(d, p):
            x, y = p(x0, y0)
            u = K * S
            e = lambda dx, dy, r, c: d.ellipse((x + dx * u - r * u, y + dy * u - r * u, x + dx * u + r * u, y + dy * u + r * u), fill=c + (255,))
            e(0, 0, r, tuple(int(v * .66) for v in base)), e(-.02, -.02, r * .95, light), e(0, 0, r * .86, base)
            if holes:
                e(.02, .02, r * .60, tuple(int(v * .9) for v in base))
                for a in range(4):
                    e(.17 * math.cos(a * math.pi / 2 + .5), .17 * math.sin(a * math.pi / 2 + .5), .065, (92, 82, 70))
            else:                                           # the relief: a wreath, worn flat
                for a in range(26):
                    v = a / 26 * 2 * math.pi
                    e(r * .70 * math.cos(v), r * .70 * math.sin(v), .055, light if a % 2 else tuple(int(v * .8) for v in base))
                e(0, 0, r * .42, tuple(int(v * .93) for v in base)), e(-.03, -.03, r * .36, base)
        return go
    s.lay(round_(4.7, -6.05, .60, (222, 214, 196), (250, 246, 234), 4), .10)
    s.lay(round_(-11.7, -5.75, 1.12, (182, 128, 84), (226, 178, 128)), .10)
    s.lay(round_(-9.6, -6.0, .92, (176, 178, 180), (222, 224, 226)), .10)
    a = s.a
    # shade in the folds along the walls
    d = np.minimum(np.minimum(x + .5, w - x - .5), np.minimum(y + .5, h - y - .5)) / K
    left_up = np.minimum(x + .5, y + .5) / K
    return a * (1 - .42 * np.exp(-d / .55) - .30 * np.exp(-left_up / 1.6))[..., None]


def colours():
    a = np.zeros((512, 512, 3)) + np.array((150, 104, 62))
    put = lambda b, im: a.__setitem__((slice(b[1], b[1] + im.shape[0]), slice(b[0], b[0] + im.shape[1])), im)
    put((0, 0), lining())
    a[283:288] = a[282]
    put(WOOD, wood(512, WOOD[3], 60))
    a[WOOD[1] + WOOD[3]:END[1]] = a[WOOD[1] + WOOD[3] - 1]
    put(END, wood(256, END[3], 70, 1.6, (150, 104, 62)) * .92)
    # a ruler of 15 cm, 20 points to the centimetre
    w, h = RULER[2] * 4, RULER[3] * 4
    im = Image.new('RGB', (w, h), (222, 186, 122))
    d = ImageDraw.Draw(im)
    for i in range(0, 151):
        x = 8 + (w - 16) * i / 150
        # a millimetre is one point of the screen: only a breath of it, or the lines clot
        far, ink = (40, (70, 46, 30)) if i % 10 == 0 else (28, (104, 74, 48)) if i % 5 == 0 else (16, (196, 158, 102))
        d.line((x, 0, x, far), fill=ink, width=5 if i % 5 == 0 else 3)
    small = np.asarray(im.resize((RULER[2], RULER[3]), Image.BOX))
    im = Image.fromarray(small)
    d = ImageDraw.Draw(im)
    d.fontmode = '1'
    for i in range(1, 15):
        d.text((2 + 296 * i / 15, 16), str(i), font=font('Galmuri9', 10), fill=(70, 46, 30), anchor='mm')
    put(RULER, np.asarray(im).astype(float) * (.95 + .08 * wood(300, 28, 80)[..., :1] / 176))
    # rubber: a paper sleeve in blue and white, open at both ends, one of them worn round and grey
    r = np.zeros((28, 96, 3)) + np.array((238, 236, 230))
    r[:, 28:88] = (52, 92, 158)
    r[:, 60:72] = (240, 238, 232)
    r[:, 28] = r[:, 87] = (34, 62, 112)
    r = mix(r, (120, 118, 122), np.clip(noise(96, 28, 2.4, 90) * 1.1, 0, 1) * np.clip((16 - np.mgrid[:28, :96][1]) / 14, 0, 1))
    put(RUBBER, r)
    # an AA cell: copper top, black and gold
    c = np.zeros((28, 100, 3)) + np.array((44, 46, 52))
    c[:, 66:] = (206, 150, 84)
    c[:, 64:66] = (236, 228, 200)
    c[:, :3] = c[:, 96:] = (170, 174, 178)
    c[:, 14:20] = (206, 62, 48)
    # round it: v runs from its back (0) down to the paper (1)
    c = np.clip(c * np.interp(np.arange(28) / 27, (0, .10, .24, .5, 1), (1.25, 1.15, 1., .80, .60))[:, None, None], 0, 250)
    c[1:4, 4:64] += 26                          # its varnish
    put(CELL, c)
    a[PLAIN[1]:PLAIN[1] + 16, PLAIN[0]:PLAIN[0] + 16] = (188, 190, 194)
    return np.clip(a, 0, 255) / 255


def uv(x, y):
    return x / 512, y / 512


def flat(b):
    return uv(b[0] + b[2] / 2, b[1] + b[3] / 2)


def board(m, c, a, b, wide, row=0, n=None, rgb=(1, 1, 1), gloss=.35, strip=WOOD):
    """A piece of wood between a and b (0 to 1 along the whole board, so that the grain goes on) and `wide` cm across; `row`: which
    part of the plank"""
    x0, y0, w, h = strip
    high = min(wide * 17.5, h - 4)
    v = y0 + 2 + row * 23 % max(1, h - 4 - high)
    u0, u1 = (x0 + 2 + t * (w - 4) for t in (a, b))
    m.face(c, [uv(u0, v + high), uv(u1, v + high), uv(u1, v), uv(u0, v)], n, rgb, gloss)


def box():
    """Floor with paper, four walls, their upper edges rounded by hands, the front with its knob"""
    m = Mesh()
    x, y, t = W / 2, H / 2, DEEP
    # the floor in pieces: light and shade of the corners run over it
    n, k = 6, 3
    for i in range(n):
        for j in range(k):
            c = [(-x + W * a / n, -y + H * b / k) for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]
            m.face([(*q, 0) for q in c], [uv((q[0] / W + .5) * 511 + .5, (.5 - q[1] / H) * 282 + .5) for q in c], gloss=.06)
    e = .14
    for side, (half, along, thick, high) in enumerate(((y, x, FRONT, t + UP), (x, y, SIDE, t), (y, x, SIDE, t), (x, y, SIDE, t))):
        # built for the wall at -y, seen from inside and above, then turned
        w = Mesh()
        cuts = np.linspace(-along, along, 4)
        for p, q in zip(cuts, cuts[1:]):
            a, b = p / along / 2 + .5, q / along / 2 + .5
            for z0, z1 in ((0, 1.4), (1.4, t - e)):
                board(w, [(q, -half, z0), (p, -half, z0), (p, -half, z1), (q, -half, z1)], b, a, z1 - z0, side + 2 * (z0 > 0), (0, 1, 0))
        o = along + (SIDE if side % 2 == 0 else 0)
        out, inn = -half - thick, -half
        ends = np.linspace(-o, o, 4)
        for p, q in zip(ends, ends[1:]):
            a, b = p / o / 2 + .5, q / o / 2 + .5
            if side == 0:                                   # it stands higher than the others
                board(w, [(q, inn, t - e), (p, inn, t - e), (p, inn, high - e), (q, inn, high - e)], b, a, UP, 4, (0, 1, 0))
            top = [(inn, high - e), (inn - e, high), (out + e, high), (out, high - e), (out, -.8 if side == 0 else 0)]
            for i, (n, r, g) in enumerate((((0, 1, 1), 5, .5), (None, 5, .4), ((0, -1, 1), 5, .5), (None, 2, .45))):
                (y1, z1), (y0, z0) = top[i], top[i + 1]
                board(w, [(p, y0, z0), (q, y0, z0), (q, y1, z1), (p, y1, z1)], a, b, math.hypot(y1 - y0, z1 - z0), r + side, n, gloss=g)
        if side == 0:
            for s in (-1, 1):                               # the ends of the front
                c = [(s * o, out, -.8), (s * o, inn, -.8), (s * o, inn, high), (s * o, out, high)]
                board(w, c[::s], .1, .3, high, 0, strip=END)
        m += w.at(R('z', side * 90))
    knob = turned([(.62, 0), (.55, .55), (1.38, .80), (1.45, 1.10), (1.05, 1.42), (0, 1.55)], 11,
                  lambda i, t, x, y: uv(20 + 120 * t, 292 + 16 * i), (), gloss=.8, rgb=(.96, .92, .86))
    return m + knob.at(T(0, -y - FRONT, 1.9) @ R('x', 90))


def desk():
    """What the drawer comes out of: the edge of the table above it, and the dark below"""
    m = Mesh()
    y, z = H / 2 + SIDE - 1.2, DEEP + .55
    for i in range(3):
        p, q, a, b = i * 20 - 30, i * 20 - 10, i / 3, (i + 1) / 3
        board(m, [(p, y, z), (q, y, z), (q, y - .25, z + .25), (p, y - .25, z + .25)], a, b, .3, 0, (0, -1, -.6), (.6, .58, .56))
        board(m, [(p, y - .25, z + .25), (q, y - .25, z + .25), (q, y - .25, z + 2.2), (p, y - .25, z + 2.2)], a, b, 2, 1, rgb=(.86, .83, .80), gloss=.5)
        board(m, [(p, y - .25, z + 2.2), (q, y - .25, z + 2.2), (q, y, z + 2.45), (p, y, z + 2.45)], a, b, .3, 2, (0, -1, 1), gloss=.6)
        board(m, [(p, y, z + 2.45), (q, y, z + 2.45), (q, y + 12, z + 2.45), (p, y + 12, z + 2.45)], a, b, 7, 3, gloss=.5)
        m.face([(q, y, z), (p, y, z), (p, y + 9, z), (q, y + 9, z)], flat(END), rgb=(.2, .2, .2), gloss=.05)
    return m


def things():
    """The few that stand higher than paper"""
    strip = lambda b, x, y: uv(b[0] + 1 + x * (b[2] - 2), b[1] + 1 + (1 - y) * (b[3] - 2))
    p, n = rounded(15.2, 1.45, .10, 1)
    m = plate(p, .22, 1, lambda x, y: strip(RULER, x / 15.2 + .5, y / 1.45 + .5), gloss=.55)
    foot, _ = rounded(15.1, 1.35, .10, 1)                   # smaller below: from straight above no thin line of its side shows
    m += wall(foot, n, 0, .22, lambda i, t: uv(RULER[0] + 150, RULER[1] + 26), q=p, rgb=(.8, .78, .74), n1=.3, gloss=.3)
    m = m.at(T(*RULER_AT[:2]) @ R('z', math.degrees(RULER_AT[4])))
    edge = rounded(4.2, 1.9, .22, 1)[0]
    def eraser(face, x, y):
        if face == 'side':                                  # what is printed goes on around the edge
            x, y = edge[round(x * len(edge)) % len(edge)][0], y - .5
        return strip(RUBBER, x / 4.2 + .5, .5 + y / 1.9)
    e = block(4.2, 1.9, 1.05, .22, eraser, .12, 1, step=9, gloss=.10)
    p = e.t[..., :3]                                        # what lies on the paper is never seen
    down = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])[:, 2] < -1e-6
    m += Mesh(e.t[~down]).at(T(*RUBBER_AT[:2], .525) @ R('z', math.degrees(RUBBER_AT[4])))
    return m + cell().at(T(12.15, -4.6, .70) @ R('z', 88))


def cell():
    """An AA cell on its side; u runs along it, v around"""
    m, x0, y0 = Mesh(), CELL[0], CELL[1]
    r, k = .70, 8
    row = [(0, 0, 1, (-1, 0)), (0, .62, 1, (-1, .2)), (.07, r, 4, (0, 1)), (4.75, r, 95, (0, 1)), (4.84, .28, 98, (1, .2)), (5.04, .24, 99, (.5, 1)), (5.05, 0, 99, (1, 0))]
    for (a, ra, ua, na), (b, rb, ub, nb) in zip(row, row[1:]):
        for i in range(k):
            t0, t1 = 2 * math.pi * i / k, 2 * math.pi * (i + 1) / k
            pt = lambda x, r, t: (x, r * math.cos(t), r * math.sin(t))
            nn = lambda n, t: (n[0], n[1] * math.cos(t), n[1] * math.sin(t))
            v0, v1 = (y0 + 1 + 26 * abs((t / math.pi + .5) % 2 - 1) for t in (t0, t1))
            hard = b - a > .02
            q = [pt(a, ra, t1), pt(b, rb, t1), pt(b, rb, t0), pt(a, ra, t0)]
            w = [uv(x0 + ua, v1), uv(x0 + ub, v1), uv(x0 + ub, v0), uv(x0 + ua, v0)]
            nq = [nn(na, t1), nn(nb, t1), nn(nb, t0), nn(na, t0)] if hard else [(1 if a > 2 else -1, 0, 0)] * 4
            m.face(q, w, nq, gloss=.8)
    assert not leaks(m)
    return m


def all_():
    b = box()
    low = lambda c: c[:, 2] < DEEP - .2
    return shade(b, [b], 3.2, 40, .60, only=low), things(), desk()
