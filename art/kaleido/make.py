# SPDX-License-Identifier: MIT
"""Makes assets/kaleido.ftg:   bash tools/newtoy.sh kaleido
A kaleidoscope of card and brass, 13 cm long, 5.2 cm thick. Centimetres; z along its axis, the ring that is turned at 0 with its
glass towards the hand, the end for the eye at -13: the measures of crates/toys/src/kaleidoscope.rs. The disc with the cover, the
loose pieces and what the mirrors make of them are drawn by crates/view/src/toy/kaleido.rs."""
import math
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, circle, outward, plate, solid, turned, unit, wall, weld
from stuff import FONTS, Paint
from toy import Toy

LONG, TUBE, CARD = 13.0, 2.35, 17                       # its length, radius of the card, points to the centimetre on it
GLASS, BED = 1.90, -.55                                 # radius of the glass in the ring, and the level of the disc behind it
EYE = 2.10                                              # radius of the opening for the eye
toy = Toy('kaleido')

# ---- Surfaces
RED, CREAM, NAVY, MUSTARD, TEAL, BRASS = (190, 60, 46), (242, 230, 202), (44, 60, 110), (228, 172, 64), (70, 142, 146), (176, 134, 66)
X0, X1 = -1.0, -12.3                                    # the card reaches into the ring and into the end for the eye
WIDE, ROUND = X0 - X1, 2 * math.pi * TUBE
MID = (X0 + X1) / 2
card = Paint(WIDE, ROUND, CARD, RED, seed=3)            # x from the ring to the eye, y around it, 0 where the light falls
at = lambda z: MID - z                                  # a level of the tube on it


def polygon(p, points, colour, k=1.):
    return p.lay(p.mask(lambda d, q: d.polygon([q(*v) for v in points], fill=255)), colour, k)


