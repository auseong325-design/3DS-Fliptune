# SPDX-License-Identifier: MIT
"""The picture on the music box, painted as a miniature is painted: a little uneven, the edges rubbed pale, no dirt.
Places are those of box.py. Drawn at three times its size."""
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
import box as B

K = 3
# Persimmon lacquer over petrol velvet; the DSi edition is green over wine, the DS edition plum over navy. The lacquer is a quarter
# darker than it looks: it stands in more light, for the sake of the brass wires in it.
LACQUER, VELVET = (170, 68, 34), (26, 76, 98)
BRASS, STEEL, PAPER, INK = (224, 164, 76), (196, 204, 216), (250, 236, 204), (86, 56, 38)
RND = np.random.RandomState(5)


def cloud(h, w, size, wrap=False):
    """Soft noise, -1 to 1, `size` points from hill to hill; with `wrap` the left edge goes on from the right one"""
    g = RND.standard_normal((h + 0, w))
    fy, fx = np.fft.fftfreq(h)[:, None], np.fft.rfftfreq(w)[None]
    sy, sx = size if isinstance(size, tuple) else (size, size)
    f = np.fft.irfft2(np.fft.rfft2(g) * np.exp(-2 * ((np.pi * fy * sy * .5) ** 2 + (np.pi * fx * sx * .5) ** 2)), (h, w))
    return np.clip(f / (f.std() * 2.2), -1, 1)


def ground(place, rgb, slow=.035, brush=.02, flat=(3, 40)):
    """Paint laid on by hand: slow clouds and the pull of the brush"""
    _, _, w, h = place
    w, h = w * K, h * K
    v = 1 + slow * cloud(h, w, 46 * K) + brush * cloud(h, w, (flat[0] * K, flat[1] * K))
    return np.array(rgb, float) * v[..., None]


def mix(a, to, k):
    return a + (np.array(to, float) - a) * np.clip(k, 0, 1)[..., None]


def lay(im, place, a):
    x, y, w, h = place
    im.paste(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)), (x * K, y * K))


def rows(place):
    return (np.arange(place[3] * K) + .5)[:, None] / K


def brass_line(a, at, wide=6.4):
    """A brass wire let into the lacquer: the wire, its light on the upper side, a dark seam below"""
    y = (np.arange(a.shape[0]) + .5)[:, None] / K - at
    a = mix(a, np.array(LACQUER) * .5, np.clip(1.6 - np.abs(y - wide / 2 - .8), 0, 1) * .4 * np.ones((1, a.shape[1])))
    wire = np.array((255, 228, 140)) * np.where(y < 1.6, 1., .84)[..., None]
    k = np.clip((wide / 2 - np.abs(y)) / .5 + .5, 0, 1) * (1 + .1 * cloud(1, a.shape[1], 30 * K))
    return a + (wire - a) * np.clip(k, 0, 1)[..., None]


def lacquer(im):
    unit = 32
    for place, tall, lines in ((B.WALLS, B.H, (.42, B.H - .42)), (B.LIDS, B.LID, (B.LID - .36,))):
        a, y = ground(place, LACQUER), rows(place)
        a *= (1.06 - .20 * (y / place[3]) ** 1.5)[..., None]    # painted light from above
        for z in lines:
            a = brass_line(a, (z if place is B.LIDS else tall - z) / tall * place[3])
        lay(im, place, a)
    a, y = ground(B.RIM, np.array(LACQUER) * 1.28, .05), rows(B.RIM) / B.RIM[3]
    worn = np.exp(-((y - .24) / .10) ** 2) * (.55 + .45 * cloud(1, a.shape[1], 22 * K))      # the outer edge, rubbed by hands
    lay(im, B.RIM, mix(a, (246, 190, 150), worn * .55))


def rounded(d, box, r, **k):
    d.rounded_rectangle([v * K for v in box], r * K, **k)


def smooth(points, n=12):
    """A round line through the points (Catmull-Rom)"""
    p = np.array([points[0], *points, points[-1]], float)
    t = np.linspace(0, 1, n, endpoint=False)[:, None]
    out = [.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - e) * t ** 2 + (3 * b - a - 3 * c + e) * t ** 3)
           for a, b, c, e in zip(p, p[1:], p[2:], p[3:])]
    return np.vstack(out + [p[-1:]])


