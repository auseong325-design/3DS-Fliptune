# SPDX-License-Identifier: MIT
"""Choosing an album: boxes of clear blue plastic on the stones beside the lagoon, their labels like the paper in the spine of a case."""
import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates
from brush import Canvas, noise, rgb, step
from case import SEA
from water import net

W, H = 416, 240
EDGE = 98                                                           # row of the picture where the stones begin


def seen(y, x, high=0.):
    """Where a point of the screen meets the plane at this height, in the units of `scene/crates.rs` (x, z)"""
    sin, cos = np.sin(.48), np.cos(.48)
    far = np.maximum((sin * .55 + 5.55 - sin * high, cos * .55 - cos * high), 0)
    t = (120 - y) / 663.6                                           # y' / -z' with y' = -far1 - sin z, -z' = far0 - cos z
    z = (-far[1] - t * far[0]) / (sin - t * cos)
    return (x - W / 2) / 663.6 * (far[0] - cos * z), z


def room():
    c = Canvas(W, H, 3)
    k = c.k
    rows = lambda v: np.float32(v * 512) % 512
    # the lagoon: the net of the upper screen lying down, deeper away from the wall
    x, z = seen(c.y, c.x, -.35)
    big, small = net(512, 512, 26, 6.5, 23, (2, 6), 4, 1.0), net(512, 512, 30, 5.0, 7, (3, 9), 4, 1.0)
    look = lambda a, s: map_coordinates(a, (rows(z * s), rows(x * s)), order=1, mode='wrap')
    line = lambda a: 1 - np.exp(-np.clip(a - .5, 0, None) * .8)
    wall = seen(np.float32(EDGE), np.float32(0))[1]
    deep = np.clip((wall - z) / 3.2, 0, 1)
    t = np.clip(line(look(big, .30)) * .80 + line(look(small, .42)) * .22 - .02, 0, 1) * (1 - .35 * deep)
    c.c[...] = 1
    c.paint(c.ramp([(0, 0x2C9FC6), (.15, 0x43B8D8), (.38, 0x74DAEC), (.7, 0xC4F5FA), (1, 0xFFFFFF)], t), np.ones_like(c.x))
    c.paint(0x1379B4, step(.05, 1, deep), .34)
    c.paint(0x0A5F92, step(14, 0, EDGE - c.y), .55)                  # under the stones it is dark
    # stones
    x, z = seen(c.y, c.x)
    front = c.y > EDGE
    slab, gap = 1.9, .012
    row = np.floor((z - wall - .42) / slab)
    shift = np.where(z - wall < .42, .55, .2 + .5 * (row % 2))
    across = (x / 2.3 + shift) % 1
    joint = np.minimum(np.minimum(across, 1 - across) * 2.3, np.where(z - wall < .42, .42 - (z - wall), np.abs((z - wall - .42) % slab)))
    joint = np.minimum(joint, np.where(z - wall < .42, 9, slab - (z - wall - .42) % slab))
    grain = noise(H * k, W * k, 2.2 * k, 3) * .020 + noise(H * k, W * k, 26 * k, 4) * .030
    tile = np.sin(np.floor(x / 2.3 + shift) * 12.9 + row * 7.7) * .012
    lit = c.ramp([(0, 0xF3F1E8), (.35, 0xECE9DD), (1, 0xD9D6C8)], (c.y - EDGE) / (H - EDGE)) * (1 + grain + tile)[..., None]
    c.paint(np.clip(lit, 0, 1), front.astype(np.float32))
    px = np.clip(1 / (663.6 / np.maximum(5.8 - .887 * z, 1)), 0, 1)  # width of a point there
    c.paint(0x9FA79C, step(gap + 1.1 * px, gap - .2 * px, joint) * front, .55)
    c.paint(0xFFFFFF, step(1.6 * px, 0, np.abs(joint - gap - 1.6 * px)) * front, .35)
    # the round edge of the first row: light on it, its shade under it
    c.paint(0xFFFFFF, np.exp(-np.square((c.y - EDGE - 2.2) / 1.6)), .85)
    c.paint(0xC2D9DA, np.exp(-np.square((c.y - EDGE + .2) / 1.0)), .8)
    c.paint(0x7FB9C9, step(EDGE - 4.0, EDGE - 3.4, c.y) * step(EDGE - .2, EDGE - .8, c.y), .85)
    # a few drops where somebody has climbed out, never on a joint
    r = np.random.default_rng(5)
    for px_, py_, s in ((66, 133, 2.6), (72, 137, 1.5), (58, 140, 1.8), (31, 168, 2.2), (38, 172, 1.4), (331, 126, 2.0), (337, 129, 1.3), (366, 160, 2.8),
                        (374, 156, 1.6), (357, 165, 1.5), (208, 112, 1.6), (322, 186, 2.4)):
        d = c.ball(px_, py_, s * r.uniform(1.0, 1.4), s * .72)
        c.shadow(d, 1.2, .35, 0x6B7768, .3, .6, ends=False)
        c.paint(0xBCD9DC, d, .8)
        c.paint(0xFFFFFF, c.cover(c.ball(px_ - s * .35, py_ - s * .25, s * .34, s * .22)), .95)
        c.paint(0xFFFFFF, np.clip(-d / s, 0, 1) * step(py_ - s * .1, py_ + s * .7, c.y), .55)
    return c.done()[..., :3]


