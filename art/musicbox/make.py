# SPDX-License-Identifier: MIT
"""Makes assets/musicbox.ftg:   bash tools/newtoy.sh musicbox
A wooden box with the common movement of 18 notes, crank and key on top. The movement (40 x 50 mm in life) is drawn 1.4 times as large
as life, so that a pen finds one tooth. Centimetres; x right, y away from the hand, z up; the origin in the middle of the upper side,
where the rules have theirs (crates/toys/src/musicbox.rs)."""
import math
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, box, circle, outward, plate, pushed, rounded, solid, turned, wall, weld
from stuff import Paint, noise
from toy import Toy

W, D, H, THICK = 10.9, 6.2, 2.85, .36                   # the box, and its upper board
OX, OY0, OY1, PIVOT = 3.05, -2.3, 2.62, 2.60            # the opening, and the hinge of the lid
FLOOR, BED = -2.45, -2.27                               # the lining, and the upper side of the bedplate
AY, AZ, RAD = .85, -1.33, .85                           # the cylinder
CZ, TIP, SLIT = -1.0, -.02, (-1.45, -.95)               # the comb: its upper side, where its teeth end and begin, low and high ones
COMB, TOOTH, POST = -2.7, .3, 4.3                       # as in the rules
GOV = (1.75, 2.16)                                      # the governor
toy = Toy('musicbox')

# 1. Surfaces
WOOD, DARK, STRING, RUB = (146, 80, 46), (74, 40, 26), (214, 176, 116), (196, 142, 94)
BRASS, STEEL, PAPER = (196, 154, 82), (168, 172, 178), (238, 227, 199)


def wood(w, h, cm, colour=WOOD, seed=1, at=(0., 0.)):
    p = Paint(w, h, cm, colour, seed, at)
    return p.brushed(.20, (46, 2.6)).brushed(.13, (60, 1.1)).brushed(.10, (12, .5)).grain(.03, .05)


def string(p, x0, y0, x1, y1, r):
    """A light line between two dark ones, let into the wood"""
    for a, b, c in ((-.075, .075, DARK), (-.035, .035, STRING)):
        p.lay(np.clip(p.area(x0 - b, y0 - b, x1 + b, y1 + b, r) - p.area(x0 - a, y0 - a, x1 + a, y1 + a, r), 0, 1), c, .9)


def pearl(p, m):
    """Mother-of-pearl: its colour changes from flake to flake"""
    a, b = noise(p.w, p.h, 5, 71)[..., None], noise(p.w, p.h, 4, 72)[..., None]
    c = np.array((214., 226., 218.)) + a * np.array((44., -34., 6.)) + b * np.array((-46., 6., 40.))
    p.under(m, .05, .5).lay(m, np.clip(c, 90, 248)).relief(m, .18)


top = wood(W, D, 27, seed=3)
string(top, -W / 2 + .24, -D / 2 + .24, W / 2 - .24, D / 2 - .24, .14)
top.under(1 - top.area(-OX, OY0, OX, OY1), .10, .32)
lx0, ly0, lx1, ly1 = -2.97, -2.25, 2.97, 2.58           # the lid is cut out of the same board
string(top, lx0 + .30, ly0 + .30, lx1 - .30, ly1 - .30, .30)
twig = [(-2.1, -1.35), (-1.5, -.95), (-.85, -.75), (-.2, -.15), (.45, .15), (1.0, .75), (1.75, 1.25)]


def branch(d, p):
    for k, (a, b) in enumerate(zip(twig, twig[1:])):
        d.line([p(*a), p(*b)], 255, int(d.k * (.15 - .017 * k)))
        d.ellipse([v + s * d.k * (.07 - .008 * k) for s in (-1, 1) for v in p(*b)], 255)
    for a, b, c in (((-.85, -.75), (-.3, -1.05), (.5, -1.05)), ((-.2, -.15), (-.55, .5), (-.45, 1.15)), ((.45, .15), (1.15, -.05), (1.75, -.35)), ((-1.5, -.95), (-1.75, -.3), (-1.7, .15))):
        d.line([p(*a), p(*b), p(*c)], 255, int(d.k * .065), 'curve')


