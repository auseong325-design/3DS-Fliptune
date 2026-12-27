# SPDX-License-Identifier: MIT
"""Makes assets/viewer.ftg:   bash tools/newtoy.sh viewer
The viewer lies on its light side, the eyepieces up. Origin: the middle of the disc (89 mm, seven pairs of pictures 63 mm apart, as the
common discs of its years), y towards the slot, z towards the eye. What one sees inside is a small theatre of cut card, with the cover
as a hoarding in it: its origin is the middle of the window that one looks through."""
import math
import sys
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
sys.path[:0] = [str(Path(__file__).resolve().parents[2] / k) for k in ('tools/art', 'art/face')]
from form import Mesh, R, T, ball, block, box, circle, outward, plate, pushed, rounded, shade, solid, tube, turned, unit, wall, weld
import theatre
import word
from stuff import Paint, noise
from toy import Toy

CM = 21                                                 # as many points as the lower screen shows
YELLOW, PALE = (206, 156, 58), (234, 208, 150)
BROWN, RUBBED = (76, 50, 40), (138, 104, 84)
EYE = 3.15                                              # middle of an eyepiece; also where the pictures lie on the disc
TOP, FOOT, LIGHT = 2.75, -4.95, -2.7                    # upper and lower edge of the body, its light side
FACE, MASK, IMAGE = 1.2, 1.7, 1.55                      # the body, the brown frame, the picture that the lens shows
RIM, LENS = 2.75, 1.47
DISC, CARD = 4.45, .04                                  # radius, half its thickness
SLOT = 4.65                                             # half its width
STEP = 2 * math.pi / 7
CAPTION = (0, 1.69, 3.4, .60)                           # window for the title: middle, width, height
PIVOT, HOUSE = (3.0, .2, .15), (6.02, 6.5)              # axis of the lever; its housing on the right side, from where to where
toy = Toy('viewer')


def fillet(p, r, k=4):
    """A polygon with its corners made round, counter-clockwise; hollow corners too"""
    p, out = np.asarray(p, float), []
    for i, q in enumerate(p):
        a, b = unit(p[i - 1] - q), unit(p[(i + 1) % len(p)] - q)
        half = math.acos(np.clip(a @ b, -1, 1)) / 2
        if r[i] <= 0:
            out.append(q)
            continue
        c = q + unit(a + b) * r[i] / math.sin(half)
        u, v = q + a * r[i] / math.tan(half) - c, q + b * r[i] / math.tan(half) - c
        a0, a1 = math.atan2(u[1], u[0]), math.atan2(v[1], v[0])
        d = (a1 - a0 + math.pi) % (2 * math.pi) - math.pi
        out += [c + r[i] * np.array((math.cos(a0 + d * j / k), math.sin(a0 + d * j / k))) for j in range(k + 1)]
    return np.array(out)


BODY = fillet([(6.1, TOP), (SLOT, TOP), (-SLOT, TOP), (-6.1, TOP), (-6.1, -1.9), (-4.75, FOOT), (4.75, FOOT), (6.1, -1.9)],
              [1.2, 0, 0, 1.2, 1.8, 1.6, 1.6, 1.8], 4)
FRAME = fillet([(5.55, 2.3), (-5.55, 2.3), (-5.55, -2.35), (-1.75, -2.35), (0, -.35), (1.75, -2.35), (5.55, -2.35)],
               [1.9, 1.9, 1.9, .55, .9, .55, 1.9], 5)
SCREWS = (4.72, -3.45)                                  # they hold the two halves together
TAPE = (1.40, -4.17, 3.1, .52)                          # the name on it: middle, width, height


def name(p, x, y, high):
    """The name of the family as on its icon, `high` cm a capital: smooth, for something that was printed. Two masks: letters, outline"""
    m, k = word.ink()[:, word.letters()[0][3][0]:].astype(float), 8        # from the F on
    m = gaussian_filter(np.pad(m, 4).repeat(k, 0).repeat(k, 1), 1.1 * k)
    row = high / 20                                     # cm
    h, w = m.shape
    u, v = (p.x - x) / row * k + w / 2, (y - p.y) / row * k + (4 + word.ABOVE + 10) * k
    inside = (u >= 0) & (u < w - 1) & (v >= 0) & (v < h - 1)
    got = np.where(inside, m[np.clip(v, 0, h - 1).astype(int), np.clip(u, 0, w - 1).astype(int)], 0)
    # how steep the blurred edge is, in the middle and further out: soft over one point of the picture
    return [np.clip((got - at) * soft + .5, 0, 1) for at, soft in ((.5, 3), (.07, 9))]


