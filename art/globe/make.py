# SPDX-License-Identifier: MIT
"""Makes assets/globe.ftg:   bash tools/newtoy.sh globe
A snow globe with a wind-up movement in its foot, 6 cm of glass, 7.6 cm high. Centimetres, x right, y away from the hand, z up; the
origin in the middle of the glass. The town is as large as the water shows it, a tenth larger than it is."""
import importlib.util
import math
import sys
from pathlib import Path
import numpy as np
from scipy.ndimage import map_coordinates
from scipy.spatial import ConvexHull
HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, block, box, circle, outward, plate, rounded, solid, tube, turned, unit, wall, weld
from stuff import Paint, noise
from toy import Toy

GLASS, MAT, FOOT = 3.0, -4.6, 3.15                      # radius of the glass, the level it stands on, radius of the foot
KEY = -3.5                                              # height of the key's axis
CM = 33                                                 # points to the centimetre: what the lower screen shows of the foot
toy = Toy('globe')

# ---- Surfaces
WOOD, BRASS, SNOW, BRICK, ROOF = (128, 62, 40), (214, 166, 84), (232, 238, 244), (196, 78, 56), (110, 52, 46)
PINE, TRUNK, COAL = (52, 108, 82), (96, 66, 46), (46, 46, 52)
# the foot, from the lathe: radius and height, from the felt to the glass
P = [(0, -4.56), (2.80, -4.56), (2.80, -4.60), (3.04, -4.60), (FOOT, -4.46), (3.13, -4.22), (2.95, -4.07), (3.00, -3.95), (2.90, -3.45), (2.76, -3.02),
     (2.86, -2.90), (2.76, -2.76), (2.74, -2.62), (2.44, -2.26), (2.18, -2.10), (2.05, -2.18)]
SIDES, BAND = 20, 11                                               # the segment that is a brass ring
way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.array(P[3:]), axis=0), axis=1))])
way /= way[-1]
LONG = 4.05                                             # of its outline from below to the glass
wood = Paint(9.9, LONG, 24, WOOD, seed=3)               # half way round; the other half is its mirror image
ring = np.random.default_rng(5)
for i in range(30):
    y0, amp, ph = ring.uniform(-LONG / 2, LONG / 2), ring.uniform(.02, .10), ring.uniform(0, 6.3)
    line = np.exp(-((wood.y - y0 - amp * np.sin(wood.x * .63 + ph) - amp * .4 * np.sin(wood.x * 1.9 + ph * 2)) / ring.uniform(.015, .06)) ** 2)
    wood.a *= (1 - ring.uniform(.12, .42) * line)[..., None]
wood.grain(.03, .06).brushed(.05, (14, .5))
edge = lambda k: (way[k - 3] - .5) * LONG               # a corner of the outline on the picture
for k, wide, much in ((4, .10, .85), (7, .06, .45), (10, .07, .65)):     # the lacquer is rubbed thin where it is held and set down
    wood.worn(np.exp(-((wood.y - edge(k)) / wide) ** 2), (184, 112, 76), much, size=5)
for x, k, up, size in ((-2.75, 4, .05, .11), (-2.55, 4, .0, .07), (3.05, 4, .04, .09), (1.75, 10, .01, .07)):    # knocked off: bare wood
    wood.disc(x, edge(k) + up, size, (92, 44, 30), .7).disc(x + .015, edge(k) + up - .02, size * .75, (206, 152, 108), .85)
plaque = Paint(4.3, .95, CM, BRASS, seed=11).brushed(.07)
plaque.relief(plaque.area(-2.05, -.385, 2.05, .385, .08), .22, raised=False)
for x, s_ in ((-1.44, '첫눈'), (1.46, '2007')):
    plaque.text(x, 0, s_, 'Galmuri11-Bold', 1, (72, 44, 22))
for x in (-2.0, 2.0):
    plaque.disc(x, 0, .055, (120, 86, 38))
