# SPDX-License-Identifier: MIT
"""The shapes: the shell with everything that is fixed in it, a hub, a pack of tape, the window, and the small parts a finger can move.
Centimetres; the middle of the shell is the origin, the hand's side looks to +z, the open edge to -y."""
import math
import numpy as np
from form import Mesh, R, T, box, circle, leaks, plate, rounded, shade, turned, unit, wall, weld
import paint as P
from paint import D, H, W, HEAD, HEAD_IN, HEAD_UP, HOLES, HX, HY, LABEL, SCREWS, STAR, WINDOW, mid

CUT, FAT = .085, .60                                    # bevel all around, and half the thickness at the open edge
Z = D / 2
LID = Z - .09                                           # underside of the front, inside
BORE, NECK, RIM = .465, .535, 1.085                     # the hub: hole, neck in the hole of the shell, core that the tape winds on
SHAFT = .575                                            # holes of the shell around the necks
SLOTS = ((0, .72), (-1.56, .30), (1.56, .30), (-2.78, .46), (2.78, .46))     # openings of the open edge: middle, half width
GREY = tuple(v / 255 for v in P.SHELL)


def uv(x, y):
    return x / 512, y / 256


def flat(box_):
    return uv(*mid(box_))


def front(x, y):
    return uv(P.U(x), P.V(y))


def rough(x, y):
    """Plain plastic for sides that nobody looks at closely"""
    x0, y0, w, h = P.BACK
    return uv(x0 + 2 + (x / W + .5) * (w - 4), y0 + 2 + (y / H + .5) * (h - 4))


def rim(inset=0., r=.36, k=4):
    p, n = rounded(W - 2 * inset, H - 2 * inset, r - inset, k)
    return p, n


def head(inset=0.):
    """The thick part, counter-clockwise from the lower left"""
    s = inset
    return np.array([(-HEAD + s, -H / 2), (HEAD - s, -H / 2), (HEAD_IN - s, HEAD_UP - H / 2 - s), (s - HEAD_IN, HEAD_UP - H / 2 - s)])


def outline():
    """The edge of the shell from the right end of the head once around to its left end, with directions outwards"""
    p, n = rim()
    q, m = rim(CUT)
    i = [k for k in range(len(p)) if n[k][1] < -.999]           # the two ends of the lower edge
    lo, hi = min(i), max(i)
    order = list(range(hi, len(p))) + list(range(lo + 1))
    p, n, q = p[order], n[order], q[order]
    down = np.array([(0., -1.)])
    ends = lambda a, y: np.concatenate([[(HEAD, y)], a, [(-HEAD, y)]])
    p, q, n = ends(p, -H / 2), ends(q, CUT - H / 2), np.concatenate([down, n, down])
    q[0, 0], q[-1, 0] = HEAD - CUT * .2126, CUT * .2126 - HEAD
    return p, q, n


def label_uv(x, y):
    """On the paper of the other side"""
    return (P.U(x) - round(P.U(-P.END))) / 256, (P.V(y) - round(P.V(LABEL[1]))) / 128


def papers(plain):
    """What lies on the front beside the thick part: shell, paper, the frame of the window. Twice for the other side: all but its
    own paper, and that"""
    l, t, r, b = LABEL
    box_ = lambda x0, x1: np.array([(x0, b), (x1, b), (x1, t), (x0, t)])
    wx, wy, wr = WINDOW
    frame, _ = rounded(2 * wx + .34, 2 * wy + .34, wr + .15, 3, 0, HY)
    glass, inwards = rounded(2 * wx, 2 * wy, wr, 3, 0, HY)
    m = plate(plain, Z, 1, front, [box_(l, r)], 2.4, .10, gloss=.3)
    m += plate(frame, Z, 1, front, [glass], 9, 0, gloss=.25)
    m += wall(glass, inwards, LID, Z, lambda i, t: front(0, .9 + HY), inward=True, gloss=.25)
    # a little below the paper and under its edge, or a dot of the dark inside shows between the two here and there
    e = P.END - .06
    ends = plate(box_(l, -e), Z - .004, 1, front, (), 9, 0, gloss=.13) + plate(box_(e, r), Z - .004, 1, front, (), 9, 0, gloss=.13)
    paper = lambda x0, x1, k: plate(box_(x0, x1), Z, 1, k, [frame], 2.4, .05, gloss=.13)
    return m, paper(l, r, front), ends, paper(-P.END, P.END, label_uv)