def lay_tape(p):
    """Embossed label tape: the owner's name and class. It lies flat: as a body of its own it had steps for edges on the upper screen"""
    x, y, w, h = TAPE
    p.under(p.area(x - w / 2, y - h / 2, x + w / 2, y + h / 2, .03), .06, .45)
    p.box(x - w / 2, y - h / 2, x + w / 2, y + h / 2, (36, 78, 138), .03)
    p.box(x - w / 2 + .03, y + h / 2 - .07, x + w / 2 - .03, y + h / 2 - .02, (84, 126, 184), .02, .8)
    m = p.lettering(x - .02, y, 'SOMI 3-2', 'Galmuri11-Bold', 1)
    p.lay(np.clip(np.roll(m, 1, 0) + np.roll(m, 1, 1), 0, 1) * (1 - m), (96, 134, 186), .8).lay(m, (236, 240, 244))
    return p.box(x - 1.39, y - .14, x - 1.33, y + .14, (170, 192, 220), k=.7)


def front_paint():
    p = Paint(12.3, 7.8, CM, YELLOW, seed=3, at=(0, (TOP + FOOT) / 2)).grain(.03, .045)
    m = p.mask(lambda d, q: d.polygon([q(*v) for v in FRAME], 255))
    p.under(m, .16, .38)
    letters, outline = name(p, 0, -2.99, 1.06)
    p.lay(np.roll(outline, 1, 0), (92, 40, 26), .9).lay(outline, (92, 40, 26), .95).lay(letters, (246, 233, 200))
    p.text(-2.62, -4.16, '입체경', 'Galmuri11-Bold', 1, (96, 58, 36))
    for k in (-1, 1):
        p.under(p.round(k * SCREWS[0], SCREWS[1], .24), .07, .45)
    inner = p.mask(lambda d, q: d.polygon([q(*v) for v in pushed(BODY, outward(BODY), .42)], 255))
    corner = np.clip(1 - (np.hypot(np.maximum(np.abs(p.x) - 4.6, 0) / 1.5, (p.y - np.where(p.y > -1, 2.75, -4.4)) / 1.2)), 0, 1)
    p.worn(np.clip((1 - inner) * (.7 + corner), 0, 1), PALE, .75)
    hand = np.exp(-((np.abs(p.x) - 5.0) / 1.0) ** 2 - ((p.y + 2.9) / 1.0) ** 2)     # where the thumbs lie
    p.worn(hand * .5, PALE, .35, 5)
    p.scratches(24, PALE, (.2, 1.5), .5, 1 - m)
    return lay_tape(p.scratches(9, (150, 104, 40), (.2, .9), .5, 1 - m))


def mask_paint():
    p = Paint(11.2, 4.75, CM, BROWN, seed=9, at=(0, -.02)).grain(.05, .07)
    for x in (-EYE, EYE):
        p.under(p.round(x, 0, 1.98), .14, .45)
    x, y, w, h = CAPTION
    p.under(p.area(x - w / 2, y - h / 2, x + w / 2, y + h / 2, .1), .05, .3)
    p.pressed(0, .62, '3-D', 'Galmuri11-Bold', 1, k=.8)
    edge = 1 - p.mask(lambda d, q: d.polygon([q(*v) for v in pushed(FRAME, outward(FRAME), .30)], 255))
    return p.worn(edge * .9, RUBBED, .6).scratches(9, RUBBED, (.2, .8), .4)


def screw_paint():
    p = Paint(.5, .5, 24, (164, 166, 170), seed=30).disc(0, 0, .15, (150, 153, 158))
    return p.box(-.15, -.03, .15, .03, (58, 58, 64)).box(-.03, -.15, .03, .15, (58, 58, 64))


def under_paint():
    p = Paint(12.2, 7.7, 9, YELLOW, seed=26, at=(0, (TOP + FOOT) / 2)).grain(.03, .05)
    p.text(0, -4.1, 'MADE IN KOREA', 'Galmuri9', 1, (112, 72, 36))
    return p.scratches(24, PALE, (.4, 2.), .4).worn(p.rim(.4), PALE, .5)


