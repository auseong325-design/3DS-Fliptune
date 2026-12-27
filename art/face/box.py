# SPDX-License-Identifier: MIT
"""The music box of the family as a solid thing of about 3,000 triangles. Sizes are those of the DSi edition's model.
z is up, y points away from the front. Every part stands where it belongs; the drum and the key turn round x."""
import numpy as np
from shape import Shape

W, D, H, R, WALL, LID = 9.7, 6.9, 2.75, .85, .40, 1.4   # case: width, depth, height, corners, wall; height of the lid
OPEN = np.radians(110)
HALF = 2 * (W + D - 4 * R) / 2 + np.pi * R              # half way round the case: left side and front, then the same again
DRUM_AT, DRUM_R, DRUM_L = np.array((.35, 1.0, 2.45)), 1.28, 5.2
KEY_AT = np.array((-W / 2, -.6, 1.45))
TRACKS = 18
SIDE = 512                                              # of the picture
# places in it: x, y, w, h and how many points one unit of length takes
WALLS, LIDS, RIM = (0, 0, 512, 90), (0, 90, 512, 48), (0, 138, 512, 14)
LINING, CARD, DRUM = (0, 156, 270, 188), (0, 348, 204, 124), (276, 156, 160, 260)
VELVET, STEEL, TURNED = (444, 156, 64, 64), (444, 224, 64, 64), (444, 292, 64, 124)
BRASS, COMB = (208, 420, 300, 88), (0, 476, 170, 36)
WHITE = (1., 1., 1.)


def lid_turn():
    c, s = np.cos(-OPEN), np.sin(-OPEN)
    turn = np.array(((1, 0, 0), (0, c, -s), (0, s, c)))
    return turn, np.array((0, D / 2 - .05, H - .03)) + turn @ (0, -D / 2, 0)


def inside(region, margin=1.5):
    """u, v from 0 to 1 inside a place of the picture"""
    x, y, w, h = region
    return lambda u, v: ((x + margin + (w - 2 * margin) * u) / SIDE, (y + margin + (h - 2 * margin) * v) / SIDE)


def ring(w, d, r, n=5):
    """A rectangle with round corners: places, normals and the way along the edge, beginning at the left of the back."""
    p, m = [], []
    for sx, sy, a in ((-1, 1, 90), (-1, -1, 180), (1, -1, 270), (1, 1, 0)):
        t = np.radians(a + 90 * np.arange(n + 1) / n)
        e = np.stack([np.cos(t), np.sin(t)], 1)
        p.append((sx * (w / 2 - r), sy * (d / 2 - r)) + r * e), m.append(e)
    return np.vstack(p), np.vstack(m)


def along():
    p, _ = ring(W, D, R)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.roll(p, -1, 0) - p, axis=1))])
    return s / s[-1] * 2                                # 0 to 1: left side and front, 1 to 2: right side and back


def tray(shape, z0, z1, wall, rim, top_uv, c=(.86,) * 3):
    """A box with round corners, open at z1. `wall`, `rim`: places in the picture."""
    s, up = along(), np.sign(z1 - z0)
    wall_uv, rim_uv = inside(wall, 0), inside(rim, 1)
    def level(inset, z, nr, nz):
        p, m = ring(W - 2 * inset, D - 2 * inset, R - inset)
        return np.column_stack([p, np.full(len(p), z)]), np.column_stack([m * nr, np.full(len(p), nz)])
    def uv(f, v):
        """Two rows of uv for a closed strip: every piece stays inside one of the two halves."""
        half = [0 if (s[i] + s[i + 1]) / 2 < 1 else 1 for i in range(len(s) - 1)]
        return lambda i, k: f(s[i + k] - half[i], v)
    b, t = .10, .13
    rows = [(level(b, z0, 0, -up), None), (level(0, z0 + up * b, 1, 0), (wall_uv, 1 - b / abs(z1 - z0))),
            (level(0, z1 - up * t, 1, 0), (wall_uv, t / abs(z1 - z0))), (level(t * .3, z1 - up * t * .3, .7, .7 * up), (rim_uv, .12)),
            (level(t, z1, 0, up), (rim_uv, .30)), (level(WALL - .10, z1, 0, up), (rim_uv, .72)),
            (level(WALL, z1 - up * .10, -1, 0), (rim_uv, .97)), (level(WALL, z1 - up * .36, -1, 0), (rim_uv, .97))]
    bright = [.70, .84, .90, 1., .95, .95, .80, .62]
    for k in range(len(rows) - 1):
        (a, na), ua = rows[k]
        (e, ne), ue = rows[k + 1]
        ua, ue = ua or (wall_uv, .99), ue
        if k == 2:                                      # the round of the edge leaves the picture of the wall
            ua = (rim_uv, .02)
        for i in range(len(a)):
            j = (i + 1) % len(a)
            q0, q1 = uv(*ua), uv(*ue)
            shape.quad((a[i], a[j], e[i], e[j]), (na[i], na[j], ne[i], ne[j]), (q0(i, 0), q0(i, 1), q1(i, 0), q1(i, 1)),
                       [(bright[k],) * 3 + (.55,)] * 2 + [(bright[k + 1],) * 3 + (.55,)] * 2)
    foot = rows[0][0][0]
    shape.fan(foot, (0, 0, -up), top_uv, (*c, .5))


