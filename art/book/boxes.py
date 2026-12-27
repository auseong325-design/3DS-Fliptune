# SPDX-License-Identifier: MIT
"""Boxes of corrugated board for the records. They stand on the cutting mat, behind them hang the flags for the next page;
their labels are sewn on. `scene/crates.rs` says how such a box is built."""
from desk import CORAL, CREAM, LEAF, LILAC, RED, TEAL, YELLOW, fibres
from paper import *
from village import mix

W, H, SIDE = 416, 240, 8            # the room looks out 8 points beyond both sides of the screen
GROUND = 110                        # where the wall ends
KRAFT, LINER, STRING = (204, 163, 116), (228, 196, 150), (205, 187, 162)
WALL, MAT = (178, 208, 200), (72, 122, 106)
# a place on the table in points of a picture from above
P, LEFT, BACK = 140, -1.75, -1.3
TOP = 490, 336


def seen(x, y, z):
    """Where a place of the room lies in the picture of the room"""
    s, c = np.sin(.48), np.cos(.48)
    y -= .55
    far = 5.55 - (y * s + z * c)
    f = 120 / .18083
    return 200 + SIDE + f * x / far, 120 - f * (y * c - z * s) / far


def spot(x, z):
    return (x - LEFT) * P, (z - BACK) * P


def bunting(p, a, b, sag, first):
    """Flags folded over a thread between two pins"""
    n = round((b[0] - a[0]) / 19)
    at = lambda t: np.array([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t + 4 * sag * t * (1 - t)])
    line = p.lines([at(t) for t in np.linspace(0, 1, 40)], width=.9)
    p.shadow(line, 1.4, 2.6, .8, .22)
    inks = (CORAL, CREAM, TEAL, YELLOW, LILAC, CREAM, LEAF)
    for i in range(n):
        u, v = at((i + .12) / n), at((i + .88) / n)
        d = (v - u) / np.hypot(*(v - u))
        down = np.array([-d[1], d[0]]) * .6 + (0, .4)
        col, seed = inks[(i + first) % len(inks)], first * 9 + i
        tip = (u + v) / 2 + down * 18
        m = p.area(scissors([u - down * .8, v - down * .8, tip], seed, .16, 9))
        p.shadow(m, 1.8, 3.2, 1.3, .30)
        p.sheet(m, col, .55, .15)
        if i % 3 == 0:                                      # printed a little beside its place
            q = [u + (v - u) * s + down * h for s, h in ((.24, 5), (.5, 5), (.76, 5), (.38, 9.4), (.62, 9.4), (.5, 13.4))]
            p.ink(p.area(*[ring(*c, 1.15) for c in q]) * m, mix(col, (255, 255, 255), .6) if col != CREAM else CORAL, .3, .2)
        elif i % 3 == 1:
            p.ink(p.area(*[[u + down * h, v + down * h, v + down * (h + 1.7), u + down * (h + 1.7)] for h in (4.6, 8.4, 12.2)]) * m,
                  mix(col, (150, 80, 70), .28) if col != CREAM else TEAL, .3, .2)
        p.shade(p.lines([u + down * 2.6, v + down * 2.6], width=.8) * m, .86)
    p.over(line, STRING)
    for q in (a, b):
        m = p.area(ring(*q, 2.6))
        p.shadow(m, 1.0, 1.9, .7, .36)
        p.sheet(m, RED, .7, .2)


