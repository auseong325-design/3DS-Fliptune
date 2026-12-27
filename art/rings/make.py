# SPDX-License-Identifier: MIT
"""Makes assets/rings.ftg:   bash tools/newtoy.sh rings
Centimetres, real sizes. x right, y up from the floor of the tank, z towards the eye: the toy as it stands, seen from the front.
The rules (crates/toys/src/rings.rs) have the same origin, but for z: the middle of the tank lies at IN here.
7.6 x 10.3 x 2.2 cm, between what was sold (15.2 x 10.2 x 2.5; the smallest 8.3 x 7.0). It works as in US 4,032,141 and 4,142,715:
bellows blow water through nozzles in the floor, rings only a little heavier than water float up and fall on pegs."""
import math
import sys
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
from scipy.spatial import ConvexHull
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, circle, plate, pushed, rounded, turned, wall, weld
from stuff import Paint, noise
from toy import Toy

W, Y0, Y1, D = 7.6, -2.95, 7.35, 2.2                    # of the case
H, CY, F, B, ROUND, EDGE = Y1 - Y0, (Y0 + Y1) / 2, D / 2, -D / 2, 1.05, .22
IN, DEEP = .18, .72                                     # middle of the tank and half of its depth
PANE = IN + DEEP + .02
PADS, PAD_Y = (-2.05, 2.05), -1.28
PEGS = ((-1.22, 1.75), (.02, 2.55), (1.24, 1.75))       # as in crates/toys/src/phys/rings.rs
CM = 34                                                 # points to the centimetre: as many as the lower screen shows
toy = Toy('rings')

BLUE, PALE, DARK = (70, 134, 186), (150, 184, 206), (40, 84, 126)
CREAM, YELLOW, RED = (234, 225, 198), (246, 202, 76), (200, 58, 50)
rnd = np.random.default_rng(5)


# ---- 1. Surfaces
def arc(x, y, rx, ry, a=0, b=360):
    return [(x + rx * math.cos(math.radians(v)), y + ry * math.sin(math.radians(v))) for v in np.linspace(a, b, 25)]


# The round letters of a cheap toy, drawn with one fat brush: strokes in a square of 1, up is up
BRUSH = {
    '퐁': ([(.12, .97), (.88, .97)], [(.33, .97), (.33, .72)], [(.67, .97), (.67, .72)], [(.08, .72), (.92, .72)], [(.5, .72), (.5, .48)], [(0, .48), (1, .48)], arc(.5, .15, .27, .16)),
    '당': ([(.54, .95), (.08, .95), (.08, .53), (.58, .53)], [(.82, 1.02), (.82, .42)], [(.82, .74), (1.03, .74)], arc(.5, .15, .28, .16)),
    '고': ([(.14, .92), (.85, .92), (.80, .42)], [(.46, .52), (.46, .08)], [(0, .08), (1, .08)]),
    '리': ([(.02, .92), (.58, .92), (.58, .53), (.04, .53), (.04, .12), (.64, .12)], [(.94, 1.02), (.94, -.02)]),
    '걸': ([(.04, .98), (.50, .98), (.42, .76), (.10, .62)], [(.90, 1.02), (.90, .56)], [(.64, .77), (.90, .77)], [(.12, .42), (.88, .42), (.88, .20), (.14, .20), (.14, -.02), (.94, -.02)]),
    '기': ([(.02, .90), (.58, .90), (.52, .56), (.34, .24), (.06, .02)], [(.94, 1.02), (.94, -.02)]),
    '\\': ([(0, .92), (.24, .06), (.5, .72), (.76, .06), (1, .92)], [(-.08, .52), (1.08, .52)]),
    '5': ([(.86, .96), (.22, .96), (.16, .54)], arc(.46, .32, .40, .33, 128, -140)),
    '0': (arc(.5, .5, .40, .48),),
}


