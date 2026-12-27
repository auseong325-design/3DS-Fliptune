# SPDX-License-Identifier: MIT
"""Makes assets/spring.ftg:   bash tools/newtoy.sh spring
Centimetres. x right, y away from the hand, z up; the origin on the table (head of crates/toys/src/spring.rs). A small one as it
came out of a box in a stationer's shop: 3.5 cm across, 24 flat coils of 3.6 x 1.25 mm; real ones measure 6 to 8 cm (Holmes and
others, "Equilibria and Instabilities of a Slinky", 2014, arXiv:1403.6809, table 1), and everything around it is as small.

The coils are single meshes. Each is one turn of a helix that begins and ends at the back (90 degrees). The program puts one between
every two places of the rules and stretches it: so there are some for every pitch, and none is stretched by more than an eighth."""
import math
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, circle, turned, unit
from stuff import Paint, noise
from toy import Toy

toy = Toy('spring')
OUT, IN, THICK, N = 1.75, 1.39, .125, 17
PITCH = [.13] + [round(.165 * 1.26 ** i, 3) for i in range(9)]
DEEP, HIGH, FRONT, BACK = 4.4, 2.2, -2.7, 2.8               # one step
BOX = (3.8, 3.8, 3.9)

# ---- The wheel of colours: the ring as if pressed flat. From the middle: inner face, edge, outer face. The cover of a song takes the
# place of this picture when the spring is dyed, so the rings stay away from the margin of it.
RINGS = (.51, .53, .77, .79)
# yellow where the lamp stands, warm towards the hand, cool behind, where one sees it through the turns
HUES = [(0, (92, 96, 186)), (32, (58, 116, 196)), (72, (60, 166, 200)), (112, (58, 164, 128)), (150, (142, 190, 80)), (188, (244, 206, 74)),
        (222, (238, 146, 54)), (258, (222, 78, 58)), (296, (220, 88, 130)), (330, (164, 102, 190)), (360, (92, 96, 186))]


def wheel():
    p = Paint(2, 2, 64, (0, 0, 0))
    a, r = np.degrees(np.arctan2(p.y, p.x)) % 360, np.hypot(p.x, p.y)
    p.a = np.stack([np.interp(a, [h[0] for h in HUES], [h[1][k] for h in HUES]) for k in range(3)], 2)
    p.grain(.02, .03)
    near = lambda q, w: np.clip(1 - np.abs(r - q) / w, 0, 1)
    p.lay(np.maximum(near(RINGS[1] + .02, .03), near(RINGS[2] - .02, .03)), (250, 240, 226), .13)       # its two edges, rubbed pale
    return p.done() / 255


toy.picture('WHEEL', wheel(), 'rgb565', mips=True)


def coil(pitch, edge, lit):
    """edge: 1 with its upper side, -1 with the lower one, 0 with none (others lie on both); lit: how much light reaches that side"""
    m, close = Mesh(), pitch < .14
    low, inner = (.78, .62) if close else (.88, .80)
    at = lambda w: math.pi / 2 + 2 * math.pi * w
    uv = lambda a, q: (.5 + .5 * q * math.cos(a), .5 - .5 * q * math.sin(a))
    ring = lambda a, r, z: (r * math.cos(a), r * math.sin(a), z)
    for j in range(N):
        (a, b), (za, zb) = (at(j / N), at((j + 1) / N)), ((j / N - .5) * pitch, ((j + 1) / N - .5) * pitch)
        t = .070 if close else .072 if pitch < .17 else THICK / 2                # those that lie on each other leave no gap to look through
        tilt = .25 if close else .5
        n = lambda q, s, up: (s * math.cos(q), s * math.sin(q), up)
        v = 1.
        m.face([ring(a, OUT, za - t), ring(b, OUT, zb - t), ring(b, OUT, zb + t), ring(a, OUT, za + t)],
               [uv(a, RINGS[3]), uv(b, RINGS[3]), uv(b, RINGS[2]), uv(a, RINGS[2])], [n(a, 1, -tilt), n(b, 1, -tilt), n(b, 1, tilt), n(a, 1, tilt)],
               rgb=[(low,) * 3, (low,) * 3, (v,) * 3, (v,) * 3], gloss=.5)
        i = inner
        m.face([ring(b, IN, zb - t), ring(a, IN, za - t), ring(a, IN, za + t), ring(b, IN, zb + t)],
               [uv(b, RINGS[0]), uv(a, RINGS[0]), uv(a, RINGS[1]), uv(b, RINGS[1])], [n(b, -1, -.4), n(a, -1, -.4), n(a, -1, .4), n(b, -1, .4)],
               rgb=[(i * low,) * 3, (i * low,) * 3, (i,) * 3, (i,) * 3], gloss=.4)
        if edge:
            c = [(a, OUT, za), (b, OUT, zb), (b, IN, zb), (a, IN, za)][::edge]
            m.face([ring(q, r, z + t * edge) for q, r, z in c], [uv(q, RINGS[2] if r == OUT else RINGS[1]) for q, r, z in c],
                   [n(q, .3 if r == OUT else -.2, edge) for q, r, z in c], rgb=(lit,) * 3, gloss=.5 * lit ** 3)
    return m


