# SPDX-License-Identifier: MIT
"""A record player seen from above: the lacquered top with platter, base of the arm and its rest; the record; the arm."""
from PIL import Image, ImageDraw, ImageFont
from pathlib import Path
from paint import *

AT = (138, 102)                                              # axle of the record on the plate (the plate begins at x = -8)
R = 146                                                      # the record


def letters(text, size=10, face='Galmuri9'):
    font = ImageFont.truetype(str(Path(__file__).resolve().parents[4] / f'fonts/{face}.ttf'), size)
    im = Image.new('L', (round(font.getlength(text)) + 2, size + 2), 0)
    d = ImageDraw.Draw(im)
    d.fontmode = '1'
    d.text((0, 0), text, 255, font)
    return np.asarray(im, np.float32) / 255


def plate():
    """Veneer under lacquer, grey: takes the colour of the wood."""
    w, h = 416, 240
    f = Field(w, h)
    bend = 5 * np.sin(f.x / 95 + .6) + 2.5 * np.sin(f.x / 37 + 2)
    g = np.random.default_rng(2)
    n = 2400
    band = gaussian_filter(g.standard_normal(n), 14) * 3.2 + gaussian_filter(g.standard_normal(n), 3.2) * 1.2
    band = np.interp((f.y + bend).ravel(), np.linspace(-12, 252, n), band / band.std()).reshape(f.x.shape)
    v = .80 + .050 * band + noise(f.x.shape, .7, 3, (18, 1)) * .022 + noise(f.x.shape, 60, 4) * .012
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), np.ones(v.shape))
    r = np.hypot(f.x - AT[0], f.y - AT[1])
    way = ((f.x - AT[0]) * -.54 + (f.y - AT[1]) * -.84) / np.maximum(r, 1)              # 1 towards the lamp
    l.mul(1 - .45 * way * inside(np.abs(r - 158.5) - 1.2))                                # hollow round the platter
    l.mul(.42, inside(r - 157.5))
    m = inside(r - 154.5)                                                                 # platter: the edge of its rubber mat
    v = .30 + .05 * np.sin(r * 7) + .10 * np.clip(way, 0, 1)
    v = v * (1 - .5 * np.clip((r - 152.6) / 1.9, 0, 1)) + .22 * np.exp(-((r - 152.4) / .7) ** 2) * (.4 + .6 * way)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), m)
    l.mul(1 - .72 * np.clip(gaussian_filter(np.roll(inside(r - R), (3 * K, 2 * K), (0, 1)), 1.5 * K), 0, 1))
    return l.done()


def base():
    """Two steps of turned metal under the axle of the arm."""
    w = 72
    f = Field(w, w, -33, -31)
    b, a = np.hypot(f.x, f.y), np.arctan2(f.y, f.x)
    l = Layer(f)
    l.put((0, 0, 0), np.roll(gaussian_filter(inside(b - 26), 3 * K), (6 * K, 4 * K), (0, 1)) * .55)
    for rad, top, bright in ((27, 3.0, .50), (19.5, 2.4, .72)):
        if rad < 27:
            l.shadow(b - rad, 1.5, 2.5, 1.6, .6)
        turned = .13 * np.cos(2 * (a - .75)) + .06 * np.cos(4 * (a + .3)) + .022 * np.sin(b * 5.5)
        l.put(np.repeat(np.clip(lit(normals(b - rad, top), .34, .60, .35) * (bright + turned), 0, 1)[..., None], 3, 2), inside(b - rad))
    return l.done()


def post():
    """Rubber pad on which the arm rests."""
    f = Field(20, 22, -8, -8)
    p = f.disc(0, 0, 5.8)
    l = Layer(f)
    l.put((0, 0, 0), np.roll(gaussian_filter(inside(p), 1.8 * K), (4 * K, 3 * K), (0, 1)) * .6)
    l.put(np.repeat(lit(normals(p, 2), .30, .55, .5)[..., None], 3, 2) * .85, inside(p))
    q = f.disc(0, 0, 3.4)
    l.put(np.repeat(lit(normals(q, 3), .10, .20, .3)[..., None], 3, 2) * .6, inside(q))
    return l.done()