def brushed(p, word, x, y, w, h, gap, fat, dance=0., tilt=0.):
    """A word that begins at x, on the line y: letters of w x h cm, strokes `fat` cm wide. dance: up and down, and a little turned"""
    def draw(d, at):
        for i, c in enumerate(word):
            side = (-1) ** i * dance
            for stroke in BRUSH[c]:
                q = []
                for u, v in stroke:
                    u, v = (u - .5) * w, (v - .5) * h
                    a = side * 1.3 + tilt
                    m, n = i * (w + gap) + w / 2, side + h / 2
                    m, n = m * math.cos(tilt) - n * math.sin(tilt), m * math.sin(tilt) + n * math.cos(tilt)
                    q.append(at(x + m + u * math.cos(a) - v * math.sin(a), y + n + u * math.sin(a) + v * math.cos(a)))
                k = fat * d.k
                d.line(q, 255, round(k), 'curve')
                for u, v in q:
                    d.ellipse((u - k / 2, v - k / 2, u + k / 2, v + k / 2), 255)
    return p.mask(draw)


def groove(p, x=None):
    """A line of the mould, once around the face"""
    if x is None:
        q, n = rounded(W, H, ROUND, 12, 0, CY)
        q = pushed(q, n, EDGE + .10)
        m = p.mask(lambda d, at: d.line([at(*v) for v in [*q, q[0]]], 255, round(.055 * d.k)))
    else:
        m = p.area(x - .0275, -9, x + .0275, 99)
    if x is None:                                       # and the edge outside of it, rubbed pale by pockets and tables
        q, n = rounded(W, H, ROUND, 12, 0, CY)
        q = pushed(q, n, EDGE + .05)
        p.worn(1 - p.mask(lambda d, at: d.polygon([at(*v) for v in q], 255)), PALE, .75, 2.6)
    return p.times(m, .62).lay(np.roll(m, (1, 1), (0, 1)) * (1 - m), PALE, .5)


def lower():
    """The case below the window: label, waves, the letters of the mould"""
    p = Paint(W, 3.1, CM, BLUE, seed=3, at=(0, -1.4)).grain(.04, .05)
    groove(p)
    # printed waves on each side, under the bellows
    for side in (-1, 1):
        x = np.linspace(1.12, 2.92, 60)
        p.line([(side * u, -2.42 + .055 * math.sin((u - 1.12) * 2 * math.pi / .45)) for u in x], .10, (222, 234, 236), .85)
    # two arrows: it is meant to be turned over
    for side in (-1, 1):
        x, y, r = side * .34, -2.41, .175
        a = np.radians(np.linspace(-40, 215, 24))
        p.line([(x + side * r * math.cos(v), y + r * math.sin(v)) for v in a], .075, (232, 238, 234))
        t = a[0] - .15
        tip = lambda u, w: (x + side * (r * math.cos(t) + u), y + r * math.sin(t) + w)
        p.lay(p.mask(lambda d, q: d.polygon([q(*tip(-.15, .07)), q(*tip(.13, .10)), q(*tip(-.04, -.12))], 255)), (232, 238, 234))
    # the label: paper, printed in two colours
    x0, y0, x1, y1 = -.93, -2.14, .93, -.28
    bed = p.area(x0, y0, x1, y1, .16)
    p.under(bed, .05, .35).lay(bed, RED).lay(p.area(x0 + .06, y0 + .06, x1 - .06, y1 - .06, .11), (252, 224, 122))
    for y, word in ((-1.12, '고리'), (-1.95, '걸기')):
        big = brushed(p, word, -.68, y, .60, .66, .16, .112, .012)
        p.lay(np.roll(big, (1, 1), (0, 1)), (214, 150, 60)).lay(big, (186, 44, 40))
    p.worn(p.area(x0, y0, x1, y1, .16) * (1 - p.area(x0 + .10, y0 + .10, x1 - .10, y1 - .10, .10)), (232, 214, 178), .5, 1.4)
    for x in PADS:                                      # where the collars stand
        p.under(p.round(x, PAD_Y, .97), .07, .4).disc(x, PAD_Y, .90, (36, 48, 64))
    # a thumb slips off the bellows, and the case shines paler there
    for x in PADS:
        p.lay(np.exp(-((p.x - x * 1.42) ** 2 + (p.y - PAD_Y + .55) ** 2) / .16) * (.6 + .4 * noise(p.w, p.h, 3, 9)), PALE, .30)
    return p.scratches(14, PALE, (.15, .6), .6, 1 - bed)


