# SPDX-License-Identifier: MIT
"""Makes assets/capsule.ftg:   bash tools/newtoy.sh capsule
The machine that stood before every stationery shop, as the shop also sold it for the desk: a third as large, 7.3 x 6 cm, 12 cm
high, capsules of 16 mm. Centimetres, x right, y away from the hand, z up; three of the rules' centimetres are one here."""
import math
import sys
from pathlib import Path
import numpy as np
from scipy.spatial import ConvexHull
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, block, box, circle, outward, plate, pushed, rounded, solid, turned, unit, wall, weld
from stuff import Paint
from toy import Toy

W, D, RC = 7.2, 6.0, .22                                # the cabinet and its upright edges
LOW, HIGH, MAT = -5.80, -.90, -6.42                     # its foot and its top, the level it stands on
FLOOR, ROOF = -.35, 4.72                                # of the glass box
CX, CZ = 1.933, -3.36                                   # the axis of the crank
OX, OZ, OW, OH = -1.80, -4.69, 2.4, 1.86                # the way out
R_ = .80                                                # a capsule
FRONT = R('x', 90)                                      # what was made lying stands upright and looks at the hand
CM = 36                                                 # points to the centimetre: what the lower screen shows of the front
toy = Toy('capsule')

# ---- Surfaces
RED, PALE, CREAM, STEEL, BLACK = (190, 48, 40), (226, 128, 108), (232, 220, 188), (164, 168, 176), (46, 48, 53)
INK, PAPER, BLUE = (56, 50, 62), (238, 226, 194), (44, 78, 140)
CAPS = [(238, 186, 56), (78, 156, 206), (226, 112, 142), (112, 176, 98), (232, 130, 58), (150, 118, 190)]
FW, FH = W - 2 * RC, HIGH - LOW
f = Paint(FW, FH, CM, RED, seed=3, at=(0, (HIGH + LOW) / 2)).grain(.03, .05)
# the front comes off as a whole when the shop empties the box: its seam, and the lock that holds it
x0, z0 = FW / 2 - .13, LOW + .26
seam = f.area(-x0, z0, x0, -1.05, .14) - f.area(-x0 + .035, z0 + .035, x0 - .035, -1.05 - .035, .11)
f.lay(np.clip(seam, 0, 1), (92, 26, 24), .8)
f.lay(np.clip(np.roll(seam, (1, 1), (0, 1)) - seam, 0, 1), PALE, .35)
LX, LZ = .28, -4.92
f.under(f.round(LX, LZ, .25), .07, .45)
# coins that missed the slot, keys that missed the lock
f.scratches(26, (240, 176, 158), (.06, .3), .5, f.round(CX, CZ + 1.3, .8) * (1 - f.round(CX, CZ, 1.42)))
f.scratches(20, (240, 176, 158), (.05, .22), .55, f.round(LX, LZ, .5))
f.worn(f.area(OX - 1.7, OZ - 1.4, OX + 1.7, OZ + 1.4, .3), PALE, .30, 1.4)
f.worn(f.round(CX, CZ, 1.68), PALE, .34, 1.2)
# a sheet of paper under tape, bleached by the sun
sx, sz = -1.80, -2.32
f.box(sx - 1.42, sz - .98, sx + 1.42, sz + .98, PAPER, r=.04).under(f.area(sx - 1.42, sz - .98, sx + 1.42, sz + .98, .04), .06, .35)
f.lay(f.area(sx - 1.42, sz + .55, sx + 1.42, sz + .98), (233, 208, 150), .35)
f.box(sx - 1.34, sz - .90, sx + 1.34, sz - .52, BLUE, r=.03)
f.text(sx, sz - .71, '장난감이 쏙!', 'Galmuri11-Bold', 1, (244, 236, 212))
f.text(sx, sz + .24, '뽑기', 'Galmuri11-Bold', 3, (196, 44, 40))
for a in (-1, 1):
    f.lay(f.area(sx + a * 1.40 - .20, sz + .84, sx + a * 1.40 + .20, sz + 1.06), (222, 210, 170), .55)
# the price above the coin, enamel
f.box(CX - 1.12, -1.88, CX + 1.12, -1.36, BLUE, r=.10).under(f.area(CX - 1.12, -1.88, CX + 1.12, -1.36, .10), .05, .3)
f.text(CX, -1.62, '1회 100원', 'Galmuri11-Bold', 1, (246, 238, 214))
# this way round, through a stencil
a = np.radians(np.linspace(168, 128, 12))
f.line([(CX + 1.56 * math.cos(t), CZ + 1.56 * math.sin(t)) for t in a], .085, CREAM, .85)
t = math.radians(126)
tip = lambda r, s: (CX + r * math.cos(t) + s * math.sin(t), CZ + r * math.sin(t) - s * math.cos(t))
f.lay(f.mask(lambda d, p: d.polygon([p(*tip(1.38, -.02)), p(*tip(1.74, -.02)), p(*tip(1.56, .26))], 255)), CREAM, .85)
f.box(CX - 1.04, -5.46, CX + 1.04, -4.96, CREAM, r=.05).under(f.area(CX - 1.04, -5.46, CX + 1.04, -4.96, .05), .05, .3)
f.text(CX, -5.21, 'No.7 별완구', 'Galmuri11-Bold', 1, INK)
f.scratches(16, PALE, (.1, .5), .5, f.area(OX - 1.6, LOW, 3.2, -4.2))
f.worn(f.area(-9, LOW, 9, LOW + .30), PALE, .45, 1.2)
f.lay(f.area(-9, LOW, 9, LOW + .10), (120, 34, 30), .5)
# the same three in English, each on a sheet of its own over these
e = Paint(2.84, 1.96, CM, PAPER, seed=4, at=(sx, sz))
e.lay(e.area(sx - 1.42, sz + .55, sx + 1.42, sz + .98), (233, 208, 150), .35)
e.box(sx - 1.34, sz - .90, sx + 1.34, sz - .52, BLUE, r=.03).text(sx, sz - .71, 'A TOY INSIDE!', 'Galmuri11-Bold', 1, (244, 236, 212))
e.text(sx, sz + .24, 'TOYS', 'Galmuri11-Bold', 3, (196, 44, 40))
for a in (-1, 1):
    e.lay(e.area(sx + a * 1.40 - .20, sz + .84, sx + a * 1.40 + .20, sz + 1.06), (222, 210, 170), .55)