pearl(top, top.mask(branch))
for x, y, r, a in ((-.42, 1.2, .56, 10), (.80, -.95, .50, 40), (1.75, -.30, .42, 5), (.98, .92, .50, 60), (-1.72, .28, .44, 25)):
    petals = [(x + .60 * r * math.cos(math.radians(a + 72 * i)), y + .60 * r * math.sin(math.radians(a + 72 * i))) for i in range(5)]
    for q in petals:
        pearl(top, top.round(*q, .43 * r))
    for i in range(5):                                  # threads around a middle of brass
        t = math.radians(a + 36 + 72 * i)
        top.line([(x, y), (x + .5 * r * math.cos(t), y + .5 * r * math.sin(t))], .035, DARK, .8)
    top.disc(x, y, .20 * r, (92, 50, 34)).disc(x, y, .14 * r, (226, 184, 96))
for x, y in ((1.85, 1.35), (.62, -1.35), (-1.62, .72), (2.02, .15), (-.9, .62)):
    pearl(top, top.round(x, y, .13))
edge = np.maximum(top.rim(.16), 1 - np.clip(np.hypot(np.abs(top.x) - W / 2, np.abs(top.y) - D / 2) / .55, 0, 1))
top.worn(edge, RUB, .6)
top.worn(np.clip(1 - np.hypot(top.x / 1.1, (top.y + 2.2) / .30), 0, 1), RUB, .5)      # where the lid is lifted
top.box(-1.75, -2.93, 1.75, -2.47, (66, 38, 26))        # the bed of the card
top.scratches(16, RUB, (.2, 1.1), .32)

inside = wood(5.94, 4.84, 25, (172, 112, 70), seed=11)  # as it is read when the lid stands open
inside.under(inside.area(-2.45, -1.72, 2.45, 1.86, .04), .07, .5).box(-2.45, -1.72, 2.45, 1.86, PAPER, .04)
sheet_ = inside.area(-2.45, -1.72, 2.45, 1.86, .04)
inside.lay(sheet_ * np.clip(1 - np.hypot(inside.x - 2.4, inside.y + 1.7) / 1.5, 0, 1), (206, 180, 128), .6)
for g, w in ((.10, .055), (.19, .03)):
    a = inside.area(-2.45 + g, -1.72 + g, 2.45 - g, 1.86 - g, .1) - inside.area(-2.45 + g + w, -1.72 + g + w, 2.45 - g - w, 1.86 - g - w, .1)
    inside.lay(np.clip(a, 0, 1), (150, 62, 50))
inside.line([(-1.9, -.72), (1.9, -.72)], .035, (170, 128, 96))
inside.text(-1.98, -1.10, '지연이에게', 'NanumPen', 1.55, (46, 62, 128), 'lm').text(2.0, -1.22, "'94. 5. 5", 'NanumPen', 1.05, (46, 62, 128), 'rm')
inside.grain(.012, .018)

p, n = rounded(W, D, .28, 3)
long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.roll(p, -1, 0) - p, axis=1))])
ROUND = long[-1]
around = wood(ROUND, H, 14, seed=5, at=(ROUND / 2, 0))
for z in (-H / 2 + .30, H / 2 - .30):
    around.box(0, z - .07, ROUND, z + .07, DARK, k=.8).box(0, z - .035, ROUND, z + .035, STRING, k=.9)
around.worn(np.clip(1 - (around.y + H / 2) / .25, 0, 1), RUB, .5)

comb = Paint(5.7, 2.1, 28, (122, 126, 136), seed=21, at=(0, -1.03)).brushed(.15, (.6, 7))
for x, word in ((-1.1, 'KOREA'), (1.1, '18 N')):
    comb.text(x, -1.72, word, 'Galmuri9', 1, (48, 52, 62), k=.9)
