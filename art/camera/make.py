# SPDX-License-Identifier: MIT
"""Makes assets/camera.ftg:   bash tools/newtoy.sh camera
A one-time-use camera with flash, about 1998: 118 x 58 x 25 mm without its lens (sold ones: 120 x 59 x 35), 27 pictures, 32 mm f/10.
A plastic case in a sleeve of printed card. x right as seen from its front, y away from the front, z up; the origin of the rules in the
middle, one of their units is 1.1 cm."""
import math
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, box, circle, outward, plate, pushed, rounded, tube, turned, unit, wall
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter
from stuff import FONTS, S, Paint, noise
from toy import Toy

W, D = 11.8, 2.55
TOP, FOOT = 2.915, -2.94                                # the plastic; the card reaches a little lower
LOW, HIGH = -2.98, 1.56                                 # the sleeve
T_CARD, RND = .045, .95                                 # its thickness; how round the upright edges are
FRONT = D / 2 + T_CARD
LENS, FINDER, FLASH = (-.24, -.70), (-.24, 2.22), (3.90, 1.50)
SHUTTER, COUNTER, LAMP, KEY = (-2.45, -.22), (1.16, 0), (2.76, .1), (4.32, 0)        # on the top: x, y
WHEEL, WHEEL_R = (-4.30, .74), 1.23
BLUE, PALE, CREAM, CORAL = (52, 122, 176), (176, 200, 214), (243, 233, 208), (218, 88, 70)
DARK, WORN, WHITE = (47, 49, 54), (150, 146, 136), (240, 238, 228)
toy = Toy('camera')
up = lambda m: m.at(R('x', 90))                         # built with y up and z out of the front


# ---- the sleeve: its picture runs on around the round edges
P, N = rounded(W + 2 * T_CARD, D + 2 * T_CARD, RND, 6)
FLAT = W / 2 + T_CARD - RND                             # so far the front is flat
ARC = math.pi * RND / 2 + (D / 2 + T_CARD - RND)        # from there to the middle of the side
WIDE = 2 * (FLAT + ARC)
MID = (LOW + HIGH) / 2


def bolt(p, x, y, k, colour):
    shape = [(.12, .5), (-.28, -.08), (-.02, -.08), (-.12, -.5), (.28, .10), (.02, .10)]
    return p.lay(p.mask(lambda d, q: d.polygon([q(x + a * k, y + b * k) for a, b in shape], 255)), colour)


def number(p, x, y, colour):
    """27, as large as the disc allows: drawn, because letters made of points have steps at this size"""
    a = np.radians(np.arange(168, -46, -7))
    two = [(x - .52 + .37 * math.cos(t), y + .30 + .36 * math.sin(t)) for t in a] + [(x - .93, y - .55), (x - .12, y - .55)]
    seven = [(x + .12, y + .62), (x + .93, y + .62), (x + .42, y - .62)]
    ends = lambda d, q, points: [d.ellipse([v - .15 * d.k for v in q(*c)] + [v + .15 * d.k for v in q(*c)], 255) for c in points]
    return p.lay(p.mask(lambda d, q: [(d.line([q(*c) for c in points], 255, round(.30 * d.k), 'curve'), ends(d, q, points)) for points in (two, seven)]), colour)


def tall(p, x, y, text, colour, at='m', font='Galmuri11-Bold', k=1.3):
    """The back is seen from above, where everything on it is lower than it is: letters of this height come out as they were drawn"""
    f = ImageFont.truetype(str(FONTS / f'{font}.ttf'), {'Galmuri9': 10}.get(font, 12) * S)

    def draw(d, q):
        x0, y0, x1, y1 = f.getbbox(text)
        im = Image.new('L', (x1 - x0, y1 - y0), 0)
        pen = ImageDraw.Draw(im)
        pen.fontmode = '1'
        pen.text((-x0, -y0), text, 255, f)
        im = im.resize((im.width, round(im.height * k)), Image.NEAREST)
        u, v = q(x, y)
        d.bitmap((round((u - {'l': 0, 'm': .5, 'r': 1}[at] * im.width) / S) * S, round(v - im.height / 2)), im, 255)
    return p.lay(p.mask(draw), colour)


def swoosh(p, flip=1):
    """The band that runs around the whole thing: it goes on on the other side where it left off"""
    x = flip * p.x
    y = -1.95 + .11 * x + .010 * x * x
    p.lay(np.clip(.5 - (p.y - y) * p.cm, 0, 1), CREAM)
    p.lay(np.clip(.5 - (np.abs(p.y - y - .13) - .15) * p.cm, 0, 1), CORAL)
    p.lay(np.clip(.5 - (np.abs(p.y - y - .42) - .055) * p.cm, 0, 1), (246, 196, 92))
    return p