ep = Paint(2.24, .52, CM, BLUE, seed=4, at=(CX, -1.62)).text(CX, -1.62, '100 WON', 'Galmuri11-Bold', 1, (246, 238, 214))
en = Paint(2.08, .50, CM, CREAM, seed=4, at=(CX, -5.21)).text(CX, -5.21, 'No.7 STAR', 'Galmuri11-Bold', 1, INK)

# the other three sides, one long sheet: right, back, left
SIDE, BACK, ARC = D - 2 * RC, W - 2 * RC, math.pi * RC / 2
LONG = 2 * SIDE + BACK + 4 * ARC
left = LONG / 2 - ARC - SIDE / 2                        # middle of the left side in it
g = Paint(LONG, FH, 13.4, RED, seed=5, at=(0, (HIGH + LOW) / 2)).grain(.03, .05)
g.worn(g.area(-9, LOW, 9, LOW + .5), PALE, .3)
# a sticker out of one of the capsules, and the shop's own strip of tape on the back
g.disc(left - .5, -2.9, 1.16, (240, 232, 206)).disc(left - .5, -2.9, 1.0, (52, 96, 160))
g.lay(g.mask(lambda d, p: d.polygon([p(left - .5 + (.78 if k % 2 else .33) * math.sin(k * math.pi / 5 + math.pi), -2.9 - (.78 if k % 2 else .33) * math.cos(k * math.pi / 5 + math.pi) * -1) for k in range(10)], 255)), (248, 204, 72))
g.box(-1.6, -2.7, 1.5, -1.7, (226, 206, 146)).text(0, -2.2, '별문방구', 'NanumPen', 1.3, (52, 58, 110))
# behind there is a door of sheet too, with its screws and slots for the air
bx, bz = BACK / 2 - .10, LOW + .34
seam = g.area(-bx, bz, bx, -1.15, .14) - g.area(-bx + .075, bz + .075, bx - .075, -1.15 - .075, .10)
g.lay(np.clip(seam, 0, 1), (92, 26, 24), .8)
for x in (-1, 1):
    for z in (bz + .30, -1.45):
        g.disc(x * (bx - .30), z, .13, (96, 30, 28)).disc(x * (bx - .30), z, .095, STEEL)
for k in range(3):
    g.box(-1.3, -4.75 + .34 * k, 1.3, -4.61 + .34 * k, (62, 20, 20), r=.06)
h = Paint(W, D, 13, RED, seed=7).grain(.03, .05)
h.worn(h.rim(.4), PALE, .45)
# what there is to win, a printed card behind the capsules
c = Paint(5.8, 4.6, 18, (240, 204, 92), seed=9, at=(0, 2.1)).grain(.012, .02)
c.box(-2.8, 2.30, 2.8, 3.10, (198, 58, 48)).text(0, 2.70, '? ? ? ? ?', 'Galmuri11-Bold', 1, (246, 236, 206))
for i, x in enumerate((-2.2, -.75, .75, 2.2)):
    c.disc(x, 3.74, .50, (246, 238, 212)).disc(x, 3.74, .30, CAPS[(i * 2 + 1) % 6]).disc(x - .08, 3.82, .12, (246, 238, 212))
# what the back of the card and the underside show: the stamp of who printed it, and the plate of the machine
cb = Paint(2.2, 2.2, 11, (150, 138, 126), seed=19)
cb.disc(0, 0, 1.06, (112, 56, 62), .8).disc(0, 0, .93, (150, 138, 126), .95).text(0, 0, '별', 'Galmuri11-Bold', 1, (112, 56, 62))
u = Paint(4.8, 1.7, 14, PAPER, seed=17).grain(.03, .05)
u.box(-2.4, .02, 2.4, .85, (190, 48, 40)).text(0, .42, 'CAPSULE No.7', 'Galmuri9', 1, (246, 236, 206)).text(0, -.42, 'KOREA', 'Galmuri9', 1, INK)
# the slip out of a capsule: outside, inside
b = Paint(1.24, 1.5, 48, (236, 224, 190), seed=11).grain(.012, .018)
b.box(-.56, -.69, .56, .69, (208, 74, 60), r=.05).box(-.50, -.63, .50, .63, (236, 224, 190), r=.04)
def notes(x, y, k):
    """Two quavers under one bar: what is on the slip in any language"""
    q = lambda a, c: (x + k * a, y + k * c)

    def draw(d, p):
        for a in (-.17, .15):
            (l, t), (r, u) = p(*q(a - .085, -.12)), p(*q(a + .085, -.25))
            d.ellipse([min(l, r), min(t, u), max(l, r), max(t, u)], fill=255)
            d.line([p(*q(a + .068, -.18)), p(*q(a + .068, .17 + .04 * (a > 0)))], 255, round(.040 * d.k))
        d.polygon([p(*q(-.12, .21)), p(*q(.238, .25)), p(*q(.238, .15)), p(*q(-.12, .11))], 255)
    return b.mask(draw)