comb.worn(comb.rim(.05), (186, 190, 196), .5)
bed = Paint(6.2, 4.6, 24, (112, 112, 112), seed=23, at=(0, .1)).brushed(.12).grain(.03, .05)
bed.under(bed.area(-2.46, -1.7, 2.46, 0), .16, .6).box(-2.46, -1.7, 2.46, 0, (34, 34, 38), k=.8)      # below the comb
bed.text(-1.30, 2.05, 'No. 0318', 'Galmuri9', 1, (52, 52, 56), k=.8)
skin = Paint(5.6, 2 * math.pi * RAD, 14, (206, 160, 80), seed=25).brushed(.09, (.4, 9)).grain(.0, .05)
skin.box(-3, -.02, 3, .02, (150, 108, 52)).worn(skin.rim(.12), (232, 200, 130))
cap = Paint(1.8, 1.8, 18, (184, 142, 76), seed=27).grain(.03, .04)
cap.disc(0, 0, .24, (120, 90, 52)).disc(0, 0, .18, STEEL)
for i in range(3):
    t = math.radians(30 + 120 * i)
    cap.disc(.5 * math.cos(t), .5 * math.sin(t), .15, (60, 44, 34))
screw = Paint(.4, .4, 40, (186, 146, 84), seed=29).under(1 - Paint(.4, .4, 40, 0).round(0, 0, .19), .03, .5)
screw.a = screw.a * (1 - .7 * screw.area(-.2, -.028, .2, .028))[..., None]
knob = Paint(.8, .8, 34, (232, 220, 190), seed=31).grain(.012, .03)
knob.disc(0, 0, .105, (90, 78, 62)).disc(0, 0, .085, STEEL)
gold = Paint(1.8, 1., 24, BRASS, seed=33).grain(.03, .05)
gold.worn(gold.rim(.10), (232, 202, 140))
velvet = Paint(4, 4, 12, (146, 34, 52), seed=35).grain(.10, .12)
board = Paint(8.2, 5.26, 26, (204, 162, 88), seed=37, at=(-1.2, -.42)).brushed(.05, (.5, 9)).grain(.01, .03)
for k in range(18):
    y = -2.98 + .285 * (k + .5)
    board.box(-5.2, y - .02, 2.8, y + .02, (134, 96, 46), k=.85 if k in (3, 11) else .42)
board.worn(board.rim(.10), (236, 208, 146), .7)
under = Paint(W, D, 14, (104, 60, 38), seed=39).grain(.05, .08)
under.box(-3.6, -1.7, 3.6, 1.7, PAPER, .1).box(-3.45, -1.55, 3.45, 1.55, (150, 62, 50), .1).box(-3.37, -1.47, 3.37, 1.47, PAPER, .1)
under.text(0, .85, 'MUSIC BOX', colour=(126, 48, 42)).text(0, 0, '손잡이는 오른쪽으로', 'Galmuri9').text(0, -.85, 'MADE IN KOREA', 'Galmuri9')
for x in (-1, 1):                                       # what holds the floor
    for y in (-1, 1):
        under.disc(x * 4.35, y * 1.15, .20, (52, 30, 22)).disc(x * 4.35, y * 1.15, .15, (190, 152, 84))
        under.line([(x * 4.35 - .10, y * 1.15 - .05), (x * 4.35 + .10, y * 1.15 + .05)], .05, (84, 60, 34))
under.box(1.7, -2.6, 4.1, -1.5, (236, 206, 84), .05).text(2.9, -2.05, '₩9,800', 'NanumPen', 1, (60, 50, 90))
card = Paint(3.5, .46, 28, PAPER, seed=41).grain(.012, .018)
card.under(1 - card.area(-1.75, -.23, 1.75, .23), .04, .25)
s = toy.skins((512, 512), TOP=top, INSIDE=inside, AROUND=around, COMB=comb, BED=bed, SKIN=skin, CAP=cap, SCREW=screw, KNOB=knob, GOLD=gold,
              VELVET=velvet, BOARD=board, UNDER=under, CARD=card, IRON=(92, 92, 96), SHAFT=(150, 154, 160))
flat = lambda k: lambda *_: k.flat