def card(p):
    n = noise(p.w, p.h, .8, 5) * .012 + noise(p.w, p.h, 14, 6) * .022
    p.a *= (1 + n)[..., None]
    edge = np.clip(1 - (HIGH - p.y) / .10, 0, 1) + np.clip(1 - (p.y - LOW) / .10, 0, 1)
    corner = np.exp(-((np.abs(p.x) - FLAT - .55) / .22) ** 2)          # a pocket has rubbed the round edges
    long = gaussian_filter(np.random.default_rng(p.more()).standard_normal((p.h, p.w)), (9, 1.2), mode='wrap')
    rubbed = np.clip(long / np.abs(long).max() * 1.1 + .25, 0, 1)
    return p.worn(np.clip(edge * .8, 0, 1), (222, 226, 222), .55, 5).lay(corner * rubbed, (196, 214, 224), .42)


front = Paint(WIDE, HIGH - LOW, 23, BLUE, seed=1, at=(0, MID))
front.a *= (1.06 - .05 * (HIGH - front.y) / (HIGH - LOW))[..., None]
sun = front.round(-4.0, .02, 1.42)
front.lay(sun, (250, 206, 96))
swoosh(front)
number(front, -4.0, .02, (252, 250, 240))
front.text(-2.30, -.42, '장', 'Galmuri11-Bold', 1, (252, 250, 240), 'mm')
front.text(1.86, .22, '플래시 내장', 'Galmuri11-Bold', 1, (250, 246, 232), 'lm')
bolt(front, 4.86, .24, .62, (252, 214, 96))
front.text(1.86, -.38, 'ISO 400 · 35mm', 'Galmuri9', 1, (206, 226, 238), 'lm')
front.text(5.05, -2.34, '일회용 사진기', 'Galmuri11-Bold', 1, (52, 84, 122), 'rm')
name = front.mask(lambda d, q: d.polygon([q(-5.62, -1.62), q(-3.10, -1.44), q(-3.17, -2.44), q(-5.69, -2.62)], 255))
front.under(name, .07, .30).lay(name, (247, 245, 236)).text(-4.38, -2.04, '소풍', 'NanumPen', 1.9, (38, 48, 104), 'mm', 4)
front.under(front.area(LENS[0] - 1.72, LENS[1] - 1.72, LENS[0] + 1.72, LENS[1] + 1.72, .5), .12, .35)
front.under(front.area(FLASH[0] - 1.52, FLASH[1] - .90, FLASH[0] + 1.52, 3, .2), .10, .35)
card(front).scratches(9, (120, 168, 202), (.3, 1.2), .35)

back = Paint(WIDE, HIGH - LOW, 24, BLUE, seed=2, at=(0, MID))
swoosh(back, -1)
back.box(-4.55, -2.28, 4.55, 1.24, CREAM, r=.16)
back.box(-4.55, .44, 4.55, 1.24, CORAL, r=.16).box(-4.55, .44, 4.55, .80, CORAL)
tall(back, -4.25, .84, '찍는 법', (255, 248, 232), 'l')
tall(back, 4.25, .84, '27장 · 필름 135', (255, 232, 214), 'r')
INK, SHEET = (52, 74, 110), (252, 247, 232)
STEPS = [-3.36 + 2.24 * i for i in range(4)]            # wind, keep away, look, press: one reads them on the way to the bus
for i, x in enumerate(STEPS):
    back.box(x - 1.05, -1.94, x + 1.05, .30, SHEET, r=.10)
    back.disc(x - .76, .02, .24, BLUE).text(x - .75, .01, str(i + 1), 'Galmuri11-Bold', 1, (255, 255, 250), 'mm')
x, y = STEPS[0] + .08, -1.14                                    # 1: a wheel with ribs and an arrow around it
for k in range(18):
    a = k * math.pi / 9
    back.line([(x + .44 * math.cos(a), y + .44 * math.sin(a)), (x + .58 * math.cos(a), y + .58 * math.sin(a))], .07, INK)