# folded, the lower half is seen upside down
b.lay(notes(0, .345, 1.), (208, 74, 60)).lay(notes(0, -.345, -1.), (208, 74, 60))
i_ = Paint(1.24, 1.5, 40, (242, 233, 210), seed=12).grain(.012, .018)
i_.line([(-.60, -.70), (.60, -.70)], .02, (170, 150, 120), .6)
# the slide: light comes in below only
ramp = Paint(2.5, 2.4, 14, (150, 138, 126), seed=15).grain(.03, .05).scratches(8, (190, 180, 168), (.2, .8), .35)
ramp.a *= np.clip(1.06 - .46 * (ramp.y + 1.2), .16, 1.)[..., None]
shell = Paint(4.8, 1.2, 25, (238, 238, 238), seed=14).grain(.02, .03)
shell.line([(-3, .50), (3, .50)], .05, (196, 196, 196), .7).pressed(0, .16, '별완구', 'Galmuri9', 1, k=.22).pressed(-1.7, .16, 'PP', 'Galmuri9', 1, k=.22).pressed(1.7, .16, 'KOREA', 'Galmuri9', 1, k=.22)
bowl = Paint(.2, 1., 32, (250, 250, 250), seed=18)
bowl.a *= np.clip(.60 + .42 * (bowl.y + .5), 0, 1.)[..., None]
# a quarter of the rim that one twists: ribs for the fingers
rim = Paint(1.32, .20, 48, (206, 208, 202), seed=16)
for x in np.arange(9) * .1467 - .5867:
    rim.lay(rim.area(x - .035, -.075, x + .035, .062, .02), (164, 168, 166), .85).lay(rim.area(x - .055, -.075, x - .035, .062), (236, 238, 234), .8)
steel = Paint(3.0, 3.0, 24, (166, 170, 178), seed=13).brushed(.07).scratches(9, (208, 212, 218), (.1, .5), .4)
s = toy.skins((512, 256), FRONT=f, AROUND=g, TOP=h, CARD=c, CARD_BACK=cb, UNDER=u, SLIP=b, INSIDE=i_, SHELL=shell, STEEL=steel, RIBS=rim, BOWL=bowl, SIGN_EN=e, PRICE_EN=ep, NAME_EN=en, RED=RED, RIM=PALE, CREAM=CREAM, BLACK=BLACK, DARK=(74, 26, 26),
              PIT=(38, 30, 32), HOLE=(116, 112, 116), RAMP=ramp, MILK=(226, 226, 216), HAZE=(206, 214, 208), SEAM=(204, 206, 200), ALU=(176, 180, 186), BRASS=(204, 172, 92), WHITE=(250, 250, 250), PALEST=(236, 236, 236),
              FLOOR=(150, 148, 142), YELLOW=(240, 190, 60), ROSE=(222, 74, 90), BLUE=(72, 150, 214), SKY=(92, 128, 158), NAVY=(58, 86, 168), TYRE=(46, 46, 52),
              **{f'C{i}': v for i, v in enumerate(CAPS)}, **{f'L{i}': tuple(int(.30 * a + .70 * b) for a, b in zip(v, (232, 232, 222))) for i, v in enumerate(CAPS)})
flat = lambda k: (lambda *_: k.flat)


def lean(p, n, z0, z1, bevel, front, back, side, holes=(), puff=0., **a):
    """`solid` with a bevel of one step, for what is seen small. Without `back` it stands on something with its whole foot."""
    q = pushed(p, n, bevel)
    m = plate(q, z1, 1, front, holes, 9, puff, **a)
    if back:
        m += plate(q[::-1] * (-1, 1), -z0, 1, lambda x, y: back(-x, y), [h[::-1] * (-1, 1) for h in holes], 9, **a).at(R('y', 180))
    foot = bevel if back else 0
    for u, v, za, zb, na, nb in ((q, p, z0, z0 + foot, -1.4, -.4), (p, p, z0 + foot, z1 - bevel, -.1, .1), (p, q, z1 - bevel, z1, .4, 1.4)):
        if zb - za > 1e-6:
            m += wall(u, n, za, zb, side, n0=na, n1=nb, q=v, **a)
    return m


def slab(w, d, r, z0, z1, k, bevel=.07, gloss=.6, top=None, make=lean, corner=2, plain=False, below=None, **a):
    """`plain`: a sharp edge below, where nobody looks. `below`: the hole there, if another one than above"""
    p, n = rounded(w, d, r, corner)
    m = make(p, n, z0, z1, bevel, top or flat(k), None if plain else flat(k), flat(k), gloss=gloss, **a)
    if plain:
        m += plate(p[::-1] * (-1, 1), -z0, 1, flat(k), [h[::-1] * (-1, 1) for h in ([below] if below is not None else a.get('holes', ()))], 9, gloss=gloss).at(R('y', 180))
    return m


def round_(m):
    """The end of a ball looks straight out, else its light comes together there as on a cone."""
    at = np.hypot(m.t[..., 0], m.t[..., 1]) < 1e-6
    m.t[at, 3:6] = np.where(m.t[at, 5:6] < 0, -1, 1) * np.array((0, 0, 1))
    return m