def half(back, open_=False):
    """Outside of one half: rim, face, thick part. `back`: closed, without paper and window; the front has its own. `open_`: only
    what both halves have, for the other side, whose face is `other`"""
    m = Mesh()
    p, q, n = outline()
    length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    x0, y0, w, h = P.SIDE
    at = lambda i, z: uv(x0 + length[i] / length[-1] * w, y0 + h / 2 - z / D * h)
    m += wall(p, n, 0, Z - CUT, lambda i, t: at(i, t * (Z - CUT)), close=False, n1=.25, gloss=.42)
    m += wall(p, n, Z - CUT, Z, lambda i, t: at(i, Z - CUT + t * CUT * 1.4), close=False, n0=.6, n1=1.6, q=q, gloss=.42)
    inner = head()[::-1]
    tubes = [circle(r, 10, x, y - H / 2) for x, y, r in HOLES]
    top = head(.05)
    if open_:
        pass
    elif back:
        shafts = [circle(SHAFT, 16, x, HY) for x in (HX, -HX)]
        m += plate(np.concatenate([q, inner[:2]]), Z, 1, rough, shafts, 9, .10, gloss=.4)
        m += plate(top, FAT, 1, rough, tubes, 9, .10, gloss=.4)
        for c in shafts:
            m += wall(c, unit(c - c.mean(0)), .30, Z, lambda i, t: flat(P.DARK), inward=True, gloss=.2)
    else:
        rest, paper, *_ = papers(np.concatenate([q, inner[:2]]))
        m += rest + paper
        m += plate(top, FAT, 1, front, tubes, 2.4, .10, gloss=.38)
    for i, s in ((0, 1), (-1, -1)):                         # where the rim ends at the thick part
        c = [(*p[i], Z - CUT), (*p[i], Z), (*q[i], Z)]
        m.face(c[::-s], flat(P.DARK), rgb=(.9, .9, .95), gloss=.2)
    # the sides of the thick part, and half of each hole through it
    foot, up = head(), top
    for i in (1, 2, 3):
        j = (i + 1) % 4
        k = rough if back else front
        g = ((.78, .80, .84), (.95, .97, 1.), (1.45, 1.42, 1.36))[i - 1]
        m.face([(*foot[i], Z), (*foot[j], Z), (*up[j], FAT), (*up[i], FAT)], [k(*foot[i]), k(*foot[j]), k(*up[j]), k(*up[i])],
               rgb=g if max(g) <= 1 else tuple(v / 1.45 for v in g), gloss=.5)
    for c in tubes:
        m += wall(c, unit(c - c.mean(0)), 0, FAT, lambda i, t: flat(P.DARK), inward=True, gloss=.2)
    return m


def other():
    """The face of the other side: everything but its paper, and its paper"""
    _, q, _ = outline()
    rest, _, ends, paper = papers(np.concatenate([q, head()[::-1][:2]]))
    tubes = [circle(r, 10, x, y - H / 2) for x, y, r in HOLES]
    return rest + ends + plate(head(.05), FAT, 1, front, tubes, 2.4, .10, gloss=.38), paper


def open_edge():
    """The edge with the gap for the head: openings with the tape behind them, a felt pad on a spring, white rollers"""
    m = Mesh()
    deep, high = .30, .37
    x0, y0, w, h = P.EDGE
    at = lambda x, z: uv(x0 + (x / HEAD / 2 + .5) * w, y0 + (.5 - z / FAT / 2) * h)
    # seen from below: x to the right, z down, so that the plate is built with y = -z
    e = .05
    edge = np.array([(-HEAD, -Z), (-HEAD + e, -FAT), (HEAD - e, -FAT), (HEAD, -Z), (HEAD, Z), (HEAD - e, FAT), (-HEAD + e, FAT), (-HEAD, Z)])
    holes = [np.array([(x - r, -high), (x + r, -high), (x + r, high), (x - r, high)]) for x, r in SLOTS]
    turn = R('x', 90)                                   # (x, y, z) to (x, -z, y): what looked up now looks along -y
    m += plate(edge, H / 2, 1, lambda x, y: at(x, y), holes, 2.4, 0, gloss=.42).at(turn)
    for (x, r), q in zip(SLOTS, holes):
        n = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * .7
        m += wall(q, n, H / 2 - deep, H / 2, lambda i, t: flat(P.DARK), inward=True, gloss=.2, rgb=(.9, .9, .95)).at(turn)
        m.face([(x - r, deep - H / 2, high), (x - r, deep - H / 2, -high), (x + r, deep - H / 2, -high), (x + r, deep - H / 2, high)], flat(P.DARK), gloss=.1)
        z = .13
        m.face([(x - r, z - H / 2, .19), (x - r, z - H / 2, -.19), (x + r, z - H / 2, -.19), (x + r, z - H / 2, .19)], flat(P.TAPE), gloss=.7,
               n=(0, -1, .35))
    for x in (-2.95, 2.95):                             # rollers: only the part that shows
        for i in range(5):
            a, b = (math.pi * (1 + v / 5) for v in (i, i + 1))
            pt = lambda a, z: (x + .19 * math.cos(a), .36 - H / 2 + .19 * math.sin(a), z)
            nn = [(math.cos(v), math.sin(v), 0) for v in (a, a, b, b)]
            m.face([pt(a, high), pt(a, -high), pt(b, -high), pt(b, high)], flat(P.ROLLER), nn, gloss=.4)
    return m


