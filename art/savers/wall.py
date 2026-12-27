# SPDX-License-Identifier: MIT
"""A clock on the wall, a calendar whose days are torn off, a memo with masking tape."""
from PIL import Image, ImageDraw, ImageFont
import figures
from paint import *

R = 99                                                       # outer radius of the rim
IN = 85                                                      # the face


PAPER = (104, 96)                                            # the pattern of the wallpaper comes again after so many points
OVER = 2                                                     # and goes on so far beyond, for a wall that lies between two points


def paperhanging():
    """Pressed wallpaper: narrow stripes, and between them a small sprig that stands half a step higher in every second row. Takes
    a colour. It is printed on every wall, whatever the room of the theme is: nobody hangs a clock over a pool."""
    w, h = PAPER
    f = Field(w, h)
    pulp = noise(f.x.shape, .8, 61) * .012 + noise(f.x.shape, 2.6, 62, (1, 2)) * .010
    step = w / 4
    u = f.x % step
    v = .80 + pulp
    v += .030 * (np.abs(u - step / 2) < step * .27)          # the broad stripe, a little lighter
    for x in (step * .23, step * .77):                       # and its two fine lines
        d = np.minimum(np.abs(u - x), step - np.abs(u - x))
        v -= .055 * np.exp(-(d / .42) ** 2)
        v += .035 * np.exp(-((d - .95) / .45) ** 2)
    sprig = f.x * 0 + 1e9
    for i in range(4):
        for j in (-1, 0, 1, 2):
            cx, cy = (i + .5) * step, (j + .25 + .5 * (i % 2)) * h / 2
            x, y = f.x - cx, f.y - cy
            stem = np.hypot(np.maximum(np.abs(y - 1.5) - 7.5, 0), x - 1.1 * np.sin(y / 4)) - .45
            sprig = np.minimum(sprig, stem)
            for side, up in ((1, 4.5), (-1, 1.0), (1, -2.5)):              # leaves
                a, b = (x - side * 3.4) * .80 - side * (y - up) * -.60, (y - up) * .80 + side * (x - side * 3.4) * -.60
                q = np.hypot(a / 3.4, b / 1.35)
                sprig = np.minimum(sprig, (q - 1) * 1.35)
            for k in range(5):                               # a flower of five petals
                t = k * 2 * np.pi / 5 - np.pi / 2
                sprig = np.minimum(sprig, np.hypot(x - 2.3 * np.cos(t), y + 8.4 - 2.3 * np.sin(t)) - 1.55)
    m = inside(sprig)
    v += .062 * m
    v += .060 * (m - np.roll(m, (3, 2), (0, 1)))             # pressed out of the paper: light above, shade below
    v = np.pad(v, OVER * K, 'wrap')
    l = Layer(Field(w + 2 * OVER, h + 2 * OVER))
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), np.ones(v.shape))
    return l.done()


def rim():
    """Turned plastic or lacquered tin, thick and round. Takes a colour."""
    f = Field(2 * R + 2, 2 * R + 2, -R - 1, -R - 1)
    r = np.hypot(f.x, f.y)
    ring = np.abs(r - (R + IN - 1) / 2) - (R - IN + 1) / 2
    k = (r - (R + IN - 1) / 2) / ((R - IN + 1) / 2)           # -1 inside, 1 outside
    s = np.sin(np.clip(k, -1, 1) * np.pi / 2 * .93)
    n = np.stack([f.x / np.maximum(r, 1) * s, f.y / np.maximum(r, 1) * s, np.sqrt(np.maximum(1 - s * s, 0))], -1)
    v = lit(n, .38, .72, .30, 30) + noise(f.x.shape, 16, 4) * .012
    v *= 1 - .30 * inside(np.abs(k - .38) * 8 - .45) + .16 * inside(np.abs(k - .30) * 8 - .4)       # a turned groove
    l = Layer(f)
    l.put(np.repeat(np.clip(v * .92, 0, 1)[..., None], 3, 2), inside(ring))
    l.mul(.72, inside(np.abs(r - R + .5) - .55) * .9)
    return l.done()


def face():
    """White enamel, printed. The rim throws a shadow on it from the upper left."""
    w = 2 * IN + 2
    f = Field(w, w, -IN - 1, -IN - 1)
    r = np.hypot(f.x, f.y)
    l = Layer(f)
    v = .945 - .035 * (f.x + f.y) / (2 * IN) + noise(f.x.shape, 30, 8) * .006
    l.put(np.repeat(v[..., None], 3, 2), inside(r - IN - .4))
    for i in range(60):
        a = i * np.pi / 30
        c, s = np.sin(a), -np.cos(a)
        big = i % 5 == 0
        m = f.line(c * (75 if big else 77.4), s * (75 if big else 77.4), c * 80.4, s * 80.4, 0)
        across = np.abs(f.x * s - f.y * c) - (1.35 if big else .5)
        along = f.x * c + f.y * s
        m = np.maximum(across, np.maximum((74.5 if big else 77.2) - along, along - 80.6))
        l.put((.10, .10, .11), inside(m))
    ink = np.zeros((w, w), np.float32)
    for n in range(1, 13):                                   # numerals stand upright, their middles on a circle
        a = n * np.pi / 6
        m = figures.number(str(n), 11, 17, 2.5, 2)
        far = 59 if n in (10, 11) else 62                    # two figures are wide, they would touch the marks
        cx, cy = w / 2 + np.sin(a) * far, w / 2 - np.cos(a) * far + .3
        x, y = round(cx - m.shape[1] / 2), round(cy - m.shape[0] / 2)
        ink[y:y + m.shape[0], x:x + m.shape[1]] = np.maximum(ink[y:y + m.shape[0], x:x + m.shape[1]], m)
    im = Image.new('L', (w, w), 0)
    d = ImageDraw.Draw(im)
    d.fontmode = '1'
    font = ImageFont.truetype(str(__import__('pathlib').Path(__file__).resolve().parents[4] / 'fonts/Galmuri9.ttf'), 10)
    d.text((w / 2 - d.textlength('QUARTZ', font) / 2, w / 2 + 27), 'QUARTZ', 255, font)
    ink = np.maximum(ink, np.asarray(im, np.float32) / 255 * .55)
    l.put((.10, .10, .11), np.repeat(np.repeat(ink, K, 0), K, 1))
    deep = gaussian_filter(np.roll(1 - inside(r - IN + 1), (5 * K, 4 * K), (0, 1)), 2.6 * K)
    l.mul(1 - .52 * np.clip(deep, 0, 1))
    l.mul(.72, np.clip((r - IN + 1.8) / 1.8, 0, 1))
    return l.done()