def sleeve(p, z0, z1, k, gloss=.4):
    """The wall of an opening"""
    return wall(p, outward(p), z0, z1, flat(k), inward=True, gloss=gloss)


# ---- The machine
def rect(w, d):
    return np.array([(-w / 2, -d / 2), (w / 2, -d / 2), (w / 2, d / 2), (-w / 2, d / 2)])


def cabinet():
    p, n = rounded(W, D, RC, 3)
    k = len(p)
    first = 12                                          # the front lies between the corners 11 and 12
    p, n = np.roll(p, -first, 0), np.roll(n, -first, 0)
    way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    m = wall(p, n, LOW, HIGH, lambda i, t: s.AROUND(way[min(i, k - 1)] - LONG / 2, LOW + (HIGH - LOW) * t), close=False, gloss=.75)
    hole = rounded(OW, OH, .16, 3, OX, OZ)[0]
    edge = np.array([(-FW / 2, LOW), (FW / 2, LOW), (FW / 2, HIGH), (-FW / 2, HIGH)])
    m += plate(edge, 0, 1, s.FRONT, [hole], step=9, gloss=.75).at(T(0, -D / 2) @ FRONT)
    # the way the capsules come: two walls, a floor, a ceiling and the slide at its end
    deep, at = 2.5, T(0, -D / 2) @ FRONT
    m += sleeve(hole, -.25, 0, s.DARK).at(at)
    x0, x1, z0, z1 = OX - OW / 2 - .02, OX + OW / 2 + .02, OZ - OH / 2 - .02, OZ + OH / 2 + .02
    big = np.array([(x0, z0), (x1, z0), (x1, z1), (x0, z1)])
    m += plate(big[::-1] * (-1, 1), .25, 1, flat(s.DARK), [hole[::-1] * (-1, 1)], step=9, gloss=.2).at(at @ R('y', 180))
    y0, y1 = -D / 2 + .25, -D / 2 + deep
    q = lambda *c: Mesh().face(c, [s.RAMP.part(.5, .04)] * len(c), gloss=.35)
    d = lambda *c: Mesh().face(c, [s.DARK.flat] * len(c), gloss=.2)
    slide = [(x0, y0 + .9, z0), (x1, y0 + .9, z0), (x1, y1, z1), (x0, y1, z1)]
    m += q((x0, y0, z0), (x1, y0, z0), (x1, y0 + .9, z0), (x0, y0 + .9, z0))
    m += Mesh().face(slide, [s.RAMP.part(*v) for v in ((.02, .02), (.98, .02), (.98, .98), (.02, .98))], gloss=.3)
    m += d((x0, y1, z1), (x1, y1, z1), (x1, y0, z1), (x0, y0, z1))
    m += d((x0, y0, z1), (x0, y0, z0), (x0, y0 + .9, z0), (x0, y1, z1)) + d((x1, y1, z1), (x1, y0 + .9, z0), (x1, y0, z0), (x1, y0, z1))
    return m


def underside():
    """Its plate, four feet of felt and the screws that hold them: seen only when somebody turns it over"""
    m = Mesh()
    below = T(0, 0, MAT) @ R('y', 180)
    m += plate(rect(4.8, 1.7), .012, 1, s.UNDER, step=9, gloss=.3).at(below @ R('z', 180))
    for x in (-1, 1):
        for y in (-1, 1):
            m += plate(circle(.46, 10, 3.05 * x, 2.45 * y), .012, 1, flat(s.SEAM), step=9, gloss=.05).at(below)
            m += plate(circle(.15, 6, 3.05 * x, 2.45 * y), .02, 1, flat(s.STEEL), step=9, gloss=.9).at(below)
    return m


def machine():
    m = cabinet()
    m += slab(7.56, 6.36, .30, MAT, LOW + .02, s.BLACK, .06, .4, plain=True)
    well = circle(2.36, 20)
    m += slab(7.44, 6.24, .32, HIGH - .02, FLOOR, s.CREAM, .09, .45, holes=[well], plain=True, below=rect(6.8, 5.6))
    m += wall(well, unit(well), FLOOR - .55, FLOOR, flat(s.PIT), inward=True, gloss=.2)
    # posts of folded sheet, and the collar that the lid lies on
    for x in (-1, 1):
        for y in (-1, 1):
            m += wall(*rounded(.17, .17, 0, 1), FLOOR, ROOF, flat(s.ALU), gloss=.9).at(T(3.24 * x, 2.64 * y))
    gap = rounded(5.7, 4.5, .3, 2)[0]
    m += slab(6.96, 5.76, .30, ROOF - .20, ROOF, s.CREAM, .06, .45, holes=[gap], plain=True) + sleeve(gap, ROOF - .20, ROOF, s.CREAM)
    # the card, bent a little in its groove
    m += box(5.8, .05, 4.6, s.CARD.flat, gloss=.1).at(T(0, 2.585, 2.1))
    m += plate(rounded(5.8, 4.6, .02, 1)[0], 0, 1, lambda x, y: s.CARD(x, y + 2.1), step=9, gloss=.12).at(T(0, 2.555, 2.1) @ FRONT)
    behind = T(0, 2.612, 2.1) @ R('z', 180) @ FRONT
    m += plate(rect(5.8, 4.6), 0, 1, lambda x, y: s.CARD_BACK.part(.03, .97), step=9, gloss=.05).at(behind) + plate(rect(2.2, 2.2), .008, 1, s.CARD_BACK, step=9, gloss=.05).at(behind)
    # the frame of the way out and the sill below it
    p, n = rounded(OW + .44, OH + .40, .24, 2)
    hole = rounded(OW, OH, .16, 3)[0]
    m += (lean(p, n, -.02, .10, .045, flat(s.CREAM), flat(s.CREAM), flat(s.CREAM), holes=[hole], gloss=.45) + sleeve(hole, -.02, .10, s.CREAM)).at(T(OX, -D / 2, OZ) @ FRONT)
    m += slab(OW + .30, .52, .10, -.07, .07, s.CREAM, .04, .45, corner=1).at(T(OX, -D / 2 - .24, OZ - OH / 2 - .13))
    # the lock
    m += turned([(.21, 0), (.20, .07), (.15, .09), (.14, .07), (0, .07)], 10, flat(s.ALU), hard=(1, 3), gloss=1.).at(T(LX, -D / 2, LZ) @ FRONT)
    m += box(.05, .17, .02, s.PIT.flat, gloss=.1).at(T(LX, -D / 2 - .071, LZ) @ FRONT @ R('z', 24))
    return m