FRONT = (2, 2, 168, 60)                                             # places in the texture: x, y, w, h
SIDE = (174, 2, 80, 18)
LIP = (174, 24, 80, 8)
BED = (174, 36, 80, 26)


def plastic():
    """Skin of the box. The front is clear; the other sides, the thick edge on top and the bottom are milky and let light through"""
    c = Canvas(256, 64)
    area = lambda r: c.box(r[0] - 2, r[1] - 2, r[0] + r[2] + 2, r[1] + r[3] + 2)
    x, y, w, h = FRONT
    u, on = (c.x - x) / w, c.cover(area(FRONT))
    t = np.clip((c.y - y) / h, 0, 1)
    c.paint(c.ramp([(0, 0x9BE4F8), (1, 0x35A6D4)], t), on * (.22 + .26 * t))
    c.paint(0x2C9CCB, np.exp(-np.minimum(c.x - x, x + w - c.x).clip(0) / 5) * on, .42)
    # the sky in the upper half, its lower end bent like the gel of the buttons
    side = step(0, .08, np.minimum(u, 1 - u)) * on
    bend = y + h * .46 - 5 * np.square(u * 2 - 1)
    c.paint(0xF2FDFF, step(bend + .6, bend - .6, c.y) * side * (.06 + .30 * np.clip((bend - c.y) / (h * .46), 0, 1) ** .7))
    v = u + (c.y - y) / h * .06
    for a, b, s in ((.10, .20, .20), (.225, .25, .14), (.80, .86, .10)):
        c.paint(0xFFFFFF, step(a - .008, a, v) * step(b + .008, b, v) * on, s)
    # light that has run down inside the wall collects at its foot
    c.paint(0xBDF6FF, np.exp(-np.square((c.y - y - h + 5) / 2.6)) * side, .55)
    c.paint(0x1B7FB0, np.exp(-np.square((c.y - y - h) / 1.4)) * on, .55)
    x, y, w, h = SIDE
    on = c.cover(area(SIDE))
    c.paint(c.ramp([(0, 0xE4F8FD), (.12, 0xBDEBF7), (.6, 0x86D3EC), (1, 0x58BADD)], (c.y - y) / h), on)
    c.paint(0xE8FCFF, np.exp(-np.square((c.y - y - h + 4) / 2.2)) * on, .45)
    c.paint(c.ramp([(0, 0xFFFFFF), (.3, 0xDDF6FD), (.65, 0x8AD6EE), (1, 0x4FB2D6)], (c.y - LIP[1]) / LIP[3]), area(LIP))
    # the bottom: grooves in which the records stand, darker towards the walls
    x, y, w, h = BED
    u, t, on = (c.x - x) / w, (c.y - y) / h, c.cover(area(BED))
    c.paint(0x9ADDF0, on)
    c.paint(0x2E8FBC, (np.exp(-np.minimum(u, 1 - u).clip(0) / .07) + np.exp(-np.minimum(t, 1 - t).clip(0) / .09)).clip(0, 1) * on, .55)
    groove = np.abs((t * 9) % 1 - .5) * 2
    inside = step(.05, .07, np.minimum(u, 1 - u)) * step(.02, .05, np.minimum(t, 1 - t)) * on
    c.paint(0x3F9FC8, step(.62, .9, groove) * inside, .55)
    c.paint(0xE6FBFF, step(.5, .2, np.abs((t * 9 + .18) % 1 - .5) * 2) * inside, .35)
    return c.done()


