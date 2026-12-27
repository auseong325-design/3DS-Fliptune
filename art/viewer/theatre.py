# SPDX-License-Identifier: MIT
"""What one sees in the viewer: a table theatre of cut card. The window in the origin, everything else behind it (z below 0), for an eye
24 cm in front of it. White card gets its colour when it is drawn, so one theatre has a day, an evening and a night."""
import math
import numpy as np
from form import Mesh, R, T, block, circle, outward, plate, rounded, tube, turned, wall
from stuff import Paint

CREAM = (240, 230, 206)


def card(outline, uv, thick=.14, edge=(.93, .92, .90)):
    """A cut-out: the face and the edge that the scissors left. Nobody sees it from behind."""
    p = np.asarray(outline, float)
    try:
        m = plate(p, 0, 1, uv, (), 9, gloss=.05)
    except ValueError:                                  # hollow corners need more points between them
        m = plate(p, 0, 1, uv, (), 1.2, gloss=.05)
    return m + wall(p, outward(p), -thick, 0, lambda i, t: uv(*(p[i % len(p)] * .97)), rgb=edge, gloss=.05)


HILLS = ((.75, .42, .4), (.35, .95, 2))
MEADOW = ((.32, .62, 2.4), (.12, 1.5, .5))


def wave(waves, x):
    return sum(k * math.sin(x * f + a) for k, f, a in waves)


def hill(wide, waves, foot, n):
    xs = np.linspace(wide / 2, -wide / 2, n)
    return np.array([(-wide / 2, foot), (wide / 2, foot)] + [(x, wave(waves, x)) for x in xs])


def shade(outline, at, top, uv, n=30):
    """The shadow of a cut-out that stands at `at` before a card with the edge `top(x)`: only as far as there is card behind it. In
    upright strips, which is right for things without a hole."""
    p, m = np.asarray(outline, float) + at, Mesh()
    a, b = p, np.roll(p, -1, 0)

    def span(x):
        """Lowest and highest place of the outline at x"""
        on = (np.minimum(a[:, 0], b[:, 0]) <= x) & (x <= np.maximum(a[:, 0], b[:, 0])) & (np.abs(a[:, 0] - b[:, 0]) > 1e-9)
        y = a[on, 1] + (b[on, 1] - a[on, 1]) * (x - a[on, 0]) / (b[on, 0] - a[on, 0])
        return (y.min(), max(y.min(), min(y.max(), top(x)))) if len(y) else (0., 0.)
    xs = np.linspace(p[:, 0].min() + 1e-6, p[:, 0].max() - 1e-6, n)
    for x0, x1 in zip(xs, xs[1:]):
        (l0, h0), (l1, h1) = span(x0), span(x1)
        if h0 - l0 > .01 or h1 - l1 > .01:
            m.face([(x0, l0, 0), (x1, l1, 0), (x1, h1, 0), (x0, h0, 0)], [uv] * 4, gloss=0.)
    return m


def bus():
    p = Paint(3.3, 1.75, 26, (192, 62, 46), seed=3).grain(.02, .03)
    p.box(-1.7, -.12, 1.7, .05, CREAM).box(-1.7, .70, 1.7, .9, CREAM)
    for x in (-1.22, -.62, -.02, .58):
        p.box(x - .24, .16, x + .24, .58, (52, 62, 74), .07).box(x - .20, .30, x + .20, .55, (150, 190, 200), .05)
    p.box(1.02, -.60, 1.46, .58, (52, 62, 74), .05).box(1.07, -.10, 1.41, .53, (150, 190, 200), .04)
    p.disc(-1.50, -.38, .09, (250, 222, 140)).text(-.05, -.30, '21', 'Galmuri9', 1, CREAM)
    for x in (-.92, .82):
        p.disc(x, -.62, .30, (38, 36, 40)).disc(x, -.62, .13, (188, 186, 178))
    body = rounded(3.24, 1.36, .22, 3, 0, .16)[0]
    low = [v for v in body if v[1] > -.31]
    under = [(-1.62, -.36), (-1.56, -.52)] + [(x + .29 * math.cos(a), -.62 + .29 * math.sin(a)) for x in (-.92, .82) for a in np.linspace(math.pi * .9, 2.1 * math.pi, 7)] + [(1.56, -.52), (1.62, -.36)]
    return p, np.array(low + under)