def print_en():
    m = Mesh()
    for k, x, y, w, h in ((s.SIGN_EN, sx, sz, 2.84, 1.96), (s.PRICE_EN, CX, -1.62, 2.26, .54), (s.NAME_EN, CX, -5.21, 2.10, .52)):
        p = rounded(w, h, .05, 1)[0]
        m += (plate(p, .014, 1, lambda a, b: k(a + x, b + y), step=9, gloss=.35) + wall(p, outward(p), 0, .014, lambda *_: k(x - w / 2, y), gloss=.2)).at(T(x, 0, y) @ FRONT)
    return m.at(T(0, -D / 2))


def lid():
    """It turns about its back edge: y 0 there, z 0 where it lies"""
    m = slab(7.24, 6.04, .36, 0, .74, s.RED, .20, .8, s.TOP, solid, puff=.25, step=9)
    m += slab(2.1, 1.6, .24, .70, 1.02, s.RED, .09, .8, corner=1, plain=True) + turned([(.30, 1.0), (.30, 1.10), (.25, 1.15), (0, 1.15)], 8, flat(s.STEEL), hard=(2,), gloss=1.)
    m += box(.10, .34, .03, s.PIT.flat, gloss=.1).at(T(0, 0, 1.155))
    return m.at(T(0, -2.95, 0))


def rotor():
    a = (np.arange(20) + .5) * 2 * math.pi / 20
    p = np.stack([np.cos(a), np.sin(a)], 1) * np.where(np.arange(20) % 4 < 2, 1.50, 2.28)[:, None]
    m = plate(p, 0, 1, flat(s.FLOOR), step=9, gloss=.5) + wall(p, outward(p), -.12, 0, flat(s.FLOOR), gloss=.5) + plate(p[::-1] * (-1, 1), .12, 1, flat(s.PIT), step=9).at(R('y', 180))
    return m + turned([(.46, 0), (.40, .20), (0, .26)], 8, flat(s.ALU), gloss=.9)


body = machine()
pit = turned([(0, FLOOR - .55), (2.36, FLOOR - .55)], 20, flat(s.PIT)).at(T(0, 0, 0))
pit = Mesh(pit.t[:, ::-1] * np.r_[1, 1, 1, -1, -1, -1, np.ones(6)]) if pit.t[0, 0, 5] < 0 else pit
body += pit


# ---- The mechanism: flat it lies before one, FRONT puts it on the cabinet
def arc(r, a0, a1, k):
    a = np.radians(np.linspace(a0, a1, k))
    return np.stack([r * np.cos(a), r * np.sin(a)], 1)


COIN, NOTCH = .80, 31                                   # where the coin lies, half the angle of the gap in which it is seen
steel_ = lambda x, y: s.STEEL(x, y)
cover = turned([(1.40, -.02), (1.36, .10), (1.20, .11), (1.20, .02)], 20, lambda i, t, x, y: s.STEEL(x, y), hard=(1, 2), gloss=1.)
q = np.concatenate([arc(1.22, 90 + NOTCH, 450 - NOTCH, 16), arc(.40, 450 - NOTCH, 90 + NOTCH, 6)])
cover += lean(q, outward(q), .05, .25, .03, steel_, None, flat(s.STEEL), gloss=1.)
for a in (45, 135, 225, 315):
    x, y = 1.27 * math.cos(math.radians(a)), 1.27 * math.sin(math.radians(a))
    cover += turned([(.075, .10), (0, .16)], 5, flat(s.ALU), gloss=1.).at(T(x, y))
disc = turned([(1.205, 0), (1.205, .05), (0, .05)], 16, flat(s.TYRE), hard=(1,), gloss=.5)
bow = [(0, -.23), (.62, -.25), (1.20, -.31), (1.36, -.20), (1.40, 0), (1.36, .20), (1.20, .31), (.62, .25)]
bow = np.array(bow + [(-x, -y) for x, y in bow])
crank = disc + turned([(.42, .05), (.52, .34), (.52, .40), (0, .40)], 10, flat(s.STEEL), hard=(1, 2), gloss=1.)
crank += lean(bow, outward(bow), .36, .66, .09, steel_, None, flat(s.STEEL), puff=.35, gloss=1.)
crank += plate(bow[::-1] * (-1, 1), -.36, 1, flat(s.STEEL), step=9, gloss=1.).at(R('y', 180))
crank += turned([(.20, .65), (.18, .71), (0, .74)], 8, flat(s.ALU), gloss=1.)
coin = turned([(0, 0), (.38, 0), (.38, .06), (.32, .045), (0, .045)], 10, lambda i, t, x, y: s.BRASS.flat, hard=(1, 2, 3), gloss=1.)
coin += plate(np.array([(.14 * (1 if j % 2 else .5) * math.sin(j * math.pi / 5), -.14 * 1.4 * (1 if j % 2 else .5) * math.cos(j * math.pi / 5)) for j in range(10)]), .052, 1, flat(s.ALU), step=9, gloss=1.)

