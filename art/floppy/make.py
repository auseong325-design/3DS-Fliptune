# SPDX-License-Identifier: MIT
"""Makes assets/floppy.ftg:   bash tools/newtoy.sh floppy
The disk after ECMA-125 (90.0 x 94.0 x 3.3 mm), its middle in the origin, the shutter towards +y, the label up. The drive after the
common size of its years (101.6 x 25.4 x 146 mm): the origin in the middle of its slot, on the plane of its front, the slot along x."""
import math
import sys
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, block, box, circle, outward, plate, pushed, rounded, turned, unit, wall
from stuff import Paint, mix, noise
from toy import Toy

W, H, D = 9.0, 9.4, .33
CM = 21                                                 # as many points as the lower screen shows of the disk
BLUE, PALE, PAPER, RED = (50, 80, 148), (132, 152, 190), (241, 234, 214), (196, 66, 50)
AXIS = -.15                                             # middle of the hub and of the film
WINDOW = (-.45, 1.80, .45, 4.18)                        # where the heads reach the film
LOCK, DENSE = (4.0, -3.83), (-4.0, -3.83)               # the hole with the slider, the hole that says "HD"
BED = (-3.65, 1.30, 2.45, 4.7)                          # the shutter runs in it
SHUT = (4.75, 1.45)                                     # width and lower edge of the shutter; its right edge is the origin of its x
LABEL = (-3.55, -4.7, 3.55, .86)
HOLE = 1.325                                            # around the hub, on the back
toy = Toy('floppy')


def shell(front):
    p = Paint(W, H, CM if front else 14, BLUE, seed=1 if front else 30).grain(.035, .05)
    s = 1 if front else -1                              # the back is seen from behind: x the other way
    area = lambda b, r=0.: p.area(min(s * b[0], s * b[2]), b[1], max(s * b[0], s * b[2]), b[3], r)
    bed = area((BED[0], BED[1], BED[2], 5))
    p.times(bed, .86).under(bed, .05, .35, outside=False).relief(bed, .35, raised=False)
    p.scratches(26, (92, 116, 172), (.3, 1.4), .55, bed)
    p.under(area(WINDOW), .10, .35)
    for x, y in (LOCK, DENSE):
        p.under(p.area(s * x - .2, y - .2, s * x + .2, y + .2), .07, .4)
    if front:
        l, b, r, t = LABEL
        paper = p.area(l, b - 1, r, t, .16)
        p.relief(p.area(l - .10, b - 1, r + .10, t + .10, .2), .4, raised=False).under(paper, .07, .45)
        p.lay(paper, PAPER)
        band = p.area(l, t - .74, r, t, .16) * paper
        p.lay(np.where(p.y < t - .74, 0, paper) * band, RED)
        p.text(l + .22, t - .40, 'HIGH DENSITY', 'Galmuri11-Bold', 1, (250, 238, 214), 'lm')
        p.text(r - .22, t - .40, '1.44MB', 'Galmuri9', 1, (250, 238, 214), 'rm')
        for i in range(4):                              # to write on
            p.box(l + .25, t - 1.62 - i * .88, r - .25, t - 1.62 - i * .88 + 1 / CM, (172, 178, 186))
        p.text(l + .28, b + .27, 'MADE IN KOREA', 'Galmuri9', 1, (150, 144, 130), 'lm')
        p.text(r - .28, b + .27, 'No.', 'Galmuri9', 1, (150, 144, 130), 'rm')
        n = noise(p.w, p.h, .7, 77) * .012 + noise(p.w, p.h, 9, 78) * .018
        p.times(paper, (1 + n)[..., None])
        sun = np.clip(1 - np.hypot((p.x + 3.4) / 4.4, (p.y + 4.6) / 3.0), 0, 1) * paper
        p.a *= 1 - sun[..., None] * np.array((.03, .08, .20))
        curl = np.clip(1 - np.hypot((p.x - 3.5) / .5, (p.y - .8) / .4), 0, 1) * paper
        p.lay(curl, (252, 246, 230), .7)
        p.pressed(3.42, 3.62, 'HD', k=.55)
        p.relief(p.mask(lambda d, q: d.polygon([q(-4.24, 4.05), q(-3.86, 4.05), q(-4.05, 4.38)], 255)), .6)      # this way in
        free = 1 - np.maximum(paper, bed)
    else:
        deep = p.round(0, AXIS, HOLE + .12)
        p.relief(deep, .4, raised=False).under(p.round(0, AXIS, HOLE), .12, .4)
        l, b, r, t = LABEL
        paper = p.area(l, b - 1, r, -3.15)
        p.under(paper, .07, .4).lay(paper, PAPER)
        p.lay(p.area(l, -3.6, r, -3.52), RED)
        rail = p.area(s * LOCK[0] - .30, -4.6, s * LOCK[0] + .30, -3.55, .06)
        p.times(rail, .7).relief(rail, .5, raised=False)
        for x in (-2.9, 2.9):                           # pins of the mould
            p.relief(p.round(x, -2.5, .22), .35, raised=False)
        for x, y in ((-4.0, 3.13), (4.0, 3.13)):        # holes that hold it in the drive
            p.times(p.round(x, y, .19), .30).under(p.round(x, y, .19), .06, .3)
        p.pressed(0, -2.45, 'MF2HD', 'Galmuri9', 1, k=.5)
        free = 1 - np.maximum(np.maximum(paper, bed), deep)
    near = np.exp(-np.hypot(np.abs(p.x) - W / 2, np.abs(p.y) - H / 2) / .7)
    p.worn(np.clip(p.rim(.10) * .7 + p.rim(.22) * near, 0, 1) * free, PALE, .6)
    return p.scratches(14, (78, 104, 164), (.2, 1.2), .35, free)