def behind():
    """The back: a plate between two rows of ribs, four screws, the letters of the mould"""
    p = Paint(W, H, 20, BLUE, seed=9).grain(.03, .05)
    q, n = rounded(W, H, ROUND, 12, 0, 0)
    q = pushed(q, n, EDGE + .16)
    p.times(p.mask(lambda d, at: d.line([at(*v) for v in [*q, q[0]]], 255, round(.10 * d.k))), .66)
    p.worn(1 - p.mask(lambda d, at: d.polygon([at(*v) for v in q], 255)), PALE, .6, 2.6)
    for x in np.arange(-2.2, 2.3, .44):                 # ribs for the fingers
        for y in (-3.3, 2.6):
            p.lay(p.area(x - .06, y - .75, x + .06, y + .75, .06), DARK, .8).lay(p.area(x + .06, y - .75, x + .14, y + .75, .04), PALE, .55)
    bed = p.area(-2.55, -2.0, 2.55, 1.3, .3)
    p.under(bed, .12, .5).lay(bed, tuple(v * 1.10 for v in BLUE)).worn(bed * (1 - p.area(-2.42, -1.87, 2.42, 1.17, .2)), PALE, .6, 1.4)
    for y, word in ((.55, 'RING TOSS'), (-.35, 'No. 215'), (-1.25, 'KOREA')):
        for off, c in ((.077, DARK), (0, (170, 200, 218))):
            p.text(off, y - off, word, 'Galmuri11-Bold', 1, c)
    for x in (-2.85, 2.85):
        for y in (-4.1, 4.1):
            p.under(p.round(x, y, .34), .06, .5).disc(x, y, .33, (30, 58, 90)).disc(x, y, .22, (196, 190, 172))
            p.lay(p.area(x - .16, y - .04, x + .16, y + .04) + p.area(x - .04, y - .16, x + .04, y + .16), (86, 82, 78))
    return p.scratches(18, PALE, (.2, .9), .6)


def upper():
    """The case above the window: its name, and the price of the shop where it hung"""
    p = Paint(W, 1.35, CM, BLUE, seed=4, at=(0, 6.72)).grain(.04, .05)
    groove(p)
    word = lambda fat: brushed(p, '퐁당퐁당', -2.76, 6.31, .76, .60, .16, fat, .022)
    name, fat = word(.095), word(.215)
    p.lay(np.roll(fat, (1, 1), (0, 1)), DARK, .75).lay(fat, (240, 240, 230)).lay(name, RED)
    # out of the pricing gun, and not quite straight
    turn, mx, my = -.06, 2.10, 6.62
    at = lambda x, y: (mx + x * math.cos(turn) - y * math.sin(turn), my + x * math.sin(turn) + y * math.cos(turn))
    piece = lambda *q: p.mask(lambda d, to: d.polygon([to(*at(*v)) for v in q], 255))
    nick = [(.72, .30), (.68, .15), (.72, 0), (.68, -.15), (.72, -.30)]
    tag = piece(*nick, *((-x, -y) for x, y in nick))
    p.under(tag, .05, .35).lay(tag, (250, 226, 120)).lay(piece((-.70, .30), (.70, .30), (.70, .17), (-.70, .17)) * tag, (226, 96, 52), .85)
    p.lay(brushed(p, '\\500', *at(-.55, -.22), .20, .30, .10, .058, 0, turn), (56, 52, 92))
    return p.scratches(6, PALE, (.15, .6), .6, 1 - np.clip(tag + fat, 0, 1))