back.disc(x, y, .47, INK).disc(x, y, .36, SHEET).disc(x, y, .12, INK)
arc = [(x + .80 * math.cos(math.radians(a)), y + .80 * math.sin(math.radians(a))) for a in range(20, 131, 6)]
back.line(arc, .09, CORAL).lay(back.mask(lambda d, q: d.polygon([q(x - .78, y + .76), q(x - .36, y + .80), q(x - .60, y + .44)], 255)), CORAL)
x, y = STEPS[1] + .09, -1.05                            # 2: somebody, and how far away
back.disc(x + .55, y + .56, .19, INK).box(x + .30, y - .27, x + .80, y + .32, INK, r=.14)
back.box(x + .34, y - .54, x + .50, y - .17, INK).box(x + .60, y - .54, x + .76, y - .17, INK)
back.box(x - .98, y - .02, x - .40, y + .32, INK, r=.05).box(x - .42, y + .08, x - .32, y + .22, INK).box(x - .88, y + .30, x - .70, y + .38, INK)
back.line([(x - .60, y - .72), (x + .50, y - .72)], .06, CORAL).text(x - .06, y - .32, '1 m', 'Galmuri9', 1, CORAL, 'mm')
for s in (-1, 1):
    back.lay(back.mask(lambda d, q: d.polygon([q(x - .05 + s * .78, y - .72), q(x - .05 + s * .54, y - .58), q(x - .05 + s * .54, y - .86)], 255)), CORAL)
x = STEPS[2] - .30                                      # 3: held to the eye
back.disc(x, y + .24, .40, INK).box(x - .16, y - .30, x + .16, y, INK).box(x - .52, y - .86, x + .46, y - .24, INK, r=.2)
back.box(x + .33, y + .10, x + .70, y + .56, CORAL, r=.05).box(x + .68, y + .18, x + .82, y + .40, CORAL)
back.line([(x + .24, y - .56), (x + .66, y - .50), (x + .56, y + .02)], .17, INK)
for up_ in (-1, 1):
    back.line([(x + .94, y + .29 + .05 * up_), (x + 1.22, y + .29 + .22 * up_)], .06, INK)
x = STEPS[3] - .04                                      # 4: a finger on the button
back.box(x - .80, y - .68, x + .74, y - .10, INK, r=.10).box(x - .28, y - .12, x + .26, y + .06, CORAL, r=.04)
back.lay(back.mask(lambda d, q: d.line([q(x + .86, y + .84), q(x + .16, y + .32)], 255, round(.36 * d.k))), INK).disc(x + .10, y + .26, .18, INK)
back.lay(back.mask(lambda d, q: d.line([q(x + .82, y + .78), q(x + .17, y + .31)], 255, round(.24 * d.k))), (250, 214, 180)).disc(x + .13, y + .28, .12, (250, 214, 180))
tall(back, -4.42, -2.55, '건전지 AA 1.5V 들어 있음', (40, 86, 128), 'l')
tall(back, 4.42, -2.55, 'KOREA', (40, 86, 128), 'r')
back.under(back.area(-.7 + .24, 1.62, .7 + .24, 3), .10, .3)
card(back).scratches(7, (222, 208, 176), (.3, 1.2), .4)

# ---- the case
def circle_rim(p):
    """How far each point of the top is from its round outline"""
    r = RND - T_CARD
    x, y = np.maximum(np.abs(p.x) - W / 2 + r, 0), np.maximum(np.abs(p.y) - D / 2 + r, 0)
    return np.where(np.abs(p.x) > W / 2 - r, r - np.hypot(x, y), D / 2 - np.abs(p.y))


top = Paint(W, D, 24, DARK, seed=10).grain(.045, .05)
ring = np.hypot(top.x - WHEEL[0], top.y - WHEEL[1])
top.lay(np.clip(.5 - (ring - WHEEL_R - .10) * 24, 0, 1), (21, 21, 24)).relief(top.round(*WHEEL, WHEEL_R + .16), .25, raised=False)
top.times(top.round(*SHUTTER, .86), .90).relief(top.round(*SHUTTER, .86), .3, raised=False)
top.under(top.round(*SHUTTER, .70), .06, .3)
hole = top.area(KEY[0] - .56, -.46, KEY[0] + .56, .46, .1)
top.under(hole, .06, .4).lay(hole, (24, 24, 27))
top.lay(top.mask(lambda d, q: d.polygon([q(COUNTER[0], .74), q(COUNTER[0] - .14, .96), q(COUNTER[0] + .14, .96)], 255)), (214, 88, 70))      # the number that counts
top.under(top.area(COUNTER[0] - .93, -.72, COUNTER[0] + .93, .72, .12), .06, .35)
# from behind, the near side of the wheel goes to the right
arrow = top.mask(lambda d, q: (d.line([q(-1.35, .86), q(-2.42, .86)], 255, round(.09 * d.k)), d.polygon([q(-2.66, .86), q(-2.31, .66), q(-2.31, 1.06)], 255)))
top.lay(arrow, (196, 196, 190), .8)
bolt(top, 3.40, -.62, .52, (232, 186, 84))
near = np.clip(np.clip(1 - (circle_rim(top)) / .13, 0, 1) + .25 * top.rim(.6) * (top.x < -1), 0, 1)
top.worn(near, WORN, .42, 6).scratches(16, (74, 76, 82), (.2, 1.1), .45)
rubbed = np.exp(-((ring - 1.5) / .16) ** 2)             # where the thumb slides off the wheel
top.worn(rubbed * .7, (96, 96, 98), .5)