def tree():
    p = Paint(2.1, 3.0, 22, (88, 134, 82), seed=5).grain(.03, .05)
    p.box(-.13, -1.6, .13, -.45, (112, 78, 54))
    for x, y, r in ((-.4, .5, .34), (.3, .85, .3), (.35, .1, .28), (-.2, -.05, .2)):
        p.disc(x, y, r, (108, 152, 92))
    crown = [((.86 + .07 * math.cos(6 * a)) * math.cos(a), .48 + (.94 + .06 * math.cos(6 * a)) * math.sin(a)) for a in np.linspace(-math.pi * .45, math.pi * 1.45, 36)]
    return p, np.array([(-.13, -1.48), (.13, -1.48), (.13, -.40)] + crown + [(-.13, -.40)])


def home():
    p = Paint(2.3, 2.3, 24, (232, 214, 178), seed=7).grain(.015, .02)
    p.lay(p.mask(lambda d, q: d.polygon([q(-1.2, .20), q(1.2, .20), q(.62, 1.10), q(-.62, 1.10)], 255)), (178, 82, 58))
    p.box(-1.2, .16, 1.2, .22, (138, 62, 46)).box(.42, .4, .72, 1.3, (150, 96, 74))
    p.box(-.70, -.50, -.16, -.02, (112, 84, 62), .03).box(-.65, -.45, -.21, -.07, (250, 216, 124)).box(-.45, -.45, -.41, -.07, (112, 84, 62))
    p.box(.22, -1.2, .68, -.10, (92, 120, 112), .04).disc(.58, -.62, .04, (238, 214, 150))
    return p, np.array([(-.92, -1.08), (.92, -1.08), (.92, .20), (1.08, .20), (.70, .82), (.70, 1.06), (.44, 1.06), (.44, 1.0), (-.60, 1.0), (-1.08, .20), (-.92, .20)])


# front things on the meadow: part, thing, its place from that of the meadow, size
STAND = [('ON_BUS', 'BUS', -2.5 - 1.6, -2.75 + 3.15, 1.), ('ON_TREE', 'TREE', 3.7 - 1.6, -1.75 + 3.15, 1.15),
         ('ON_TREE_B', 'TREE', 3.8 + 1.6, -2.0 + 3.15, 1.), ('ON_TREE_C', 'TREE', -3.7 + 1.6, -1.75 + 3.15, 1.15), ('ON_HOME', 'HOME', -2.9 + 1.6, -2.2 + 3.15, 1.)]