def sea():
    """The picture behind the water, printed in few colours. Pale, so that the rings stand out"""
    p = Paint(6.0, 6.0, CM, (0, 0, 0), seed=7, at=(0, 3))
    k = np.clip(p.y / 6, 0, 1)[..., None]
    p.a = np.array((98, 170, 192.)) * (1 - k) + np.array((176, 222, 224.)) * k
    # light falls in from above in broad beams
    for x, w, s in ((-2.3, .50, .34), (-.7, .32, .30), (1.0, .56, .36), (2.4, .26, .28)):
        u = p.x - x + (6 - p.y) * s
        p.lay(np.clip((w + (6 - p.y) * .05 - np.abs(u)) * 14, 0, 1) * np.clip((p.y - 1.1) / 4, 0, 1), (214, 240, 234), .55)
    hill = lambda pts, c: p.lay(p.mask(lambda d, q: d.polygon([q(*v) for v in pts], 255)), c)
    curve = lambda f, y: [(x, f(x)) for x in np.linspace(-3.1, 3.1, 70)] + [(3.1, y), (-3.1, y)]
    hill(curve(lambda x: 1.55 + .55 * math.sin(x * 1.3 + .6) + .22 * math.sin(x * 3.1), 0), (92, 160, 178))
    hill(curve(lambda x: 1.05 + .42 * math.sin(x * 1.7 + 2.6) + .12 * math.sin(x * 4.3), 0), (76, 144, 160))
    sand = curve(lambda x: .62 + .16 * math.sin(x * 1.1 + 1.2) + .05 * math.sin(x * 3.7), 0)
    hill(sand, (222, 202, 150))
    hill(curve(lambda x: .34 + .10 * math.sin(x * 1.6 + 3.6), 0), (232, 214, 166))
    p.lay(p.mask(lambda d, q: [d.ellipse((*q(x - .02, y + .02), *q(x + .02, y - .02)), 255) for x, y in zip(rnd.uniform(-2.9, 2.9, 90), rnd.uniform(.05, .55, 90))]), (188, 160, 108), .8)

    def weed(x, y, h, c, lean=.10, w=.11):
        t = np.linspace(0, 1, 22)
        for u, v in zip(t, t[1:]):
            at = lambda q: (x + lean * h * q + .10 * math.sin(q * h * 4.2 + x * 3), y + h * q)
            p.line([at(u), at(v)], max(w * (1 - .75 * u), .035), c)
    for a in ((-2.62, .45, 2.5, (58, 134, 116)), (-2.36, .40, 1.7, (88, 164, 120), -.05), (-2.80, .40, 1.3, (104, 176, 124), .2),
              (2.66, .50, 2.9, (58, 134, 116), -.08), (2.42, .42, 1.9, (88, 164, 120), .06), (2.84, .42, 1.2, (104, 176, 124), -.2), (.66, .45, 1.0, (80, 156, 128))):
        weed(*a)
    for x, y, h, a in ((1.86, .42, .80, .5), (1.86, .42, .95, .0), (1.86, .42, .70, -.5), (1.70, .75, .42, .9), (2.04, .72, .40, -.8)):       # coral
        p.line([(x, y), (x - math.sin(a) * h, y + math.cos(a) * h)], .13, (222, 122, 112))
    star = lambda x, y, r, turn: [(x + (r if i % 2 == 0 else r * .45) * math.sin(math.pi * i / 5 + turn), y + (r if i % 2 == 0 else r * .45) * math.cos(math.pi * i / 5 + turn)) for i in range(10)]
    hill(star(-.72, .36, .25, .3), (226, 128, 74))
    shell = [(-1.72 + .22 * math.cos(a), .30 + .22 * math.sin(a)) for a in np.linspace(0, math.pi, 14)]
    hill(shell, (238, 196, 186))
    for a in (.5, 1.0, 1.57, 2.1, 2.6):
        p.line([(-1.72, .31), (-1.72 + .2 * math.cos(a), .30 + .2 * math.sin(a))], .03, (206, 142, 136))

    def fish(x, y, s, c, band, big=1.):
        o = lambda u, v: (x + s * u * big, y + v * big)
        body = [o(.46 * math.cos(a), .25 * math.sin(a) * (1.05 if math.cos(a) > 0 else .92)) for a in np.linspace(0, 2 * math.pi, 26)]
        hill([o(-.36, 0), o(-.74, .24), o(-.66, 0), o(-.74, -.24)], c)
        hill([o(.10, .20), o(-.14, .38), o(-.24, .18)], c)
        hill(body, c)
        for u in (.10, -.14):
            hill([o(u - .04, .235), o(u + .04, .235), o(u + .06, 0), o(u + .04, -.235), o(u - .04, -.235), o(u - .02, 0)], band)
        p.disc(*o(.28, .06), .065 * big, (250, 250, 242)).disc(*o(.295, .06), .036 * big, (40, 52, 76))
    fish(1.62, 4.20, -1, (240, 168, 82), (250, 236, 206))
    fish(-1.55, 3.62, 1, (226, 118, 118), (248, 224, 212), .85)
    fish(.10, 4.62, 1, (244, 206, 104), (120, 160, 190), .62)
    fish(-.38, 1.72, 1, (150, 132, 186), (232, 220, 238), .60)
    for x, y, r in ((-.85, 4.10, .10), (-.72, 4.42, .07), (-.80, 4.70, .05), (.70, 4.72, .08), (.84, 4.96, .055), (.78, 5.16, .04), (.12, 2.02, .06), (.20, 2.26, .04)):
        p.disc(x, y, r, (232, 246, 244)).disc(x, y, r - .032, (178, 220, 224))
    # cheap offset print: a fine screen in the darker parts, one colour a little beside the others
    px, py = np.meshgrid(np.arange(p.w), np.arange(p.h))
    p.times(((px + py) % 4 == 0) * np.clip(1.3 - p.y / 3, 0, 1), .955)
    p.a[..., 0] = np.roll(p.a[..., 0], 1, 1)
    # the card stands behind the wall of the tank: no light reaches it at the edge
    rim = np.minimum(3 - np.abs(p.x), np.minimum(p.y, 6 - p.y))
    p.a *= (1 - .30 * np.exp(-np.clip(rim, 0, 9) / .14))[..., None]
    return p.grain(.012, .02)