lens = Paint(3.7, 3.7, 21, DARK, seed=20).grain(.045, .04)
r_ = np.hypot(lens.x, lens.y)
for r, w, k in ((1.42, .03, .7), (1.05, .03, .55), (.80, .03, .55), (.60, .03, .5)):
    lens.a *= (1 - (1 - k) * np.exp(-((r_ - r) / w) ** 2))[..., None]
lens.lay(np.exp(-((r_ - 1.24) / .035) ** 2), (208, 86, 68), .9)        # the one coloured ring, and marks beside it
for k in range(24):
    a = k * math.pi / 12
    lens.line([(1.10 * math.cos(a), 1.10 * math.sin(a)), (1.16 * math.cos(a), 1.16 * math.sin(a))], .05, (150, 150, 146), .8)
lens.worn(np.exp(-((r_ - 1.46) / .05) ** 2) + lens.rim(.10), WORN, .5)
glass = Paint(1.0, 1.0, 21, (40, 52, 98), seed=21)
g_ = np.hypot(glass.x, glass.y)
glass.lay(np.clip(1.25 - g_ * 3, 0, 1), (112, 92, 168)).disc(0, 0, .15, (12, 12, 16))
opened = Paint(1.0, 1.0, 21, (30, 38, 66), seed=21).lay(np.clip(1.2 - g_ * 3, 0, 1), (70, 62, 116)).disc(0, 0, .22, (196, 190, 170))

flash = Paint(2.5, 1.24, 23, (206, 211, 214), seed=30)  # the dish behind a ribbed pane, and the tube in it
flash.a *= (1 - .30 * (np.abs(flash.y) / .62) ** 2 - .16 * (np.abs(flash.x) / 1.25) ** 3)[..., None]
flash.a *= (1 + .045 * np.sign(np.sin(flash.x * math.pi * 11.5)))[..., None]
flash.box(-1.05, -.07, 1.05, .07, (240, 242, 238)).box(-1.05, -.11, 1.05, -.07, (150, 156, 164))
flash.box(-1.14, -.10, -1.02, .10, (92, 94, 100)).box(1.02, -.10, 1.14, .10, (92, 94, 100)).under(flash.area(-1.22, -.60, 1.22, .60, .1), .10, .4, outside=False)
view = Paint(1.44, .74, 22, (34, 42, 58), seed=31)      # one looks through both windows of the finder
view.box(-.36, -.18, .36, .18, (118, 140, 150), r=.05).under(view.area(-.72, -.37, .72, .37), .10, .5, outside=False)
eye = Paint(.90, .50, 24, (30, 34, 44), seed=32)
eye.box(-.32, -.17, .32, .17, (146, 168, 176), r=.04).under(eye.area(-.45, -.25, .45, .25), .07, .5, outside=False)
wheel = Paint(2.5, 2.5, 24, (96, 99, 107), seed=40).grain(.04, .05)
w_ = np.hypot(wheel.x, wheel.y)
wheel.worn(np.exp(-((w_ - 1.10) / .10) ** 2), (168, 168, 164), .6).relief(wheel.round(0, 0, .86), .3, raised=False).relief(wheel.round(0, 0, .30), .3)
for k in range(3):
    a = math.radians(k * 120 + 20)
    wheel.lay(wheel.mask(lambda d, q: d.polygon([q(.58 * math.cos(a + u) * f, .58 * math.sin(a + u) * f) for u, f in ((-.20, .82), (-.20, 1.18), (.24, 1.0))], 255)), (206, 206, 198), .85)