# more of them on the mat
pile = turned([(.36, 0), (.38, .05), (.355, .062), (.385, .11), (.36, .124), (.38, .18), (0, .175)], 8, lambda i, t, x, y: s.BRASS.flat, hard=(1, 2, 3, 4, 5), gloss=1.)

# the flap: a rod, a clear leaf with a thick lower edge
OPEN = OH - .07
flap = turned([(0, -1.14), (.05, -1.14), (.05, 1.14), (0, 1.14)], 5, flat(s.ALU), hard=(1, 2), gloss=.8).at(R('y', 90))
flap += slab(1.0, .15, .05, -.10, .10, s.CREAM, .03, .5, corner=1).at(T(0, -.02, -OPEN + .10))
leaf = box(OW - .10, .05, OPEN, (.5, .5), gloss=1.).at(T(0, 0, -OPEN / 2))


# ---- Capsules: small ones in the machine, one of each colour; the one in the hand in its parts
def small(k, l):
    up = lambda i, t, x, y: (k if i < 2 else l).flat
    a = lambda r, d: (r * math.cos(math.radians(d)), r * math.sin(math.radians(d)))
    return round_(turned([(0, -R_), a(R_, -44), a(R_ + .02, 2), a(R_, 46), (0, R_)], 10, up, hard=(2,), gloss=.55))


def polar(r, d):
    return r * math.cos(math.radians(d)), r * math.sin(math.radians(d))


SIDES = 28


def passing():
    """One that is on its way between the machine and the hand: rounder than those in there, and with its rim"""
    low = round_(turned([(0, -R_), *(polar(R_, d) for d in (-62, -32, -5)), (0, -.07)], 15, flat(s.WHITE), hard=(3,), gloss=.55))
    rim = turned([(.76, -.105), (.845, -.075), (.845, .055), polar(R_, 6)], 15, flat(s.SEAM), hard=(1, 2), gloss=.45)
    up = rim + turned([(0, -.105), (.76, -.105)], 15, flat(s.SEAM)) + round_(turned([polar(R_, 6), polar(R_, 34), polar(R_, 62), (0, R_)], 15, flat(s.HAZE), gloss=.8))
    return low, up


def cup():
    high = [(0, -R_), *(polar(R_, d) for d in (-72, -53, -34, -16)), polar(R_, -3), (.745, -.04), polar(.745, -33), polar(.745, -64), (0, -.745)]
    m = round_(turned(high, SIDES, lambda *_: s.WHITE.flat, hard=(5, 6), gloss=.55))
    # by the place, so that both ends of a band are right; a bowl is darker at its bottom
    for c in m.t:
        far = np.linalg.norm(c[:, :3], axis=1)
        if far.min() > .79:
            u = ((np.arctan2(c[:, 1], c[:, 0]) + math.pi / 2) / math.tau + .5) % 1.
            u = np.where((u < .5) & (u.max() - u.min() > .5), 1., u)     # the seam of the picture
            c[:, 6:8] = [s.SHELL.part(np.clip(a, .01, .99), np.clip((z + R_) / R_, .02, .98)) for a, z in zip(u, c[:, 2])]
        elif far.max() < .79:
            c[:, 6:8] = [s.BOWL.part(.5, np.clip(-z / .745, .03, .97)) for z in c[:, 2]]
            c[:, 11] *= .3
    for x in (-.17, .17):                               # so that nobody chokes on it
        m += turned([(0, 0), (.045, 0)], 8, flat(s.HOLE), gloss=0.).at(R('y', -math.degrees(math.asin(x / R_))) @ T(0, 0, -.7935))
    return m


def band():
    """The rim of the clear half that goes over the other: ribs, and a tongue that shows how far it is turned"""
    m, n = Mesh(), SIDES
    a = np.arange(n + 1) * 2 * math.pi / n
    c, d = np.cos(a), np.sin(a)
    # inside, below, ribs, above
    prof = [(.775, .085), (.80, -.105), (.845, -.075), (.845, .055), (.775, .085)]
    for k, ((r, z), (q, w), (n0, n1), out) in enumerate(zip(prof, prof[1:], ((0, 0), (-2, -.5), (-.1, .1), (.6, 2)), (-1, 1, 1, 1))):
        for i in range(n):
            j = i + 1
            uv = [s.SEAM.flat] * 4
            if k == 2:
                lo, hi = i % 7 / 7, i % 7 / 7 + 1 / 7
                uv = [s.RIBS.part(lo, .04), s.RIBS.part(hi, .04), s.RIBS.part(hi, .96), s.RIBS.part(lo, .96)]
            m.face([(r * c[i], r * d[i], z), (r * c[j], r * d[j], z), (q * c[j], q * d[j], w), (q * c[i], q * d[i], w)], uv,
                   [(out * c[e], out * d[e], v) for e, v in ((i, n0), (j, n0), (j, n1), (i, n1))], gloss=.45)
    for a in (-112, 68):
        m += lean(*rounded(.26, .15, .06, 1), -.035, .055, .03, flat(s.SEAM), None, flat(s.SEAM), gloss=.5).at(R('z', a + 90) @ T(0, -.845, -.01) @ FRONT)
    return m