for k, p in enumerate(PITCH):
    for name, edge in (('LOW', -1), ('TOP', 1)):
        toy.part(f'{name}{k}', coil(p, edge, .94), painted=True)
        if k < 4:                                       # the next one is so near that it stands in its light
            toy.part(f'{name}{k}N', coil(p, edge, (.50, .56, .68, .80)[k]), painted=True)
toy.part('MID', coil(PITCH[0], 0, 1), painted=True)
# where the strip was cut off: seen from the left for its beginning, from the right for its end
for name, s in (('CUT0', 1), ('CUT1', -1)):
    c, m = [(0, IN, -THICK / 2), (0, OUT, -THICK / 2), (0, OUT, THICK / 2), (0, IN, THICK / 2)], Mesh()
    m.face(c[::s], [(.5, .5 - q / 2) for q in (RINGS[1], RINGS[2], RINGS[2], RINGS[1])], rgb=(.8,) * 3, gloss=.3)
    toy.part(name, m, painted=True)

# ---- Surfaces of the rest
WOOD, INK = (188, 134, 86), (54, 58, 82)


def wood(p, seed, up=False, k=.075):
    r = np.random.default_rng(seed)
    a = r.uniform(0, 6.28, 4)
    u, v = (p.y, p.x) if up else (p.x, p.y)
    s = np.sin(v * 15 + 1.7 * np.sin(u * .9 + a[0]) + a[1]) * .5 + np.sin(v * 38 + np.sin(u * 1.6 + a[2]) + a[3]) * .3
    p.a = p.a * (1 + k * s + .03 * noise(p.w, p.h, .9, seed))[..., None]
    return p


def drawer(k, word):
    p = wood(Paint(4.12, 1.80, 22, tuple(v * (1 + .03 * (k % 3 - 1)) for v in WOOD), seed=30 + k), 40 + k)
    paper = p.area(-.86, .06, .86, .68, .04)
    p.under(paper, .10, .45).box(-.92, .0, .92, .74, (150, 118, 62), .06).box(-.82, .09, .82, .65, (240, 230, 204), .02)
    p.under(p.area(-.82, .09, .82, .65, .02), .05, .25, outside=False)
    p.text(0, .37, word, 'NanumPen', 1.1, INK, turn=(1, -2, 2, -1)[k])
    p.under(p.round(0, -.42, .21), .16, .5)
    return p.worn(p.rim(.07), (226, 184, 136), .5)


tread = wood(Paint(DEEP + .2, 5.7, 14, (206, 156, 106), seed=3), 5, k=.06).grain(.012, .03)
tread.worn(np.clip((tread.x - 1.9) / .4, 0, 1), (232, 196, 152), .5).scratches(9, (228, 184, 136), (.3, 1.1), .3)