around = Paint(31, D, 8, BLUE, seed=5).grain(.04, .05).box(-20, -.05, 20, .05, tuple(v * .55 for v in BLUE))         # the seam of the two halves
around.worn(around.rim(.2), PALE, .7)
cap = Paint(1.8, 1.8, CM, YELLOW, seed=8).grain(.03, .05)
cap.worn(np.exp(-(cap.x ** 2 + cap.y ** 2) / .12), (250, 222, 130), .55, 3)                                         # where the thumb lies
frame = Paint(6.4, .6, 12, CREAM, seed=9).grain(.02, .05)
frame.worn(frame.rim(.1), (246, 240, 222), .4)
s = toy.skins((512, 512), LOWER=lower(), UPPER=upper(), SEA=sea(), AROUND=around, CAP=cap, FRAME=frame,
              BACK=behind(), BODY=groove(Paint(.8, 6.0, CM, BLUE, seed=11, at=(3.4, 3)).grain(.04, .05), W / 2 - EDGE - .10),
              TANK=(122, 176, 190), SAND=(206, 198, 164), CREAM=(228, 216, 182), BRASS=(222, 176, 74), HOLE=(34, 58, 78), RING=(255, 255, 255))
flat = lambda skin: lambda *_: skin.flat


# ---- 2. Shapes
def cut(p, y, above):
    """The part of an outline above or below a level"""
    out, up = [], (lambda v: v[1] >= y - 1e-9) if above else (lambda v: v[1] <= y + 1e-9)
    for a, b in zip(p, np.roll(p, -1, 0)):
        if up(a):
            out.append(a)
        if up(a) != up(b) and abs(a[1] - y) > 1e-9 and abs(b[1] - y) > 1e-9:
            out.append(a + (b - a) * (y - a[1]) / (b[1] - a[1]))
    return np.array(out)