button = Paint(1.3, 1.3, 24, CORAL, seed=41).grain(.02, .04)
button.worn(np.exp(-(np.hypot(button.x, button.y) / .30) ** 2) * .8, (236, 142, 122), .5)
key = Paint(1.02, .82, 24, (222, 218, 204), seed=42).grain(.02, .03)
bolt(key, 0, 0, .68, (196, 84, 62)).worn(key.rim(.07), (244, 242, 234), .6)
paper = Paint(4.2, 3.2, 12, (246, 245, 240), seed=50).grain(.008, .012)
behind = Paint(4.2, 3.2, 12, (238, 236, 226), seed=51).grain(.010, .014)
for i in range(-3, 6):                                  # the paper's maker has printed pale lines across it
    behind.line([(-2.4 + .8 * i, -1.7), (-.4 + .8 * i, 1.7)], .10, (226, 225, 216))
under = Paint(W + 2 * T_CARD, D + 2 * T_CARD, 16, (226, 218, 198), seed=52).grain(.012, .025)     # its flap is glued on
under.box(-6, -.60, 6, 2, (232, 225, 206)).under(under.area(-7, -.60, 7, 3), .07, .35)
under.text(-5.2, .30, '135-27', 'Galmuri11-Bold', 1, (88, 104, 128), 'lm').text(-2.25, .30, '유효기간 2001.8', 'Galmuri9', 1, (88, 104, 128), 'lm')
under.box(2.74, -.32, 5.12, .92, (248, 246, 238))
x = 2.90
for k, wide in enumerate((1, 1, 2, 1, 1, 2, 1, 2, 1, 1, 3, 1, 1, 1, 2, 2, 1, 1, 1, 2, 2, 1, 1)):    # bars and gaps, in points
    if k % 2 == 0:
        under.box(x, -.20, x + wide / 16, .80, (52, 54, 62))
    x += wide / 16
under.scratches(14, (196, 186, 164), (.3, 1.4), .5)

s = toy.skins((512, 256), FRONT=front, TOP=top, LENS=lens, GLASS=glass, OPEN=opened, FLASH=flash, VIEW=view, PAPER=paper, BEHIND=behind, UNDER=under,
              PLASTIC=(60, 62, 69), HOLE=(23, 23, 26), CARD=(214, 206, 184), GREY=(112, 115, 122), AMBER=(168, 92, 46), HOT=(255, 176, 84),
              CORD=(196, 58, 52), SEAT=(232, 229, 216), LIT=(255, 255, 250))
b = toy.skins((512, 128), 'BACK_ATLAS', BACK=back, WHEEL=wheel, BUTTON=button, KEY=key, EYE=eye, RIB=(74, 77, 84), RIM=(168, 60, 48), SIDE=(176, 172, 158))


def around(half):
    """The sleeve from the middle of one narrow side to the middle of the other; half -1: the front, 1: the back"""
    ends = []
    for k in range(13):                                 # from the middle of the right side to the flat part
        t = k / 12 * ARC
        flat = D / 2 + T_CARD - RND
        if t <= flat:
            ends.append((W / 2 + T_CARD, t, 1, 0, t))
        else:
            a = (t - flat) / RND
            ends.append((FLAT + RND * math.cos(a), flat + RND * math.sin(a), math.cos(a), math.sin(a), t))
    ends = [e for i, e in enumerate(ends) if i in (0, 1, 3, 5, 7, 9, 11, 12)]
    line = [(x, y, nx, ny, FLAT + ARC - t) for x, y, nx, ny, t in ends]
    line += [(x, D / 2 + T_CARD, 0, 1, x) for x in (3.2, 1.6, 0, -1.6, -3.2)]
    line += [(-x, y, -nx, ny, -(FLAT + ARC - t)) for x, y, nx, ny, t in ends[::-1]]
    m, skin = Mesh(), s.FRONT if half < 0 else b.BACK
    for (x0, y0, a0, c0, u0), (x1, y1, a1, c1, u1) in zip(line, line[1:]):
        z = np.linspace(LOW, HIGH, 3)
        for z0, z1 in zip(z, z[1:]):
            q = [(x0, half * y0, z0), (x1, half * y1, z0), (x1, half * y1, z1), (x0, half * y0, z1)]
            n = [(a0, half * c0, 0), (a1, half * c1, 0), (a1, half * c1, 0), (a0, half * c0, 0)]
            f = -half                                   # seen from behind, right is left
            uv = [skin(f * u0, z0), skin(f * u1, z0), skin(f * u1, z1), skin(f * u0, z1)]
            if half < 0:
                q, n, uv = q[::-1], n[::-1], uv[::-1]
            m.face(q, uv, n, gloss=.30)
    return m