def mesh():
    """The box of `scene/crates.rs`: bottom, milky walls with a thick edge that rises towards the back; the front of it is the
    glass part, which lies over the records. Corners are (place, normal, uv, colour, gloss or opacity)."""
    R, X, Z0, Z1 = .075, .61, -1.05, .79
    ring = []                                                       # x, z, nx, nz: counter-clockwise from above

    def corner(cx, cz, start):
        for a in start + np.radians([0, 45, 90]):
            ring.append((cx + R * np.cos(a), cz + R * np.sin(a), np.cos(a), np.sin(a)))
    corner(X - R, Z0 + R, -np.pi / 2)
    rise = (-.62, -.32, -.04, .26)
    ring += [(X, z, 1, 0) for z in rise]
    corner(X - R, Z1 - R, 0)
    corner(-X + R, Z1 - R, np.pi / 2)
    ring += [(-X, z, -1, 0) for z in rise[::-1]]
    corner(-X + R, Z0 + R, np.pi)
    n = len(ring)
    high = lambda z: .50 + .30 * (lambda t: t * t * (3 - 2 * t))(np.clip((.42 - z) / 1.12, 0, 1))
    v, solid, glass = [], [], []
    # light goes through it: every side turns a little towards the lamp
    lamp = np.array([-.42, .74 * .887 + .62 * .462, .62 * .887 - .74 * .462])

    def at(p, m, r, u, t, c=1., o=1.):
        m = np.array(m, float) / np.linalg.norm(m) * .45 + lamp
        v.append((*p, *(m / np.linalg.norm(m)), (r[0] + u * r[2]) / 256, (r[1] + t * r[3]) / 64, c * .93, c * .96, c, o))

    for k in sorted(range(n), key=lambda k: ring[k][1] + ring[(k + 1) % n][1]):
        a, b = ring[k], ring[(k + 1) % n]
        front = min(a[1], b[1]) > Z1 - R - .001
        tri = glass if front else solid

        def quad(p):
            j = len(v)
            for q in p:
                at(*q)
            tri.extend(((j, j + 1, j + 2), (j + 1, j + 3, j + 2)))
        wall, inside, face, top = [], [], [], []
        for x, z, nx, nz in (a, b):
            t, o, i = high(z), .016, .026
            foot = (x - nx * .03, 0, z - nz * .03)
            u = (x + X) / (2 * X) if front else .5 + (x if abs(nz) > .7 else z + .13) / 2
            wall += [(foot, (nx, 0, nz), FRONT if front else SIDE, u, 1), ((x, t - .02, z), (nx, 0, nz), FRONT if front else SIDE, u, 0)]
            inside += [(foot, (-nx, 0, -nz), SIDE, u, 1, .87, .1), ((x - nx * .002, t - .02, z - nz * .002), (-nx, 0, -nz), SIDE, u, .1, .97, .1)]
            face += [((x + nx * o, t - .045, z + nz * o), (nx, -.2, nz), LIP, .5, 1, .96), ((x + nx * o, t, z + nz * o), (nx, .5, nz), LIP, .5, .3)]
            top += [(face[-1][0], (nx * .3, 1, nz * .3), LIP, .5, .3), ((x - nx * i, t, z - nz * i), (-nx * .3, 1, -nz * .3), LIP, .5, 0)]
        quad(wall)
        if not front:
            quad(inside[2:] + inside[:2])
        quad(face)
        quad(top)
    j = len(v)
    at((0, .012, (Z0 + Z1) / 2), (0, 1, 0), BED, .5, .5, .98, .1)
    for x, z, nx, nz in ring:
        at((x - nx * .03, .012, z - nz * .03), (0, 1, 0), BED, (x + X) / (2 * X), (z - Z0) / (Z1 - Z0), .98, .1)
    solid += [(j, j + 1 + (k + 1) % n, j + 1 + k) for k in range(n)]
    return np.array(v, np.float32), np.array(solid), np.array(glass)


def spine(w, h, ribs):
    """Paper in the clear spine of a case, with room for words. `ribs` on the hinge at each end"""
    c = Canvas(w, h)
    d = c.box(1, 1, w - 2, h - 3, 2)
    c.shadow(d, 3, .50, SEA, .3, 1.4)
    c.paint(c.ramp([(0, 0xF4FCFE), (.10, 0xC6E7F2), (.5, 0xDCF3F9), (.90, 0xA6D4E3), (1, 0x74B4CB)], (c.y - 1) / (h - 4)), d)
    rib = 2 * ribs + 3
    p = c.box(rib, 3.6, w - 1 - rib, h - 5.6, .6)
    t = (c.y - 3.6) / (h - 9.2)
    c.paint(c.ramp([(0, 0xF3F8FA), (.06, 0xFFFFFF), (.46, 0xFFFFFF), (.50, 0xF4F9FB), (.85, 0xEFF6F8), (1, 0xD8E6EC)], t), p)
    c.paint(0x3888A6, np.exp(-np.square((p - .3) / .45)), .45)
    for x in [v for i in range(ribs) for v in (3 + 2 * i, w - 5 - 2 * i)]:
        c.paint(0x5EA6BF, c.box(x, 5, x + 1, h - 7), .75)
        c.paint(0xFFFFFF, c.box(x + 1, 5, x + 1.7, h - 7), .75)
    c.paint(0xFFFFFF, c.box(2.5, 1.4, w - 3.5, 2.4), .95)
    c.paint(0x26718F, np.exp(-np.square((d - .1) / .45)), .75)
    return c.done()