def steel(front):
    p = Paint(SHUT[0], 4.72 - SHUT[1], CM if front else 14, (150, 153, 158), seed=50 + front, at=(-SHUT[0] / 2, (4.72 + SHUT[1]) / 2))
    p.brushed(.16).brushed(.10, (24, .7)).scratches(12, (126, 130, 138), (.3, 1.6), .5).worn(p.rim(.05), (186, 189, 194), .6)
    hole = p.area(-1.975, 1.75, -.775, 4.24)
    p.relief(p.area(-2.12, 1.62, -.63, 4.38, .1), .16, raised=False).under(hole, .05, .3)
    if front:
        p.lay(p.lettering(-4.45, 1.86, 'MF2HD', 'Galmuri9', 1, 'lm'), (84, 90, 104))
        p.box(-4.45, 2.14, -2.95, 2.14 + 1 / CM, (112, 118, 132))
        p.relief(p.area(-.36, 1.9, -.22, 4.3, .05), .22)
    return p


hub = Paint(3.3, 3.3, CM, (30, 29, 33), seed=60)
hub.disc(0, 0, 1.25, (92, 95, 102)).disc(0, 0, 1.21, (152, 155, 160)).disc(0, 0, .95, (122, 125, 131)).disc(0, 0, .91, (148, 151, 157))
for r_ in np.linspace(.3, 1.15, 9):                     # turned on a lathe
    ring = np.exp(-((np.hypot(hub.x, hub.y) - r_) / .02) ** 2)
    hub.lay(ring, (126, 130, 137), .6)
around = np.arctan2(hub.y, hub.x)                       # and light stands in the grooves like the hands of a clock
hub.a *= (1 + .16 * np.cos(2 * (around - .9)) * (np.hypot(hub.x, hub.y) < 1.2))[..., None]
hub.under(hub.area(-.2, -.2, .2, .2), .05, .3)
film = Paint(8.76, 8.76, 10, (58, 45, 41), seed=61)
rr = np.hypot(film.x, film.y)
film.a *= (1 + .10 * np.interp(rr, np.linspace(0, 6.3, 130), noise(130, 1, .8, 62)[0]))[..., None]
film.scratches(9, (84, 68, 60), (.4, 1.4), .4)