def knit():
    """Stocking stitch, one V two millimetres wide, with a band of another wool"""
    p = Paint(9.6, 7.2, 14, (214, 204, 184), seed=11)
    u, v = p.x / .26, p.y / .21
    leg = np.abs((u % 1) - .5) * 2                      # 0 in the middle of a V, 1 between two
    s = np.sin(2 * math.pi * (v - leg * .75))
    band = ((p.y > -2.75) & (p.y < -1.65))
    row, col = np.floor((v - leg * .75)).astype(int), np.floor(u).astype(int)
    dots = (row + col) % 2 == 0
    inner = (p.y > -2.52) & (p.y < -1.88)
    navy = band & ~(inner & dots)
    p.a = np.where(navy[..., None], (66, 82, 118), p.a)
    p.a = p.a * (1 + .10 * s - .16 * np.clip(leg - .72, 0, 1) / .28 - .10 * np.clip(.2 - leg, 0, 1) / .2)[..., None]
    return p.grain(.05, .05)


rib = Paint(9.6, 1.7, 14, (66, 82, 118), seed=13)
rib.a = rib.a * (1 + .22 * np.sin(rib.x * 2 * math.pi / .4))[..., None]
rib.grain(.05, .04)
sleeve = Paint(8, 6, 16, (126, 96, 72), seed=15)            # corduroy, its hem sewn twice
sleeve.a = sleeve.a * (1 + .17 * np.sin(sleeve.x * 2 * math.pi / .30))[..., None]
sleeve.grain(.05, .07).times(np.maximum(sleeve.area(-5, 1.98, 5, 2.04), sleeve.area(-5, 1.80, 5, 1.86)), .72)
# the box it was sold in
SKY, RED, CREAM = (92, 158, 188), (206, 66, 56), (244, 236, 214)
RAIN = [(214, 70, 74), (234, 138, 50), (242, 204, 70), (112, 184, 88), (58, 120, 190), (118, 92, 176)]


# round letters as a sign painter draws them, every one in a square of 1 x 1
O = [(.72 + .19 * math.cos(a), .20 + .19 * math.sin(a)) for a in np.linspace(0, 2 * math.pi, 16)]
LETTERS = {
    '무': ([(.2, .95), (.8, .95), (.8, .54), (.2, .54), (.2, .95)], [(.02, .33), (.98, .33)], [(.5, .33), (.5, .0)]),
    '지': ([(.05, .88), (.65, .88)], [(.35, .88), (.31, .5), (.02, .18)], [(.34, .56), (.68, .2)], [(.92, 1), (.92, .0)]),
    '개': ([(.05, .86), (.44, .86), (.36, .45), (.04, .14)], [(.62, .96), (.62, .05)], [(.62, .52), (.92, .52)], [(.92, 1), (.92, .0)]),
    '스': ([(.5, .98), (.44, .66), (.12, .38)], [(.48, .72), (.88, .38)], [(.02, .12), (.98, .12)]),
    '프': ([(.1, .92), (.9, .92)], [(.3, .92), (.33, .46)], [(.7, .92), (.67, .46)], [(.08, .46), (.92, .46)], [(.02, .12), (.98, .12)]),
    '링': ([(.08, .96), (.58, .96), (.58, .74), (.1, .74), (.1, .52), (.62, .50)], [(.92, 1), (.92, .46)], [(x - .12, y) for x, y in O]),
}


def sign(p, word, x, y, size, gap, wide, c):
    """The middle of its foot at (x, y)"""
    left = x - (len(word) * size + (len(word) - 1) * gap) / 2
    for k, letter in enumerate(word):
        for stroke in LETTERS[letter]:
            p.line([(left + k * (size + gap) + u * size, y + v * size) for u, v in stroke], wide, c)
    return p


def front():
    p = Paint(3.8, 3.9, 22, CREAM, seed=21)
    p.box(-2, .20, 2, 2, SKY)
    sign(p, '무지개', .05, .89, .84, .20, .17, (38, 74, 108))
    sign(p, '무지개', 0, .94, .84, .20, .17, (252, 246, 226))
    for k, c in enumerate(RAIN):                        # it goes from one side to the other
        r = 1.62 - k * .11
        p.line([(r * math.cos(a), -1.22 + 1.25 * r * math.sin(a)) for a in np.linspace(0, math.pi, 30)], .13, c)
    sign(p.box(-2, -2, 2, -1.22, RED), '스프링', 0, -1.79, .42, .14, .08, (252, 240, 214))
    p.grain(.012, .02)
    return p.worn(p.rim(.07), (246, 240, 226), .7)