def case():
    p, n = rounded(W, H, ROUND, 5, 0, CY)
    q, k = pushed(p, n, EDGE), len(p)
    lo, hi, side = 0., 6., 3.
    m = plate(cut(q, lo, False), F, 1, s.LOWER, (), 1.5, .10, gloss=.42) + plate(cut(q, hi, True), F, 1, s.UPPER, (), 1.5, .10, gloss=.42)
    x = q[:, 0].max()
    for sx in (-1, 1):                                  # the two uprights beside the window
        a, b = sorted((sx * side, sx * x))
        m += plate([(a, lo), (b, lo), (b, hi), (a, hi)], F, 1, lambda u, v: s.BODY(abs(u), v), (), 9, 0, gloss=.42)
    m += plate(q[::-1] * (-1, 1), F, 1, lambda u, v: s.BACK(u, v - CY), (), 3, gloss=.4).at(R('y', 180))
    c = 1 - math.sqrt(.5)
    long = np.append(0, np.cumsum(np.hypot(*(np.roll(p, -1, 0) - p).T)))
    long /= long[-1]
    rows = [(EDGE, B, -1.3), (EDGE * c, B + EDGE * c, -1.0), (0, B + EDGE, 0), (0, F - EDGE, 0), (EDGE * c, F - EDGE * c, 1.0), (EDGE, F, 1.3)]
    for (a, za, na), (b, zb, nb) in zip(rows, rows[1:]):
        m += wall(pushed(p, n, a), n, za, zb, lambda i, t, za=za, zb=zb: s.AROUND.part(long[i], (za + (zb - za) * t - B) / D), n0=na, n1=nb, q=pushed(p, n, b), gloss=.42)
    return m


def frame_():
    """The frame, raised by 1.4 mm, its edge going down to the pane"""
    out, n = rounded(6.36, 6.36, .52, 3, 0, 3)
    hole, h = rounded(5.84, 5.84, .32, 3, 0, 3)
    top, e = F + .14, .085
    # one place of the picture beside the other: where it leaps, the chip takes the coarsest one, which is grey
    uv = lambda x, y: s.FRAME((x + y - 3) * .45, 0)
    ring = lambda i, t: s.FRAME(out[i % len(out)].sum() * .45 - 1.35, .1 - .2 * t)
    m = plate(pushed(out, n, e), top, 1, uv, [pushed(hole, h, -e)], 9, gloss=.5)
    m += wall(out, n, F, top - e, ring, n1=.2, gloss=.05) + wall(out, n, top - e, top, ring, n0=.4, n1=1.4, q=pushed(out, n, e), gloss=.3)
    m += wall(pushed(hole, h, 0), h, PANE, top - e, ring, inward=True, n1=.2, gloss=.5)
    m += wall(pushed(hole, h, 0), h, top - e, top, ring, inward=True, n0=.4, n1=1.4, q=pushed(hole, h, -e), gloss=.5)
    return m


def tank():
    """Behind the frame it is a little wider than the hole. Pegs and nozzles stand on its floor."""
    hole = rounded(5.84, 5.84, .32, 3, 0, 3)[0]
    rim, w = rounded(6, 6, .35, 3, 0, 3)
    m = plate(rim[::-1] * (-1, 1), -PANE, 1, flat(s.CREAM), [hole[::-1] * (-1, 1)], 9, gloss=.2).at(R('y', 180))
    m += wall(rim, w, IN - DEEP, PANE, lambda i, t: s.TANK.flat, inward=True, gloss=.35)
    m += plate(rim, IN - DEEP, 1, s.SEA, (), 9, gloss=.12)
    up = R('x', -90)                                    # the lathe stands
    for x, h in PEGS:
        m += turned([(.34, 0), (.32, .10), (.13, .17), (.115, h - .13), (.07, h - .03), (0, h)], 8, flat(s.CREAM), hard=(1,), gloss=.6).at(T(x, 0, IN - .02) @ up)
    for x in (-2, 2):
        m += turned([(.27, 0), (.20, .16), (.10, .16), (.10, .05), (0, .05)], 8, flat(s.BRASS), hard=(1, 2, 3), gloss=.5).at(T(x, 0, IN) @ up)
    return m