# 2. Shapes
def cube(x0, y0, z0, x1, y1, z1, k, **o):
    return box(x1 - x0, y1 - y0, z1 - z0, k.flat, **o).at(T((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2))


def pit(x0, y0, x1, y1, z0, z1, uv, **o):
    """The four walls of an opening, seen from within; uv(along, up)"""
    m = Mesh()
    for (ax, ay), (bx, by) in (((x1, y0), (x0, y0)), ((x0, y1), (x1, y1)), ((x0, y0), (x0, y1)), ((x1, y1), (x1, y0))):
        k = max(1, round(math.hypot(bx - ax, by - ay) / 2))
        q = [(ax + (bx - ax) * i / k, ay + (by - ay) * i / k) for i in range(k + 1)]
        for a, b in zip(q, q[1:]):
            ua, ub = (v[0] + v[1] for v in (a, b))
            m.face([(*a, z0), (*b, z0), (*b, z1), (*a, z1)], [uv(ua, z0), uv(ub, z0), uv(ub, z1), uv(ua, z1)], **o)
    return m


rect = lambda x0, y0, x1, y1: np.array([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], float)
ALONG = np.array([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1.]])       # what stood along z lies along x
STAND = np.array([[1, 0, 0, 0], [0, 0, -1, 0], [0, 1, 0, 0], [0, 0, 0, 1.]])      # what lay in x, y stands in x, z
hole = rect(-OX, OY0, OX, OY1)

# the box: outside, the board with its opening, the lining
B = .11
q = pushed(p, n, B)
run = lambda i, t: s.AROUND(long[i], (t - .5) * H)
case = plate(q, 0, 1, s.TOP, [hole], 2.4, gloss=.75)
case += plate(q[::-1] * (-1, 1), H, 1, s.UNDER, step=9, gloss=.2).at(R('y', 180))
c = 1 - math.sqrt(.5)
rows = [(B, -H, -.95), (B * c, B * c - H, -.7), (0, B - H, 0), (0, -B, 0), (B * c, -B * c, .7), (B, 0, .95)]
for (a, za, na), (b, zb, nb) in zip(rows, rows[1:]):
    f = lambda i, t, za=za, zb=zb: run(i, (za + (zb - za) * t + H) / H)
    case += wall(pushed(p, n, a), n, za, zb, f, n0=na * 1.4, n1=nb * 1.4, q=pushed(p, n, b), gloss=.75)
case += pit(*hole[0], *hole[2], -THICK, 0, lambda u, z: s.AROUND(8 + u, z), gloss=.5)
VX, VY = 3.50, 2.80                                     # crank and key have their own room below the wood beside it
case += plate(rect(-VX, -VY, VX, VY)[::-1] * (-1, 1), THICK, 1, flat(s.VELVET), [hole[::-1] * (-1, 1)], 9, gloss=.0).at(R('y', 180))
soft = lambda u, z: s.VELVET.part((u * .23) % .9 + .05, .5 + z * .15)
case += pit(-VX, -VY, VX, VY, FLOOR, -THICK, soft, gloss=0.)
ends = (-VX, -2.7, 0, 2.7, VX)                          # in pieces, so that only the corners are dark
strips = [(a, y0, b, y1) for a, b in zip(ends, ends[1:]) for y0, y1 in ((-VY, -2.1), (2.4, VY))]
for x0, y0, x1, y1 in (*strips, (-VX, -2.1, -3.25, 2.4), (3.25, -2.1, VX, 2.4)):      # the plate of the works hides the rest
    case.face([(x0, y0, FLOOR), (x1, y0, FLOOR), (x1, y1, FLOOR), (x0, y1, FLOOR)], [s.VELVET.part(.5 + x * .13, .5 + y * .16) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))], gloss=0.)
for sx in (-1, 1):                                      # what the lid rests on
    case += cube(sx * 3.025 - .095, OY0 - .02, -.48, sx * 3.025 + .095, OY1 + .02, -.352, s.VELVET, gloss=0.)
    for sy in (-1, 1):
        x, y = sx * (W / 2 - .75), sy * (D / 2 - .7)
        case += cube(x - .4, y - .35, -H - .14, x + .4, y + .35, -H + .02, s.IRON, gloss=.1)