def side():
    p = Paint(3.8, 3.9, 22, CREAM, seed=23)
    p.box(-2, 1.0, 2, 2, SKY).text(0, 1.50, '사용연령 5세 이상', 'Galmuri9', 1, (38, 74, 108))
    for k, c in enumerate(RAIN):                        # broad stripes: small print would only be a blur from the side
        p.box(-2, .62 - k * .26, 2, .88 - k * .26, c)
    p.box(-2, -2, 2, -1.42, RED).text(0, -1.68, 'MADE IN KOREA', 'Galmuri9', 1, (252, 240, 214))
    p.grain(.012, .02)
    return p.worn(p.rim(.07), (246, 240, 226), .7)


def lid():
    p = Paint(3.8, 3.8, 22, SKY, seed=25)
    p.box(-1.62, -1.86, 1.62, -1.80, (52, 96, 122)).box(-.34, -1.9, .34, -1.60, (52, 96, 122), .12)      # the flap is tucked in there
    p.text(-.05, .72, '3-2', 'NanumPen', 2, (40, 44, 70), turn=5).text(.0, -.35, '윤 아', 'NanumPen', 2.6, (40, 44, 70), turn=4)
    p.box(.62, .98, 1.62, 1.58, (246, 214, 84), .04).text(1.12, 1.28, '500', 'Galmuri9', 1, (180, 44, 40))
    p.grain(.012, .02)
    return p.worn(p.rim(.08), (236, 240, 236), .7)


WORDS = ('양말', '엽서', '단추', '실')
s = toy.skins((512, 256), **{f'DRAWER{k}': drawer(k, w) for k, w in enumerate(WORDS)}, TREAD=tread, KNIT=knit(), RIB=rib, SLEEVE=sleeve, FRONT=front(), SIDE=side(), LID=lid(),
              FRAME=wood(Paint(DEEP, HIGH, 14, (150, 100, 62), seed=6), 7), RISER=wood(Paint(5.5, HIGH, 12, (172, 120, 76), seed=8), 9), EDGE=(226, 180, 130), KNOB=(196, 158, 84), DARK=(52, 36, 28),
              CARD=(196, 180, 150))