def collars():
    m = Mesh()
    for x in PADS:
        m += turned([(.96, 0), (.95, .13), (.91, .17), (.86, .17), (.84, .13), (.84, 0)], 20, flat(s.CREAM), gloss=.5).at(T(x, PAD_Y, F))
    return m


def plug():
    """The stopper of the filling hole, in the lid: soft and pale, with a tab to pull it out by"""
    m = turned([(.46, 0), (.46, .10), (.42, .14), (.26, .14), (.24, .08), (0, .08)], 14, flat(s.CREAM), hard=(4,), gloss=.4)
    tab, n = rounded(.62, .30, .12, 2, .56, 0)
    m += plate(tab, .10, 1, flat(s.CREAM), (), 9, gloss=.4) + wall(tab, n, .02, .10, lambda *_: s.CREAM.flat, gloss=.4)
    m += plate(tab[::-1] * (-1, 1), -.02, 1, flat(s.CREAM), (), 9, gloss=.4).at(R('y', 180))
    return m.at(T(1.55, Y1 - .005, 0) @ R('x', -90))


def cushion(top=((.63, .36), (.50, .50), (.28, .58), (0, .60))):
    """A bellows of soft vinyl. It goes on into the case under its collar, so that no gap is left around it"""
    return turned([(0, -.45), (.848, -.45), (.848, .13), (.79, .24), (.67, .275), *top], 20, lambda i, t, x, y: s.CAP(x, y), hard=(1,), gloss=.55)


def dented():
    """The same under a thumb"""
    return cushion(((.60, .29), (.47, .22), (.26, .13), (0, .10)))


def ring(k, sides):
    """A ring of 11 mm, its axis along z. White: each gets its colour when it is drawn"""
    a = np.linspace(0, 2 * math.pi, sides + 1) + .5
    prof = [(.46 + .09 * math.cos(v), .09 * math.sin(v)) for v in a]
    return turned(prof, k, flat(s.RING), gloss=.8)


body, water = weld(case() + frame_() + collars() + plug()), weld(tank())
pads = [cushion().at(T(x, PAD_Y, F)) for x in PADS]

# ---- 3. Parts
toy.whole(body, water, *pads)
toy.whole(body, water, *(dented().at(T(x, PAD_Y, F)) for x in PADS))
toy.whole(ring(14, 5))
printed = lambda c: ~((c[:, 2] > F - .01) & (c[:, 2] < F + .01) & (np.abs(c[:, 1] - PAD_Y) < 1.2))
toy.part('TANK', water, near=[body], only=lambda c: c[:, 2] > IN - DEEP + .01, deep=.55, reach=1.3)
toy.part('CASE', body, near=[*pads, water], only=printed, deep=.48, reach=1.0)
toy.part('PAD', cushion(), near=[body.at(T(-PADS[0], -PAD_Y, -F))], only=lambda c: c[:, 2] > .10, deep=.5, reach=.5)
toy.part('PAD_IN', dented(), near=[body.at(T(-PADS[0], -PAD_Y, -F))], only=lambda c: c[:, 2] > .05, deep=.5, reach=.5)
toy.part('RING', ring(14, 5), painted=True)
toy.part('RING_FAR', ring(11, 5), painted=True)