def carton():
    """What it is sold in, torn open along the top: the same picture on both sides, plain card inside"""
    o, n = rounded(W + .7, D + 1.54, .08, 1)
    side = lambda i, t: s.CARD.flat
    m = wall(o, n, LOW, 2.9, side, gloss=.2) + wall(pushed(o, n, .06)[::-1], -n[::-1], LOW, 2.9, side, gloss=.1)
    x, y, tall_ = W / 2 + .30, D / 2 + .775, (HIGH + .6 - LOW) / (HIGH - LOW)
    for turn in (0, 180):
        face = Mesh()
        for a, b_ in zip(np.linspace(-x, x, 7), np.linspace(-x, x, 7)[1:]):
            q = [(a, -y, LOW), (b_, -y, LOW), (b_, -y, HIGH + .6), (a, -y, HIGH + .6)]
            face.face(q, [s.FRONT(c[0], LOW + (c[2] - LOW) / tall_) for c in q], [(0, -1, 0)] * 4, gloss=.3)
        lens_, (cx, cy) = [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)], LENS
        q = [(cx + u, -y - .01, LOW + (cy + v - LOW) * tall_) for u, v in lens_]
        face.face(q, [s.LENS(*c) for c in lens_], [(0, -1, 0)] * 4, gloss=.3)
        m += face.at(R('z', turn))
    return m


def raised(w, h, foot, head, r, front, side, bevel=.07, k=3, puff=0., x=0., y=0., **look):
    """What stands out of something: nobody sees its underside. The edge is round in two steps"""
    o, n = rounded(w, h, r, k, x, y)
    c, uv = 1 - math.sqrt(.5), lambda i, t: side
    edge = lambda i, t: front(o[i % len(o)][0] - x, o[i % len(o)][1] - y)       # worn like the rim of its face
    m = wall(o, n, foot, head - bevel, uv, **look)
    m += wall(o, n, head - bevel, head - bevel * c, edge, n1=1, q=pushed(o, n, bevel * c), **look)
    m += wall(pushed(o, n, bevel * c), n, head - bevel * c, head, edge, n0=1, n1=1.4, q=pushed(o, n, bevel), **look)
    return m + plate(pushed(o, n, bevel), head, 1, lambda a, b_: front(a - x, b_ - y), (), 9, puff, **look)


def case():
    plain = lambda x, y: s.PLASTIC.flat
    m = raised(W, D, HIGH - .2, TOP, RND - T_CARD, s.TOP, s.PLASTIC.flat, .13, 6, .06, gloss=.42)
    m += plate(P, HIGH, 1, lambda x, y: s.CARD.flat, [pushed(P, N, T_CARD + .02)], 9, gloss=.1)        # the card's own thickness
    m += plate(P[::-1] * (-1, 1), 0, 1, s.UNDER, (), 9, gloss=.1).at(R('y', 180)).at(T(0, 0, LOW))
    # the lens: a panel through the card, a barrel, steps down to a very small glass
    v = raised(3.34, 3.34, FRONT - .1, FRONT + .14, .50, s.LENS, s.PLASTIC.flat, .09, 4, .06, *LENS, gloss=.42)
    face = FRONT + .14
    v += turned([(1.52, -.05), (1.52, .22), (1.45, .30), (1.03, .30), (.98, .27), (.80, .14), (.80, .10), (.60, .02), (.60, -.02), (.40, -.02)], 24,
                lambda i, t, x, y: s.LENS(x, y), (2, 3, 4, 5, 6, 7, 8), gloss=.5).at(T(*LENS, face))
    # the finder, and the flash
    v += raised(2.02, 1.20, FRONT - .3, FRONT + .10, .16, plain, s.PLASTIC.flat, .07, 3, 0, *FINDER, gloss=.45)
    v += raised(3.02, 1.76, FRONT - .3, FRONT + .14, .22, plain, s.PLASTIC.flat, .08, 3, 0, *FLASH, gloss=.45)
    v += plate(rounded(1.44, .74, .08, 2, *FINDER)[0], FRONT + .112, 1, lambda x, y: s.VIEW(x - FINDER[0], y - FINDER[1]), (), 9, .1, gloss=1)
    for i in range(6):                                  # for the fingers of the other hand
        v += box(.09, .78, .10, s.GREY.flat, rgb=(.62, .62, .62), gloss=.5).at(T(-4.72 + .27 * i, 2.22, D / 2 + .03))
    m += up(v)
    # behind: the eyepiece
    e = raised(1.46, .92, FRONT - .3, FRONT + .14, .16, plain, s.PLASTIC.flat, .07, 3, 0, -FINDER[0], FINDER[1] - .02, gloss=.45)
    m += up(e).at(R('z', 180))
    # on top: the collar of the button, the frame of the counter, the lamp's seat
    m += turned([(.74, -.05), (.74, .05), (.70, .09), (.60, .09), (.60, -.05)], 20, lambda *_: s.GREY.flat, (2, 3), gloss=.5).at(T(*SHUTTER, TOP))
    m += plate(circle(.60, 20), 0, 1, lambda x, y: s.HOLE.flat, (), 9, gloss=.1).at(T(*SHUTTER, TOP + .012))
    f, fn = rounded(1.78, 1.38, .12, 3)
    inner = rounded(1.44, 1.04, .05, 3)[0]
    g = wall(f, fn, -.05, .05, lambda i, t: s.GREY.flat, gloss=.5) + wall(f, fn, .05, .09, lambda i, t: s.GREY.flat, n0=.4, n1=1.4, q=pushed(f, fn, .04), gloss=.5)
    g += plate(pushed(f, fn, .04), .09, 1, lambda x, y: s.GREY.flat, [inner], 9, gloss=.5)
    g += wall(inner, rounded(1.44, 1.04, .05, 3)[1], .015, .09, lambda i, t: s.GREY.flat, inward=True, gloss=.2, rgb=(.6, .6, .62))
    g += plate(inner, .015, 1, lambda x, y: s.SEAT.flat, (), 9, gloss=.2)
    m += g.at(T(*COUNTER, TOP))
    m += turned([(.31, -.05), (.31, .04), (.27, .07), (.19, .07), (.19, .0)], 14, lambda *_: s.GREY.flat, (2, 3), gloss=.5).at(T(*LAMP, TOP))
    # two eyes for the cord, moulded to the side
    for z in (-1.316, 1.316):
        m += raised(.34, .32, -.1, .27, .10, plain, s.PLASTIC.flat, .05, 1, gloss=.4).at(R('y', 90)).at(T(W / 2 + T_CARD, 0, z))
    return m


