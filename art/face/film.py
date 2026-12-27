# SPDX-License-Identifier: MIT
"""The name as drawn letters, as the DSi and DS editions write it: thin `3DS`, bold `Fliptune` whose u and n are one line.
Units: small letters are 500 high, capitals 710, y up. Letters are whole curves, joined and cut."""
from types import SimpleNamespace
import cv2
import numpy as np
from pathops import Path, PathOp, op

SMALL, TALL, DEPTH, ROUND = 500, 710, -200, .60
# upright stroke, level stroke, radius of the bowls, width of the n, dot of the i, space at a straight, round and open side
BOLD = SimpleNamespace(v=122, h=106, r=217, w=444, dot=75, end=30, side=dict(I=41, O=27, C=25, T=5, F=0, S=22))
THIN = SimpleNamespace(v=62, h=57, r=207, w=430, dot=47, end=30, side=dict(I=54, O=40, C=34, T=5, F=0, S=30))
GAP = 178


def poly(*p):
    path = Path()
    pen = path.getPen()
    pen.moveTo(p[0])
    for q in p[1:]:
        pen.lineTo(q)
    pen.closePath()
    return path


def box(x0, y0, x1, y1):
    return poly((x0, y0), (x1, y0), (x1, y1), (x0, y1))


def round_box(x0, y0, x1, y1, tl=0, tr=0, br=0, bl=0, q=ROUND):
    """Radii are numbers or (across, up)"""
    (a, b), (c, d), (e, g), (h, i) = (r if isinstance(r, tuple) else (r, r) for r in (tl, tr, br, bl))
    path, k = Path(), 1 - q
    n = path.getPen()
    n.moveTo((x0, y1 - b))
    n.curveTo((x0, y1 - b * k), (x0 + a * k, y1), (x0 + a, y1))
    n.lineTo((x1 - c, y1))
    n.curveTo((x1 - c * k, y1), (x1, y1 - d * k), (x1, y1 - d))
    n.lineTo((x1, y0 + g))
    n.curveTo((x1, y0 + g * k), (x1 - e * k, y0), (x1 - e, y0))
    n.lineTo((x0 + h, y0))
    n.curveTo((x0 + h * k, y0), (x0, y0 + i * k), (x0, y0 + i))
    n.closePath()
    return path


def join(first, *more):
    for p in more:
        first = op(first, p, PathOp.UNION)
    return first


def cut(first, *more):
    for p in more:
        first = op(first, p, PathOp.DIFFERENCE)
    return first


def both(a, b):
    return op(a, b, PathOp.INTERSECTION)


def turned(p, w):
    return p.transform(-1, 0, 0, -1, w, SMALL)


def moved(p, x):
    return p.transform(1, 0, 0, 1, x, 0)


def ring(s, x0, y0, x1, y1, r, left=1):
    """A closed bowl; `left` 0: the left side has square corners"""
    i = (max(8, r - s.v), max(8, r - s.h))
    a = (i[0] * left, i[1] * left)
    return cut(round_box(x0, y0, x1, y1, r * left, r, r, r * left), round_box(x0 + s.v, y0 + s.h, x1 - s.v, y1 - s.h, a, i, i, a))


def bowl(s, y0, y1, w, r):
    """Open to the left: the lower half of the S, both halves of the 3"""
    i = (max(8, r - s.v), max(8, r - s.h))
    return cut(round_box(0, y0, w, y1, 0, r, r, 0), round_box(-99, y0 + s.h, w - s.v, y1 - s.h, 0, i, i, 0))


def middle(s):
    return TALL * .508, s.h / 2


def three(s):
    w, (m, t) = s.w * 1.06, middle(s)
    up, low = (min(s.r * 1.02, v / 2) for v in (TALL - m + t, m + t))
    p = join(bowl(s, m - t, TALL, w, up), bowl(s, 0, m + t, w, low))
    return cut(p, box(-9, m - t - 1, w * .30, m + t + 1), box(-9, m + t, s.end * .6, TALL + 9), box(-9, -9, s.end * .6, m - t)), w


def d(s):
    w = s.w * 1.2
    return ring(s, 0, 0, w, TALL, s.r * 1.28, left=0), w


def capital_s(s):
    w, (m, t) = s.w * 1.08, middle(s)
    up, low = (min(s.r * 1.02, v / 2) for v in (TALL - m + t, m + t))
    top = bowl(s, 0, TALL - m + t, w, up).transform(-1, 0, 0, 1, w, m - t)
    top = cut(top, box(w - s.end, m + t + 1, w + 99, TALL + 9), box(w - low, m - t - 9, w + 9, m + t + 1))
    foot = cut(bowl(s, 0, m + t, w, low), box(-9, -9, s.end * .6, m - t - 1), box(-9, m - t - 9, up, m + t + 9))
    return join(top, foot), w