def build(toy):
    parts = dict(BUS=bus(), TREE=tree(), HOME=home())
    white = Paint(4, 4, 18, (250, 248, 243), seed=1).grain(.014, 0)
    dark = Paint(1, 1, 8, (30, 27, 31))                  # even: the few steps that black has would show
    wood = Paint(3.0, .3, 20, (150, 108, 70), seed=4).brushed(.12)
    s = toy.skins((256, 128), 'THEATRE_ATLAS', WHITE=white, BLACK=dark, WOOD=wood, TIN=(96, 104, 104), BULB=(255, 226, 150), **{k: v[0] for k, v in parts.items()})
    # the same fleck of card again and again would show: it is laid out large
    paper = lambda k: (lambda x, y: s.WHITE(x * k, y * k))
    flat = lambda *a: s.WHITE.flat

    hole = rounded(9.0, 7.5, .7, 4)
    m = plate(rounded(17, 12, .1, 1)[0], 0, 1, lambda x, y: s.BLACK.flat, [hole[0]], 9, gloss=.05)
    m += wall(*hole, -.35, 0, flat, inward=True, rgb=(.30, .28, .29), gloss=.05)
    toy.part('WINDOW', m, painted=True)
    toy.part('FILM', plate(rounded(11, 10, .1, 1)[0], 0, 1, lambda x, y: s.BLACK.flat, (), 9, gloss=.05), painted=True)
    # A full lean and the circle pad together can turn a corner of the sky into the window.
    # Continue the same paper past its edges, with a small overlap behind it. The centre keeps its grain.
    sky = plate(rounded(25, 20, .1, 1)[0], 0, 1, paper(.15), (), 9, gloss=.02)
    for x, u in ((-25, -12.3), (-12.3, 12.3), (12.3, 25)):
        for y, v in ((-22, -9.8), (-9.8, 9.8), (9.8, 22)):
            if x < 0 < u and y < 0 < v:
                continue
            q = [(x, y), (u, y), (u, v), (x, v)]
            sky.face([(a, b, -.1) for a, b in q], [paper(.15)(a if abs(a) < 25 else 0, b if abs(b) < 22 else 0) for a, b in q], gloss=.02)
    toy.part('SKY', sky, painted=True)
    # what is there without a disc: the milky pane with the light behind it, its upper edge in the origin
    pane = Mesh()
    for i in range(8):
        for j in range(6):
            q = [((i + a) * 1.3 - 5.2, (j + b) * 1.4 - 8.4) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))]
            glow = [1 - .30 * min(1, math.hypot(x / 5.6, (y + 4.2) / 5.0) ** 2) for x, y in q]
            pane.face([(x, y, 0) for x, y in q], [s.WHITE.flat] * 4, rgb=[(g, g, g * .97) for g in glow], gloss=0.)
    toy.part('LIGHT', pane, painted=True)
    far = card(hill(24, HILLS, -9, 26), paper(.16))
    toy.part('HILLS', far, painted=True)
    near = card(hill(18, MEADOW, -5, 24), paper(.2))
    toy.part('MEADOW', near, painted=True)
    toy.part('SUN', card(circle(1.25, 22), paper(.8), .1), painted=True)
    puff = [(-2.1, 0), (2.1, 0), (2.28, .28), (2.0, .62), (1.5, .68), (1.15, 1.08), (.55, 1.20), (.05, .98), (-.45, 1.12), (-.98, .92), (-1.2, .60), (-1.75, .66), (-2.2, .32)]
    toy.part('CLOUD', card(puff, paper(.4), .12), painted=True)
    for name, (_, outline) in parts.items():
        toy.part(name, card(outline, getattr(s, name)), painted=True)
    # the hoarding: a frame of battens on two posts
    # shadows, each on the one card that is behind the thing: origin of that card (see STAND in toy/viewer.rs)
    on = lambda waves: (lambda x: wave(waves, x))
    for name, thing, x, y, size in STAND:
        toy.part(name, shade(parts[thing][1] * size, (x + .24, y - .16), on(MEADOW), s.WHITE.flat), painted=True)
    square = rounded(6.42, 6.42, .05, 1)[0]
    posts = [np.array([(x - .17, -6.8), (x + .17, -6.8), (x + .17, -2.4), (x - .17, -2.4)]) for x in (-1.9, 1.9)]
    for name, side in (('BOARD_A', 1), ('BOARD_B', -1)):
        at = np.array((2.0 * side + 1.15, .42 + 1.6 - .95))
        toy.part(name, shade(square, at, on(HILLS), s.WHITE.flat, 24) + shade(posts[1], at, on(HILLS), s.WHITE.flat, 3), painted=True)
    b = block(6.42, 6.42, .22, .06, lambda f, x, y: s.WHITE(x * .5, y * .5), .05, 1, 9, gloss=.1).at(T(0, 0, -.13))
    for x in (-1.9, 1.9):
        b += block(.34, 4.4, .2, .03, lambda f, x_, y_: s.WOOD(y_ * .6, x_ * .5), .03, 1, 9, gloss=.1).at(T(x, -4.6, -.36))
        # a lamp on an arm that bends over the edge and lights the board
        b += tube([(x, 3.1, -.3), (x, 3.62, -.1), (x, 3.72, .35), (x, 3.52, .62)], .045, 5, lambda t, a: s.TIN.flat, gloss=.2)
        lamp = turned([(.07, .20), (.12, .12), (.30, -.10), (.26, -.10), (0, .02)], 12, lambda i, t, u, v: s.TIN.flat if i < 3 else s.BULB.flat, (2, 3), gloss=.2)
        b += lamp.at(R('x', -62)).at(T(x, 3.46, .66))
    toy.part('HOARDING', b, painted=True)