def felt():
    """A pad on a strip of copper, wider than the tape, so that it shows on both sides of it. Pushed in, it moves along +y."""
    m, y = Mesh(), .25 - H / 2
    m.face([(-.64, y, .33), (-.64, y, -.33), (.64, y, -.33), (.64, y, .33)], flat(P.COPPER), gloss=.9, n=(0, -1, .3))
    return m + box(.54, .11, .62, flat(P.FELT), gloss=0).at(T(0, y - .055))


def inside():
    """What the window shows between the reels: a dark sheet below, walls, the underside of the front"""
    m = Mesh()
    p, n = rounded(9.1, 4.9, .3, 1, 0, .5)
    lo = -.30
    wx, wy, wr = WINDOW
    glass, _ = rounded(2 * wx, 2 * wy, wr, 3, 0, HY)
    shafts = [circle(SHAFT, 16, x, HY) for x in (HX, -HX)]
    dark = lambda x, y: flat(P.DARK)
    m += plate(p, lo, 1, dark, shafts, 9, 0, rgb=(1, 1, 1), gloss=.25)
    m += plate(p, LID, -1, dark, [glass], 9, 0, rgb=(.6, .6, .6), gloss=.1)
    m += wall(p, n, lo, LID, lambda i, t: flat(P.DARK), inward=True, gloss=.1, rgb=(.8, .8, .8))
    return m


def tab():
    """A tongue of the write protection, hinged on its inner side: the origin lies in the middle of the hinge"""
    return box(.50, .22, .10, rough(1, 1), gloss=.55, rgb=(1, 1, 1)).at(T(0, .11, -.05))


def shell():
    """Closed from behind: so it is looked through, as from the front only the front can be seen into"""
    return half(False) + half(True).at(R('y', 180)) + open_edge() + inside()


def hub():
    """White plastic with six teeth for the drive (or a pencil), open all the way through"""
    m, k = Mesh(), 20
    x0, y0, w, h = P.HUB
    cx, cy, s = x0 + w / 2, y0 + h / 2, w / 2 / 1.11
    top = lambda x, y: uv(cx + x * s, cy - y * s)
    hole = []
    for i in range(6):
        for a, r in ((-9, BORE), (-8, .375), (8, .375), (9, BORE), (30, BORE)):
            a = math.radians(60 * i + a)
            hole.append((r * math.cos(a), r * math.sin(a)))
    hole = np.array(hole)
    d = unit(np.roll(hole, -1, 0) - hole)
    out = np.stack([d[:, 1], -d[:, 0]], 1)
    foot = -.20                                             # nobody looks at its underside: flat
    for i in range(len(hole)):                              # each side of a tooth is flat
        j = (i + 1) % len(hole)
        c = [(*hole[j], foot), (*hole[i], foot), (*hole[i], .335), (*hole[j], .335)]
        m.face(c, [top(*c[0][:2])] * 4, (*-out[i], 0), rgb=(.80, .79, .76), gloss=.4)
    m += plate(circle(NECK, k), .335, 1, top, [hole], 9, 0, gloss=.5)
    m += plate(circle(RIM, k), foot, -1, top, [hole], 9, 0, gloss=.3, rgb=(.7, .7, .7))
    return m + turned([(RIM, .20), (NECK, .20), (NECK, .335)], k, lambda i, t, x, y: top(x, y), (1,), gloss=.45)    # the tape hides its rim