def stroke(d, points, wide, ink):
    for (x, y), r in zip(points * K, np.broadcast_to(wide, len(points)) * K / 2):
        d.ellipse((x - r, y - r, x + r, y + r), fill=ink)


def clef(d, x, y, s, ink):
    """A treble clef; y is the line it winds round, s the distance of two lines"""
    p = smooth([(.05, .45), (-.55, .1), (-.35, -.75), (.45, -.85), (1.0, -.1), (.55, .85), (-.4, 1.0), (-1.15, .3), (-1.0, -.9), (-.1, -2.0),
                (.6, -3.0), (.55, -4.1), (.15, -4.3), (-.25, -3.4), (.0, -1.5), (.4, 1.2), (.45, 2.1), (-.1, 2.5), (-.6, 2.1)], 24) * (1, .82)
    stroke(d, p * s + (x, y), .30 * s, ink)
    stroke(d, np.array([(x - .45 * s, y + 1.75 * s)]), .75 * s, ink)


LEFT, RIGHT, PITCH = 17, B.CARD[2] - 17, 6.8
TUNE = ((2, 4, 6, 4, 5, 7), (6, 5, 3, 4, 2, 1))         # steps above the lowest line


def staves():
    """Lowest and highest line of each stave, and its notes: place of the stem, its beginning at the head and its end"""
    for low, steps in zip((B.CARD[3] * .42, B.CARD[3] * .86), TUNE):
        notes = []
        for i, step in enumerate(steps):
            s = 1 if step > 4 else -1                   # stems of high notes hang down
            y = low - step * PITCH / 2
            notes.append((LEFT + 40 + i * (RIGHT - LEFT - 52) / 5 - s * 4.4, y, y + s * 23))
        yield low, low - 4 * PITCH, notes


def score(d, w, h):
    """The sheet of a tune: two staves with a clef and six notes each"""
    pitch, left, right = PITCH, LEFT, RIGHT
    for low, high, notes in staves():
        for i in range(5):
            y = low - i * pitch
            d.rectangle((left * K, (y - .55) * K, right * K, (y + .55) * K), fill=(172, 140, 104))
        for x in (left, right):
            d.rectangle(((x - .7) * K, (high - .5) * K, (x + .7) * K, (low + .5) * K), fill=(150, 112, 74))
        clef(d, left + 15, low - pitch, pitch, INK)
        for stem, y, end in notes:
            x = stem + (4.4 if end > y else -4.4)
            t = np.linspace(0, 2 * np.pi, 30)
            e = np.stack([5.4 * np.cos(t), 3.9 * np.sin(t)], 1) @ np.array(((np.cos(.4), -np.sin(.4)), (np.sin(.4), np.cos(.4))))
            d.polygon([((x + a) * K, (y + b) * K) for a, b in e], fill=INK)
            d.line((stem * K, y * K, stem * K, end * K), fill=INK, width=round(1.9 * K))


def lining(im):
    x, y, w, h = B.LINING
    a = ground(B.LINING, VELVET, .06, .03, (5, 5))
    p = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(p)
    for q, wide, c in ((12, 5.4, tuple(int(v * .6) for v in VELVET)), (12.5, 5.0, (255, 214, 104)), (15.0, 1.8, (236, 176, 76))):
        rounded(d, (q, q, w - q, h - q), 24 - q, outline=c, width=round(wide * K))
    im.paste(p, (x * K, y * K))
    lay(im, B.VELVET, ground(B.VELVET, np.array(VELVET) * .92, .06, .03, (5, 5)))


def card(im):
    x, y, w, h = B.CARD
    a = ground(B.CARD, PAPER, .015, .012, (4, 4))
    yy, xx = np.mgrid[:h * K, :w * K] / K
    a = mix(a, (228, 196, 140), np.clip(1 - np.hypot((xx - w) / w * 1.3, yy / h) / .6, 0, 1) * .35)     # one corner the sun has seen
    p = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(p)
    rounded(d, (6, 6, w - 6, h - 6), 4, outline=(150, 112, 74), width=round(1.3 * K))
    score(d, w, h)
    im.paste(p, (x * K, y * K))