def side_paint(low):
    """The wall all round, or `low`: the lower one, which the upper screen shows"""
    p = Paint(9.6, 3.9, 20, YELLOW, seed=20, at=(0, (LIGHT + FACE) / 2)) if low else Paint(30, 3.9, 8, YELLOW, seed=24, at=(15, (LIGHT + FACE) / 2))
    p.grain(.03, .05)
    if low:
        for i in range(23):                             # ribs for the fingers
            x = (i - 11) * .36
            p.relief(p.area(x - .08, -2.15 + abs(x) * .12, x + .08, -.5, .08), .55).under(p.area(x - .08, -2.15 + abs(x) * .12, x + .08, -.5, .08), .05, .22)
    p.worn(np.clip(1 - np.abs(p.y - 1.05) / .22, 0, 1), PALE, .6)
    p.worn(np.clip(1 - np.abs(p.y - .14) / .10, 0, 1), PALE, .4)
    return p.scratches(6 if low else 20, PALE, (.2, 1.2), .35)


def disc_paint():
    """Card with fourteen windows; the number of a picture stands on top while it is in its place"""
    p = Paint(8.96, 8.96, 24, (238, 229, 205), seed=41).grain(.012, .02)
    r, a = np.hypot(p.x, p.y), np.arctan2(p.y, p.x)
    p.a *= (1 - .05 * np.clip(r - 3.4, 0, 1))[..., None] * np.array((1, .99, .95))
    p.disc(0, 0, 2.34, (50, 104, 122)).disc(0, 0, 2.22, (238, 229, 205)).disc(0, 0, 2.14, (50, 104, 122))
    p.disc(0, 0, .98, (238, 229, 205))
    arc(p, 'FLIPTUNE', 1.62, 90, 15.5, (244, 236, 214))
    arc(p, '입체그림7장면', 1.62, 270, -19, (238, 198, 104))
    p.text(0, .66, 'DISC', 'Galmuri9', 1, (50, 104, 122))
    for k in range(7):
        q = math.pi / 2 + k * STEP
        p.text(4.02 * math.cos(q), 4.02 * math.sin(q), str(k + 1), 'Galmuri11-Bold', 1, (196, 62, 44), turn=math.degrees(k * STEP))
    for i in range(14):
        q = i * STEP / 2
        x, y = p.x * math.cos(q) + p.y * math.sin(q), p.y * math.cos(q) - p.x * math.sin(q)
        d = np.maximum(np.abs(x - EYE) - .60, np.abs(y) - .58)
        p.a = p.a * (1 - .25 * np.exp(-np.maximum(d, 0) / .05))[..., None]
        p.lay(np.clip(.5 - d * p.cm, 0, 1), (34, 30, 34))
    p.disc(0, 0, .36, (120, 112, 98)).disc(0, 0, .30, (30, 27, 26))
    p.box(-.09, .25, .09, .52, (30, 27, 26))
    thumb = np.exp(-((p.x - 2.6) / .8) ** 2 - ((p.y - 3.4) / .5) ** 2)
    p.lay(np.clip(thumb * (.6 + noise(p.w, p.h, 3, 44)), 0, 1), (168, 146, 108), .22)
    return p.worn(np.clip((r - 4.28) / .15, 0, 1), (206, 190, 156), .7)


def arc(p, text, r, middle, step, colour):
    n = len(text)
    for i, c in enumerate(text):
        a = middle - (i - (n - 1) / 2) * step
        up = a - 90 if step > 0 else a + 90
        p.text(r * math.cos(math.radians(a)), r * math.sin(math.radians(a)), c, 'Galmuri11-Bold', 1, colour, turn=up)


MOODS = [((148, 196, 214), (92, 138, 104), (66, 108, 74)), ((240, 176, 118), (172, 98, 84), (122, 64, 70)), ((62, 74, 124), (48, 62, 92), (34, 44, 66))]


def view_paint(sky, far, near):
    """The theatre as small as the lens shows it on the table; above and below it the dark film"""
    p = Paint(2.3, 2.56, 18, (22, 20, 24), seed=60)
    f = p.area(-1.04, -1.04, 1.04, 1.04, .12)
    p.lay(f, sky)
    p.lay(f * np.clip((.05 + .16 * np.sin(p.x * 2.6 + .6) - p.y) * p.cm + .5, 0, 1), far)
    p.lay(f * np.clip((-.62 + .10 * np.sin(p.x * 3.4 + 2) - p.y) * p.cm + .5, 0, 1), near)
    return p