# the works
floor = cube(-3.3, -2.15, FLOOR - .02, 3.3, 2.45, BED - .001, s.BED, gloss=.8)
floor += plate(rect(-3.3, -2.15, 3.3, 2.45), BED, 1, lambda x, y: s.BED(x * .9, y), step=1.5, gloss=.8)
m = cube(-2.8, -2.05, BED - .02, 2.8, -1.52, CZ - .121, s.IRON, gloss=.5)
back = np.array([(-2.8, -2.05), (2.8, -2.05), (2.8, SLIT[1]), (-2.8, SLIT[0])])
m += solid(back, outward(back), CZ - .12, CZ, .02, s.COMB, flat(s.IRON), lambda i, t: s.COMB(0, -1.98), step=1.4, gloss=.9)
low = lambda k: SLIT[0] + (SLIT[1] - SLIT[0]) * (k + .5) / 18
for k in range(18):
    x0, x1, y0 = COMB + TOOTH * k + .032, COMB + TOOTH * (k + 1) - .032, low(k) - .06
    a = [(x0, y0), (x1, y0), (x1, TIP), (x0, TIP)]
    z0, z1 = CZ - .10, CZ + .002
    m.face([(*v, z1) for v in a], [s.COMB(*v) for v in a], gloss=.95)
    dark = [s.COMB(0, -1.6)] * 4
    m.face([(x0, TIP, z0), (x0, y0, z0), (x0, y0, z1), (x0, TIP, z1)], dark, rgb=(.45,) * 3, gloss=.4)
    m.face([(x1, y0, z0), (x1, TIP, z0), (x1, TIP, z1), (x1, y0, z1)], dark, rgb=(.45,) * 3, gloss=.4)
    m.face([(x1, TIP, z0), (x0, TIP, z0), (x0, TIP, z1), (x1, TIP, z1)], dark, gloss=.8)
    m.face([(x0, TIP, z0), (x1, TIP, z0), (x1, y0, z0), (x0, y0, z0)], dark, rgb=(.3,) * 3, gloss=.2)
head = turned([(.19, 0), (.18, .07), (.13, .10), (0, .11)], 8, lambda i, t, x, y: s.SCREW(x, y), (1,), gloss=1.)
for x, a in ((-2.2, 20), (0, 75), (2.2, 140)):
    m += head.at(T(x, -1.72, CZ) @ R('z', a))
for x, a in ((-2.75, 110), (.15, 35)):
    m += head.at(T(x, 2.08, BED) @ R('z', a))
cheek = np.array([(AY - .5, BED - .02), (AY + .5, BED - .02), (AY + .5, AZ + .2), (AY + .33, AZ + .52), (AY - .33, AZ + .52), (AY - .5, AZ + .2)])
for x in (-2.92, 2.80):
    m += solid(cheek, outward(cheek), 0, .12, .025, lambda y, z: s.GOLD(y - AY, z * .5 + .7), flat(s.GOLD), flat(s.GOLD), step=9, gloss=.9).at(ALONG).at(T(x))
gx, gy = GOV
m += cube(gx - .75, gy - .24, BED - .02, gx + .35, gy + .24, -2.0, s.GOLD, gloss=.8)
m += cube(gx - .75, gy - .16, -2.01, gx - .63, gy + .16, -.62, s.GOLD, gloss=.8) + cube(gx - .75, gy - .16, -.70, gx + .22, gy + .16, -.62, s.GOLD, gloss=.9)
m += turned([(0, -.04), (.42, -.04), (.42, .04), (0, .04)], 12, lambda i, t, x, y: s.CAP(x * 1.9, y * 1.9), (1, 2), gloss=.9).at(ALONG).at(T(gx - .92, gy, -1.42))
m += cube(gx - 1.6, gy - .04, -1.46, gx - .74, gy + .04, -1.38, s.SHAFT, gloss=.9)
works, m = m + floor, Mesh()                            # the floor last: what stands on it hides most of it
# this is seen when the lid is shut, too
m += turned([(.46, 0), (.46, .06), (.40, .10), (.20, .13), (0, .13)], 16, flat(s.GOLD), (1,), gloss=1.).at(T(POST))
m += turned([(.40, 0), (.40, .06), (.34, .10), (0, .10)], 14, flat(s.GOLD), (1,), gloss=1.).at(T(-POST))
for x in (-1.9, 1.9):                                   # hinges
    m += turned([(0, -.42), (.10, -.42), (.10, .42), (0, .42)], 8, flat(s.GOLD), (1, 2), gloss=1.).at(ALONG).at(T(x, PIVOT + .06, .05))
    m += cube(x - .40, PIVOT + .10, -.01, x + .40, PIVOT + .36, .035, s.GOLD, gloss=.9)