def wall(p):
    """Printed paper, two inks that do not quite fit; its lower edge is cut into waves"""
    p.over(p.area(box(-1, -1, W + 1, GROUND + 1)), WALL)
    p.ink(p.area(*[box(x, -1, x + 13, GROUND + 1) for x in range(-5, W, 26)]), mix(WALL, (255, 255, 255), .26), 0, 0, .8)
    for i, x in enumerate(range(-12, W + 13, 13)):
        for y in range(6 + i % 2 * 13, GROUND, 26):
            if i % 2:
                p.ink(p.area(ring(x + 1.5, y, 1.5)), CORAL, .5, .3, .62)
            else:
                p.ink(p.lines([(x - 1, y), (x + 4, y)], [(x + 1.5, y - 2.5), (x + 1.5, y + 2.5)], width=1.1), CREAM, -.4, .3, .8)
    bunting(p, (-74, 6), (112, 14), 15, 2)
    bunting(p, (304, 14), (490, 6), 15, 5)
    bunting(p, (112, 14), (304, 14), 9, 0)
    lace = p.area(np.concatenate([[(-9, GROUND + 9)], *[ring(x, GROUND - 7, 4.6, 3.4)[len(ring(x, 0, 4.6, 3.4)) // 2:] for x in range(-4, W + 9, 9)], [(W + 9, GROUND + 9)]]))
    p.shadow(lace, 0, -1.2, 1.4, .24)
    p.sheet(lace, CREAM, .3, .1)
    p.ink(p.area(*[ring(x, GROUND - 6.4, 1.3) for x in range(-4, W + 9, 9)]), CORAL, .3, .1, .8)


def house(x, y, s):
    return [(x + a * s, y + b * s) for a, b in ((-.5, .5), (-.5, -.12), (-.66, -.12), (0, -.7), (.66, -.12), (.5, -.12), (.5, .5))]


def table():
    """What lies between the boxes, from above: the board that is the table below too, the mat, and what is used on it"""
    w, h = TOP
    p = Pic(w, h, 31)
    g = np.random.default_rng(8)
    p.over(p.area(box(-1, -1, w + 1, h + 1)), (216, 184, 144))
    p.shade(noise(w * K, h * K, 60 * K, 4) * .5 + .5, .965)
    fibres(p, g, w, h, 2)
    x0, z0 = spot(-1.34, -1.17)
    x1, z1 = spot(1.34, 1.4)
    mat = p.area(box(x0, z0, x1, z1, 7))
    p.shadow(mat, 1.2, 1.6, 1.4, .4)
    p.sheet(mat, MAT, .34, .2)
    fine, bold = [], []
    for i, x in enumerate(np.arange(x0 + 10, x1 - 5, 14)):
        (fine if i % 5 else bold).append([(x, z0 + 10), (x, z1)])
    for i, z in enumerate(np.arange(z0 + 10, z1, 14)):
        (fine if i % 5 else bold).append([(x0 + 10, z), (x1 - 11, z)])
    p.ink(p.lines(*fine, width=.7) * mat, mix(MAT, (255, 255, 240), .34), 0, 0, .75)
    p.ink(p.lines(*bold, [(x0 + 10, z0 + 290), (x0 + 300, z0)], [(x1 - 11, z0 + 290), (x1 - 301, z0)], width=1.0) * mat, mix(MAT, (255, 255, 240), .55), 0, 0, .85)
    for _ in range(26):                                     # where the knife went
        x, z, a, l = g.uniform(x0, x1), g.uniform(z0, z1), g.uniform(0, np.pi), g.uniform(8, 34)
        p.over(p.lines([(x, z), (x + l * np.cos(a), z + l * np.sin(a))], width=.45) * mat, mix(MAT, (20, 40, 40), .3), .5)
    # a sheet with the hole of a house, and the house
    cx, cz = spot(1.07, -.42)
    q = turn(box(cx - 36, cz - 32, cx + 36, cz + 32), -9, cx, cz)
    m = p.area(scissors(q, 4, .3, 14)) * (1 - p.area(scissors(turn(house(cx - 4, cz + 2, 38), -9, cx, cz), 5, .2, 9)))
    p.shadow(m, 1.6, 2.4, 1.2, .40)
    p.sheet(m, YELLOW, .6, .16)
    cx, cz = spot(1.13, .16)
    m = p.area(scissors(turn(house(cx, cz, 34), 24, cx, cz), 5, .2, 9))
    p.shadow(m, 1.6, 2.4, 1.2, .40)
    p.sheet(m, CORAL, .6, .16)
    p.ink(p.area(turn(box(cx - 5, cz + 3, cx + 4, cz + 17), 24, cx, cz)) * m, mix(CORAL, (90, 40, 40), .4), .5, .3)
    pencil(p, *spot(.98, .62), 62, -16)
    snips(p, *spot(-1.05, .22), 74, -64)
    for x, z, r, s, c in ((-1.25, -.5, 20, 7, TEAL), (-.92, -.72, 70, 9, CORAL), (-1.12, -.82, 140, 6, CREAM), (-1.5, .5, 35, 8, YELLOW), (1.52, .3, 80, 7, LILAC), (1.45, .82, 10, 9, TEAL),
                          (-.7, .84, 30, 7, YELLOW), (.68, .86, 100, 6, CREAM), (-1.42, -.9, 80, 8, LILAC)):
        x, z = spot(x, z)
        q = turn([(x - s * .5, z + s * .4), (x - s * .1, z - s * .4), (x + s * .55, z + s * .2)] if s % 2 else [(x - s * .7, z - 1.2), (x + s * .7, z - .7), (x + s * .5, z + 1.2)], r, x, z)
        m = p.area(q)
        p.shadow(m, .8, 1.2, .7, .34)
        p.sheet(m, c, .5, .14)
    return p


def pencil(p, x, z, long, deg):
    part = lambda *q: p.area(turn([(x + a * long, z + b) for a, b in q], deg, x, z))
    a = .36
    whole = part((-.5, -4), (a, -4), (.5, 0), (a, 4), (-.5, 4))
    p.shadow(whole, 1.8, 3.2, 1.4, .42)
    p.sheet(whole, (238, 208, 168), .2, .2)
    for y0, y1, c in ((-4, -1.6, 1.12), (-1.6, 1.8, 1.0), (1.8, 4, .80)):       # six-sided, the light comes from behind
        p.over(part((-.36, y0), (a, y0), (a - .03, (y0 + y1) / 2), (a, y1), (-.36, y1)), np.clip(np.array(YELLOW) * c, 0, 255))
    p.over(part((-.5, -4), (-.42, -4), (-.42, 4), (-.5, 4)), (222, 130, 118))
    p.over(part((-.42, -4), (-.36, -4), (-.36, 4), (-.42, 4)), (196, 192, 178))
    p.over(part((.45, -1.5), (.5, 0), (.45, 1.5)), (84, 62, 60))


def snips(p, x, z, long, deg):
    """Scissors, a little open"""
    s = long / 100
    out = lambda q, r: turn(turn([(x + a * s, z + b * s) for a, b in q], r, x, z), deg, x, z)
    for r, c in ((-9, 1), (9, -1)):
        blade = p.area(out([(-6, -5 * c), (4, -6 * c), (58, .5 * c), (4, 4.5 * c), (-6, 5 * c)], r))
        hole = [np.array(q) for q in (ring(-32, 11 * c, 15, 10), ring(-32, 11 * c, 9, 5.4))]
        grip = np.maximum(p.area(out(hole[0], r)) * (1 - p.area(out(hole[1], r))), p.area(out([(-20, 3 * c), (-2, -4.5 * c), (4, 2 * c), (-18, 12 * c)], r)))
        p.shadow(np.maximum(blade, grip), 1.6, 2.6, 1.2, .40)
        p.sheet(blade, (212, 212, 204), .6, .22)
        p.over(p.area(out([(4, -6 * c), (58, .5 * c), (4, -3 * c)], r)), (238, 238, 230), .8)
        p.sheet(grip, RED, .5, .22)
    p.sheet(p.area(ring(x, z, 2.2)), (150, 146, 138), .8, .3)


def room():
    p = Pic(W, H, 33)
    wall(p)
    t = table()
    w, h = TOP
    q = [(LEFT + a * w / P, BACK + b * h / P) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))]
    m = cv2.getPerspectiveTransform(np.float32([(a * w * K, b * h * K) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))]),
                                    np.float32([np.multiply(seen(x, 0, z), K) for x, z in q]))
    flat = cv2.warpPerspective(t.rgb, m, (W * K, H * K), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
    p.rgb[GROUND * K:] = flat[GROUND * K:]
    p.a[:] = 1
    y = (np.arange(H * K, dtype=np.float32)[:, None] / K - GROUND) * np.ones((1, W * K), np.float32)
    p.shade(np.where(y > 0, np.exp(-y / 7), 0), .72)        # under the wall
    x = np.arange(W * K, dtype=np.float32)[None] / (W * K)
    p.shade(np.clip(np.hypot(x - .42, (y + GROUND - 70) / 420) - .2, 0, 1) * np.ones_like(p.a), .74)
    return p.out(tooth=.085)


# the box ------------------------------------------------------------------------------------------------------------------
# Its picture, 256 points wide: rows of points of what is outside in front, the cut edge, the outside of a side, the inside
FRONT, EDGE, BESIDE, INSIDE = (0, 105), (108, 122), (126, 170), (174, 254)
WIDE = 1.22


def board():
    p = Pic(256, 256, 51)
    g = np.random.default_rng(6)
    area = lambda r: p.area(box(-1, r[0] - 1, 257, r[1] + 1))
    p.over(np.ones_like(p.a), KRAFT)
    p.shade(noise(256 * K, 256 * K, 40 * K, 5) * .5 + .5, .95)
    fibres(p, g, 256, 256, 1)
    x = np.arange(256 * K, dtype=np.float32)[None] / K * np.ones((256 * K, 1), np.float32)
    ribs = np.cos(x * 2 * np.pi * 40 / 256)
    p.shade(np.clip(-ribs, 0, 1) * np.maximum(area(FRONT), area(BESIDE)), .955)          # they show through the paper
    # inside there is no paper over them
    y0, y1 = INSIDE
    p.over(area(INSIDE), LINER)
    p.shade((.5 - .5 * ribs) ** 1.5 * area(INSIDE), .60)
    # what is printed on it, the band that is sewn round it, the corners
    dark = (118, 78, 54)
    umbrella(p, 29, 62, dark)
    arrows(p, 227, 62, dark)
    p.fold((0, 97), (256, 97), .14, 1.6)
    m = p.area([(-9, 3), (265, 3)] + [(260 - i * 4, 25.4 if i % 2 else 20.6) for i in range(69)])
    p.shadow(m, .6, 1.4, .9, .36)
    p.sheet(m, RED, .5, .16)
    for y in (7.6, 17):
        stitch(p, [((i + .16) * 8, y + g.uniform(-.2, .2), (i + .84) * 8, y + g.uniform(-.2, .2)) for i in range(32)], (252, 240, 218), 1.5)
    for x0, c in ((4, 1), (252, -1)):
        stitch(p, [(x0 - 3 * c, y, x0 + 7 * c, y + 6) for y in (34, 48, 62, 76, 90)], (250, 240, 220), 1.9)
    # the cut edge: two papers and the wave between them
    y0, y1 = EDGE
    p.over(area(EDGE), (112, 74, 46))
    wave = [(i / 4, (y0 + y1) / 2 + 3.6 * np.sin(i / 4 * 2 * np.pi * 26 / 256)) for i in range(-8, 1040)]
    p.over(p.lines(wave, width=2.1), KRAFT)
    p.over(p.area(box(-1, y0 - 1, 257, y0 + 2.6), box(-1, y1 - 2.6, 257, y1 + 1)), (238, 210, 168))
    return p.out(tooth=.09)[..., :3]


def stitch(p, all, col, width):
    m = p.lines(*[[(a, b), (c, d)] for a, b, c, d in all], width=width)
    p.shadow(m, .4, .9, .4, .42)
    p.over(p.lines(*[[(a, b), (a + .01, b)] for q in all for a, b in (q[:2], q[2:])], width=width * 1.4), (70, 46, 40), .5)
    p.over(m, col, .95)


def umbrella(p, x, y, col):
    """Keep dry; printed a little unevenly, as such boxes are"""
    top = [(x + 13 * np.cos(a), y - 2 + 13 * np.sin(a)) for a in np.linspace(np.pi, 2 * np.pi, 20)]
    low = [(x + 13 - 26 / 3 * (i + t), y - 2 - 2.6 * np.sin(np.pi * t)) for i in range(3) for t in np.linspace(0, 1, 6)]
    p.ink(p.area(top + low), col, .3, .2, .82)
    p.ink(p.lines([(x, y - 4), (x, y + 11), (x + 1.4, y + 13.4), (x + 4, y + 13.6), (x + 5.4, y + 11)], width=2.2), col, .3, .2, .82)
    p.ink(p.lines(*[[(x + a, y - 24), (x + a - 2, y - 18.5)] for a in (-9, 0, 9)], width=1.8), col, .3, .2, .82)


def arrows(p, x, y, col):
    """This side up"""
    for a in (-7.5, 7.5):
        p.ink(p.area([(x + a, y - 20), (x + a + 6.4, y - 9), (x + a + 2.2, y - 9), (x + a + 2.2, y + 8), (x + a - 2.2, y + 8), (x + a - 2.2, y - 9), (x + a - 6.4, y - 9)]), col, .3, .2, .82)
    p.ink(p.area(box(x - 14, y + 11, x + 14, y + 14.2)), col, .3, .2, .82)


def mesh():
    """Corners are place, normal, place in the picture, colour, opacity. The second part are rims one point wide that fade, so
    that the slanting edges have no steps."""
    v, solid, rims = [], [], []
    X, F, D = WIDE / 2, .79, -1.05
    IN, FI, BI = X - .06, F - .06, D + .06
    LOW, HIGH, TALL = .50, .62, .80         # height of the front, of the sides at the back, of the back

    def face(q, uv, light, clear=(1, 1, 1, 1), into=solid):
        q = np.array(q, float)
        n = np.cross(q[1] - q[0], q[2] - q[0])
        n = n / np.linalg.norm(n) + (0, .75, 0)             # paper lets the light from above go round its corners
        k = len(v)
        for a, (s, t), c, o in zip(q, uv, light, clear):
            v.append((*a, *n, s, t / 256, c, c * .99, c * .97, 0 if into is solid else o))
        into.extend((k, k + 1, k + 2, k, k + 2, k + 3))
    out = lambda y: .70 + .30 * min(y / .3, 1)
    dark = lambda y: .38 + .56 * (y / .8) ** 1.2

    def upright(a, b, ya, yb, rows, high, run, light):
        """Stands on the ground from a to b (x, z), ya and yb high. `high`: the height that all rows of the picture have"""
        r0, n = rows[0], (rows[1] - rows[0]) / high
        q = [(a[0], 0, a[1]), (b[0], 0, b[1]), (b[0], yb, b[1]), (a[0], ya, a[1])]
        face(q, [(0, r0 + n * ya), (run, r0 + n * yb), (run, r0), (0, r0)], [light(0), light(0), light(yb), light(ya)])

    def cut(q, run, light=1.0):
        """The edge: q goes along the front of it and back along the other side"""
        face(q, [(0, EDGE[1]), (run, EDGE[1]), (run, EDGE[0]), (0, EDGE[0])], [light] * 4)
    upright((-X, F), (X, F), LOW, LOW, FRONT, .5, 1, out)
    cut([(-X, LOW, F), (X, LOW, F), (X, LOW, FI), (-X, LOW, FI)], 1)
    upright((IN, FI), (-IN, FI), LOW, LOW, INSIDE, .8, IN / X, dark)
    long = (FI - BI) / WIDE
    for s in (1, -1):
        order = lambda q: q if s > 0 else [q[1], q[0], q[3], q[2]]
        ends = lambda a, b: (a, b) if s > 0 else (b, a)
        (a, ya), (b, yb) = ends(((s * X, F), LOW), ((s * X, FI), LOW))
        upright(a, b, ya, yb, BESIDE, .64, .03, out)
        (a, ya), (b, yb) = ends(((s * X, FI), LOW), ((s * X, BI), HIGH))
        upright(a, b, ya, yb, BESIDE, .64, 1, out)
        (a, ya), (b, yb) = ends(((s * X, BI), TALL), ((s * X, D), TALL))
        upright(a, b, ya, yb, BESIDE, .80, .03, out)
        (a, ya), (b, yb) = ends(((s * IN, BI), HIGH), ((s * IN, FI), LOW))
        upright(a, b, ya, yb, INSIDE, .8, long, dark)
        q = [(s * X, LOW, FI), (s * X, HIGH, BI), (s * IN, HIGH, BI), (s * IN, LOW, FI)]
        cut(order(q), long, .97)
        for x, way in ((X, .009), (IN, -.009)):
            q = [(s * x, LOW, FI), (s * x, HIGH, BI), (s * (x + way), HIGH, BI), (s * (x + way), LOW, FI)]
            r = EDGE[1] - 1.5
            face(order(q) if way < 0 else order(q)[::-1], [(0, r), (long, r), (long, r), (0, r)], [.97] * 4,
                 [1, 1, 0, 0] if way < 0 else [0, 0, 1, 1], rims)
    upright((-X, BI), (X, BI), TALL, TALL, INSIDE, .8, 1, dark)
    cut([(-X, TALL, BI), (X, TALL, BI), (X, TALL, D), (-X, TALL, D)], 1, .92)
    upright((X, D), (-X, D), TALL, TALL, BESIDE, .8, 1, out)
    flat = lambda y, x, a, b: [(-x, y, a), (x, y, a), (x, y, b), (-x, y, b)]
    grey = [(0, INSIDE[1]), (1, INSIDE[1]), (1, INSIDE[0]), (0, INSIDE[0])]
    face(flat(.015, IN, FI, BI), grey, [.32] * 4)
    face(flat(0, X, D, F), grey, [.3] * 4)
    return np.array(v, np.float32), solid, rims


# labels -------------------------------------------------------------------------------------------------------------------

def label():
    """Held by thread all round. Stitches lie 6 points apart, in the corners as in what is repeated between them."""
    w, h = 13 + 12 + 15, 9 + 12 + 12
    p = Pic(w, h, 61)
    # The names want nearly all of the plate: the thread runs close to its edge
    m = p.area(scissors(box(1, .8, w - 3, h - 3.2, 2), 7, .14, 24))
    p.shadow(m, 1.0, 1.7, 1.0, .44, False)
    p.sheet(m, CREAM, .5, .18)
    x0, y0, x1, y1 = 2.9, 2.7, w - 4.9, h - 5.1
    q = [(13 + 6 * i + 1.1, y, 13 + 6 * i + 4.9, y) for i in range(-1, 3) for y in (y0, y1)]
    q += [(x, 9 + 6 * i + 1.1, x, 9 + 6 * i + 4.9) for i in range(-1, 3) for x in (x0, x1)]
    stitch(p, q, RED, 1.05)
    return p


def tag():
    """A thread over each corner"""
    w, h = 27, 22
    p = Pic(w, h, 62)
    a, b, c, d = 2.4, 2, w - 4.6, h - 5
    m = p.area(scissors(box(a, b, c, d, 1.4), 7, .12, 24))
    p.shadow(m, 1.1, 2.0, 1.2, .42, False)
    p.sheet(m, CREAM, .5, .18)
    for x, y, i, j in ((a, b, 1, 1), (c, b, -1, 1), (a, d, 1, -1), (c, d, -1, -1)):
        stitch(p, [(x - 1.2 * i, y + 3.8 * j, x + 3.8 * i, y - 1.2 * j)], RED, 1.1)
    return p


def dark():
    """The shadow that boxes throw: a soft round spot"""
    y, x = np.mgrid[:28, :28] - 13.5
    a = np.clip(1 - np.hypot(x, y) / 13, 0, 1) ** 1.5
    return np.concatenate([np.full((28, 28, 3), .11), a[..., None]], 2)