# around the body: how far each corner lies along it
long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([BODY, BODY[:1]]), axis=0), axis=1))])
long /= long[-1]
low = [i for i, v in enumerate(BODY) if abs(v[1] - FOOT) < 1e-6]

s = toy.skins((512, 256), FRONT=front_paint(), MASK=mask_paint(), SIDE=side_paint(False), LOW=side_paint(True), UNDER=under_paint(), SCREW=screw_paint(),
              VIEW0=view_paint(*MOODS[0]), VIEW1=view_paint(*MOODS[1]), VIEW2=view_paint(*MOODS[2]),
              CUP=Paint(2, .5, 12, (46, 40, 42), seed=70).grain(.04, .05), BALL=(190, 58, 42), BRASS=(176, 140, 72), SHADY=(120, 86, 36), DARK=(24, 22, 24), HOLLOW=(17, 15, 17),
              CREAM=(240, 232, 210), MILK=(218, 220, 210), HOUSE=(66, 44, 36), CARD=(206, 194, 166), STEEL=(150, 153, 158), BLANK=(255, 255, 255))
d = toy.skins((256, 256), 'DISC_ATLAS', FACE=disc_paint())


# ---- the body
def rows(p, n, steps, uv, part=None, **k):
    """Walls one above the other: (how far inwards, z, how much the normal looks up). `part`: only along these corners"""
    m, close = Mesh(), part is None
    part = range(len(p)) if close else part
    for (a, z0, n0), (b, z1, n1) in zip(steps, steps[1:]):
        m += wall(pushed(p, n, a)[part], n[part], z0, z1, lambda i, t, z0=z0, z1=z1: uv(i, z0 + (z1 - z0) * t), close=close, n0=n0, n1=n1, q=pushed(p, n, b)[part], **k)
    return m


def body_mesh():
    n = outward(BODY)
    n = np.where(np.abs(BODY[:, 1:] - TOP) < 1e-6, (0, 1), n)
    k = len(BODY)
    m, rest = Mesh(), [(low[-1] + j) % k for j in range(k - (low[-1] - low[0]) + 1)]
    for part, side in ((low, lambda i, z: s.LOW(BODY[low[min(i, len(low) - 1)]][0], z)), (rest, lambda i, z: s.SIDE((i % len(rest)) * 30 / len(rest), z))):
        m += rows(BODY, n, [(.32, LIGHT, -1.4), (.10, LIGHT + .10, -.8), (0, LIGHT + .32, 0), (0, -.17, 0), (.05, -.12, .8)], side, part, gloss=.42)
        m += rows(BODY, n, [(.05, .12, -.8), (0, .17, 0), (0, FACE - .34, 0), (.10, FACE - .10, .8), (.34, FACE, 1.4)], side, part, gloss=.42)
    under = pushed(FRAME, outward(FRAME), .45)
    m += plate(pushed(BODY, n, .34), FACE, 1, s.FRONT, [under], 9, .10, gloss=.40)
    for x in (-1, 1):
        m += screw().at(R('z', 20 + 25 * x)).at(T(SCREWS[0] * x, SCREWS[1], FACE))
    back = pushed(BODY, n, .32)
    m += plate(back[::-1] * (-1, 1), -LIGHT, 1, lambda x, y: s.UNDER(x, y), (), 9, gloss=.4).at(R('y', 180))
    for x in (-EYE, EYE):                               # two milky panes let the light in
        m += block(4.2, 5.2, .16, .5, lambda f, x_, y_: s.MILK.flat, .05, 2, 9, gloss=.7).at(T(x * .78, -.7, LIGHT - .03))
    # the slot runs between the halves; all the way round the seam is a narrow groove
    in_, y0, y1 = pushed(BODY, n, .05), 1.2, TOP - .05
    i0, i1 = (int(np.flatnonzero((np.abs(BODY - (x, TOP)) < 1e-6).all(1))[0]) for x in (-SLOT, SLOT))
    way = [(i0 + j) % k for j in range((i1 - i0) % k + 1)]
    m += wall(in_[way], n[way], -.12, .12, lambda i, t: s.SHADY.flat, close=False, gloss=.2)
    for q in ([(-SLOT, y0, -.12), (SLOT, y0, -.12), (SLOT, y1, -.12), (-SLOT, y1, -.12)], [(-SLOT, y1, .12), (SLOT, y1, .12), (SLOT, y0, .12), (-SLOT, y0, .12)],
              [(-SLOT, y0, .12), (SLOT, y0, .12), (SLOT, y0, -.12), (-SLOT, y0, -.12)], [(-SLOT, y1, .12), (-SLOT, y0, .12), (-SLOT, y0, -.12), (-SLOT, y1, -.12)],
              [(SLOT, y0, .12), (SLOT, y1, .12), (SLOT, y1, -.12), (SLOT, y0, -.12)]):
        m.face(q, s.HOLLOW.flat, gloss=.1)
    return m