plaque.disc(0, 0, .30, (150, 110, 50)).disc(0, 0, .19, (40, 30, 24)).worn(plaque.rim(.05), (224, 190, 124), .6)
felt = Paint(5.6, 5.6, 14, (40, 82, 66), seed=15).grain(.10, .08)
label = Paint(4.3, 2.75, 18, (238, 228, 202), seed=17).grain(.012, .018)
label.box(-2.05, -1.27, 2.05, 1.27, (150, 72, 58)).box(-1.99, -1.21, 1.99, 1.21, (238, 228, 202))
label.text(0, .82, '오르골 18음', 'Galmuri11-Bold', 1, (130, 48, 40))
label.text(0, .02, '민지 거', 'NanumPen', 1.9, (36, 58, 140), 'mm', 5)
label.text(0, -.84, 'MADE IN KOREA', 'Galmuri9', 1, (96, 86, 78))
label.worn(label.rim(.12), (206, 192, 158), .6)
hw, hd, hh, DUG = .84, .64, 1.16, .25                   # the house: half as wide, half as deep, as high to the eaves, its walls in the snow


def boards(w, h, seed):
    p = Paint(w, h, 36, BRICK, seed=seed)
    for y in np.arange(-h / 2, h / 2, .145):
        p.box(-9, y, 9, y + .028, tuple(v * .72 for v in BRICK))
    return p.grain(.03, .05)


def window(p, x, y, w=.40, h=.42):
    p.under(p.area(x - w / 2 - .05, y - h / 2 - .05, x + w / 2 + .05, y + h / 2 + .05), .04, .4)
    p.box(x - w / 2 - .05, y - h / 2 - .05, x + w / 2 + .05, y + h / 2 + .05, (236, 232, 220)).box(x - w / 2, y - h / 2, x + w / 2, y + h / 2, (255, 222, 118))
    p.box(x - .018, y - h / 2, x + .018, y + h / 2, (236, 232, 220)).box(x - w / 2, y - .018, x + w / 2, y + .018, (236, 232, 220))
    p.box(x - w / 2 - .10, y - h / 2 - .12, x + w / 2 + .10, y - h / 2 - .03, SNOW)


front = boards(2 * hw, hh, 21)
front.box(-.60, -hh / 2, -.12, .22, (236, 232, 220)).box(-.55, -hh / 2, -.17, .17, (84, 56, 44)).box(-.36 - .015, -hh / 2, -.345, .17, (60, 40, 34))
front.disc(-.36, -.02, .13, (54, 118, 76)).disc(-.36, -.02, .06, (84, 56, 44)).disc(-.36, -.14, .035, (214, 52, 44)).disc(-.22, -.24, .03, (232, 190, 92))
window(front, .38, .02)
rear, side = boards(2 * hw, hh, 23), boards(2 * hd, hh, 25)
window(rear, 0, .05), window(side, 0, .02, .36)
lit = Paint(.42, .44, 36, (255, 204, 104), seed=26)      # a lamp is on in there: brighter in the middle, low down
lit.a *= (1.04 - .30 * np.clip(np.hypot(lit.x, lit.y + .06) / .3, 0, 1) ** 2)[..., None]
lit.box(-.018, -1, .018, 1, (196, 178, 150)).box(-1, -.018, 1, .018, (196, 178, 150))
gable = boards(2 * hd + .2, .9, 27)
snow = Paint(2.6, 1.6, 16, SNOW, seed=31).grain(.02, .035)
pine = Paint(3.4, .75, 20, PINE, seed=35).grain(.12, .10)
pine.a *= (1 + .22 * np.sin(pine.x * 15 + 2 * noise(pine.w, pine.h, 5, 36) * 3) * (pine.y < .25))[..., None]
pine.lay(np.clip((noise(pine.w, pine.h, 3.2, 37) * 1.3 + pine.y * 1.5 - .12) * 6, 0, 1), SNOW)