# ---- Shapes
def carton(w, d, h, b, skin, gloss=.15):
    """A box with narrow slanted edges. skin(face, x, y): face is front, back, left, right, top or bottom, seen from outside"""
    half, m = np.array((w, d, h)) / 2, Mesh()
    look = {(1, -1): 'front', (1, 1): 'back', (0, -1): 'left', (0, 1): 'right', (2, 1): 'top', (2, -1): 'bottom'}
    flat = {'front': lambda p: (p[0], p[2]), 'back': lambda p: (-p[0], p[2]), 'left': lambda p: (-p[1], p[2]), 'right': lambda p: (p[1], p[2]),
            'top': lambda p: (p[0], p[1]), 'bottom': lambda p: (p[0], -p[1])}
    unitv = np.eye(3)

    def at(a, sa, b_, sb, sc):
        p = np.zeros(3)
        c = 3 - a - b_
        p[a], p[b_], p[c] = sa * half[a], sb * (half[b_] - b), sc * (half[c] - b)
        return p

    def put(c, uv, n, out):
        c, uv, n = list(c), list(uv), list(n)
        if np.dot(np.cross(c[1] - c[0], c[2] - c[0]), out) < 0:
            c, uv, n = c[::-1], uv[::-1], n[::-1]
        m.face(c, uv, n, gloss=gloss)
    for (a, sa), name in look.items():
        q = (a + 1) % 3
        c = [at(a, sa, q, i, j) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        o = unitv[a] * sa
        put(c, [skin(name, *flat[name](p)) for p in c], [o] * 4, o)
    for a, q in ((0, 1), (1, 2), (0, 2)):
        for sa in (-1, 1):
            for sq in (-1, 1):
                name, o = look[(a, sa)], unitv[a] * sa + unitv[q] * sq
                c = [at(a, sa, q, sq, -1), at(a, sa, q, sq, 1), at(q, sq, a, sa, 1), at(q, sq, a, sa, -1)]
                n = [unitv[a] * sa + unitv[q] * sq * .4] * 2 + [unitv[q] * sq + unitv[a] * sa * .4] * 2
                put(c, [skin(name, *flat[name](p)) for p in c], n, o)
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                o, name = np.array((sx, sy, sz)), look[(0, sx)]
                c = [at(0, sx, 1, sy, sz), at(1, sy, 0, sx, sz), at(2, sz, 0, sx, sy)]
                put(c, [skin(name, *flat[name](p)) for p in c], [o] * 3, o)
    return m


def loft(rings, uv, begin=True, end=True, under=True, gloss=.06):
    """Rings of the same number of places, one after the other, the normals from the shape itself. uv(i, j) with j from 0 to k.
    under: also what looks down, where no eye ever is"""
    g, m = np.asarray(rings, float), Mesh()
    rows, k = g.shape[:2]
    along, round_ = np.gradient(g, axis=0), np.roll(g, -1, 1) - np.roll(g, 1, 1)
    n = unit(np.cross(round_, along))
    if ((g[1, 0] - g[1].mean(0)) * n[1, 0]).sum() < 0:
        n = -n
    for i in range(rows - 1):
        for j in range(k):
            q = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
            c = np.array([g[a, b % k] for a, b in q])
            w, o = [uv(a, b) for a, b in q], [n[a, b % k] for a, b in q]
            if not under and max(v[2] for v in o) < -.4:
                continue
            if np.dot(np.cross(c[1] - c[0], c[2] - c[0]), o[0] + o[2]) < 0:
                c, w, o = c[::-1], w[::-1], o[::-1]
            m.face(c, w, o, gloss=gloss)
    for on, i, way in ((begin, 0, -1), (end, rows - 1, 1)):
        if not on:
            continue
        mid, out = g[i].mean(0), unit(g[i].mean(0) - g[i - way].mean(0))
        for j in range(k):
            c, w, o = [mid, g[i, j], g[i, (j + 1) % k]], [uv(i, .5), uv(i, j), uv(i, j + 1)], [out, n[i, j] + out, n[i, (j + 1) % k] + out]
            if np.dot(np.cross(c[1] - c[0], c[2] - c[0]), out) < 0:
                c, w, o = c[::-1], w[::-1], o[::-1]
            m.face(c, w, o, gloss=gloss)
    return m


# the step chest: one column for each step, with as many drawers below it as can be seen
def column(kind, rows):
    m, nose, high = Mesh(), .14, .26
    X, F = DEEP + nose, FRONT - nose
    top = lambda x, y: s.TREAD(x - 2.3, y - .05)
    m.face([(0, F + .05, 0), (X - .05, F + .05, 0), (X - .05, BACK, 0), (0, BACK, 0)], [top(0, F), top(X, F), top(X, BACK), top(0, BACK)], gloss=.3)
    lines = [(.05, 0, .8), (0, -.05, .3), (0, -high + .04, -.3), (.04, -high, -.8)]
    for (i0, z0, u0), (i1, z1, u1) in zip(lines, lines[1:]):
        a, b, c = lambda i, z: (0, F + i, z), lambda i, z: (X - i, F + i, z), lambda i, z: (X - i, BACK, z)
        m.face([a(i1, z1), b(i1, z1), b(i0, z0), a(i0, z0)], [s.EDGE.flat] * 4, [(0, -1, u1), (.3, -1, u1), (.3, -1, u0), (0, -1, u0)], gloss=.35)
        m.face([b(i1, z1), c(i1, z1), c(i0, z0), b(i0, z0)], [s.EDGE.flat] * 4, [(1, -.3, u1), (1, 0, u1), (1, 0, u0), (1, -.3, u0)], gloss=.35)
    dark = (.55,) * 3
    m.face([(0, FRONT, -high), (DEEP, FRONT, -high), (X - .04, F + .04, -high), (0, F + .04, -high)], [s.DARK.flat] * 4)
    m.face([(DEEP, FRONT, -high), (DEEP, BACK, -high), (X - .04, BACK, -high), (X - .04, F + .04, -high)], [s.DARK.flat] * 4)
    riser = lambda y, z: s.RISER(y, z + HIGH / 2)
    m.face([(DEEP, FRONT, -HIGH), (DEEP, BACK, -HIGH), (DEEP, BACK, -high), (DEEP, FRONT, -high)], [riser(-2.7, -HIGH), riser(2.7, -HIGH), riser(2.7, -high), riser(-2.7, -high)],
           rgb=[(.72,) * 3, (.62,) * 3, (.62,) * 3, (.78,) * 3], gloss=.25)
    for r in range(rows):
        lo, hi = -HIGH * (r + 1), -HIGH * r - (high if r == 0 else 0)
        frame = lambda x, z: s.FRAME(x - DEEP / 2, z + HIGH * r + HIGH / 2)
        m.face([(0, FRONT, lo), (DEEP, FRONT, lo), (DEEP, FRONT, hi), (0, FRONT, hi)], [frame(0, lo), frame(DEEP, lo), frame(DEEP, hi), frame(0, hi)], rgb=(.62,) * 3, gloss=.2)
        k = (kind * 3 + r) % 4
        skin = getattr(s, f'DRAWER{k}')
        z = -HIGH * r - 1.23
        frames = [[(sx * (2.06 - i), y, z + sz * (.90 - i)) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for i, y in ((.05, F), (0, F + .05), (0, FRONT))]
        put = lambda p: skin(min(max(p[0] - DEEP / 2, -2.04), 2.04), p[2] - z)
        c = [[(x + DEEP / 2, y, h) for x, y, h in f] for f in frames]
        m.face(c[0], [put(p) for p in c[0]], gloss=.3)
        for j, o in enumerate(((0, -1), (1, 0), (0, 1), (-1, 0))):
            q = (j + 1) % 4
            m.face([c[1][j], c[1][q], c[0][q], c[0][j]], [put(p) for p in (c[1][j], c[1][q], c[0][q], c[0][j])], [(o[0], -.5, o[1])] * 2 + [(o[0] * .4, -1, o[1] * .4)] * 2, gloss=.3)
            m.face([c[2][j], c[2][q], c[1][q], c[1][j]], [put(p) for p in (c[1][j], c[1][q], c[1][q], c[1][j])], [(o[0], 0, o[1])] * 4, rgb=(.8,) * 3, gloss=.2)
        knob = turned([(.15, 0), (.20, .19), (0, .27)], 7, lambda *_: s.KNOB.flat, gloss=.9)
        m += knob.at(T(DEEP / 2, FRONT - .14, z - .42) @ R('x', 90))
    return m


for kind in range(4):
    for rows in range(1, 7):
        toy.part(f'COL{kind}{rows}', column(kind, rows), painted=True)


def paper():
    """Wallpaper, 2.2 cm from one repeat to the next: a step is one repeat down and two to the right"""
    p = Paint(2.2, 2.2, 29.1, (226, 220, 200), seed=41)
    p.a = np.where((np.abs(p.x) < .55)[..., None], (216, 214, 194), p.a)
    for x, y in ((0, .55), (-1.1, -.55), (1.1, -.55)):
        p.disc(x, y + .16, .10, (190, 120, 108)).disc(x - .12, y, .08, (150, 164, 138)).disc(x + .12, y - .03, .08, (150, 164, 138))
        p.line([(x, y + .1), (x, y - .22)], .04, (150, 164, 138))
    return p.done()[:64, :64] / 255


toy.picture('PAPER', paper(), 'rgb565', wrap='xy', mips=True)
m = Mesh()
for x0, x1, a0, a1 in ((-22, -6, .86, 1), (-6, 6, 1, 1), (6, 22, 1, .86)):
    for z0, z1 in ((-14, 2), (2, 16)):
        m.face([(x0, BACK, z0), (x1, BACK, z0), (x1, BACK, z1), (x0, BACK, z1)], [(x / 2.2, -z / 2.2) for x, z in ((x0, z0), (x1, z0), (x1, z1), (x0, z1))],
               rgb=[(a,) * 3 for a in (a0, a1, a1, a0)], gloss=.05)
toy.part('WALL', m, painted=True)

# the box: which way its sides look
carton_ = carton(*BOX, .05, lambda f, x, y: {'front': s.FRONT, 'back': s.FRONT, 'left': s.SIDE, 'right': s.SIDE, 'top': s.LID, 'bottom': s.LID}[f](x, y)).at(T(0, 0, BOX[2] / 2))
toy.whole(carton_)
toy.part('BOX', carton_, painted=True)


# a mitten, palm up: its fingers away from the hand that plays, the coils lie at the origin
def oval(x, y, z, w, t, k, p=.78):
    f = lambda v: math.copysign(abs(v) ** p, v)
    return [(x + w * f(math.cos(a)), y, z + t * f(math.sin(a))) for a in np.arange(k) * 2 * math.pi / k]


def mitten(side):
    K = 12
    rows = [(-2.75, 1.20, .62, -.62), (-1.9, 1.95, .62, -.58), (-.4, 2.28, .60, -.60), (1.3, 2.26, .57, -.57), (2.6, 2.02, .50, -.40), (3.4, 1.52, .40, -.14), (3.82, .80, .22, .06)]
    hand = loft([oval(0, y, z, w, t, K) for y, w, t, z in rows], lambda i, j: s.KNIT((j / K - .5) * 9.4, rows[i][0] - .5), begin=False)
    P = 6
    path = [(1.25, -1.7, -.60, .50), (2.05, -.75, -.42, .58), (2.62, .15, -.12, .55), (2.95, .85, .16, .42), (3.05, 1.18, .28, .20)]
    rings = []
    for x, y, z, r in path:                             # round, across the way the thumb goes
        d, u = np.array((.55, .78, .30)), np.array((0, 0, 1.))
        d = d / np.linalg.norm(d)
        a = np.cross(d, u)
        a /= np.linalg.norm(a)
        b = np.cross(a, d)
        rings.append([np.array((x, y, z)) + r * (a * math.cos(q) + b * math.sin(q)) for q in np.arange(P) * 2 * math.pi / P])
    thumb = loft(rings, lambda i, j: s.KNIT((j / P - .5) * 4, i * .8), begin=False)
    cuff = loft([oval(0, y, z, w, t, K, 1) for y, w, t, z in ((-2.35, 1.42, .72, -.62), (-2.55, 1.60, .84, -.63), (-3.85, 1.62, .86, -.68))],
                lambda i, j: s.RIB((j / K - .5) * 9.4, (-.8, -.6, .6)[i]), end=False, under=False)                              # it goes on in the sleeve
    arm = loft([oval(0, y, z, w, t, K, 1) for y, w, t, z in ((-3.55, 1.70, 1.00, -.72), (-3.75, 1.92, 1.16, -.74), (-6.5, 2.05, 1.26, -1.0), (-13.5, 2.45, 1.55, -1.7))],
               lambda i, j: s.SLEEVE((j / K - .5) * 7.8, (2.8, 2.5, .5, -2.8)[i]), end=False, under=False)
    m = hand + thumb + cuff + arm
    return m if side > 0 else m.at(np.diag([-1., 1, 1, 1]))


for name, side_ in (('LEFT', -1), ('RIGHT', 1)):
    m = mitten(side_)
    toy.part(name, m, near=[turned([(OUT, 0), (OUT, 2.4)], 10, lambda *_: (0, 0))], reach=1.4, deep=.7)

toy.shadow('DISC', circle(OUT, 24), room=1.2)
toy.shadow('TIGHT', circle(OUT, 24), room=.35, k=8, soft=(.18, .10))
toy.shadow('BOX_SHADE', [(-1.9, -1.9), (1.9, -1.9), (1.9, 1.9), (-1.9, 1.9)])
toy.save()