def mask_mesh():
    n = outward(FRAME)
    x, y, w, h = CAPTION
    cap = rounded(w, h, .1, 1, x, y)
    holes = [circle(1.9, 11, -EYE), circle(1.9, 11, EYE), cap[0]]
    house = lambda i, z: s.HOUSE.flat
    m = rows(FRAME, n, [(0, FACE - .02, 0), (0, MASK - .22, 0), (.07, MASK - .07, .8), (.22, MASK, 1.4)], house, gloss=.45)
    m += plate(pushed(FRAME, n, .22), MASK, 1, s.MASK, holes, 9, .10, gloss=.42)
    m += wall(*cap, FACE + .05, MASK, lambda i, t: s.DARK.flat, inward=True, gloss=.2)
    m += plate(cap[0], FACE + .05, 1, lambda x, y: s.DARK.flat, (), 9, gloss=.1)
    for x in (-EYE, EYE):
        cup = [(1.98, MASK - .03), (1.96, MASK + .14), (1.85, RIM - .12), (1.72, RIM), (1.58, RIM - .05), (LENS, 2.28), (LENS, 1.45), (0, 1.45)]
        skin = lambda i, t, x, y: s.HOLLOW.flat if i > 4 else s.CUP.part(t, i / 5)
        m += turned(cup, 22, skin, (5, 6), gloss=.3).at(T(x))
    return m


def screw():
    return turned([(.24, -.02), (.20, .05), (0, .06)], 8, lambda i, t, x, y: s.SCREW(x, y), (1, ), gloss=.9)


def house_mesh():
    """The housing of the lever, screwed to the right side: a slot with a dark floor"""
    turn = np.array([(0, 0, 1, HOUSE[0]), (1, 0, 0, PIVOT[1]), (0, 1, 0, PIVOT[2]), (0, 0, 0, 1.)])
    deep = HOUSE[1] - HOUSE[0]
    slot = rounded(1.72, .42, .2, 2)
    skin = lambda *a: s.HOUSE.flat
    m = solid(*rounded(3.3, 1.25, .3, 2), 0, deep, .10, skin, skin, skin, 9, holes=[slot[0]], gloss=.45)
    m += wall(*slot, .0, deep, lambda i, t: s.DARK.flat, inward=True, gloss=.1)
    m += plate(slot[0], .03, 1, lambda x, y: s.HOLLOW.flat, (), 9, gloss=.1)
    for u in (-1.28, 1.28):
        m += screw().at(T(u, 0, deep))
    return m.at(turn)


def lever_mesh():
    """Brass, the origin on its axis inside the viewer, pointing to the right"""
    arm = tube([(3.08, 0, 0), (3.6, 0, 0), (4.35, 0, 0)], (.15, .15, .12), 8, lambda t, a: s.BRASS.flat, gloss=1)
    collar = turned([(.12, 0), (.23, .0), (.23, .10), (.12, .14)], 10, lambda *a: s.BRASS.flat, (1, 2), gloss=1).at(R('y', 90)).at(T(4.02))
    return arm + collar


def knob_mesh():
    return ball(.44, 14, 8, lambda i, t, x, y: s.BALL.flat, gloss=.8).at(R('y', 90)).at(T(4.52))