def switch():
    """For the two speeds; it stands at 33."""
    f = Field(22, 34, -11, -14)
    l = Layer(f)
    plate_ = f.box(-7.5, -12.5, 7.5, 13.5, 2)
    l.shadow(plate_, .4, .8, .8, .5)
    l.put((0, 0, 0), np.roll(gaussian_filter(inside(plate_), 1.0 * K), (K, K // 2), (0, 1)) * .5)
    l.put(np.repeat(np.clip(lit(normals(plate_, 1.2), .36, .56, .3) * .62 + .03 * np.sin(f.y * 9), 0, 1)[..., None], 3, 2), inside(plate_))
    l.put((.05, .05, .06), inside(f.line(0, -7, 0, 8, 2.6)))
    knob = f.box(-5.2, 1.2, 5.2, 11, 1.6)
    l.shadow(knob, 1.0, 2.4, 1.2, .6)
    ridge = .12 * np.sin(f.y * 3.3) * inside(knob + 2)
    l.put(np.repeat(np.clip(lit(normals(knob, 1.8), .30, .56, .4) * .95 + ridge, 0, 1)[..., None], 3, 2), inside(knob))
    return l.done()


def record():
    """The left half; the other one is the same turned by half a turn, as the sheen of grooves is."""
    w, h = R + 1, 2 * R + 2
    f = Field(w, h, -R - 1, -R - 1)
    r = np.hypot(f.x, f.y)
    a = np.arctan2(f.y, f.x)
    g = np.random.default_rng(8)
    # loud and quiet places of the music: rings that reflect more or less
    n = 1400
    rings = gaussian_filter(g.standard_normal(n), 1.3) * 1.1 + gaussian_filter(g.standard_normal(n), 9) * 3.0
    rings = np.interp(r.ravel(), np.linspace(0, 150, n), rings / rings.std()).reshape(r.shape)
    music = inside(np.abs(r - 100.5) - 38.5)
    gap = np.zeros(r.shape, np.float32)
    for q in (78.5, 94, 113, 126.5):
        gap = np.maximum(gap, np.exp(-((r - q) / .75) ** 2))
    wedge = lambda at, wide: np.exp(-(np.arcsin(np.clip(np.sin(a - at), -1, 1)) / wide) ** 2)
    sheen = 1.0 * wedge(-2.12, .20) + .55 * wedge(-2.12, .55) + .22 * wedge(-.62, .22)
    v = .055 + .012 * rings * music
    v += sheen * (.30 + .055 * rings) * music * (1 - .65 * gap)
    v += (sheen * .16 + .02) * (1 - music) * inside(r - R)
    v += .05 * gap * (1 - np.clip(sheen, 0, 1))
    spiral = np.abs(((r - a / (2 * np.pi) * 3.4) % 3.4) - 1.7) - .22                      # the run-out groove
    v += .10 * inside(spiral) * inside(np.abs(r - 56.5) - 4.5) * (.35 + sheen)
    v += .10 * np.exp(-((r - R + 2.0) / .8) ** 2) * (.4 + 1.2 * sheen)                    # the bead at the edge
    v *= 1 - .6 * np.clip((r - R + 1.2) / 1.2, 0, 1)
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(r - R))
    return l.done()


def ring():
    """Lies over the edge of the turning label, so its outline is clean."""
    w = 108
    f = Field(w, w, -w / 2, -w / 2)
    r = np.hypot(f.x, f.y)
    l = Layer(f)
    l.put((.05, .05, .055), inside(np.abs(r - 51.8) - 2.0))
    lightest = np.clip(-(f.x * .54 + f.y * .84) / np.maximum(r, 1), 0, 1)
    l.add(np.array([.30, .30, .30]), inside(np.abs(r - 50.3) - .4) * lightest)
    m = inside(np.abs(r - 18) - .5) * .20                                                 # pressed into the paper
    l.put((0, 0, 0), m)
    l.put((1, 1, 1), inside(np.abs(r - 18.9) - .35) * .20)
    hole = r - 3.4
    l.put((0, 0, 0), np.clip(gaussian_filter(np.roll(inside(hole), (3, 2), (0, 1)), .9 * K), 0, 1) * .7)
    n = normals(hole, 3.2)
    l.put(np.repeat(np.clip(lit(n, .34, .6, .9, 14) * .86, 0, 1)[..., None], 3, 2), inside(hole))
    return l.done()


def label():
    """Paper of a record without a cover. Takes a colour. Asymmetric, so one sees it turn."""
    w = 104
    f = Field(w, w, -w / 2, -w / 2)
    r = np.hypot(f.x, f.y)
    v = .90 + noise(f.x.shape, 1.2, 4) * .012
    l = Layer(f)
    l.put(np.repeat(v[..., None], 3, 2), np.ones(v.shape))
    l.mul(.50, inside(np.abs(r - 45.5) - .5))
    l.mul(.50, inside(np.abs(r - 43.2) - .25))
    l.mul(.42, inside(np.maximum(f.disc(0, 0, 41), f.y + 9)))                             # the printed upper half
    for i, wide in enumerate((26, 20, 23)):                                               # printing too small to read
        l.mul(.45, inside(f.box(-wide / 2, 21 + i * 5, wide / 2, 22.4 + i * 5)) * .9)
    m = np.zeros((w, w), np.float32)
    for t, x, y, up in (('STEREO', w // 2 - 14, w // 2 - 28, True), ('33', w // 2 - 35, w // 2 - 1, False), ('A', w // 2 + 28, w // 2 - 1, False)):
        a = letters(t)
        if up:
            l.put((.97, .97, .97), np.repeat(np.repeat(np.pad(a, ((y, w - y - a.shape[0]), (x, w - x - a.shape[1]))), K, 0), K, 1))
        else:
            m[y:y + a.shape[0], x:x + a.shape[1]] = a
    l.mul(.30, np.repeat(np.repeat(m, K, 0), K, 1))
    return l.done()


ARM = (44, 278)                                              # its axle lies at (22, 48), the needle 215 below


def arm():
    """Tube, counterweight and joint, hanging straight down from the axle. The head is another picture."""
    w, h = ARM
    f = Field(w, h, -w / 2, -48)
    l = Layer(f)
    metal = lambda d, r: np.repeat(np.clip(lit(normals(d, r), .26, .62, .75, 16), 0, 1)[..., None], 3, 2)
    tube = f.line(0, -30, 0, 192, 2.6)
    l.put(metal(tube, 2.6) * .86, inside(tube))
    weight = f.box(-9.5, -43, 9.5, -20, 3)
    n = normals(weight, 7) * np.array([1, .35, 1])
    v = lit(n / np.linalg.norm(n, axis=-1, keepdims=True), .22, .52, .6, 12) * .62
    v *= 1 - .35 * inside(np.abs(f.y + 25.5) - .5) - .22 * (np.sin(f.y * 5.2) > .3) * inside(np.abs(f.y + 22.8) - 2)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(weight))
    for y0, y1, r, k in ((-13, 13, 6.4, .52), (184, 192, 3.8, .80)):                      # housing of the axle, collar at the head
        d = f.box(-r, y0, r, y1, 2)
        l.shadow(d, .8, 1.2, .8, .5, only=inside(tube - .5))
        l.put(metal(d, r * .8) * k, inside(d))
    d = f.disc(0, 0, 3.6)
    l.put(metal(d, 3.6) * .95, inside(d))
    l.mul(.45, inside(f.line(-2.2, -1.4, 2.2, 1.4, .55)))
    return l.done()


def head():
    """Shell with the pick-up, a little bent inwards as it must be. Takes a colour."""
    w, h = 26, 40
    f = Field(w, h, -w / 2, 186)
    l = Layer(f)
    body = f.shape([(-4.0, 190), (4.0, 190), (5.6, 196), (4.8, 218), (-1.6, 220), (-6.4, 217), (-6.0, 196)]) - .8
    v = lit(normals(body, 2.4), .46, .66, .55, 18)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(body))
    for y in (200.5, 206.5):
        l.mul(.40, inside(f.line(-2.6, y, 2.0, y - .3, .9)))
    lift = f.path([(5, 207), (9.0, 208.5), (10.2, 211)], .8)                             # the small handle
    l.shadow(lift, .6, 1.0, .5, .4, only=inside(body))
    l.put((.80, .80, .82), inside(lift))
    return l.done()


def add(g):
    g.sprite('DECK', plate(), fmt='l8')
    g.sprite('BASE', base(), fmt='la8')
    g.sprite('POST', post(), fmt='la8')
    g.sprite('SWITCH', switch(), fmt='la8')
    g.sprite('RECORD', record(), fmt='la8')
    g.sprite('RING', ring(), fmt='la8')
    g.sprite('LABEL', label(), fmt='l8')
    g.sprite('ARM', arm(), fmt='la8')
    g.sprite('HEAD', head(), fmt='la8')