def key_mesh():
    return raised(1.02, .82, -.2, .20, .12, b.KEY, b.SIDE.flat, .07, 3, .14, gloss=.5)


def wheel_mesh():
    """Ribs for the thumb; the origin in the middle of its upper face, .5 thick"""
    n, m = 30, Mesh()
    a = np.arange(2 * n) * math.pi / n
    r = np.where(np.arange(2 * n) % 2, WHEEL_R, WHEEL_R - .09)
    o = np.stack([r * np.cos(a), r * np.sin(a)], 1)
    q = o * ((r - .05) / r)[:, None]
    m += wall(o, outward(o), -.50, -.05, lambda i, t: b.RIB.flat, gloss=.5)
    m += wall(o, unit(o), -.05, 0, lambda i, t: b.WHEEL(*(q[i % len(q)])), n0=.3, n1=1.5, q=q, gloss=.55)
    m += plate(q, 0, 1, b.WHEEL, (), 9, .05, gloss=.45)
    m += plate(o[::-1] * (-1, 1), 0, 1, lambda x, y: b.RIB.flat, (), 9, gloss=.3).at(R('y', 180)).at(T(0, 0, -.5))
    return m


def print_mesh():
    """A photograph on paper, its picture is a mesh of its own"""
    o, n = rounded(4.0, 3.0, .06, 2)
    hole = np.array([(-1.82, -1.32), (1.82, -1.32), (1.82, 1.32), (-1.82, 1.32)])
    m = plate(o, .02, 1, s.PAPER, [hole], 9, gloss=.5) + wall(o, n, -.02, .02, lambda i, t: s.PAPER.flat, gloss=.2)
    return m + plate(o[::-1] * (-1, 1), .02, 1, lambda x, y: s.BEHIND(x, y), (), 9, gloss=.15).at(R('y', 180))