# the pane: clear, with some years of scratches and a rim of lime where the water stood
g = 128
im = np.zeros((g, g, 4)) + (.90, .97, 1.0, .05)
old = Paint(6, 6, g / 6, (0, 0, 0), seed=21).scratches(16, (255, 255, 255), (.3, 1.3), .9).a[..., 0] / 255
yy, xx = (np.mgrid[:g, :g] + .5) / g * 6
lime = np.exp(-((yy - .47 - .05 * np.sin(xx * 3.1) - .03 * np.sin(xx * 7.7)) / .035) ** 2) * (.5 + .5 * noise(g, g, 5, 3))
im[..., 3] = np.clip(im[..., 3] + .30 * old + .20 * np.clip(lime, 0, 1), 0, .4)
im[..., :3] = np.where((old + lime)[..., None] > .1, 1, im[..., :3])
toy.picture('CLEAR', im, 'la4')
hole, h = rounded(5.84, 5.84, .32, 3, 0, 3)
toy.glass('PANE', plate(hole, PANE + .01, 1, lambda x, y: ((x + 3) / 6, (6 - y) / 6), (), 3, .25, gloss=1.))

# a bubble: a silver rim, light in its lower half, one bright spot
d = 24
y, x = (np.mgrid[:d, :d] + .5) / d * 2 - 1
r = np.hypot(x, y)
rim = np.clip(1 - np.abs(r - .78) / .17, 0, 1)
low = np.clip(.75 - r, 0, 1) * np.clip(y + .2, 0, 1)
spot = np.clip(1.6 - np.hypot(x + .32, y + .36) / .13, 0, 1)
light = np.clip(.35 + .5 * low + .65 * spot + .35 * np.clip(-y, 0, 1), 0, 1)
a = np.clip(.85 * rim + .55 * low + spot + .10, 0, 1) * np.clip((.97 - r) * 9, 0, 1)
toy.g.sprite('BUBBLE', np.dstack([.55 + .45 * light, .72 + .28 * light, .78 + .22 * light, a]), 'rgba4')
# the sign for the bubbles of the song: a note, and they rise beside it
for key, lit in (('SONG', True), ('SONG_OFF', False)):
    p = Paint(16, 16, 1, (0, 0, 0), at=(8, 8))
    a = p.mask(lambda d, q: d.ellipse([q(1.2, 5.4), q(6.6, 1.0)], 255))
    a = np.maximum(a, p.area(5.0, 3.2, 6.6, 14.4))
    a = np.maximum(a, p.mask(lambda d, q: d.polygon([q(5.4, 14.6), q(10.2, 11.6), q(10.2, 9.4), q(5.4, 11.8)], 255)))
    for x, y, r in ((11.6, 3.4, 2.5), (13.6, 8.2, 1.6), (12.4, 13.4, 1.3)):
        a = np.maximum(a, p.round(x, y, r) - p.round(x, y, r - 1.05))
    if not lit:
        a = np.clip(a - p.mask(lambda d, q: d.line([q(0, 1.6), q(14.4, 16)], 255, 14)), 0, 1)
        a = np.maximum(a, p.mask(lambda d, q: d.line([q(1, .6), q(15.4, 15)], 255, 5)))
    toy.g.sprite(key, a, 'a4')
# what a ring throws on the card behind it
y, x = (np.mgrid[:d, :d] + .5) / d * 2 - 1
toy.g.sprite('CAST', np.exp(-((np.hypot(x, y) - .62) / .17) ** 2), 'a4')

# ---- its shadows on the mat, away from the light, standing and lying on its side; `room::shadow` moves them by .35 of the way itself
L = np.array((-.42, .28))
for name, wide, high in (('SHADE', W - .7, H), ('SHADE_SIDE', H - .7, W)):
    dots = np.concatenate([rounded(wide, D - .1, .3, 2)[0] - L * (z - .35) / .92 * .75 for z in (.35, high)])
    toy.shadow(name, dots[ConvexHull(dots).vertices], k=4)
toy.save()
print('  ', toy.count)