# ---- a disc, and what the lenses show of it
def disc_mesh():
    edge = circle(DISC, 44)
    m = plate(edge, CARD, 1, d.FACE, (), 9, gloss=.12)
    m += plate(edge[::-1] * (-1, 1), CARD, 1, lambda x, y: d.FACE(-x, -y * .999), (), 9, gloss=.12).at(R('y', 180))
    return m + wall(edge, edge / DISC, -CARD, CARD, lambda i, t: d.FACE(3.9, 1.0), gloss=.1)


def sheet(w, h, uv, z=0., x=0., y=0., **k):
    m = Mesh()
    p = [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]
    return m.face([(x + a, y + b, z) for a, b in p], [uv(a, b) for a, b in p], **k)


def case_parts(case, near, flat):
    """Shade the closed case once. A face pointing away from every corner of a box is invisible throughout it.
    The boxes include both eyes at full depth, tilt and the lever's kick. Keep every face for arbitrary views."""
    case = shade(case, [case, *near], 1.0, only=flat)
    a, b, c = case.t[:, :, :3].transpose(1, 0, 2)
    n = np.cross(b - a, c - a)

    def facing(low, high):
        far = np.where(n >= 0, high, low)
        return ((far - a) * n).sum(axis=1) >= -.2 * np.linalg.norm(n, axis=1)

    hand = facing((-.5, -2, 37), (1.5, 0, 40))
    eye = facing((-8.5, -25, 25), (2.5, -14, 33))
    for name, keep in [('BODY', hand & eye), ('GRIP', hand & ~eye), ('SIDE', eye & ~hand), ('BACK', ~eye & ~hand)]:
        toy.part(name, Mesh(case.t[keep]), painted=True)


body, mask, house, lever, knob, disc = body_mesh(), mask_mesh(), house_mesh(), lever_mesh(), knob_mesh(), disc_mesh()
arm = lambda a: (lever + knob).at(R('z', a)).at(T(*PIVOT))
for a, up in ((9, 0), (-9, 0), (0, 5)):
    toy.whole(body, mask, house, arm(a), disc.at(T(0, up)))
for m in (body + mask + house, lever, knob, disc):
    toy.whole(m)
flat_top = lambda c: ~((np.abs(c[:, 2] - FACE) < .01) & (c[:, 5] > .8) | (np.abs(c[:, 2] - MASK) < .01) & (c[:, 5] > .8))
case_parts(weld(body + mask + house), [arm(9), disc], flat_top)
toy.part('LEVER', lever, painted=True)
toy.part('KNOB', knob, painted=True)
toy.part('DISC', weld(disc), painted=True)
unit_uv = lambda a, b: (a + .5, .5 - b)
for i, v in enumerate((s.VIEW0, s.VIEW1, s.VIEW2)):
    toy.part(f'VIEW{i}', sheet(2.3, 2.56, v), painted=True)
toy.part('PICTURE', sheet(1, 1, unit_uv), painted=True)                             # a cover, 1 x 1 cm
for i, side in enumerate('LR'):                                                     # what a lens has room for of the picture of one eye
    toy.part(f'PICTURE_{side}', sheet(1, 1, lambda a, b, i=i: ((i + .164 + .672 * (a + .5)) / 2, .75 * (.01 + .98 * (.5 - b)))), painted=True)
toy.part('BLANK', sheet(1, 1, lambda a, b: s.BLANK.flat), painted=True)
toy.part('MILK', plate(rounded(2.08, 2.08, .14, 2)[0], 0, 1, lambda a, b: s.MILK.flat, (), 9), painted=True)       # the milky pane behind the film
toy.part('TITLE', sheet(CAPTION[2], CAPTION[3], lambda a, b: s.CREAM.flat, y=CAPTION[1]), painted=True)
toy.glass('GLASS', sum((turned([(1.51, 2.38), (1.05, 2.45), (.55, 2.49), (0, 2.50)], 16, lambda *a: (.5, .5), gloss=1).at(T(x)) for x in (-EYE, EYE)), Mesh()))
pane = np.zeros((8, 8, 4)) + (.62, .62, .62, .16)
toy.picture('PANE', pane, 'la4')
toy.shadow('SHADE', BODY, .9)
toy.shadow('SHADE_DISC', circle(DISC, 30), .9)
rim = circle(DISC, 60)
toy.shadow('SHADE_RIM', rim[rim[:, 1] > 1.6] - (0, 3), 1.1, 4)

theatre.build(toy)
toy.save()