def hand(w, h, pts, more=()):
    """A mask; the axle is the middle of the picture."""
    f = Field(w, h, -w / 2, -h / 2)
    m = inside(f.shape(pts))
    for d in more:
        m = np.maximum(m, inside(d(f)))
    return m.reshape(h, K, w, K).mean((1, 3))


def cap():
    f = Field(14, 14, -7, -7)
    r = np.hypot(f.x, f.y) - 5.4
    l = Layer(f)
    l.put((0, 0, 0), np.clip(gaussian_filter(np.roll(inside(r), (3, 2), (0, 1)), .8 * K), 0, 1) * .6)
    l.put(np.repeat(lit(normals(r, 4), .42, .62, .5)[..., None], 3, 2), inside(r))
    return l.done()


def calendar():
    """The pad of paper below its board: torn rest of yesterday at the top, tomorrow's edges at the bottom."""
    w, h = 100, 108
    f = Field(w, h)
    l = Layer(f)
    g = np.random.default_rng(3)
    for i in (3, 2, 1):                                      # sheets below
        l.put(np.full(3, .80 - .07 * i), inside(f.box(1 + .3 * i, 2, w - 1 - .3 * i, h - 5 + 1.35 * i, .8)))
    d = f.box(1, -6, w - 1, h - 5, .8)
    v = .955 + noise(f.x.shape, 1.1, 5) * .008 + noise(f.x.shape, 24, 6) * .006 - .05 * np.clip((f.y - h + 26) / 22, 0, 1) ** 2
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(d))
    jag = gaussian_filter(g.standard_normal(w * K), 2.2)
    jag = 4.4 + jag / jag.std() * .8
    torn = f.y - jag[None, :]
    l.shadow(torn, 0, 1.0, .7, .35, only=inside(d))
    l.put((.985, .975, .95), inside(torn) * inside(d))
    l.mul(.86, inside(np.abs(torn + .3) - .35) * inside(d))
    l.mul(.80, inside(np.abs(f.y - h + 5.2) - .4) * .6)
    return l.done()


def board():
    """Pressed cardboard with two staples, hung on a nail. Takes a colour."""
    w, h = 104, 24
    f = Field(w, h)
    d = f.box(1, 5, w - 1, h - 1, 1.6)
    l = Layer(f)
    ear = np.minimum(d, f.disc(w / 2, 6.5, 5.5))
    v = lit(normals(ear, 1.6), .42, .60) * .94 + noise(f.x.shape, .9, 12) * .012
    v -= .10 * inside(np.abs(d + 2.6) - .3)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(ear))
    for x in (17, w - 25):
        l.shadow(f.line(x, 15.2, x + 8, 15.2, .6), .5, .9, .4, .5)
        l.put((.93, .93, .95), inside(f.line(x, 14.8, x + 8, 14.8, .65)))
    l.put((.06, .05, .05), inside(f.disc(w / 2, 5.6, 2.0)))
    l.put((.92, .92, .94), inside(f.disc(w / 2 - .2, 5.4, 1.35)))
    return l.done()


def mask():
    """Masking tape torn off by hand, thin enough to see through. Takes a colour."""
    w, h = 44, 15
    f = Field(w, h)
    g = np.random.default_rng(12)
    j = lambda: gaussian_filter(g.standard_normal(h * K), 1.6)[:, None] * 2.6
    d = np.maximum(f.box(-4, 1, w + 4, h - 1, 0), np.maximum(2.2 + j() - f.x, f.x - w + 2.2 + j()))
    v = .93 + .03 * np.sin(f.x * 2.1) + noise(f.x.shape, .9, 3) * .02
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(d) * .80)
    return l.done()


def add(g):
    g.sprite('WALL', paperhanging(), fmt='l8')
    g.sprite('RIM', rim(), fmt='la8')
    g.sprite('FACE', face(), fmt='la8')
    g.sprite('HOUR', hand(14, 104, [(-2.2, -48), (2.2, -48), (3.4, 14), (-3.4, 14)]), fmt='a8')
    g.sprite('MINUTE', hand(12, 146, [(-1.3, -70), (1.3, -70), (2.6, 16), (-2.6, 16)]), fmt='a8')
    g.sprite('SECOND', hand(12, 156, [(-.55, -75), (.55, -75), (.8, 0), (.8, 8), (2.3, 11), (2.3, 24), (-2.3, 24), (-2.3, 11), (-.8, 8), (-.8, 0)],
                            [lambda f: f.disc(0, 0, 3.4)]), fmt='a8')
    g.sprite('CAP', cap(), fmt='la8')
    g.sprite('PAD', calendar(), fmt='la8')
    g.sprite('BOARD', board(), fmt='la8')
    g.sprite('MASK', mask(), fmt='la8')
    for c in '0123456789':
        g.sprite('DAY_' + c, figures.figure(c, 34, 50, 7.6), fmt='a4')