body, wrap, back_ = case(), around(-1), around(1)
wheel_, key_ = wheel_mesh(), key_mesh()
button_ = turned([(.57, -.30), (.57, .16), (.50, .24), (.36, .22), (0, .16)], 20, lambda i, t, x, y: b.BUTTON(x, y) if i > 0 else b.RIM.flat, (1,), gloss=.55)
at_wheel, at_button, at_key = T(*WHEEL, TOP + .18), T(*SHUTTER, TOP + .10), T(*KEY, TOP + .02)
flash_ = up(plate(rounded(2.5, 1.24, .12, 3, *FLASH)[0], FRONT + .152, 1, lambda x, y: s.FLASH(x - FLASH[0], y - FLASH[1]), (), 9, .16, gloss=1))
lit = up(plate(rounded(2.5, 1.24, .12, 3, *FLASH)[0], FRONT + .152, 1, lambda x, y: s.LIT.flat, (), 9, gloss=0))
eye_ = up(plate(rounded(.90, .50, .06, 2, -FINDER[0], FINDER[1] - .02)[0], FRONT + .152, 1, lambda x, y: b.EYE(x + FINDER[0], y - FINDER[1] + .02), (), 9, .1, gloss=1)).at(R('z', 180))
glass_ = lambda skin: up(turned([(.42, -.02), (.30, .05), (.16, .08), (0, .09)], 16, lambda i, t, x, y: skin(x, y), gloss=1).at(T(*LENS, FRONT + .12)))
bead = lambda skin: ball(.20, 12, 3, lambda *_: skin.flat, 0, gloss=1).at(T(*LAMP, TOP + .02))
all_ = (body, wrap, back_, wheel_.at(at_wheel), button_.at(at_button), key_.at(at_key), flash_, eye_, glass_(s.GLASS), bead(s.AMBER))
toy.whole(*all_)
photo = print_mesh()
picture = plate(np.array([(-1.82, -1.32), (1.82, -1.32), (1.82, 1.32), (-1.82, 1.32)]), .02, 1, lambda x, y: ((x + 1.82) / 3.64, (1.32 - y) / 2.64), (), 9, gloss=.7)
toy.whole(photo, picture)

painted = lambda c: ~((c[:, 2] > TOP - .005) & (c[:, 2] < TOP + .005))
toy.part('CASE', body, [wrap, back_, all_[3], all_[4]], painted, deep=.6, reach=.9)
toy.part('WRAP', wrap, painted=True)
toy.part('BACK', back_ + eye_, painted=True)
toy.part('WHEEL', wheel_, painted=True)
toy.part('BUTTON', button_, painted=True)
toy.part('KEY', key_, painted=True)
toy.part('FLASH', flash_, painted=True)
toy.part('FLASH_LIT', lit, painted=True)
toy.part('GLASS', glass_(s.GLASS), painted=True)
toy.part('GLASS_OPEN', glass_(s.OPEN), painted=True)
toy.part('LAMP', bead(s.AMBER), painted=True)
toy.part('LAMP_LIT', bead(s.HOT), painted=True)
toy.part('CORD', tube([(-.04, 0, 0), (1.04, 0, 0)], .105, 6, lambda t, a: s.CORD.flat, gloss=.15), painted=True)
toy.part('CARTON', carton(), painted=True)
toy.part('PHOTO', photo, painted=True)
toy.part('PICTURE', picture, painted=True)

# ---- flat pictures
dial = Paint(29 * 20 / 24, 1.0, 24, (238, 234, 220), seed=60)       # S 27 26 ... 1 0, as they pass below the window
for i in range(29):
    n, x = 28 - i, (i - 14) * 20 / 24
    dial.text(x, .02, 'S' if n == 28 else str(n), 'Galmuri11-Bold', 1, (190, 52, 44) if n in (28, 0) else (44, 46, 56), 'mm')
    dial.box(x + .40, .30, x + .44, .5, (150, 146, 136)).box(x + .40, -.5, x + .44, -.30, (150, 146, 136))
for name_, part in (('DIAL_A', dial.done()[:, :300]), ('DIAL_B', dial.done()[:, 280:])):
    toy.g.sprite(name_, part / 255, 'rgb565')
yy, xx = np.mgrid[:64, :64] / 31.5 - 1
far = np.hypot(xx, yy)
toy.g.sprite('GLOW', np.clip(1 - far, 0, 1) ** 2.2, 'a8')
far = (np.abs(xx) ** 6 + np.abs(yy) ** 6) ** (1 / 6)    # what the eye sees around the picture of a small finder: soft, dark, rounded
q = np.clip((far - .80) / .18, 0, 1)
toy.g.sprite('TUNNEL', np.clip(q * q * (3 - 2 * q) + np.clip(np.hypot(xx, yy) - .8, 0, 1) * .5, 0, 1), 'a8')
toy.picture('PLAIN', np.ones((8, 8, 3)), 'rgb565')      # paper of any colour
toy.shadow('SHADE', P)
toy.shadow('SHADE_PHOTO', rounded(4.0, 3.0, .06, 2)[0], room=.8)
toy.save()