def lacquer():
    s = Shape()
    plain = inside(LIDS, 8)
    face = lambda p: plain((p[0] / W + .5) * .4, .5 + p[1] / D * .3)
    tray(s, 0, H, WALLS, RIM, face)
    lid = Shape()
    tray(lid, LID, 0, LIDS, RIM, face)
    s.add(lid, *lid_turn())
    # what closes the gap between the two along the back
    s.box((R - W / 2, D / 2 - .16, H - .1), (W / 2 - R, D / 2 + .04, H + .2), face, (.8, .8, .8, .2))
    return s


def velvet():
    """The lining of the case and the padded board in the lid."""
    s, uv, c = Shape(), inside(VELVET, 16), (1, 1, 1, .02)
    a, m = ring(W - 2 * WALL, D - 2 * WALL, R - WALL)
    rows = [np.column_stack([a, np.full(len(a), z)]) for z in (H - .36, 1.5, .34)]
    n = np.column_stack([-m, np.zeros(len(a))])
    for up, low in zip(rows, rows[1:]):
        s.strip(up, low, n, n, [uv(i % 6 / 6, .0) for i in range(len(a) + 1)], [uv(i % 6 / 6, .9) for i in range(len(a) + 1)], c, closed=True)
    s.fan(rows[-1], (0, 0, 1), lambda p: uv(p[0] / W + .5, p[1] / D + .5), c, (0, 0, .34))
    lid, z, board = Shape(), LID - .43, inside(LINING, 4)
    wall = [np.column_stack([a, np.full(len(a), q)]) for q in (.36, z)]
    lid.strip(wall[0], wall[1], n, n, [uv(i % 6 / 6, .1) for i in range(len(a) + 1)], [uv(i % 6 / 6, .5) for i in range(len(a) + 1)], c, closed=True)
    w, d = W - 2 * WALL, D - 2 * WALL
    lid.fan(wall[1], (0, 0, -1), lambda p: board(.5 + p[0] / w, .5 + p[1] / d), c, (0, 0, z))
    return s.add(lid, *lid_turn())


def card():
    """The tune sheet in the lid: a thin board."""
    s, uv, c = Shape(), inside(CARD, 2), (1, 1, 1, .06)
    w, d, z = W - 3.1, D - 2.95, LID - .52
    a, m = ring(w, d, .22, 2)
    s.fan(np.column_stack([a, np.full(len(a), z)]), (0, 0, -1), lambda p: uv(.5 + p[0] / w, .5 + p[1] / d), c)
    low, up = (np.column_stack([a, np.full(len(a), q)]) for q in (z, z + .1))
    n = np.column_stack([m, np.zeros(len(a))])
    s.strip(low, up, n, n, [uv(.02, .5)] * (len(a) + 1), [uv(.02, .5)] * (len(a) + 1), (.8, .8, .8, 0), closed=True)
    return Shape().add(s, *lid_turn())


def rod(a, b, r, c):
    """Profile of a rod from a to b that ends flat at b"""
    e = np.sign(b - a)
    return [(a, r, 0, 1, c), (b, r, 0, 1, c), (b, r, e, 0, c), (b, .01, e, 0, c)]