def dome():
    m = round_(turned([polar(R_, d) for d in (4, 20, 37, 54, 72)] + [(0, R_)], SIDES, lambda *_: (.5, .5), gloss=1.))
    i = round_(turned([polar(.76, d) for d in (4, 30, 60)] + [(0, .76)], 14, lambda *_: (.5, .5), gloss=.1))
    i.t = i.t[:, ::-1].copy()
    i.t[..., 3:6] *= -1
    return i + m


# ---- What is inside: a slip folded once with a song on it, and a trinket
SW, SH, PW, HEAD = 1.24, 1.50, 1.12, .69                # the slip; the cover on it, and where its upper edge is


def half_slip(up):
    y0, y1 = (0, SH / 2) if up else (-SH / 2, 0)
    m = Mesh()
    c = [(-SW / 2, y0), (SW / 2, y0), (SW / 2, y1), (-SW / 2, y1)]
    m.face([(*q, .008) for q in c], [s.INSIDE(*q) for q in c], gloss=.1)
    m.face([(*q, -.008) for q in c[::-1]], [s.SLIP(-q[0], q[1]) for q in c[::-1]], gloss=.1)
    p = np.array(c)
    return m + wall(p, outward(p), -.008, .008, flat(s.INSIDE), gloss=.1)


def picture(up, uv):
    y0, y1 = (0, HEAD) if up else (HEAD - PW, 0)
    c = [(-PW / 2, y0), (PW / 2, y0), (PW / 2, y1), (-PW / 2, y1)]
    return Mesh().face([(*q, .014) for q in c], [uv(q[0] / PW + .5, (q[1] - HEAD + PW) / PW) for q in c], gloss=.3)