def pack():
    """Wound tape. Radius 1 here: scaled to the radius it has just then, but the core is a hub, whatever the scale."""
    m, k, core = Mesh(), 32, .425                           # under the rim of the hub when it is full, outside its bore when empty
    x0, y0, w, h = P.PACK
    cx, cy, s = x0 + w / 2, y0 + h / 2, w / 2 - 1
    for i in range(k):
        a, b = 2 * math.pi * i / k, 2 * math.pi * (i + 1) / k
        c = [(r * math.cos(v), r * math.sin(v)) for r, v in ((core, a), (1, a), (1, b), (core, b))]
        # the light runs over the layers as over a record
        n = [(-.16 * math.sin(v), .16 * math.cos(v), 1) for v in (a, a, b, b)]
        m.face([(*q, .19) for q in c], [uv(cx + x * s, cy - y * s) for x, y in c], n, gloss=.55)
        q = [(*c[1], -.19), (*c[2], -.19), (*c[2], .19), (*c[1], .19)]
        m.face(q, flat(P.TAPE), [(math.cos(v), math.sin(v), 0) for v in (a, b, b, a)], gloss=.5, rgb=(.8, .8, .8))
    return m


def pane():
    """The window, clear, with holes for the necks of the hubs"""
    wx, wy, wr = WINDOW
    glass, _ = rounded(2 * wx, 2 * wy, wr, 3, 0, HY)
    shafts = [circle(SHAFT, 16, x, HY) for x in (HX, -HX)]
    k = 192 / (2 * wx)
    at = lambda x, y: ((96 + x * k) / 256, (24 - (y - HY) * k) / 64)
    m = plate(glass, Z - .035, 1, at, shafts, 1.6, .22, gloss=1)
    for c in shafts:                                        # the cut edge catches the light
        d = unit(c - c.mean(0))
        for i in range(len(c)):
            j = (i + 1) % len(c)
            o = c + d * .05
            m.face([(*c[i], Z - .034), (*o[i], Z - .034), (*o[j], Z - .034), (*c[j], Z - .034)], (200 / 256, 32 / 64), gloss=1)
    return m


def screw():
    x0, y0, w, h = P.SCREW
    at = lambda x, y: uv(x0 + w / 2 + x / .19 * (w / 2 - .5), y0 + h / 2 - y / .19 * (h / 2 - .5))
    return turned([(.185, 0), (.13, .025), (0, .03)], 8, lambda i, t, x, y: at(x, y), (), math.pi / 8, gloss=1)


def star():
    """A paper star as a net, so that a tip can be lifted. Middle at the origin, radius 1."""
    x0, y0, w, h = P.STAR_AT
    at = lambda x, y: uv(x0 + w / 2 + x * w / 2, y0 + h / 2 - y * h / 2)
    p = [(math.sin(math.pi / 5 * i) * (1 if i % 2 == 0 else .52), math.cos(math.pi / 5 * i) * (1 if i % 2 == 0 else .52)) for i in range(10)]
    m = Mesh()
    for i in range(10):
        c = [(0, 0), p[(i + 1) % 10], p[i]]
        m.face([(*q, 0) for q in c], [at(*q) for q in c], gloss=.2)
    return m