def drum():
    """The brass drum with its pins, round its own middle."""
    s, face, end = Shape(), inside(DRUM, 0), inside(TURNED, 3)
    L, r, g = DRUM_L / 2, DRUM_R, .95
    s.lathe((0, 0, 0), 'x', [(-L, r, 0, 1, (.92,) * 3 + (g,)), (L, r, 0, 1, (.92,) * 3 + (g,))], 24, lambda t, k, a: face(a, t))
    for e in (-1, 1):
        c, R = lambda v: (v, v, v, g), r + .07
        cap = [(-.16 * e, r, -.5 * e, 1, c(1.)), (-.07 * e, R, -.5 * e, 1, c(1.)), (-.07 * e, R, 0, 1, c(1.)), (.05 * e, R, .3 * e, 1, c(1.)),
               (.05 * e, R, e, .2, c(1.)), (.05 * e, .55, e, 0, c(.8)), (.05 * e, .55, e, 0, c(.6)), (.02 * e, .22, e, 0, c(.45))]
        s.lathe((e * (L + .06), 0, 0), 'x', cap, 24, lambda t, k, a: end(t * 2 % 1.001, (.05, .1, .15 + .5 * a, .7 + .25 * a)[k]))
        s.lathe((e * (L + .45), 0, 0), 'x', rod(-.42 * e, .36 * e, .2, (.62, .66, .72, g)), 6, lambda t, k, a: inside(STEEL, 6)(t, a))
    for x, a in pins():
        out, side = np.array((0, np.cos(a), np.sin(a))), np.array((1., 0, 0))
        fore = np.cross(out, side)
        foot = [out * (r - .02) + side * .085 * i + fore * .10 * j for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        tip = [out * (r + .17) + side * .055 * i + fore * .05 * j for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        q = inside(BRASS, 8)(.5, .2)
        for k, n in enumerate((-fore, side, fore, -side)):
            m = (k + 1) % 4
            s.quad([v + (x, 0, 0) for v in (foot[k], foot[m], tip[k], tip[m])], [n, n, n + out, n + out], [q] * 4,
                   [(.55, .5, .45, .6)] * 2 + [(1, 1, 1, 1)] * 2)
        s.quad([v + (x, 0, 0) for v in (tip[0], tip[1], tip[3], tip[2])], [out] * 4, [q] * 4, (1, 1, 1, 1))
    return s


def pins():
    """Where the pins stand: (along the drum, angle). A tune of its own, no two of a track too close."""
    rnd, out = np.random.RandomState(11), []
    for t in range(TRACKS):
        a = rnd.uniform(0, 80)
        first = a
        while a < first + 330:
            out.append((-DRUM_L / 2 + .34 + (DRUM_L - .68) * t / (TRACKS - 1), np.radians(a)))
            a += rnd.choice((75, 90, 90, 120, 150))
    return out


def brass():
    """What stands still: plate, supports, spring barrel, governor, hinges, clasp."""
    s, uv, turned = Shape(), inside(BRASS, 3), inside(TURNED, 3)
    flat = lambda p: uv(p[0] / 10 + .5, .5 + p[1] / 8 + p[2] / 9)
    c = lambda v, g=.8: (v, v, v, g)
    s.box((-4.1, -2.45, .84), (4.1, 2.55, 1.06), flat, c(.80, .5), .05, skip=((2, -1),))
    cx, cy, cz = DRUM_AT
    for x in (-2.95, 3.65):
        s.box((x - .1, cy - .6, 1.0), (x + .1, cy + .6, 2.6), flat, c(.9), .04, skip=((2, -1),))
    def turn(at, r, h, sides, k0=.3, k1=.95):
        s.lathe(at, 'z', [(h - .07, r, .2, 1, c(1.)), (h, r - .07, 1, .2, c(1.)), (h, r - .07, 1, 0, c(1.)), (h, .01, 1, 0, c(.92))], sides,
                lambda t, k, a: turned(t * 2 % 1.001, .02 if k == 0 else .05 + .9 * a * .45))
        s.lathe(at, 'z', [(0, r, 0, 1, c(.75)), (h - .07, r, 0, 1, c(1.))], sides, lambda t, k, a: turned(t * 2 % 1.001, k1 + (k0 - k1) * a))
    turn((-3.55, -.55, 1.06), .95, 1.34, 20, .52, .98)
    turn((-3.55, -.55, 2.40), .52, .12, 14, .5, .52)
    s.box((3.48, -1.72, 1.0), (4.22, -.28, 1.95), flat, c(.92), .05, skip=((2, -1),))
    wing = lambda p: uv(.3 + p[0] * .1, .4)
    fan = Shape()
    fan.box((-.42, -.03, 2.22), (.42, .03, 2.68), wing, c(1.), 0)
    q = .5
    s.add(fan, np.array(((np.cos(q), -np.sin(q), 0), (np.sin(q), np.cos(q), 0), (0, 0, 1))), (3.85, -1.0, 0))
    for x in (-3.1, 3.1):
        s.lathe((x, D / 2 - .12, H + .12), 'x', [(-.6, .01, -1, 0, c(.8)), (-.6, .16, -1, 0, c(.8))] + rod(-.6, .6, .16, c(1.)), 8,
                lambda t, k, a: turned(.1 + .15 * t, .55 + .2 * a))
    s.box((-.5, -D / 2 - .10, H - .98), (.5, -D / 2 + .02, H - .26), flat, c(1.), .05, skip=((1, 1),))
    s.lathe((0, -D / 2 - .10, H - .66), 'y', rod(0, -.12, .14, c(1.)), 8, lambda t, k, a: uv(.4 + .1 * a, .15))
    return s


def steel():
    """The comb with its screws, and what else is steel."""
    s, top, plain = Shape(), inside(COMB, 2), inside(STEEL, 6)
    cx, cy, cz = DRUM_AT
    z, tip = cz - .02, cy - DRUM_R - .17
    x0, x1 = cx - DRUM_L / 2 - .08, cx + DRUM_L / 2 + .08
    c = (1, 1, 1, .75)
    flat = lambda p: top((p[0] - x0) / (x1 - x0), .5 - (p[1] + 1.92) / .96 * .94)
    s.box((x0, -2.40, z - .24), (x1, -1.44, z), flat, c, .04)
    s.box((x0 + .12, -2.30, 1.0), (x1 - .12, -1.55, z - .24), lambda p: plain(.2, .8), (.62, .50, .30, .4), 0, skip=((2, -1), (2, 1)))
    pitch = (DRUM_L - .68) / (TRACKS - 1)
    for t in range(TRACKS):
        x, w = cx - DRUM_L / 2 + .34 + pitch * t, pitch * .34
        lo, hi = np.array((x - w, tip, z - .11)), np.array((x + w, -1.44, z - .01))
        u = t / (TRACKS - 1)
        s.box(lo, hi, lambda p: plain(u, .9 + (p[1] - tip) * .8), c, 0, skip=((1, 1),))
    for x in (-1.6, .35, 2.3):
        blue = (.10, .27, .66, .4)
        s.lathe((x, -1.96, z), 'z', rod(0, .13, .26, blue), 9, lambda t, k, a: plain(.5, .5))
        q = np.array((np.cos(x + .5), np.sin(x + .5), 0)) * .22             # its slot
        d = np.array((-q[1], q[0], 0)) * .16
        o = np.array((x, -1.96, z + .134))
        s.quad((o - q - d, o + q - d, o - q + d, o + q + d), [(0, 0, 1)] * 4, [plain(.5, .5)] * 4, (.06, .08, .16, 0))
    s.lathe((-3.55, -.55, 2.52), 'z', rod(0, .12, .16, c), 7, lambda t, k, a: plain(t, .5))
    s.lathe((3.85, -1.0, 1.9), 'z', rod(0, .95, .06, c), 5, lambda t, k, a: plain(t, .5))
    return s


def key():
    """The winding key, round its own shaft."""
    s, uv = Shape(), inside(BRASS, 4)
    c = lambda v, g=.95: (v, v, v, g)
    s.lathe((0, 0, 0), 'x', [(0, .42, 0, 1, c(.7)), (-.15, .40, -.2, 1, c(.95)), (-.15, .40, -1, 0, c(.95)), (-.15, .16, -1, 0, c(.55)),
                             (-.15, .17, 0, 1, c(.6)), (-1.05, .17, 0, 1, c(1.))], 10, lambda t, k, a: uv(t, .3 + .1 * a))
    s.box((-1.32, -.36, -.24), (-1.0, .36, .24), lambda p: uv(.5 + p[1] * .2, .3), c(.96), .08)
    for e in (-1, 1):
        s.torus((-1.2, e * .68, 0), .55, .18, 13, 6, lambda u, v: uv(u, .3 + .3 * v), c(1.))
    return s


PARTS = dict(LACQUER=lacquer, VELVET=velvet, CARD=card, BRASS=brass, STEEL=steel, DRUM=drum, KEY=key)
AT = dict(DRUM=DRUM_AT, KEY=KEY_AT)

if __name__ == '__main__':
    n = {k: len(f().p) for k, f in PARTS.items()}
    print(n, sum(n.values()))