ex, ey, fx, fy = 1.95, .33, 1.72, .22                   # the frame of the card
o, on = rounded(2 * ex, 2 * ey, .08, 2)
h = rect(-fx, -fy, fx, fy)
frame = plate(pushed(o, on, .03), .075, 1, lambda x, y: s.GOLD(x * .4, y), [h], 2., gloss=1.)
frame += wall(o, on, 0, .05, flat(s.GOLD), gloss=.9) + wall(o, on, .05, .075, flat(s.GOLD), n1=1., q=pushed(o, on, .03), gloss=1.)
frame += pit(*h[0], *h[2], 0, .075, flat(s.GOLD), gloss=.6)
m += frame.at(T(0, -2.70, 0))
for x in (-ex + .115, ex - .115):
    m += ball(.05, 6, 2, flat(s.SHAFT), 0, gloss=1.).at(T(x, -2.70, .07))
trim = m

# what moves
tw = Mesh()                                             # one tooth, a centimetre long: only while it swings
a = [(-.118, -1), (.118, -1), (.118, 0), (-.118, 0)]
tw.face([(*v, 0) for v in a], [s.COMB(v[0], -.95 + v[1] * .5) for v in a], gloss=.95)
roll = turned([(0, -2.78), (RAD - .02, -2.78), (RAD, -2.76), (RAD, 2.76), (RAD - .02, 2.78), (0, 2.78)], 28,
              lambda i, t, x, y: s.CAP(x, y) if i in (0, 4) else s.SKIN((-2.76, -2.76, 2.76, 2.76, 2.76)[i], (t - .5) * 2 * math.pi * RAD), (1, 2, 3, 4), gloss=1.)
# where the skin ends and begins again its place in the picture goes on
shaft = turned([(0, -3.55), (.10, -3.55), (.10, 3.55), (0, 3.55)], 8, flat(s.SHAFT), (1, 2), gloss=.8)
cylinder = (roll + shaft).at(ALONG)
fan = cube(-.035, -.035, -1.98, .035, .035, -.64, s.SHAFT, gloss=.9)
for sg in (-1, 1):
    v = [(sg * .03, -.02, -1.62), (sg * .30, .03 * sg, -1.62), (sg * .30, .03 * sg, -1.02), (sg * .03, -.02, -1.02)]
    for f in (v, v[::-1]):
        fan.face(f, [s.GOLD.flat] * 4, gloss=1.)
lid = rounded(lx1 - lx0, ly1 - ly0, .10, 1)
mid = (ly0 + ly1) / 2
cover = solid(*lid, -THICK, 0, .07, lambda x, y: s.TOP(x, y + mid), lambda x, y: s.INSIDE(x, -y), lambda i, t: s.AROUND(4 + 3 * (i % 2), t - .5), step=2.4, gloss=.75).at(T(0, mid - PIVOT))
cover += turned([(.15, 0), (.10, .05), (.09, .10), (.17, .17), (.17, .22), (.10, .28), (0, .29)], 12, flat(s.GOLD), gloss=1.).at(T(0, -2.0 - PIVOT, -.01))
wing, wn = rounded(1.64, .76, .30, 2)
eyes = [circle(.17, 8, x=v) for v in (-.47, .47)]
key = solid(wing, wn, -.11, .11, .035, lambda x, y: s.GOLD(x, y), lambda x, y: s.GOLD(x, y), lambda i, t: s.GOLD(.8, t * .3), holes=eyes, gloss=1.)
for h in eyes:
    k = np.array(h)
    key += wall(k, outward(k), -.11, .11, flat(s.GOLD), inward=True, gloss=.7)
key = key.at(STAND).at(T(0, 0, .80)) + turned([(0, .05), (.11, .05), (.11, .30), (.21, .33), (.21, .52), (0, .54)], 10, flat(s.GOLD), gloss=1.)
arm = []
for x, r, a0 in ((0, .20, 90), (.95, .16, -90)):
    arm += [(x + r * math.cos(math.radians(a0 + 180 * i / 6)), r * math.sin(math.radians(a0 + 180 * i / 6))) for i in range(7)]