def metal(im):
    for place, c, size in ((B.BRASS, BRASS, (1.2, 60)), (B.STEEL, STEEL, (1.2, 40)), (B.TURNED, BRASS, (60, 1.2))):
        lay(im, place, ground(place, c, .03, .05, size))
    x, y, w, h = B.TURNED                               # the grooves of the spring barrel: the lower half of the place
    a = ground(B.TURNED, BRASS, .03, .04, (60, 2))
    q = rows(B.TURNED)
    for at in np.linspace(h * .58, h * .93, 4):
        k = np.exp(-((q - at) / 1.5) ** 2) * np.ones((1, w * K))
        a = mix(a, (92, 54, 24), k * .85)
        a = mix(a, (255, 226, 158), np.exp(-((q - at - 2.4) / 1.) ** 2) * .6 * np.ones((1, w * K)))
    lay(im, B.TURNED, a)
    a = ground(B.COMB, STEEL, .02, .05, (1.2, 40))      # the comb's plate: bright edge, a line where the teeth begin
    q = rows(B.COMB) / B.COMB[3]
    a = mix(a, (255, 255, 255), np.exp(-((q - .97) / .05) ** 2) * .8 * np.ones((1, a.shape[1])))
    a = mix(a, (132, 142, 160), np.exp(-((q - .14) / .035) ** 2) * .8 * np.ones((1, a.shape[1])))
    lay(im, B.COMB, a)


def drum(im):
    x, y, w, h = B.DRUM
    a = ground(B.DRUM, BRASS, .03, .045, (60, 1.4))
    xx = (np.arange(w * K) + .5)[None] / K / w
    for t in range(B.TRACKS):                           # a fine line under every row of pins
        at = (.34 + (B.DRUM_L - .68) * t / (B.TRACKS - 1)) / B.DRUM_L
        a = mix(a, (150, 104, 48), np.exp(-(((xx - at) * w) / .8) ** 2) * .30 * np.ones((h * K, 1)))
    a = mix(a, (120, 78, 34), (np.exp(-xx * w / 5) + np.exp(-(1 - xx) * w / 5)) * .6 * np.ones((h * K, 1)))
    yy = (np.arange(h * K) + .5)[:, None] / K
    for px, ang in B.pins():                            # what a pin takes from the light around its foot
        t = ang / (2 * np.pi) % 1 * h
        dy = np.minimum(np.abs(yy - t), h - np.abs(yy - t))
        a = mix(a, (108, 68, 28), np.exp(-(((xx * w - (px / B.DRUM_L + .5) * w) / 3.3) ** 2 + (dy / 4.2) ** 2)) * .75)
    lay(im, B.DRUM, a)


def picture():
    im = Image.new('RGB', (B.SIDE * K,) * 2, LACQUER)
    for f in (lacquer, lining, card, metal, drum):
        f(im)
    return im.resize((B.SIDE,) * 2, Image.BOX)


def room(tint=(1, 1, 1), n=64):
    """What stands around the box, as a mirror ball shows it: a window up on the left, a pale ceiling, a warm table.
    `tint`: a metal of its own colour colours what it mirrors."""
    y, x = (np.mgrid[:n, :n] + .5) / n * 2 - 1
    up = np.clip(.5 - y * .5, 0, 1)[..., None]
    a = np.array((64, 44, 34)) * (1 - up) + np.array((92, 98, 112)) * up
    a = np.where((np.abs(y - .10) < .06)[..., None], a * .72, a)
    pane = lambda lo, hi, v: np.clip((v - lo) / .09, 0, 1) * np.clip((hi - v) / .09, 0, 1)
    k = pane(-.66, -.08, x) * pane(-.80, -.26, y) * (1 - .55 * (np.abs(x + .37) < .035))
    k = k + pane(.52, .74, x) * pane(-.5, .4, y) * .30
    return Image.fromarray(np.clip(mix(a, (255, 250, 238), k) * tint, 0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(n / 48))