s = toy.skins((512, 256), WOOD=wood, PLAQUE=plaque, FELT=felt, LABEL=label, FRONT=front, REAR=rear, SIDE=side, GABLE=gable, LIT=lit, SNOW=snow, PINE=pine,
              BRASS=BRASS, PALE=(214, 176, 104), DARK=(34, 26, 24), CARD=(222, 210, 180), ROOF=ROOF, STONE=(140, 92, 78), TRUNK=TRUNK, COAL=COAL,
              UNDER=(30, 66, 52), CARROT=(226, 120, 44), SCARF=(204, 44, 46), STRIPE=(238, 226, 208), CHIP=(172, 98, 74))
flat = lambda c: (lambda *_: c.flat)

# ---- The foot, from the lathe
def lathe_wood():
    """Its picture goes round twice, once forwards and once back, so that nothing is seen where it meets itself: at the sides"""
    m = Mesh()
    for i, (a, b) in enumerate(zip(P, P[1:])):
        lo, hi = P[max(i - 1, 0)], P[min(i + 2, len(P) - 1)]
        if i < 3:
            m += turned([a, b], SIDES, (lambda _, t, x, y: s.FELT(x, y)) if i == 0 else flat(s.DARK), a0=0., gloss=.05)
            continue
        if i == BAND:                                   # a round wire
            m += turned([a, (2.87, -2.69), b], SIDES, flat(s.PALE), a0=0., gloss=1.)
            continue
        q = [lo, a, b, hi] if i > 3 else [a, b, hi]
        k = 1 if i > 3 else 0
        if i + 1 in (BAND, len(P) - 1):
            q = q[:-1]
        if i - 1 == BAND:
            q, k = q[1:], 0
        piece = turned(q, SIDES, lambda j, t, x, y, i=i, k=k: (j, t), a0=0., gloss=.62)
        rows = len(q) - 1
        n = len(piece.t) // rows
        part = piece.t[k * n:(k + 1) * n].copy()
        # which end of the segment a corner belongs to is told by its height and radius
        r = np.hypot(part[..., 0], part[..., 1])
        d = np.array(b) - a
        share = ((r - a[0]) * d[0] + (part[..., 2] - a[1]) * d[1]) / (d @ d)
        ang = np.arctan2(part[..., 1], part[..., 0])
        u = 1 - np.abs(ang) / np.pi
        for c in np.ndindex(share.shape):
            part[c][6:8] = s.WOOD.part(u[c], way[i - 3] + (way[i - 2] - way[i - 3]) * share[c])
        m += Mesh(part)
    return m


def bent(x, z, out=0.):
    """A place on the cove of the foot, in front: x along it"""
    r = float(np.interp(z, [-3.95, -3.45, -3.02], [3.00, 2.90, 2.76])) + out
    a = x / 2.93
    return r * math.sin(a), -r * math.cos(a), z


def plaque_mesh():
    m, w, h, d, k = Mesh(), 2.15, .44, .06, 10
    xs = np.linspace(-w, w, k + 1)
    z0, z1 = KEY - h + .01, KEY + h - .01
    nr = lambda x, up=0.: (math.sin(x / 2.93), -math.cos(x / 2.93), .25 + up)
    b = .035
    for a, c in zip(xs, xs[1:]):
        m.face([bent(a, z0 + b, d), bent(c, z0 + b, d), bent(c, z1 - b, d), bent(a, z1 - b, d)],
               [s.PLAQUE(q, v) for q, v in ((a, -h + .03), (c, -h + .03), (c, h - .03), (a, h - .03))], [nr(a), nr(c), nr(c), nr(a)], gloss=.9)
        for (za, da, ua), (zb, db, ub) in (((z1 - b, d, .5), (z1, 0, 2.)), ((z0, 0, -2.), (z0 + b, d, -.5))):
            m.face([bent(a, za, da), bent(c, za, da), bent(c, zb, db), bent(a, zb, db)], [s.PALE.flat] * 4, [nr(a, ua), nr(c, ua), nr(c, ub), nr(a, ub)], gloss=.9)
    for x, e in ((-w, -1), (w, 1)):
        q = [bent(x, z0, 0), bent(x, z0, d), bent(x, z1, d), bent(x, z1, 0)]
        m.face(q if e < 0 else q[::-1], [s.PALE.flat] * 4, gloss=.9)
    return m