def pencil():
    """A short one, used up by half. Its point lies at the origin, it stands along +z: wood, paint, tin, rubber"""
    m, r = Mesh(), .385
    a0 = math.pi / 6
    x0, y0, w, h = P.PENCIL
    tx, ty, tw, th = P.TIP
    z0, z1 = 1.55, 4.55
    six = circle(r, 6, a0=a0)
    # the cone ends where the paint begins: lower in the middle of a side
    ring = [np.array((*(np.array(six[i // 2]) * .885), z0 + .02)) if i % 2 == 0 else
            np.array((*((np.array(six[i // 2]) + six[(i // 2 + 1) % 6]) / 2 * .985), z0 - .10)) for i in range(12)]
    lead = [(.055 * math.cos(a0 + i * a0), .055 * math.sin(a0 + i * a0), .22) for i in range(12)]
    out = lambda i: (math.cos(a0 + i * a0) * .96, math.sin(a0 + i * a0) * .96, -.25)
    for i in range(12):
        j = (i + 1) % 12
        m.face([(0, 0, 0), lead[j], lead[i]], uv(tx + 3, ty + th / 2), [out(i), out(j), out(i)], gloss=.5)
        t0, t1 = ty + 2 + 20 * i / 12, ty + 2 + 20 * (i + 1) / 12
        m.face([lead[i], lead[j], ring[j], ring[i]], [uv(tx + 7, t0), uv(tx + 7, t1), uv(tx + 22, t1), uv(tx + 22, t0)],
               [out(i), out(j), out(j), out(i)], gloss=.12)
    for i in range(6):
        j, d = (i + 1) % 6, a0 + (i + .5) * math.pi / 3
        a, b = np.array(six[i]), np.array(six[j])
        n = (math.cos(d), math.sin(d), 0)
        v0, v1 = y0 + 6 * i + .3, y0 + 6 * i + 5.7
        e = (a + b) / 2 * .985
        lo = [(*a, z0 + .30), (*e, z0 - .10), (*b, z0 + .30)]
        w_ = [uv(x0 + 9, v0), uv(x0 + 1, (v0 + v1) / 2), uv(x0 + 9, v1)]
        up = [(*b, z1 + .02), (*a, z1 + .02)]                # into the tin
        far = [uv(x0 + w - 1, v1), uv(x0 + w - 1, v0)]
        m.face([lo[1], lo[2], up[0]], [w_[1], w_[2], far[0]], n, gloss=.75)
        m.face([lo[1], up[0], up[1]], [w_[1], far[0], far[1]], n, gloss=.75)
        m.face([lo[1], up[1], lo[0]], [w_[1], far[1], w_[0]], n, gloss=.75)
        wood = uv(tx + 22, ty + 12)
        m.face([ring[2 * i], lo[1], lo[0]], wood, n, gloss=.12)
        m.face([lo[1], ring[2 * j], lo[2]], wood, n, gloss=.12)
    at = lambda i, t, x, y: flat(P.FERRULE if i < 6 else P.RUBBER)
    m += turned([(.30, z1), (.41, z1 + .02), (.41, z1 + .16), (.385, z1 + .20), (.41, z1 + .24), (.41, z1 + .41), (.33, z1 + .42)], 12, at, (1,), gloss=1)
    m += turned([(.36, z1 + .42), (.375, z1 + .80), (.30, z1 + .95), (0, z1 + 1.0)], 12, lambda *a: flat(P.RUBBER), (), gloss=.08)
    return m


def ground():
    """The mat, 60 x 48 cm around the origin at z 0, finer in the middle where the eye is near"""
    m = Mesh()
    xs, ys = (-30, -14, -7, 0, 7, 14, 30), (-24, -11, -4, 4, 11, 24)
    for x0, x1 in zip(xs, xs[1:]):
        for y0, y1 in zip(ys, ys[1:]):
            c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            m.face([(*q, 0) for q in c], [(x / 20 + 2, 2 - y / 20) for x, y in c], gloss=.1)
    return m


def fixed():
    """Shell and hub with the shade that folds and holes keep, for both reels half full"""
    h, p = hub(), pack()
    reels = [h.at(T(x, HY)) + p.at(T(x, HY) @ np.diag([1.9, 1.9, 1, 1])) for x in (HX, -HX)]
    # paper and front are painted with their shade already
    deepish = lambda c: ~((np.abs(c[:, 2] - Z) < .01) | (np.abs(np.abs(c[:, 2]) - FAT) < .01))
    s = weld(shell())
    shut = weld(half(False) + half(False, True).at(R('y', 180)) + open_edge())
    s2, inner = shade(shut, [s, *reels], only=deepish), shade(weld(inside()), [s, *reels], only=deepish)
    return s2, inner, shade(h, [h, p.at(np.diag([1.9, 1.9, 1, 1]))], 1., only=lambda c: c[:, 2] > -.3), p


def closed():
    """No ray from any side may meet the back of a surface first, with the reels as different as they get and in the middle"""
    s, h, p = shell(), hub(), pack()
    play = .06                                              # as far as a hub can move in its hole
    for r0, r1, dx, dy in ((1.12, 2.41, 0, -play), (1.9, 1.9, play, 0), (2.41, 1.12, -play, 0), (1.5, 2.2, 0, play)):
        reel = lambda x, r: (h + p.at(np.diag([r, r, 1, 1]))).at(T(x + dx, HY + dy))
        found = leaks(s + reel(HX, r0) + reel(-HX, r1) + felt().at(T(0, .07 if dx else 0)))
        assert not found, found
    for name, m in dict(pencil=pencil(), tab=tab()).items():
        assert not leaks(m), name