arm = np.array(arm)
crank = solid(arm, outward(arm), .32, .46, .03, flat(s.SHAFT), flat(s.SHAFT), flat(s.SHAFT), step=9, gloss=1.)
crank += turned([(0, .05), (.10, .05), (.10, .33)], 8, flat(s.SHAFT), gloss=1.)
crank += turned([(0, .45), (.17, .45), (.17, .52), (.12, .56), (0, .57)], 10, flat(s.GOLD), (1, 2), gloss=1.)
grip = turned([(0, .455), (.12, .455), (.13, .52), (.20, .62), (.265, .86), (.25, 1.18), (.17, 1.30), (0, 1.33)], 12, lambda i, t, x, y: s.KNOB(x, y) if i > 4 else s.KNOB(.3, 0), gloss=.7).at(T(.95))
paper = cube(-1.72, -.215, .004, 1.72, .215, .03, s.CARD, gloss=.1)
paper += plate(rect(-1.72, -.215, 1.72, .215), .032, 1, s.CARD, step=9, gloss=.1)
rolled = solid(*rounded(8.2, 5.26, .10, 2), -.05, 0, .02, lambda x, y: s.BOARD(x - 1.2, y - .42), flat(s.GOLD), flat(s.GOLD), step=2.8, gloss=.5).at(T(-1.2, -.42, 0))

# 3. Parts
case, works, trim, cylinder, cover, key, crank, grip = (weld(v) for v in (case, works, trim, cylinder, cover, key, crank, grip))
at = dict(roll=cylinder.at(T(0, AY, AZ)), key=key.at(T(-POST)), crank=(crank + grip).at(T(POST)), fan=fan.at(T(gx, gy)))
shut, wide = (cover.at(T(0, PIVOT) @ R('x', v)) for v in (0, -94))
for one in (case + works, cover, cylinder, key, crank + grip):
    toy.whole(one)
near = [works, at['roll']]
inner = lambda c: (c[:, 2] < -.05) & (np.abs(c[:, 0]) < 5.2) & (np.abs(c[:, 1]) < 2.95)
toy.part('CASE', case, near, only=inner, deep=.62)
toy.part('WORKS', works, [case, at['roll']], only=lambda c: c[:, 2] < -.05, deep=.8)
toy.part('TRIM', trim, [case])
toy.part('ROLL', cylinder, painted=True)
toy.part('FAN', fan, painted=True)
toy.part('LID', cover)
toy.part('KEY', key)
toy.part('CRANK', crank)
toy.part('GRIP', grip)
toy.part('CARD', paper, painted=True)
toy.part('TOOTH', tw, painted=True)
toy.part('BOARD', rolled, painted=True)

# the head of a pin with its small shadow, as the board shows it, and a point of light as the cylinder does
yy, xx = np.mgrid[:64, :64] / 4. + .125
r = lambda x, y, r: np.clip(.5 - (np.hypot(xx - x, yy - y) - r) * 2, 0, 1)
pin = np.zeros((64, 64, 4))
for mask, colour in ((r(8.9, 9.1, 4.6) * .5, (60, 34, 10)), (r(8, 8, 4.3), (58, 62, 72)), (r(7.7, 7.6, 3.5), (150, 156, 166)), (r(6.9, 6.7, 1.7), (236, 240, 244))):
    k = mask[..., None]
    pin[..., :3] = np.where(k > 0, pin[..., :3] * (1 - k) + np.array(colour) / 255 * k, pin[..., :3])
    pin[..., 3] = np.maximum(pin[..., 3], mask)
toy.g.sprite('PIN', pin.reshape(16, 4, 16, 4, 4).mean((1, 3)), 'rgba4')
yy, xx = np.mgrid[:32, :32] / 4. + .125
spot = np.ones((32, 32, 4))
spot[..., 3] = np.clip((3.6 - np.hypot(xx - 4, yy - 4)) / 1.2, 0, 1)
toy.g.sprite('DOT', spot.reshape(8, 4, 8, 4, 4).mean((1, 3)), 'rgba4')
toy.shadow('SHADE', p, room=1.0)
toy.shadow('ARM_SHADE', arm, room=.45, k=14, soft=(.14, .05))
toy.shadow('KEY_SHADE', rounded(1.64, .22, .1, 1)[0], room=.45, k=14, soft=(.14, .05))
print('  triangles', toy.count, sum(toy.count.values()))
toy.save()