paper = plate(rounded(4.3, 2.75, .06, 1)[0], .015, 1, s.LABEL, step=9, gloss=.1) + wall(*rounded(4.3, 2.75, .06, 1), -.02, .015, flat(s.CARD), gloss=.1)
paper = paper.at(T(.12, .1, -4.575) @ R('z', 184) @ R('x', 180))
foot = lathe_wood() + plaque_mesh() + paper

# ---- The key: a brass sheet with two eyes on a square shaft, its axis along -y
wing = [(.20, -.20), (.42, -.43)]
for a in np.linspace(-62, 62, 6):
    wing.append((.50 + .46 * math.cos(math.radians(a)), .44 * math.sin(math.radians(a))))
wing += [(.42, .43), (.20, .20)]
out = np.array(wing + [(-x, -y) for x, y in wing])
eyes = [circle(.17, 8, x, 0) for x in (.60, -.60)]
bow = solid(out, outward(out), -.075, .075, .04, flat(s.BRASS), flat(s.BRASS), flat(s.PALE), step=.6, puff=.25, holes=eyes, gloss=1.)
for e in eyes:
    bow += wall(e, unit(e - e.mean(0)), -.075, .075, flat(s.PALE), inward=True, gloss=.8)
# z of the sheet becomes -y of the room; it stands .95 before the plaque
key = bow.at(T(0, 0, .78)) + turned([(0, .12), (.13, .12), (.13, .62), (.24, .66), (.24, .90), (.18, .95), (0, .95)], 6, flat(s.BRASS), hard=(1, 3), gloss=1.)
key = key.at(T(0, -2.85, 0) @ R('x', 90) @ R('z', 101))             # nearly upright, so that both words can be read
boss = turned([(.36, 0), (.36, .09), (.30, .13), (0, .13)], 10, flat(s.BRASS), hard=(1,), gloss=1.).at(T(0, -2.95, KEY) @ R('x', 90))
foot += boss


# ---- The town. The ground as in the rules (globe_ground), a tenth larger
def ground(r):
    return 1.09 * (-1.68 - .075 * (r / 1.09) ** 2)


mound = [(1.86, -2.32), (2.085, ground(2.08))] + [(r, ground(r)) for r in (1.55, .9)] + [(0, ground(0))]
town = turned(mound, 20, lambda i, t, x, y: s.SNOW(x * .55, y * .35), gloss=.12)
GR = ground(.6)


def face_mesh(p, uv, **k):
    m = Mesh()
    m.face(p, uv, **k)
    return m


def house():
    m = Mesh()
    for w, d, skin, turn in ((hw, hd, s.FRONT, 0), (hw, hd, s.REAR, 180), (hd, hw, s.SIDE, 90), (hd, hw, s.SIDE, -90)):
        m += face_mesh([(-w, -d, -DUG), (w, -d, -DUG), (w, -d, hh), (-w, -d, hh)], [skin(x, y) for x, y in ((-w, -hh / 2), (w, -hh / 2), (w, hh / 2), (-w, hh / 2))], gloss=.15).at(R('z', turn))
    rise = .74
    for e in (1, -1):
        g = [(e * hw, -hd, hh), (e * hw, hd, hh), (e * hw, 0, hh + rise)]
        m += face_mesh(g if e > 0 else g[::-1], [s.GABLE(y, z - hh - .42) for _, y, z in (g if e > 0 else g[::-1])], gloss=.15)
    slope = math.degrees(math.atan2(rise, hd))
    deep = math.hypot(rise, hd) + .20
    for e in (0, 180):
        at = R('z', e) @ T(0, 0, hh + rise) @ R('x', slope)
        m += block(2 * hw + .30, deep, .07, .03, flat(s.ROOF), bevel=.02, k=1, step=9, gloss=.25).at(at @ T(0, -deep / 2 + .02, .035))
        m += block(2 * hw + .34, deep - .02, .17, .07, lambda f, x, y: s.SNOW(x, y), bevel=.06, k=1, step=9, puff=.25, gloss=.12).at(at @ T(0, -deep / 2 + .05, .15))
    m += box(.30, .30, .75, s.STONE.flat, gloss=.1).at(T(.42, .22, hh + rise - .02))
    m += block(.40, .40, .13, .08, flat(s.SNOW), bevel=.05, k=1, step=9, puff=.3, gloss=.12).at(T(.42, .22, hh + rise + .40))
    for a, b in ((-.36, .30),):                         # a step before the door
        m += block(.66, .26, .12, .05, flat(s.SNOW), bevel=.04, k=1, step=9, gloss=.12).at(T(a, -hd - .12, .0))
    return m