side = Paint(24, D, CM, BLUE, seed=70).grain(.03, .05)
side.box(-20, -.018, 20, .018, tuple(v * .55 for v in BLUE)).worn(side.rim(.09), PALE, .7)
s = toy.skins((512, 256), FRONT=shell(True), BACK=shell(False), SIDE=side, STEEL=steel(True), BEHIND=steel(False), HUB=hub, FILM=film,
              BARE=(182, 185, 191), DARK=(20, 21, 26), INNER=(30, 46, 86), SLIDER=(46, 47, 54), RIB=(84, 85, 94))

# ---- the disk
Z = D / 2
cut = .5                                                # one corner is cut off, so that it goes into the drive one way only
p, n = rounded(W, H, .2, 3)
ring_ = np.concatenate([p[~((p[:, 0] > 0) & (p[:, 1] > 0))], [(W / 2, H / 2 - cut), (W / 2 - cut, H / 2)]])
ring_ = ring_[np.argsort(np.arctan2(ring_[:, 1] / H, ring_[:, 0] / W))]
norm = outward(ring_)
around = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([ring_, ring_[:1]]), axis=0), axis=1))])
around = around / around[-1]
BEVEL = .05
face = pushed(ring_, norm, BEVEL)
square = lambda x0, y0, x1, y1: np.array([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
near_ = lambda q, r=.2: square(q[0] - r, q[1] - .175, q[0] + r, q[1] + .175)


def shell_mesh():
    m = Mesh()
    along = lambda z: (lambda i, t, z=z: s.SIDE.part(around[min(i, len(around) - 1)], z[0] + (z[1] - z[0]) * t))
    m += wall(face, norm, -Z, BEVEL - Z, along((0, .16)), n0=-1.4, n1=-.3, q=ring_, gloss=.42)
    m += wall(ring_, norm, BEVEL - Z, Z - BEVEL, along((.16, .84)), n0=-.3, n1=.3, gloss=.42)
    m += wall(ring_, norm, Z - BEVEL, Z, along((.84, 1)), n0=.3, n1=1.4, q=face, gloss=.42)
    holes = [square(*WINDOW), near_(LOCK), near_(DENSE)]
    m += plate(face, Z, 1, s.FRONT, holes, 9, .08, gloss=.34)
    flat = lambda i, t: s.INNER.flat
    out4 = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * .7
    mirror = lambda h: h[::-1] * (-1, 1)
    back = Mesh() + plate(mirror(face), Z, 1, s.BACK, [mirror(holes[0]), mirror(near_(LOCK)), mirror(near_(DENSE)), circle(HOLE, 24, 0, AXIS)], 9, .08, gloss=.36)
    c = circle(HOLE, 24, 0, AXIS)
    back += wall(c, unit(c - (0, AXIS)), .035, Z, flat, inward=True, gloss=.3)
    back += wall(square(*WINDOW), out4, .02, Z, flat, inward=True, gloss=.2)
    m += wall(square(*WINDOW), out4, .02, Z, flat, inward=True, gloss=.2)
    for h in (LOCK, DENSE):
        m += wall(near_(h), out4, -Z, Z, flat, inward=True, gloss=.2)
    m += back.at(R('y', 180))
    return m


def film_mesh():
    """The sheet between the two halves, and what of the hub is seen from behind"""
    m, k = Mesh(), 28
    out = circle(4.37, k)
    for up in (1, -1):
        m += plate(out if up > 0 else out, up * .016, up, lambda x, y: s.FILM(x * .99, y * .99), (), 3, gloss=.55)
    return m


def hub_mesh():
    h = turned([(1.62, .0), (1.26, .0), (1.21, .035), (0, .035)], 24, lambda i, t, x, y: s.HUB(x, y), (1, 2), gloss=1).at(T(0, 0, .05))
    for x0, y0, w, h_, a in ((-.2, -.2, .4, .4, 0), (-.40, .72, .80, .30, 0)):           # the square and the slot for the pin of the motor
        q = square(x0, y0, x0 + w, y0 + h_)
        h.face([(*v, .0865) for v in q], s.DARK.flat, gloss=.1)
    return h.at(R('y', 180))


def shutter_mesh():
    """One sheet of steel, bent around the upper edge: .25 mm thick, with a window in both sides"""
    m, w, y0, top, t = Mesh(), SHUT[0], SHUT[1], H / 2 + .03, .028
    hx0, hx1, hy0, hy1 = -1.975, -.775, 1.75, 4.24
    for f, skin in ((1, s.STEEL), (-1, s.BEHIND)):
        q = square(-w, y0, 0, top - .03)
        h = square(hx0, hy0, hx1, hy1)
        g = Mesh() + plate(q, Z + t, 1, skin, [h], 9, .10, gloss=1)
        bare = lambda i, t_: s.BARE.flat
        g += wall(h, np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * .7, Z - .01, Z + t, bare, inward=True, gloss=.8, rgb=(.62, .63, .66))
        for a, b, nn in ((q[0], q[1], (0, -1, .5)), (q[1], q[2], (1, 0, .5)), (q[3], q[0], (-1, 0, .5))):
            g.face([(*a, Z - .012), (*b, Z - .012), (*b, Z + t), (*a, Z + t)], s.BARE.flat, nn, rgb=(.86, .87, .9), gloss=1)
        # the bend: two narrow faces
        c = [(-w, top - .03, Z + t), (0, top - .03, Z + t), (0, top, Z - .01), (-w, top, Z - .01)]
        g.face(c, s.BARE.flat, [(0, .3, 1), (0, .3, 1), (0, 1, .3), (0, 1, .3)], gloss=1)
        g.face([(-w, top, Z - .01), (0, top, Z - .01), (0, top, 0), (-w, top, 0)], s.BARE.flat, (0, 1, 0), gloss=1)
        for x, nx in ((-w, -1), (0, 1)):                # its two narrow ends over the edge
            c = [(x, top - .03, Z + t), (x, top, Z - .01), (x, top, 0), (x, top - .06, 0), ]
            c = c if nx < 0 else c[::-1]
            g.face(c, s.BARE.flat, (nx, 0, 0), rgb=(.8, .8, .83), gloss=.8)
            c = [(x, top - .03, Z + t), (x, top - .06, 0), (x, top - .06, Z - .012), (x, top - .03, Z - .012)]
        if f > 0:
            m += g
        else:                                           # turned over, x stays where it is
            tri = g.t.copy()
            tri[..., 2] *= -1
            tri[..., 5] *= -1
            m += Mesh(tri[:, ::-1])
    return m


def slider_mesh():
    """The tongue that locks it, seen from both sides through its hole: origin in the middle of the hole"""
    m = block(.46, .52, .20, .04, lambda f, x, y: s.SLIDER.flat, .03, 1, 9, gloss=.5)
    for i in (-1, 0, 1):
        m += box(.34, .05, .05, s.RIB.flat, gloss=.6).at(T(0, i * .13, -.12))
    return m


# ---- the drive
DW, DH, DEEP, FRAME = 10.16, 2.54, 14.6, .60            # width, height, length, length of the plastic front
SLOT_UP = 1.70                                          # middle of the slot above its underside
SW, SH = 9.36, .58                                      # opening for the disk
CREAM, OLD = (214, 203, 174), (170, 158, 128)
UNDER, OVER = -SLOT_UP, DH - SLOT_UP
LAMP, KNOB = (-3.55, -1.02), (3.45, -1.0)               # on the front, from the middle of the slot
KNOB_SIZE = (1.36, .54)


def front_paint():
    p = Paint(DW, DH, 24, CREAM, seed=80, at=(0, (UNDER + OVER) / 2)).grain(.02, .035)
    slot = p.area(-SW / 2, -SH / 2, SW / 2, SH / 2, .05)
    thumb = p.area(-1.75, -.72, 1.75, .60, .3)          # the hollow for the thumb
    p.times(thumb, .955).relief(thumb, .22, raised=False)
    p.under(slot, .06, .45)
    knob = p.area(KNOB[0] - KNOB_SIZE[0] / 2 - .04, KNOB[1] - KNOB_SIZE[1] / 2 - .04, KNOB[0] + KNOB_SIZE[0] / 2 + .04, KNOB[1] + KNOB_SIZE[1] / 2 + .04, .05)
    p.under(knob, .06, .4)
    p.under(p.area(LAMP[0] - .27, LAMP[1] - .12, LAMP[0] + .27, LAMP[1] + .12, .03), .05, .4)
    p.pressed(-.02, -1.04, '3.5" 1.44MB', 'Galmuri9', 1, k=.4)
    y = np.clip((OVER - p.y) / DH, 0, 1)
    p.a *= 1 - (.05 * (1 - y))[..., None] * np.array((.2, .6, 1.6))      # yellower above, where the sun reached it
    p.worn(p.rim(.07), (236, 228, 204), .7)
    dirt = np.exp(-((p.x - KNOB[0]) / .9) ** 2 - ((p.y - KNOB[1] + .1) / .5) ** 2) * (.5 + noise(p.w, p.h, 3, 82))
    return p.lay(np.clip(dirt, 0, 1), (150, 138, 112), .28).scratches(8, (186, 174, 146), (.2, .9), .5)


def lid_paint():
    """The zinc-plated cover: sheet metal with spangles, a sticker, stamped ribs"""
    p = Paint(DW, DEEP - FRAME, 12, (150, 153, 156), seed=90, at=(0, (DEEP + FRAME) / 2))
    g = np.random.default_rng(91)
    q = g.uniform(0, 1, (420, 2)) * (p.w, p.h)
    yy, xx = np.mgrid[:p.h, :p.w]
    which = np.hypot(xx[..., None] - q[:, 0], yy[..., None] - q[:, 1]).argmin(2)
    p.a *= (1 + gaussian_filter(g.uniform(-.022, .022, 420)[which], .8))[..., None]            # crystals of zinc
    for x in (-3.9, 3.9):
        p.relief(p.area(x - .25, 2.6, x + .25, 13.4, .25), .28)
    for x, y in ((-4.6, 1.3), (4.6, 1.3), (-4.6, 13.9), (4.6, 13.9)):
        p.disc(x, y, .26, (118, 121, 126)).disc(x, y, .20, (176, 178, 182)).box(x - .16, y - .035, x + .16, y + .035, (60, 62, 68)).box(x - .035, y - .16, x + .035, y + .16, (60, 62, 68))
    card = p.area(-2.6, 3.4, 2.6, 6.9, .08)
    p.under(card, .08, .35).lay(card, (236, 231, 216))
    p.box(-2.6, 5.98, 2.6, 6.9, (64, 92, 120))
    p.text(-2.35, 6.44, 'DISK DRIVE', 'Galmuri9', 1, (240, 238, 226), 'lm')
    for i, t in enumerate(('DC 5V  0.6A', '300 rpm')):
        p.text(-2.35, 5.50 - i * .78, t, 'Galmuri9', 1, (84, 88, 98), 'lm')
    g = np.random.default_rng(93)
    x = -2.3
    while x < 2.2:                                      # the bars that a till reads
        w = g.choice((1, 1, 2, 3)) / 12
        p.box(x, 3.62, x + w, 4.20, (58, 60, 68))
        x += w + g.choice((1, 1, 2)) / 12
    return p.scratches(16, (196, 200, 204), (.3, 1.8), .5).scratches(8, (128, 132, 136), (.3, 1.2), .5)


foot = Paint(DW, DEEP - FRAME, 6, (120, 124, 128), seed=95, at=(0, (DEEP + FRAME) / 2)).brushed(.05)
foot.box(-4.2, 2, 4.2, 12, (78, 64, 40)).disc(0, 6.6, 2.9, (166, 170, 176)).disc(0, 6.6, 1.0, (192, 195, 200))
knob = Paint(1.36, .54, 24, (204, 192, 160), seed=96).grain(.02, .03)
knob.worn(knob.rim(.06), (232, 224, 198), .7).relief(knob.mask(lambda d, q: d.polygon([q(-.14, -.06), q(.14, -.06), q(0, .14)], 255)), .5, raised=False)
d = toy.skins((256, 256), 'DRIVE_ATLAS', FACE=front_paint(), LID=lid_paint(), FOOT=foot, KNOB=knob, CREAM=CREAM, SHADY=(150, 140, 114),
              METAL=(150, 154, 158), HOLLOW=(26, 25, 26), RAIL=(92, 95, 100), FLAP=(178, 166, 136), OFF=(64, 82, 52), LIT=(150, 255, 96), PLUG=(24, 24, 28))


def upright(mesh):
    """What was built with y up and z to the eye, standing: the face to -y, up to +z"""
    return mesh.at(R('x', 90))


def drive_mesh():
    lx, ly = LAMP
    front, fn = rounded(DW, DH, .10, 2, 0, (UNDER + OVER) / 2)
    b = .07
    slot, sn = rounded(SW, SH, .06, 2)
    kx, ky = KNOB_SIZE[0] / 2 + .03, KNOB_SIZE[1] / 2 + .03
    pit = square(KNOB[0] - kx, KNOB[1] - ky, KNOB[0] + kx, KNOB[1] + ky)
    m = plate(pushed(front, fn, b), 0, 1, d.FACE, [slot, pit], 9, .06, gloss=.32)
    cream = lambda i, t: d.CREAM.flat
    m += wall(front, fn, -b, 0, cream, n0=.3, n1=1.4, q=pushed(front, fn, b), gloss=.4, rgb=(1, 1, .98))
    m += wall(front, fn, -FRAME, -b, cream, n1=.3, gloss=.36)
    # the mouth: plastic as far as the front is thick, then the dark carriage that takes the disk
    m += wall(slot, sn, -.42, 0, lambda i, t: d.SHADY.flat, inward=True, gloss=.25)
    m += wall(pushed(slot, sn, -.02), sn, -10.4, -.42, lambda i, t: d.HOLLOW.flat, inward=True, gloss=.15)
    m += plate(pushed(slot, sn, -.02), -10.4, 1, lambda x, y: d.HOLLOW.flat, (), 9, gloss=.1)
    m += plate(pushed(slot, sn, -.02), -.42, 1, lambda x, y: d.SHADY.flat, [slot], 9, gloss=.1)
    out4 = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * .7
    m += wall(pit, out4, -.40, 0, lambda i, t: d.SHADY.flat, inward=True, gloss=.2, rgb=(.7, .7, .7))
    m += plate(pit, -.40, 1, lambda x, y: d.HOLLOW.flat, (), 9, gloss=.1)
    m += plate(front, -FRAME, -1, lambda x, y: d.SHADY.flat, [pushed(slot, sn, -.02)], 9, gloss=.2)
    m = upright(m)
    # the metal box behind it, a little smaller, so that the front has a step
    w, u, o = DW / 2 - .06, UNDER + .05, OVER - .07
    y0, y1 = FRAME, DEEP
    e = .05                                             # the cover is bent at its long edges
    lid = lambda x, y: d.LID(x, y)
    ys = np.linspace(y0, y1, 5)
    for a, b_ in zip(ys, ys[1:]):
        m.face([(-w + e, a, o), (w - e, a, o), (w - e, b_, o), (-w + e, b_, o)], [lid(-w + e, a), lid(w - e, a), lid(w - e, b_), lid(-w + e, b_)], gloss=.8)
        for k in (-1, 1):
            q = [(k * (w - e), a, o), (k * w, a, o - e), (k * w, b_, o - e), (k * (w - e), b_, o)]
            m.face(q if k > 0 else q[::-1], d.METAL.flat, [(k * .3, 0, 1), (k, 0, .3), (k, 0, .3), (k * .3, 0, 1)][::k], gloss=1)
            q = [(k * w, a, u), (k * w, b_, u), (k * w, b_, o - e), (k * w, a, o - e)]
            m.face(q if k > 0 else q[::-1], d.METAL.flat, (k, 0, 0), rgb=(.86, .87, .9), gloss=.8)
    m.face([(w, y0, u), (-w, y0, u), (-w, y1, u), (w, y1, u)], [d.FOOT(-w, y0), d.FOOT(w, y0), d.FOOT(w, y1), d.FOOT(-w, y1)], gloss=.5)
    m.face([(w, y1, u), (-w, y1, u), (-w, y1, o - e), (w, y1, o - e)], d.METAL.flat, rgb=(.7, .7, .72), gloss=.6)
    m.face([(w, y1, o - e), (-w, y1, o - e), (-w + e, y1, o), (w - e, y1, o)], d.METAL.flat, (0, 1, 0), rgb=(.7, .7, .72), gloss=.6)
    m += box(5.2, .5, .8, d.PLUG.flat, gloss=.3).at(T(-1.6, y1 + .2, u + .9))
    return m


def flap_mesh():
    """Closes the slot from inside. The origin is its hinge, at the upper edge; it hangs down, its face to -y."""
    return block(SW - .06, SH - .02, .07, .03, lambda f, x, y: d.FLAP.flat, .02, 1, 9, gloss=.3).at(T(0, -(SH - .02) / 2, -.035)).at(R('x', 90))


def knob_mesh():
    m = block(*KNOB_SIZE, .62, .05, lambda f, x, y: d.KNOB(x, y) if f == 'front' else d.CREAM.flat, .05, 1, 9, .10, gloss=.4)
    return upright(m.at(T(0, 0, -.31)))


def lamp_mesh(skin):
    m = plate(rounded(.48, .20, .03, 1)[0], .035, 1, lambda x, y: skin.flat, (), 9, .3, gloss=1)
    q, qn = rounded(.50, .22, .03, 1)
    return upright(m + wall(q, qn, -.01, .035, lambda i, t: skin.flat, q=rounded(.48, .20, .03, 1)[0], n1=.8, gloss=.8))


disk, sheet, hub_, tin, tongue = shell_mesh(), film_mesh(), hub_mesh(), shutter_mesh(), slider_mesh()
at_film, at_tin, at_lock = T(0, AXIS, 0), T(2.42, 0, 0), T(*LOCK, 0)
for shut in (0, 1.3):
    toy.whole(disk, sheet.at(at_film), hub_.at(at_film), tin.at(T(2.42 - shut, 0, 0)), tongue.at(at_lock))
case, lid = drive_mesh(), flap_mesh()
knob_, hinge = knob_mesh(), T(0, .30, SH / 2)
for a in (0, 80):
    toy.whole(case, lid.at(hinge @ R('x', a)), knob_.at(T(KNOB[0], 0, KNOB[1])))
painted = lambda c: np.abs(np.abs(c[:, 2]) - Z) > .008
toy.part('SHELL', disk, [sheet.at(at_film)], painted)
toy.part('FILM', sheet, [disk.at(T(0, -AXIS, 0))], reach=.6)
toy.part('HUB', hub_, painted=True)
toy.part('SHUTTER', tin, painted=True)
toy.part('SLIDER', tongue, painted=True)
toy.part('DRIVE', case, [lid.at(hinge)], lambda c: ~((np.abs(c[:, 1]) < .01) | (c[:, 2] > OVER - .09)), reach=1.2)
toy.part('FLAP', lid, [case.at(T(0, -.30, -SH / 2))], reach=.8)
toy.part('KNOB', knob_, painted=True)
toy.part('LAMP_OFF', lamp_mesh(d.OFF), painted=True)
toy.part('LAMP_ON', lamp_mesh(d.LIT), painted=True)
toy.shadow('SHADE', ring_)
toy.shadow('SHADE_DRIVE', square(-DW / 2, -DEEP / 2, DW / 2, DEEP / 2), k=4)
toy.save()