for z0, z1, way in ((-1.55, -2.85, 1), (-10.45, -11.75, -1)):          # a garland around both ends
    a, b = at(z0), at(z1)
    card.box(a, -9, b, 9, CREAM)
    n = 12
    for i in range(-n // 2 - 1, n // 2 + 1):
        y = i * ROUND / n
        foot, head = (a + .10, b - .16) if way > 0 else (b - .10, a + .16)
        polygon(card, [(foot, y + .07), (foot, y + ROUND / n - .07), (head, y + ROUND / n / 2)], (NAVY, MUSTARD, TEAL)[i % 3])
    for x in (a, b):
        card.box(x - .045, -9, x + .045, 9, MUSTARD)


def star(x, y, r, colour, turn=0.):
    q = [(x + (r if k % 2 == 0 else r * .42) * math.sin(k * math.pi / 5 + turn), y + (r if k % 2 == 0 else r * .42) * math.cos(k * math.pi / 5 + turn)) for k in range(10)]
    polygon(card, q, colour)


for i, y in enumerate(np.arange(-7.38 + .62, 7.38, 1.2306)):            # stars all over it, but not below the writing
    for j, z in enumerate(np.arange(-3.6, -10., -1.42)):
        z -= .71 * (i % 2)
        if z > -10.1 and not (abs(y) < 1.5 and -9.6 < z < -3.4) and not (-5.2 < y < -3.3 and z < -7.6) and not (1. < y < 2.7 and -8.9 < z < -4.1) and not (abs(y) > 5.9 and -9.6 < z < -3.7):
            star(at(z), y, .27 if (i + j) % 3 else .18, CREAM if (i + 2 * j) % 4 else MUSTARD, .3 * (j - i))
card.text(at(-6.65), .42, '만화경', 'Galmuri11-Bold', 2, CREAM)
# held at an angle its letters come close to one another: one point more between them
f = ImageFont.truetype(str(FONTS / 'Galmuri11-Bold.ttf'), 12)
word = 'KALEIDOSCOPE'
x = round((WIDE / 2 + at(-6.65)) * CARD - (f.getlength(word) + len(word) - 1) / 2) / CARD - WIDE / 2         # whole points
for c in word:
    card.text(x, -.88, c, 'Galmuri11-Bold', 1, MUSTARD, 'lm')
    x += (f.getlength(c) + 1) / CARD
# the paper of the maker, at the back; its middle lies where the picture begins and ends
back = Paint(5.3, 2.6, CARD, CREAM, seed=9).grain(.012, .02)
back.box(-2.55, -1.2, 2.55, 1.2, NAVY).box(-2.47, -1.12, 2.47, 1.12, CREAM)
back.text(0, .66, '해를 보지 마세요', 'Galmuri9', 1, (176, 48, 40)).text(0, -.02, '거울 3장', 'Galmuri9', 1, NAVY)
back.text(0, -.72, 'MADE IN KOREA', 'Galmuri9', 1, (84, 84, 104)).worn(back.rim(.12), (206, 192, 158), .6)


def stuck(z, y, wide, high, turn, colour):
    """Something of paper that a hand has stuck on, never quite straight"""
    c, q = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    m = card.mask(lambda d, p: d.polygon([p(at(z) + a * c - b * q, y + a * q + b * c) for a, b in ((-wide, -high), (wide, -high), (wide, high), (-wide, high))], fill=255))
    card.under(m, .06, .3).lay(m, colour)


stuck(-6.50, 1.88, 1.95, .50, 2, (232, 214, 160))                        # whose it is: a strip of paper tape, gone yellow
card.text(at(-6.50), 1.90, '유진이네', 'NanumPen', 1.9, (40, 56, 128), turn=3)
stuck(-8.95, -4.25, .95, .47, -3, (240, 196, 72))                        # what it cost
card.text(at(-8.95), -4.25, '900원', 'Galmuri9', 1, (150, 36, 30))
card.box(-9, 5.10, 9, 5.13, tuple(v * .55 for v in RED), k=.7)           # where the paper overlaps
card.grain(.03, .04)
for z in (-1.5, -11.8):                                                   # rubbed at the brass, pale card shows
    card.worn(np.exp(-((card.x - at(z)) / .12) ** 2), (214, 190, 156), .8, size=4)
card.worn(np.exp(-(((card.x - at(-8.8)) / 1.9) ** 2 + ((card.y + 3.3) / 1.6) ** 2)) * .75, (206, 128, 104), .55, size=2)   # and where the hand holds it

lathe = Paint(5.4, 5.4, 30, BRASS, seed=21)
r = np.hypot(lathe.x, lathe.y)
lines = np.repeat(np.random.default_rng(4).normal(0, 1, 160), 3)
lathe.a *= (1 + .045 * np.interp(r, np.linspace(0, 4, len(lines)), lines))[..., None]
turned_by = np.arctan2(lathe.y, lathe.x)
for at_r, k in ((2.425, .55), (2.165, .45)):                             # polish does not reach into the turned lines
    lathe.lay(np.exp(-((r - at_r) / .022) ** 2), (84, 58, 28), k)
for k in range(20):                                                      # a mark for every notch, cut into the brass
    a = (k + .5) * math.tau / 20
    lathe.line([(q * math.cos(a), q * math.sin(a)) for q in (2.35, 2.43)], .05, (84, 56, 26), .8)
# gone dull all round, bright again where two fingers take it
dull = np.clip(.55 + .45 * np.sin(3 * turned_by + 1.1) * np.sin(7 * turned_by), 0, 1)
lathe.worn(dull * np.clip((2.44 - r) / .1, 0, 1), (140, 102, 52), .22, size=1.1)
lathe.worn(np.clip((r - 2.44) / .1, 0, 1), (236, 206, 146), .5).grain(.02, .05)
strip = Paint(14.8, 1.5, CARD, BRASS, seed=23).brushed(.06).grain(.02, .06)
s = toy.skins((512, 256), CARD=card, BACK=back, LATHE=lathe, STRIP=strip, BRASS=BRASS, PALE=(200, 162, 94), DEEP=(130, 94, 46),
              BLACK=(38, 37, 40), EDGE=(200, 176, 140), ENAMEL=(196, 40, 36), DARK=(24, 24, 28))
flat = lambda c: (lambda *_: c.flat)
around = lambda i, t, x, y: s.STRIP.part(t, .5)

# ---- The tube, and the paper on its back
def drum(r, za, zb, k, uv, **g):
    m = Mesh()
    for j in range(k):
        a, b = (j * math.tau / k - math.pi, (j + 1) * math.tau / k - math.pi)
        p = [(r * math.cos(q), r * math.sin(q), z) for q, z in ((a, zb), (b, zb), (b, za), (a, za))]
        n = [(math.cos(q), math.sin(q), 0) for q in (a, b, b, a)]
        m.face(p, [uv(q, z) for q, z in ((a, zb), (b, zb), (b, za), (a, za))], n, **g)
    return m


SIDES = 26
# The writing lies on the right, where x grows, and the paper of the maker opposite: whichever way a hand turns the standing tube over,
# what comes up from the side stands upright. The overlap of the picture is no longer than the paper that covers it.
tube = Mesh()
levels = (X0, -1.45, -2.3, -10.7, -11.7, X1)     # shade lies only where the brass is near
for z0, z1 in zip(levels, levels[1:]):
    tube += drum(TUBE, z0, z1, SIDES, lambda q, z: s.CARD(at(z), q * TUBE * .9985), gloss=.42)


def bent(q, z, up):
    return (TUBE + up) * math.cos(q), (TUBE + up) * math.sin(q), z


paper, w, h, n = Mesh(), 2.65, 1.3, 5
for j in range(n):
    a, b = ((2 * v / n - 1) * h / TUBE for v in (j, j + 1))
    z0, z1 = -6.6 + w, -6.6 - w
    paper.face([bent(a, z1, .02), bent(b, z1, .02), bent(b, z0, .02), bent(a, z0, .02)], [s.BACK(x, -q * TUBE) for q, x in ((a, -w), (b, -w), (b, w), (a, w))],
               [(math.cos(q), math.sin(q), 0) for q in (a, b, b, a)], gloss=.1)
    for z, e in ((z0, 1), (z1, -1)):
        q = [bent(a, z, .02), bent(b, z, .02), bent(b, z, -.06), bent(a, z, -.06)]
        paper.face(q if e > 0 else q[::-1], [s.EDGE.flat] * 4, gloss=.1)
for a, e in ((-h / TUBE, -1), (h / TUBE, 1)):
    q = [bent(a, -6.6 - w, .02), bent(a, -6.6 + w, .02), bent(a, -6.6 + w, -.06), bent(a, -6.6 - w, -.06)]
    paper.face(q if e < 0 else q[::-1], [s.EDGE.flat] * 4, gloss=.1)
collar = turned([(TUBE - .03, -1.66), (TUBE + .07, -1.62), (TUBE + .10, -1.52), (TUBE + .07, -1.42), (TUBE - .03, -1.38)], SIDES, around, gloss=1.)

# ---- The end for the eye: a brass cap with a black cup in it, seen from outside with its face up
OUT = 2.52
cap = turned([(OUT - .03, -.92), (OUT - .03, -.22), (OUT - .07, -.08), (OUT - .15, -.01), (2.28, -.01)], 28, around, gloss=1.)
# its rolled edge, on its own: it is drawn before the picture, or a line of it shines out behind the rim of the cup from the side
bead = turned([(TUBE - .02, -1.16), (OUT - .06, -1.16), (OUT + .04, -1.10), (OUT + .04, -.98), (OUT - .03, -.92)], 28, around, hard=(1,), gloss=1.)
cup = turned([(2.28, -.01), (2.265, .015), (2.22, .025), (2.16, .005), (EYE, -.05), (EYE - .08, -.42)], 28, flat(s.BLACK), gloss=.35)
end, bead = (m.at(T(0, 0, -LONG) @ R('x', 180)) for m in (cap + cup, bead))
body = tube + paper.at(R('z', 180)) + collar

# ---- The ring, with a grip for the fingers
TEETH, RING = 36, 2.60
p = []
for k in range(TEETH):
    for off, rr in ((0, RING - .08), (.27, RING), (.73, RING)):
        a = (k + off) * math.tau / TEETH
        p.append((rr * math.cos(a), rr * math.sin(a)))
p = np.array(p)
n = unit(outward(p) * 1.0)
q, foot = (p * (v / np.hypot(p[:, 0], p[:, 1]))[:, None] for v in (2.38, 2.44))
hole = circle(2.16, 36)
grip = lambda i, t: s.STRIP.part(i / len(p), .2 + .6 * t)
ring = wall(p, n, -1.28, -.17, grip, n0=-.15, n1=.25, gloss=.6) + wall(p, n, -.17, -.01, grip, q=q, n0=.5, n1=1.6, gloss=.8)
ring += wall(foot, n, -1.36, -1.28, grip, q=p, n0=-1.5, n1=-.4, gloss=1.) + plate(foot, -1.36, -1, flat(s.DEEP), step=9, holes=[hole], gloss=.8)
# rounded like a wedding ring, then down to the glass
turn = lambda i, t, x, y: (s.LATHE(x, y) if i < 3 else s.PALE.flat if i == 3 else s.DEEP.flat if i == 4 else s.BLACK.flat)
ring += turned([(2.45, -.12), (2.42, -.01), (2.30, .02), (2.17, -.02), (2.06, -.11), (1.96, -.24), (GLASS, -.27), (GLASS, BED - .06)], 36, turn, hard=(5, 6), gloss=1.)
back_wall = wall(hole, unit(hole), -1.36, -.6, flat(s.DEEP), inward=True, gloss=.5)
A = math.radians(63)
dot = turned([(.135, -.03), (.13, .02), (.09, .05), (0, .06)], 10, flat(s.ENAMEL), gloss=1.).at(T(2.31 * math.cos(A), 2.31 * math.sin(A), .015))
ring += back_wall + dot

# what closes both openings: pictures that are drawn before the rest
lids = plate(circle(GLASS + .01, 36), BED - .03, 1, flat(s.DARK), step=9) + plate(circle(EYE - .05, 28), -.40, 1, flat(s.DARK), step=9).at(T(0, 0, -LONG) @ R('x', 180))
toy.whole(body, bead, end, ring, lids)

toy.part('BODY', weld(body), near=[ring, bead, end])
toy.part('BEAD', weld(bead), near=[tube, end])
toy.part('END', weld(end), near=[tube, bead])
# the first corners of the round part lie hidden in the grip: no shade from there
toy.part('RING', weld(ring), near=[tube], only=lambda c: ~((np.hypot(c[:, 0], c[:, 1]) > 2.4) & (np.abs(c[:, 2] + .12) < .01)))
toy.glass('PANE', plate(circle(GLASS + .02, 24), -.27, 1, lambda x, y: (.5 + x / 4, .5 - y / 4), step=9, puff=.35, gloss=1.))
toy.glass('LENS', plate(circle(EYE - .02, 24), -.10, 1, lambda x, y: (.5 + x / 4, .5 - y / 4), step=9, puff=.5, gloss=1.).at(T(0, 0, -LONG) @ R('x', 180)))

# ---- Clear things: only what they mirror is seen of the panes
toy.picture('CLEAR', Image.new('LA', (8, 8), (225, 14)), 'la4')

# nine loose pieces, each in a cell of 42 points that is 2.4 of its radii wide
K, CELL = 8, 42
pieces = Image.new('RGBA', (128 * K, 128 * K), (0, 0, 0, 0))


def piece(k, points, colour, table=.55):
    """A flat stone with cut edges: the side towards the light is pale, the other one deep"""
    cx, cy = (k % 3 + .5) * CELL * K, (k // 3 + .5) * CELL * K
    c = np.array(points, float)
    q = c * CELL / 2.4 * K * [1, -1] + [cx, cy]
    m = q.mean(0)
    im = Image.new('RGBA', pieces.size, tuple(colour) + (0,))
    d = ImageDraw.Draw(im)
    for a, b, o in zip(q, np.roll(q, -1, 0), c + np.roll(c, -1, 0)):
        lit = float(unit(o) @ unit(np.array([-.6, .8])))
        tone = [int(np.clip(v + (255 - v) * .55 * max(lit, 0) - v * .45 * max(-lit, 0), 0, 255)) for v in colour]
        d.polygon([tuple(a), tuple(b), tuple(m)], tuple(tone) + (228,))
    # the flat top is clear: what lies below it is seen in its colour, more so where the light leaves the glass
    top = Image.new('RGBA', pieces.size)
    ImageDraw.Draw(top).polygon([tuple(m + (v - m) * table) for v in q], tuple(int(v + (255 - v) * .12) for v in colour) + (255,))
    ys, xs = np.mgrid[0:im.height, 0:im.width]
    along = np.clip(.5 + ((xs - m[0]) * .6 + (ys - m[1]) * .8) / (CELL * .7 * K), 0, 1)
    see = np.asarray(top).astype(float)
    see[..., :3] += (255 - see[..., :3]) * (along[..., None] * .26)
    keep = see[..., 3] > 0
    under = np.asarray(im).copy()
    under[keep] = np.dstack([np.clip(see[..., :3], 0, 255), 200 - 56 * along]).astype(np.uint8)[keep]
    im = Image.fromarray(under)
    pieces.alpha_composite(im)


ngon = lambda n, a=0., e=1.: [(math.cos(k * math.tau / n + a), e * math.sin(k * math.tau / n + a)) for k in range(n)]
piece(0, [(-.55, -.8), (.5, -.95), (.95, .1), (.1, .98), (-.8, .5)], (226, 54, 48))
piece(1, ngon(6, .3), (244, 176, 46))
piece(2, ngon(3, .5), (38, 150, 150))
piece(3, ngon(20), (246, 240, 226), .7)
piece(4, [(-1, -.36), (.9, -.42), (1, .3), (-.9, .42)], (56, 92, 190), .6)
piece(5, ngon(5, 1.0), (206, 84, 140))
# a drop: a circle, and the two lines that touch it from its tip
piece(6, [(.34 * x, .98 if k == 6 else .62 * y - .36) for k, (x, y) in enumerate((1.82 * math.cos(a), math.sin(a)) for a in (math.radians(k * 25 - 60) for k in range(13)))], (62, 158, 74))
piece(7, [(r * math.cos(k * math.pi / 5 + .3), r * math.sin(k * math.pi / 5 + .3)) for k, r in enumerate([1, .52] * 5)], (240, 128, 42), .5)
# a splinter, bent as it came off a rim
piece(8, [(-1, -.10), (-.45, -.36), (.25, -.40), (1, -.06), (.42, .06), (-.30, .12)], (128, 74, 176), .5)
toy.picture('PIECES', pieces.resize((128, 128), Image.LANCZOS), 'rgba4')

# the disc that came with it, for songs without a cover: cut paper flowers
own = Image.new('RGB', (512, 512), NAVY)
d = ImageDraw.Draw(own)
rng = np.random.default_rng(12)
for k in range(46):
    x, y = rng.uniform(0, 512, 2)
    size, c, leaves = rng.uniform(34, 78), (CREAM, (206, 66, 48), MUSTARD, TEAL, (232, 150, 140))[k % 5], (5, 6, 8)[k % 3]
    for j in range(leaves):
        a = j * math.tau / leaves + k
        px, py, w = x + size * .58 * math.cos(a), y + size * .58 * math.sin(a), size * .36
        d.ellipse([px - w, py - w, px + w, py + w], fill=c)
    d.ellipse([x - size * .3, y - size * .3, x + size * .3, y + size * .3], fill=(NAVY, CREAM, (206, 66, 48), MUSTARD)[k % 4])
toy.picture('OWN', own.resize((128, 128), Image.LANCZOS), 'rgb565')

# ---- It stands on the mat, 13 cm high: its shade grows long
end = np.array(circle(2.45, 24))
from scipy.spatial import ConvexHull
hull = np.vstack([end, end * .9 + [4.3, -2.9]])
SHADED = (2.02, -1.33)                                   # its middle: SHADED in crates/view/src/toy/kaleido.rs
toy.shadow('SHADE', hull[ConvexHull(hull).vertices] - SHADED, soft=(.75, .2))
toy.shadow('SHADE_ROD', np.array([(-2.6, -5.4), (2.6, -5.4), (2.6, 5.4), (-2.6, 5.4)]), room=1.0)          # of the tube when it is turned
toy.save()