def f(s):
    w, m = s.w * .90, TALL * .468
    return join(box(0, 0, s.v, TALL), box(0, TALL - s.h, w, TALL), box(0, m - s.h / 2, w * .92, m + s.h / 2)), w


def l(s):   # noqa: E741, E743
    return box(0, 0, s.v, TALL), s.v


def i(s):
    c, y, r = s.v / 2, TALL - s.dot + 14, s.dot
    return join(box(0, 0, s.v, SMALL), round_box(c - r, y - r, c + r, y + r, r, r, r, r, q=.5523)), s.v


def p(s):
    w = s.w + 14
    return join(ring(s, 0, 0, w, SMALL, s.r), box(0, DEPTH, s.v, SMALL - s.r)), w


def t(s):
    w, x, r, far = s.w * .72, s.w * .19, s.r * .80, s.w + 900
    hook = cut(round_box(x, 0, x + far, 1200, bl=r), round_box(x + s.v, s.h, x + far, 1200, bl=(max(8, r - s.v), max(8, r - s.h))))
    return join(both(hook, box(0, 0, w, SMALL + 146)), box(0, SMALL - s.h * .96, w, SMALL)), w


def un(s):
    """Down, round, up the stroke that u and n share, round, down"""
    n = both(ring(s, 0, -900, s.w, SMALL, s.r), box(-9, 0, s.w + 9, SMALL + 9))
    half, far = SMALL / 2, s.w - s.v
    u = cut(turned(n, s.w), box(far - 1, half, s.w + 9, SMALL + 9))
    return join(u, moved(cut(n, box(-9, -9, s.v + 1, half)), far)), s.w + far


def e(s):
    w, m, h, r = s.w + 14, SMALL * .495, s.h * .92, s.r
    a = cut(ring(s, 0, 0, w, SMALL, r), box(w - r, -9, w + 9, m - h / 2))
    return join(a, box(w - r - 5, 0, w - 34, s.h), box(s.v / 2, m - h / 2, w - s.v / 2, m + h / 2), box(w - s.v, m - h / 2, w, m + h / 2)), w


GLYPHS = {'3': (three, 'SO'), 'D': (d, 'IO'), 'S': (capital_s, 'SS'), 'F': (f, 'IF'), 'l': (l, 'II'), 'i': (i, 'II'), 'p': (p, 'IO'), 't': (t, 'TT'),
          '~': (un, 'II'), 'e': (e, 'OC')}
CLOSER = {'Fl': 14, 'pt': 4, '~e': 2}


def name():
    """The curves of all letters where they stand, and how wide the name is"""
    x, out = 0, []
    for word, s in (('3DS', THIN), ('Flipt~e', BOLD)):
        before = None
        for k in word:
            make, side = GLYPHS[k]
            path, w = make(s)
            if before:
                x += s.side[GLYPHS[before][1][1]] + s.side[side[0]] + CLOSER.get(before + k, 0)
            out.append(moved(path, x))
            x, before = x + w, k
        x += GAP
    return out, x - GAP


def svg(rgb):
    paths, w = name()
    num = lambda a: ' '.join(f'{round(x, 1):g} {round(TALL + 30 - y, 1):g}' for x, y in a)
    kind = dict(moveTo='M', lineTo='L', curveTo='C', closePath='Z')
    lines = ''.join(f'  <path d="{"".join(kind[v] + (num(a) if a else "") for v, a in p.segments)}"/>\n' for p in paths)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-100 -100 {round(w) + 200} {TALL - DEPTH + 245}" fill="{rgb}">'
            f'<title>3DS Fliptune</title>\n{lines}</svg>\n')


def drawn(wide, ss=8):
    """Opacity 0 to 1, `wide` points across; the picture ends at the feet of the capitals and under the p"""
    paths, w = name()
    k = wide / w * ss
    h = int(np.ceil((TALL + 30 - DEPTH) * k / ss))
    m = np.zeros((h * ss, wide * ss), np.uint8)
    for path in paths:
        rows = []
        for v, a in path.segments:
            if v == 'moveTo':
                rows.append([a[0]])
            elif v == 'lineTo':
                rows[-1].append(a[0])
            elif v == 'curveTo':
                c, u = np.array([rows[-1][-1], *a]), np.linspace(0, 1, 24)[1:, None]
                rows[-1] += list((1 - u) ** 3 * c[0] + 3 * (1 - u) ** 2 * u * c[1] + 3 * (1 - u) * u * u * c[2] + u ** 3 * c[3])
        one = np.zeros_like(m)
        cv2.fillPoly(one, [np.round((np.array(r) * (k, -k) + (0, (TALL + 30) * k) - .5) * 256).astype(np.int32) for r in rows], 255, shift=8)
        m = np.maximum(m, one)
    return cv2.resize(m, (wide, h), interpolation=cv2.INTER_AREA).astype(float) / 255