def marble():
    """Three vanes of coloured glass, twisted, as one body: the clear ball around it is `MARBLE`"""
    m, n, rows = Mesh(), 12, 8

    def at(i, t):
        w = .31 * math.sin(math.pi * (.06 + .88 * t)) ** .8
        r, a = w * (.64 + .36 * math.cos(3 * math.tau * i / n)), math.tau * i / n + 1.9 * t
        return np.array((r * math.cos(a), r * math.sin(a), (t - .5) * .70))

    def out(i, t):
        return unit(np.cross(at(i + .3, t) - at(i - .3, t), at(i, t + .04) - at(i, t - .04)))
    for j in range(rows):
        t0, t1 = j / rows, (j + 1) / rows
        for i in range(n):
            col = (s.YELLOW, s.ROSE, s.MILK)[(i + 2) % n // 4]
            m.face([at(i, t0), at(i + 1, t0), at(i + 1, t1), at(i, t1)], [col.flat] * 4, [out(i, t0), out(i + 1, t0), out(i + 1, t1), out(i, t1)], gloss=.5)
    for t, z in ((0, -1), (1, 1)):
        m.face([at(i, t) for i in range(n)][::z], [s.ROSE.flat] * n, (0, 0, z))
    return m


def ring():
    a = np.arange(20) * 2 * math.pi / 20
    from form import tube
    m = tube([(.33 * math.cos(t), 0, .33 * math.sin(t)) for t in a], .05, 6, flat(s.BRASS), closed=True, gloss=1.)
    m += turned([(.0, .33), (.13, .34), (.20, .44), (.17, .50), (0, .50)], 10, flat(s.BRASS), gloss=1.)
    return m + turned([(.155, .49), (.185, .56), (.12, .66), (0, .68)], 8, flat(s.ROSE), hard=(1, 2, 3), gloss=1.)


def car():
    side = np.array([(-.52, -.12), (.52, -.12), (.54, .06), (.32, .10), (-.54, .12)])
    m = lean(side, outward(side), -.24, .24, .04, flat(s.BLUE), flat(s.BLUE), flat(s.BLUE), gloss=.8).at(FRONT)
    cab = np.array([(-.36, .09), (.24, .09), (.12, .29), (-.28, .30)])
    m += lean(cab, outward(cab), -.19, .19, .03, flat(s.SKY), flat(s.SKY), flat(s.SKY), gloss=1.).at(FRONT)
    m += box(.40, .38, .035, s.BLUE.flat, gloss=.8).at(T(-.08, 0, .305))
    for y in (-.14, .14):
        m += box(.02, .12, .07, s.YELLOW.flat, gloss=.6).at(T(.535, y, .0))
    for x in (-.31, .31):
        for e in (-1, 1):
            m += turned([(0, 0), (.13, 0), (.13, .07), (.075, .075), (.07, .09), (0, .09)], 10, lambda i, t, x, y: (s.TYRE if i < 3 else s.MILK).flat, hard=(1, 2, 3), gloss=.3).at(T(x, e * .20, -.13) @ R('x', -90 * e))
    return m


def stone(near=True):
    """One of five: a drop of plastic with six soft sides and a flat face above and below. Not `near`: as it is seen in the chute"""
    m, n = Mesh(), 18 if near else 12
    side = [(.100, .153), (.160, .118), (.196, .048)] if near else [(.112, .150), (.195, .052)]
    prof = [(0, -.156), *((r, -z) for r, z in side), *side[::-1], (0, .156)]
    lobe = lambda j: 1 + .045 * math.cos(6 * 2 * math.pi * j / n + math.pi) * -1
    at = lambda k, j: np.array((prof[k][0] * lobe(j) * math.cos(j * math.tau / n), prof[k][0] * lobe(j) * math.sin(j * math.tau / n), prof[k][1]))

    def out(k, j):
        if not prof[k][0]:
            return np.array((0, 0, math.copysign(1., prof[k][1])))
        return unit(np.cross(at(k, j + 1) - at(k, j - 1), at(k + 1, j) - at(k - 1, j)))
    for k in range(len(prof) - 1):
        for j in range(n):
            q = [(k, j), (k, j + 1), (k + 1, j + 1), (k + 1, j)]
            q = [v for i, v in enumerate(q) if not (prof[v[0]][0] == 0 and i in (1, 3))]
            m.face([at(*v) for v in q], [s.PALEST.flat] * len(q), [out(*v) for v in q], gloss=.75)
    return m


def top():
    col = lambda i, t, x, y: (s.ALU, s.ALU, s.NAVY, s.NAVY, s.YELLOW, s.NAVY, s.ROSE, s.ROSE, s.MILK, s.MILK)[i].flat
    return turned([(0, -.46), (.045, -.40), (.05, -.34), (.34, -.12), (.46, .02), (.46, .10), (.36, .16), (.07, .20), (.055, .46), (.04, .50), (0, .50)], 14, col, hard=(3, 4, 5, 6, 7), gloss=.7)


# ---- Parts
body, crank, coin, over, wheel = weld(body), weld(crank), weld(coin), weld(lid()), weld(rotor())
hang = T(OX, -D / 2 - .14, OZ + OH / 2 - .01)
on = T(CX, -D / 2, CZ) @ FRONT
glass = Mesh(wall(*rounded(6.52, 5.32, .08, 1), FLOOR, ROOF - .20, lambda *_: (.5, .5), gloss=1.).t)
shut = [glass, over.at(T(0, 2.95, ROOF)), wheel.at(T(0, 0, FLOOR - .02))]
toy.whole(body, *shut, cover.at(on), crank.at(on), flap.at(hang))
for m in (coin, flap, over, wheel, small(s.C0, s.L0), car(), stone(), stone(False), top(), ring(), band(), *passing()):
    toy.whole(m)
toy.whole(cup(), band(), turned([(.76, .05), (.82, .05), (0, .5)], 22, flat(s.MILK)))
def painted(c):
    out = np.maximum(np.abs(c[:, 0]) / (W / 2), np.abs(c[:, 1]) / (D / 2))
    return ~((out > .985) & (out < 1.002) & (c[:, 2] > LOW - .01) & (c[:, 2] < HIGH + .01))



toy.part('BODY', body, near=[over.at(T(0, 2.95, ROOF)), cover.at(on)], only=painted)
toy.part('BELOW', underside(), painted=True)
toy.part('LID', over, only=lambda c: c[:, 2] < .73)
toy.part('ROTOR', wheel, reach=.6)
toy.part('COVER', cover, near=[crank], reach=.5)
toy.part('CRANK', crank, near=[cover], reach=.5)
toy.part('COIN', coin, painted=True)
toy.part('PILE', pile, reach=.3)
toy.part('PRINT_EN', print_en(), painted=True)
toy.part('FLAP', flap, painted=True)
for i in range(6):
    toy.part(f'BALL{i}', small(getattr(s, f'C{i}'), getattr(s, f'L{i}')), painted=True)
for name, m in zip(('FARCUP', 'FARTOP'), passing()):
    toy.part(name, m, painted=True)
toy.part('CUP', weld(cup()), reach=1., deep=.7)
toy.part('BAND', band(), painted=True)
toy.part('SLIP_UP', half_slip(True), painted=True)
toy.part('SLIP_LOW', half_slip(False), painted=True)
for name, uv in (('PIC', lambda u, v: (u, v)), ('BLANK', lambda u, v: s.WHITE.flat)):
    toy.part(name + '_UP', picture(True, uv), painted=True)
    toy.part(name + '_LOW', picture(False, uv), painted=True)
toy.part('LEAVES', marble(), painted=True)
for name, m in (('RING', ring()), ('CAR', car()), ('STONE', stone()), ('FARSTONE', stone(False)), ('TOP', top())):
    toy.part(name, m, reach=.5)
toy.glass('GLASS', glass)
toy.glass('LEAF', leaf)
toy.glass('DOME', dome())
toy.glass('MARBLE', ball(.42, 16, 8, lambda *_: (.5, .5), gloss=1.))
toy.picture('CLEAR', np.full((8, 8, 4), (.86, .92, .92, .06)), 'la4')
toy.picture('MILKY', np.full((8, 8, 4), (.96, .96, .96, .46)), 'la4')
toy.picture('SMOKE', np.full((8, 8, 4), (.90, .92, .92, .20)), 'la4')

# ---- Shadows: the machine thrown on the mat, away from the light; `room::shadow` moves it by .35 of the way itself
L = np.array((-.42, .28))
dots = np.concatenate([rounded(w, d, .3, 2)[0] - L * (z - MAT - .35) / .92 for w, d, z in ((7.5, 6.3, MAT + .4), (7.2, 6.0, ROOF + .7))])
SHADED = (dots.min(0) + dots.max(0)) / 2                 # its middle: SHADED in crates/view/src/toy/capsule.rs
print('  SHADED:', SHADED.round(2))
toy.shadow('SHADE', dots[ConvexHull(dots).vertices] - SHADED)
toy.shadow('ROUND', circle(R_, 20), room=.26, k=18, soft=(.115, .045))
toy.shadow('SQUARE', rounded(SW, SH, .02, 1)[0], room=.22, k=18, soft=(.09, .035))
toy.save()
print('  ', dict(toy.count))