def lamps():
    m = Mesh()
    high = lambda y: -DUG + (y / hh + .5) * (hh + DUG)      # where the painted wall shows it
    for x, z, w, deep, turn in ((.38, .02, .40, hd, 0), (0, .05, .40, hd, 180), (0, .02, .36, hw, 90), (0, .02, .36, hw, -90)):
        c = [(x + a * w / 2, z + b * .21) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        m += face_mesh([(a, -deep - .018, high(b)) for a, b in c], [s.LIT(a - x, b - z) for a, b in c], gloss=0.).at(R('z', turn))
    return m


def tree(k, seed):
    m, g = turned([(.10, -.12), (.10, .42)], 4, flat(s.TRUNK), gloss=.1), np.random.default_rng(seed)
    for i in range(3):
        r, z = .66 - .15 * i, .30 + .44 * i
        c = turned([(0, z + .10), (r, z), (r * .97, z + .07), (r * .50, z + .36), (.03 if i < 2 else 0, z + (.60 if i < 2 else .68))], 8,
                   lambda j, t, x, y, i=i, z=z: s.UNDER.flat if j == 0 else s.PINE.part(abs(1 - 2 * ((t + i * .2) if t + i * .2 <= 1 else t + i * .2 - 1)), (.02, .10, .55, 1.)[j - 1 if j < 5 else 3]), hard=(1,), gloss=.12)
        # height in the picture by the place, so that both ends of a band are right
        for q in np.ndindex(c.t.shape[:2]):
            x, y, h = c.t[q][:3]
            low = np.hypot(x, y)
            if (c.t[q][6:8] != np.array(s.UNDER.flat)).any():
                a = (math.atan2(y, x) / (2 * math.pi) + .5 + i * .23) % 1.
                c.t[q][6:8] = s.PINE.part(abs(1 - 2 * a), min(1., (h - z) / .66))
        # branches are not a perfect circle
        a = np.arctan2(c.t[..., 1], c.t[..., 0])
        f = 1 + .07 * np.sin(a * 3 + seed + i * 2) + .04 * np.sin(a * 5 + i)
        c.t[..., 0] *= f
        c.t[..., 1] *= f
        m += c
    return m.at(np.diag([k, k, k, 1.]) @ R('z', seed * 40))


def snowman():
    m = Mesh()
    white = lambda i, t, x, y: s.SNOW(x, y)
    m += ball(.38, 10, 5, white, lo=-60, gloss=.14).at(T(0, 0, .27)) + ball(.265, 9, 5, white, gloss=.14).at(T(0, 0, .80))
    m += turned([(.20, .565), (.275, .60), (.275, .66), (.20, .70)], 8, flat(s.SCARF), gloss=.1)
    m += block(.12, .34, .06, .03, flat(s.SCARF), bevel=.02, k=1, step=9, gloss=.1).at(T(.13, -.335, .44) @ R('x', 78) @ R('z', 8))
    m += turned([(.055, 0), (0, .27)], 6, flat(s.CARROT), gloss=.2).at(T(0, -.24, .80) @ R('x', 90))
    m += turned([(.0, .97), (.28, .97), (.28, 1.02), (.175, 1.03), (.165, 1.29), (0, 1.30)], 8, lambda i, t, x, y: s.COAL.flat, hard=(1, 2, 3, 4), gloss=.25)
    m += turned([(.178, 1.035), (.180, 1.10), (.165, 1.11)], 8, flat(s.SCARF), gloss=.1)
    for x, y, z, r in ((-.095, -.232, .875, .034), (.095, -.232, .875, .034), (0, -.372, .40, .036), (0, -.376, .25, .036)):
        m += ball(r, 4, 2, flat(s.COAL), gloss=.4).at(T(x, y, z))
    for e in (1, -1):
        m += tube([(.32 * e, 0, .40), (.52 * e, -.04, .56), (.66 * e, -.06, .74)], (.03, .024, .015), 3, flat(s.TRUNK), gloss=.1)
    return m


HOUSE, MAN, BIG = (-.50, .36, 18), (.66, -1.16, -14), 1.22
there = T(HOUSE[0], HOUSE[1], GR) @ R('z', HOUSE[2]) @ np.diag([BIG, BIG, BIG, 1.])
town += house().at(there)
for x, y, k, seed in ((1.36, .46, 1.46, 1), (-1.36, -1.08, .72, 2), (.42, 1.62, .95, 3)):
    town += tree(k, seed).at(T(x, y, ground(math.hypot(x, y))))
# it makes room for a sticker
man = snowman().at(T(MAN[0], MAN[1], ground(math.hypot(*MAN[:2])) - .02) @ R('z', MAN[2]) @ np.diag([BIG, BIG, BIG, 1.]))
far = max(np.linalg.norm(m.t[..., :3], axis=-1).max() for m in (town, man))
print(f'  the town reaches {far:.2f} of {GLASS}')

glass = ball(GLASS, 16, 8, (lambda *_: (.5, .5)), lo=-45., gloss=1.)
foot, town, man, key = weld(foot), weld(town), weld(man), weld(key)
closed = turned([(0, -2.25), (2.06, -2.25)], 24, flat(s.DARK)).at(R('y', 0))
toy.whole(foot, ball(GLASS, 24, 12, flat(s.SNOW)))      # the glass closes it
toy.whole(town, turned([(0, -2.32), (1.86, -2.32)], 20, flat(s.DARK)))
toy.whole(key)
toy.part('FOOT', foot, near=[key.at(T(0, 0, KEY))] * 0)
toy.part('KEY', key, reach=.5)
toy.part('TOWN', town, near=[man], reach=1.1)
toy.part('MAN', man, near=[town], reach=1.1)
toy.part('LAMPS', lamps().at(there), painted=True)
toy.glass('GLASS', glass)
# a sticker: one centimetre high and wide, upright on its lower edge, seen from both sides
toy.glass('STICKER', Mesh().face([(-.5, 0, 0), (.5, 0, 0), (.5, 0, 1), (-.5, 0, 1)], [(0, 1), (1, 1), (1, 0), (0, 0)], gloss=1))
# the next one lies on the mat
toy.shadow('STICKER_SHADE', [(-.45, -.45), (.45, -.45), (.45, .45), (-.45, .45)], room=.5)
toy.picture('CLEAR', np.full((8, 8, 4), (.8, .8, .8, .07)), 'la4')

# ---- A flake
yy, xx = np.mgrid[:16, :16] + .5 - 8
edge = np.hypot(xx, yy) + .7 * np.sin(3 * np.arctan2(yy, xx) + 1)
toy.g.sprite('FLAKE', np.dstack([np.ones((16, 16, 3)), np.clip((6.6 - edge) / 1.6, 0, 1)]), 'rgba4')

# a bubble of air: dark where the light does not come through its wall, bright where it does
yy, xx = (np.mgrid[:16, :16] + .5 - 8) / 7
far = np.hypot(xx, yy)
lit = np.exp(-((xx + .38) ** 2 + (yy + .42) ** 2) / .045) + .55 * np.exp(-((far - .72) / .13) ** 2) * np.clip(xx * .6 + yy * .8, 0, 1)
wall_ = np.exp(-((far - .90) / .13) ** 2)
white = lit / np.maximum(lit + .55 * wall_, 1e-6)
toy.g.sprite('AIR', np.dstack([np.stack([20 + 225 * white, 52 + 200 * white, 46 + 200 * white], -1) / 255, np.clip(lit + .55 * wall_, 0, 1) * np.clip((1.06 - far) * 7, 0, 1)]), 'rgba4')


# ---- What the eye sees through the empty water: the mat, bent and upside down, and the room in the rim
def behind(name, at, turn, tip, n=126):
    """`at`, `turn`, `tip` as in the Rust file (`Hold`)"""
    spec = importlib.util.spec_from_file_location('cassette_paint', HERE.parents[1] / 'cassette/paint.py')
    paint = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(HERE.parents[1] / 'cassette'))
    spec.loader.exec_module(paint)
    mat = np.asarray(paint.mat(), float)
    rot = (R('x', math.degrees(tip)) @ R('z', math.degrees(turn)))[:3, :3]
    k = 2
    v, u = (np.mgrid[:n * k, :n * k] + .5) / (n * k) * 2 - 1
    far = -at[2]
    wide = GLASS * far / math.sqrt(far * far - GLASS * GLASS)
    p = np.stack([u * wide, -v * wide, np.zeros_like(u)], -1) @ rot
    eye = -np.asarray(at, float) @ rot
    d = unit(p - eye)
    b = (d @ eye)
    hit = np.maximum(b * b - (eye @ eye - GLASS ** 2), 0)
    q = eye + d * (-b - np.sqrt(hit))[..., None]
    nrm = unit(q)
    bend = lambda d, m, r: r * d + (r * -(d * m).sum(-1) - np.sqrt(np.maximum(1 - r * r * (1 - (d * m).sum(-1) ** 2), 0)))[..., None] * m
    face = np.clip(-(d * nrm).sum(-1), 0, 1)
    fres = .02 + .98 * (1 - face) ** 5
    w = unit(bend(d, nrm, 1 / 1.33))
    q2 = q - 2 * (q * w).sum(-1)[..., None] * w
    e = unit(bend(w, -unit(q2), 1.33))

    def room(o, d):
        low = d[..., 2] < -.02
        t = np.where(low, (MAT - o[..., 2]) / np.where(low, d[..., 2], -1), 0)
        x, y = o[..., 0] + d[..., 0] * t, o[..., 1] + d[..., 1] * t
        n_ = mat.shape[0]
        c = np.stack([map_coordinates(mat[..., i], [(2 - y / 20) * n_ % n_, (x / 20 + 2) * n_ % n_], order=1, mode='wrap') for i in range(3)], -1) * 255
        # the room begins as softly as on both screens (`room::GROUND`), or the globe looks half empty; above it is lighter
        k, up = np.exp(-t / 45)[..., None], np.clip(d[..., 2], 0, 1)[..., None]
        ground = np.array((44, 116, 97.))
        return np.where(low[..., None], c * k + ground * (1 - k), ground * (1 - up) + np.array((176, 204, 192)) * up)
    c = room(q2, e) * np.array((.90, .97, .97))
    back = d - 2 * (d * nrm).sum(-1)[..., None] * nrm
    c = c * (1 - fres[..., None]) + room(q, back) * fres[..., None]
    a = np.clip((1 - np.hypot(u, v)) * n * k / 2, 0, 1)
    im = np.dstack([np.clip(c, 0, 255) / 255, a]).reshape(n, k, n, k, 4).mean((1, 3))
    toy.g.sprite(name, im, 'rgba8')


behind('BEHIND', (0, .75, -29.5), .42, -1.10)
behind('BEHIND_LOW', (0, 2.76, -26.2), 0, -1.33)

# ---- Its shadow: every ring of it thrown on the mat, away from the light; `room::shadow` moves it by .35 of the way itself
L = np.array((-.42, .28))
dots = [circle(FOOT, 24)] + [circle(math.sqrt(9 - z * z), 16) - L * (z - MAT - .35) / .92 * .8 for z in (-1.5, 0, 1.5, 2.6)]
dots = np.concatenate(dots)
SHADED = (dots.min(0) + dots.max(0)) / 2                 # its middle: SHADED in crates/view/src/toy/globe.rs
print('  SHADED:', SHADED.round(2))
toy.shadow('SHADE', dots[ConvexHull(dots).vertices] - SHADED)
toy.save()
