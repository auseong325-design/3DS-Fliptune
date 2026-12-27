# SPDX-License-Identifier: MIT
"""The lower screen: a table of grey board, a page, tabs, sewn patches, strips, signs and the small cut-out pictures."""
import numpy as np
from paper import *
from village import mix

# Coloured papers have steps of 17, those that the chip keeps: the fewer steps have to be mixed, the quieter they lie
INK, NOTE, RED = (70, 48, 44), (170, 92, 72), (204, 68, 51)
CREAM, YELLOW, GREEN, CORAL, LILAC, TEAL = (250, 244, 230), (238, 187, 102), (102, 153, 119), (221, 136, 102), (170, 170, 204), (136, 187, 170)
LEAF, STRAW, SLATE = (170, 187, 119), (255, 221, 136), (68, 102, 119)
GREY = (226, 216, 198)
PAPER = (255, 250, 237)     # what cream paper is multiplied with when it is drawn, `CREAM` in scene/book.rs
L, T, R, B = 2, 2, 4, 5     # room for the shadow around everything that lies on the table


def fibres(p, g, w, h, many):
    for c, n in (((196, 160, 118), 210), ((236, 210, 176), 170), ((178, 138, 100), 60)):
        q = []
        for _ in range(n * many):
            x, y, a, l = g.uniform(0, w), g.uniform(0, h), g.uniform(-.7, .7), g.uniform(2, 7)
            q.append([(x, y), (x + l * .5 * np.cos(a), y + l * .5 * np.sin(a) + g.uniform(-.7, .7)), (x + l * np.cos(a), y + l * np.sin(a))])
        p.over(p.lines(*q, width=.55), c, .8)


def table():
    """Unbleached board with fibres, and what fell off the scissors"""
    p = Pic(320, 240, 21)
    t = np.linspace(0, 1, 240 * K, dtype=np.float32)[:, None, None]
    p.rgb[:] = (np.array((224, 193, 153)) * (1 - t) + np.array((208, 174, 134)) * t) / 255
    p.a[:] = 1
    g = np.random.default_rng(3)
    p.shade(noise(320 * K, 240 * K, 60 * K, 4) * .5 + .5, .965)
    fibres(p, g, 320, 240, 1)
    for x, y, r, c in ((101, 95, 10, CORAL), (105, 184, 70, YELLOW), (217, 101, 200, TEAL), (28, 181, 35, LILAC), (288, 180, 100, CORAL), (217, 187, 160, CREAM)):
        w, h = g.uniform(3.4, 6.2), g.uniform(2.2, 3.8)
        q = turn([(x - w / 2, y + h / 2), (x - w * .2, y - h / 2), (x + w / 2, y + h * .2)] if g.random() < .6 else [(x - w * .6, y - .9), (x + w * .6, y - .6), (x + w * .5, y + .9), (x - w * .6, y + .7)], r, x, y)
        p.sheet(p.area(q), c, .5, .14, (.7, 1, .7, .30))
    return p.out(tooth=.10)


def stitches(p, x0, y0, x1, y1, col=(238, 240, 226), seed=1, long=4.0, gap=2.4, width=.95, sides='ltrb', full=.9):
    """Thread through the paper: short lines a little askew, a hole at each end"""
    g = np.random.default_rng(seed)
    q, holes = [], []
    runs = dict(t=((x0, y0), (x1, y0)), r=((x1, y0), (x1, y1)), b=((x1, y1), (x0, y1)), l=((x0, y1), (x0, y0)))
    for s in sides:
        a, b = np.array(runs[s][0], float), np.array(runs[s][1], float)
        n = max(1, round((np.hypot(*(b - a)) + gap) / (long + gap)))
        d, side = (b - a) / n, np.array([-(b - a)[1], (b - a)[0]]) / np.hypot(*(b - a))
        for i in range(n):
            u, v = a + d * (i + gap / (long + gap) / 2), a + d * (i + 1 - gap / (long + gap) / 2)
            u, v = u + side * g.uniform(-.22, .22), v + side * g.uniform(-.22, .22)
            q.append([u, v])
            holes += [u, v]
    m = p.lines(*q, width=width)
    p.shadow(m, .3, .7, .35, .42)
    p.over(p.lines(*[[h, h + .01] for h in holes], width=width * 1.25), (60, 44, 44), .42)
    return p.over(m * p.a, col, full)


def slab(w, h, col, r=3, seed=1, up=2.2, press=False, edge=.6, wander=.2, sew=None, under=None, soft=None, sides='ltrb'):
    """A piece of paper of w x h on the table with its shadow; the picture is larger by L, T, R, B"""
    p = Pic(w + L + R, h + T + B, seed)
    up = .8 if press else up
    m = p.area(scissors(box(L, T, L + w, T + h, r), seed, wander, 16))
    p.shadow(m, .4 + up * .35, up * .85, soft or .5 + up * .42, .42, False)
    if under:
        q = p.area(scissors(box(L - .6, T + .6, L + w + 1, T + h + 1.6, r), seed + 1, wander, 16))
        p.sheet(q, under, edge * .6, .14)
        p.shadow(m, .4, .8, .6, .30)
    p.sheet(m, col, edge, .15)
    if sew:
        stitches(p, L + 3.6, T + 3.6, L + w - 3.6, T + h - 3.6, sew, seed, sides=sides)
    return p


def key(col, press, sew, seed):
    """A key, 30 to 180 points wide: 48 x 34, and what lies between its ends repeats every 30. Its thread has steps of 5 points,
    so it goes on whole whatever multiple of 5 the middle is wide."""
    p = slab(48, 34, col, 3, seed, press=press)
    g = np.random.default_rng(seed)
    y = T + 34 - 3.8
    q = [[(11 + 5 * i + 1.2, y + g.uniform(-.2, .2)), (11 + 5 * i + 3.9, y + g.uniform(-.2, .2))] for i in range(-1, 7)]
    m = p.lines(*q, width=1)
    p.shadow(m, .2, .7, .2, .34)
    return p.over(m * p.a, sew, .9)


def tab(col, on):
    """An index tab. The one that is open runs into the page, the others go under it."""
    w, h = 60, 31 if on else 28
    p = Pic(w + 4, h, 30 + col[2])
    y = 2 if on else 5
    m = p.area(scissors(box(2, y, 2 + w, y + 40, 4.5), col[0], .2, 14))
    p.shadow(m, .9, 1.2, 1.1, .34, False)
    p.sheet(m, col, .62, .15)
    if on:
        p.over(p.area(box(2, h - 4, 2 + w, h)), col)        # no edge where it becomes the page
        p.a[int((h - 1.9) * K):, :] *= p.area(box(2, 0, 2 + w, h))[int((h - 1.9) * K):, :]
    else:
        p.shade(np.linspace(0, 1, h * K, dtype=np.float32)[:, None] ** 9 * np.ones_like(p.a), .74)
        p.ink(m * p.area(box(0, y + 3, w + 4, y + 3.8)), mix(col, (255, 255, 255), .5), 0, 0, .55)
    return p


def page(w, h, seed=40):
    """The open page with the edges of the ones below it"""
    p = Pic(w + L + R, h + T + B, seed)
    for i, (d, c) in enumerate(((2.4, (222, 206, 176)), (1.6, (242, 232, 210)), (.8, (228, 214, 186)))):
        m = p.area(scissors(box(L, T, L + w + d - .4, T + h + d, 1.5), seed + i, .12, 30))
        if i == 0:
            p.shadow(m, .8, 1.6, 1.3, .42, False)
        p.sheet(m, c, .2, .22)
    p.sheet(p.area(scissors(box(L, T, L + w, T + h, 1.5), seed + 5, .12, 30)), CREAM, .5, .16)
    return p


def band(h=55):
    """The strip of page above the big buttons"""
    p = Pic(64, h + 7, 41)
    m = p.area(scissors(box(-20, 1, 90, 1 + h), 4, .18, 9))
    p.shadow(m, .5, 2.0, 1.7, .42, False)
    p.sheet(m, CREAM, .5, .16)
    return p


# marks, cut out of cream paper ------------------------------------------------------------------------------------------

def mark(kind, r, col=(252, 246, 232), pad=3):
    """prev, next, play, pause, cut from a sheet"""
    n = 2 * (int(np.ceil(r)) + pad)
    p = Pic(n, n, 4)
    c = n / 2
    t = lambda *q: scissors([(c + a * r, c + b * r) for a, b in q], 3 + len(q), .10, 9)
    b = lambda x0, y0, x1, y1: t((x0, y0), (x1, y0), (x1, y1), (x0, y1))
    parts = dict(pause=[b(-.62, -.82, -.18, .82), b(.18, -.82, .62, .82)], play=[t((-.58, -.88), (.88, 0), (-.58, .88))],
                 prev=[b(-.96, -.70, -.70, .70), t((-.66, 0), (.10, -.70), (.10, .70)), t((.12, 0), (.90, -.70), (.90, .70))],
                 next=[b(.70, -.70, .96, .70), t((.66, 0), (-.10, .70), (-.10, -.70)), t((-.12, 0), (-.90, .70), (-.90, -.70))])[kind]
    m = p.area(*parts)
    p.shadow(m, .6, 1.1, .7, .40, False)
    return p.sheet(m, col, .0, .20)


def favourite(on, r=6.0):
    n = 2 * (int(r) + 3)
    p = Pic(n, n, 6)
    c = n / 2
    q = [(c + np.sin(i * np.pi / 5) * (r if i % 2 == 0 else r * .48), c + .4 - np.cos(i * np.pi / 5) * (r if i % 2 == 0 else r * .48)) for i in range(10)]
    m = p.area(scissors(q, 3, .1, 9))
    if on:
        p.shadow(m, .5, .9, .6, .34, False)
        return p.sheet(m, (232, 152, 48), .55, .16)
    p.over(m, (232, 220, 198))                              # the hole it was cut from
    p.shade(m * (1 - shift(m, .7, 1)), .62)
    return p


def bead():
    """What is dragged along the line: a round of red paper, sewn on"""
    p = Pic(20, 20, 7)
    m = p.area(scissors(ring(9.5, 9, 7.2), 5, .12, 4))
    p.shadow(m, .8, 1.7, 1.1, .44, False)
    p.sheet(m, RED, .66, .16)
    p.ink(p.lines(ring(9.5, 9, 5, n=40), width=.6), mix(RED, (60, 10, 20), .3), 0, 0, .6)
    p.over(p.lines([(8, 7.5), (11, 10.5)], [(11, 7.5), (8, 10.5)], width=.9), (252, 240, 222), .95)
    return p


def thread(col, seed):
    """One stitch of the time line"""
    p = Pic(8, 5, seed)
    m = p.lines([(1.6, 2.1), (5.9, 2.1 + .1 * (seed % 3 - 1))], width=2.1)
    p.shadow(m, .3, .8, .4, .34, False)
    p.over(m, col)
    p.over(p.lines([(2.0, 1.6), (5.4, 1.6)], width=.5), mix(col, (255, 255, 255), .45), .8)
    return p


# small pictures -----------------------------------------------------------------------------------------------------------
# Each is a white-edged cut-out of 20 x 20 with two or three inks that sit beside each other a little.

def cutout(seed, *layers, halo=1.25, n=20, back=(255, 252, 244)):
    """`layers`: (function that makes a mask of a Pic, colour)"""
    p = Pic(n, n, seed)
    ms = [(f(p), c) for f, c in layers]
    whole = np.clip(sum(m for m, _ in ms), 0, 1)
    d = 2 * int(halo * K) + 1
    rim = cv2.dilate(whole, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (d, d)))
    rim = blur(rim, .16)
    p.shadow(rim, .5, .9, .6, .40, False)
    p.sheet(rim, back, .0, .14)
    off = ((.22, -.12), (-.18, .16), (.15, .2), (-.2, -.15))
    for i, (m, c) in enumerate(ms):
        p.ink(m, c, *off[(i + seed) % 4], .97)
    return p


def A(*q):
    return lambda p: p.area(*[np.asarray(v, float) for v in q])


def icons():
    c = lambda f, *a: (f, a[0])
    dk = (66, 50, 58)
    out = {}
    out['BUS'] = cutout(1, (A(box(2.4, 4.6, 17.2, 13.6, 2.4)), (212, 78, 62)), (A(box(4, 6.4, 7.2, 9.6, .6), box(8.2, 6.4, 11.4, 9.6, .6), box(12.4, 6.4, 15.6, 12.4, .6)), (206, 232, 236)),
                        (A(box(2.4, 11.2, 12, 12.1)), (250, 238, 214)), (A(ring(6, 14, 2), ring(13.6, 14, 2)), dk))
    out['TREE'] = cutout(2, (A(box(9, 13, 11, 17.4)), (134, 92, 66)), (A([(10, 2.6), (13.6, 8), (6.4, 8)], [(10, 5.6), (15, 11.4), (5, 11.4)], [(10, 9), (16, 15), (4, 15)]), (84, 142, 102)))
    out['CLOUD'] = cutout(3, (A(ring(6.4, 11.4, 3.4), ring(10.4, 8.8, 4), ring(14, 11.6, 3), box(6, 11, 14.4, 14.8, 1)), (150, 190, 206)), (A(box(6, 13, 14, 13.9)), (110, 154, 176)))
    out['HOUSE'] = cutout(4, (A([(4.6, 17), (4.6, 9), (15.4, 9), (15.4, 17)]), (244, 200, 116)), (A([(2.8, 9.8), (10, 3), (17.2, 9.8)]), (206, 90, 70)), (A(box(8.6, 11.6, 11.6, 17)), (120, 80, 62)))
    out['SUN'] = cutout(5, (A(*[[(10 + 8 * np.cos(a), 10 + 8 * np.sin(a)), (10 + 4.6 * np.cos(a + .34), 10 + 4.6 * np.sin(a + .34)), (10 + 4.6 * np.cos(a - .34), 10 + 4.6 * np.sin(a - .34))] for a in np.arange(8) * np.pi / 4 + .2]), (240, 164, 66)),
                        (A(ring(10, 10, 4.8)), (250, 200, 90)), halo=.9)
    um = np.concatenate([ring(10, 10.4, 7, n=32)[16:], [(17, 10.4)]])
    out['UMBRELLA'] = cutout(6, (A(um, [(3, 10.2), (17, 10.2), (17, 10.8), (14.6, 9.8), (12.3, 11), (10, 9.8), (7.7, 11), (5.4, 9.8), (3, 10.8)]), (226, 108, 92)), (A([(10, 3.4), (12.3, 10.2), (7.7, 10.2)]), (246, 190, 150)),
                             (lambda p: p.lines([(10, 9), (10, 15.4), (10.4, 16.6), (11.6, 16.8), (12.4, 15.8)], width=1.1), dk))
    out['CAT'] = cutout(7, (A(ring(10, 9.8, 5.6, 4.8), [(4.8, 9), (4.8, 2.8), (9, 5.6)], [(15.2, 9), (15.2, 2.8), (11, 5.6)], box(5.6, 12, 14.4, 17.4, 2.4)), (92, 78, 92)),
                        (A(ring(7.8, 9.4, .95, n=8), ring(12.2, 9.4, .95, n=8)), (250, 222, 120)), (A([(9.3, 11.2), (10.7, 11.2), (10, 12)]), (240, 160, 150)))
    out['BOAT'] = cutout(8, (A([(2.6, 12.4), (17.4, 12.4), (14.6, 16.8), (5.4, 16.8)]), (84, 124, 160)), (A([(9.4, 2.6), (9.4, 11.6), (3.6, 11.6)]), (250, 240, 220)), (A([(10.6, 4), (16, 11.6), (10.6, 11.6)]), (226, 108, 92)))
    # what is not a song
    out['ALBUM'] = cutout(9, (A(ring(13, 10, 5.4)), dk), (A(ring(13, 10, 1.8)), (240, 190, 96)), (A(box(3, 4, 13.4, 16.2, .6)), (112, 160, 128)), (A(ring(8.2, 9, 2.4), [(3.2, 15.8), (7, 12), (9.6, 14), (11, 12.6), (13.2, 15.8)]), (246, 226, 170)))
    out['ARTIST'] = cutout(10, (A(np.concatenate([[(3.6, 17)], ring(10, 16.6, 6.4, 5, n=24)[12:], [(16.4, 17)]])), (222, 140, 110)), (A(ring(10, 8, 3.7, 4)), (246, 206, 170)),
                           (A(np.concatenate([ring(10, 6.8, 4.1, 3.8, n=24)[12:], [(14.1, 7.4), (6, 7.4)]])), dk))
    out['FOLDER'] = cutout(11, (A([(3, 5), (8.4, 5), (9.8, 6.8), (17, 6.8), (17, 15.8), (3, 15.8)]), (214, 158, 78)), (A(box(4.6, 7.6, 15.6, 10, .4)), (252, 246, 232)), (A([(3, 9), (17, 9), (16.6, 16), (3.4, 16)]), (240, 190, 96)))
    out['LIST'] = cutout(12, (A(box(4.4, 3, 15.6, 17, .8)), (246, 236, 212)), (A(box(6.4, 6, 13.6, 7), box(6.4, 9, 13.6, 10), box(6.4, 12, 11, 13)), (142, 184, 172)), (A(ring(12.8, 13.6, 1.8), box(13.7, 8.6, 14.6, 13.4)), RED))
    q = [(10 + np.sin(i * np.pi / 5) * (7 if i % 2 == 0 else 3.3), 10.6 - np.cos(i * np.pi / 5) * (7 if i % 2 == 0 else 3.3)) for i in range(10)]
    out['STARS'] = cutout(13, (A(q), (240, 176, 70)))
    out['RECENT'] = cutout(14, (A(ring(10, 10, 6.8)), (142, 184, 172)), (A(ring(10, 10, 5)), (252, 247, 234)), (lambda p: p.lines([(10, 6.4), (10, 10.2), (12.8, 11.6)], width=1.2), dk))
    out['UP'] = cutout(15, (A([(10, 3.4), (16, 9.6), (12.2, 9.6), (12.2, 16.4), (7.8, 16.4), (7.8, 9.6), (4, 9.6)]), (112, 160, 128)))
    out['NOW'] = cutout(16, (A(ring(10, 10, 7)), RED), (A([(7.9, 6.2), (14, 10), (7.9, 13.8)]), (253, 248, 236)))
    out['FIND'] = cutout(17, (lambda p: p.lines([(12, 12), (16.2, 16.2)], width=2.6), (134, 92, 66)), (A(ring(8.6, 8.6, 5.4)), (84, 124, 160)), (A(ring(8.6, 8.6, 3.5)), (206, 232, 236)))
    return out


def label(shape, col, seed):
    """A sign cut out of coloured paper, for what is not a song. 48 x 21"""
    w, h = 48, 21
    p = Pic(w + L + R, h + T + B, seed)
    x0, y0, x1, y1, ym = L, T, L + w, T + h, T + h / 2
    q = dict(arrow=[(x0, y0), (x1 - 9, y0), (x1, ym), (x1 - 9, y1), (x0, y1)],
             notch=[(x0 + 3, y0), (x1 - 3, y0), (x1 - 3, y0 + 3), (x1, y0 + 3), (x1, y1 - 3), (x1 - 3, y1 - 3), (x1 - 3, y1), (x0 + 3, y1), (x0 + 3, y1 - 3), (x0, y1 - 3), (x0, y0 + 3), (x0 + 3, y0 + 3)],
             tail=[(x0, y0), (x1, y0), (x1 - 6, ym), (x1, y1), (x0, y1)])[shape]
    m = p.area(scissors(q, seed, .16, 14))
    p.shadow(m, .8, 1.6, 1.1, .40, False)
    p.sheet(m, col, .62, .16)
    pale = mix(col, (255, 252, 240), .46)
    p.ink(m * p.area(box(x0, y0 + 2.2, x1 - (10 if shape == 'arrow' else 4), y0 + 2.9), box(x0, y1 - 2.9, x1 - (10 if shape == 'arrow' else 4), y1 - 2.2)), pale, .2, .1, .75)
    return p


def pull(h, seed=60):
    """The strip that is pulled out of the page: a chosen song. Its end has ridges for the finger."""
    w = 72
    p = Pic(w + L + R, h + T + B, seed)
    x1 = L + w
    body = [(L, T + 1), (x1 - 13, T + 1), (x1 - 10, T), (x1 - 4, T), (x1, T + 4), (x1, T + h - 4), (x1 - 4, T + h), (x1 - 10, T + h), (x1 - 13, T + h - 1), (L, T + h - 1)]
    m = p.area(scissors(body, seed, .14, 14))
    p.shadow(m, .9, 1.8, 1.3, .42, False)
    p.sheet(m, STRAW, .7, .16)
    for x in (x1 - 6.8, x1 - 4.4, x1 - 2.0):
        p.over(p.lines([(x, T + 5), (x, T + h - 5)], width=.8), (206, 160, 86), .9)
        p.over(p.lines([(x + .8, T + 5), (x + .8, T + h - 5)], width=.6), (255, 240, 200), .9)
    return p


def ribbon(on, seed=70):
    """The marker of a song that comes next. Out: a short end. In: hanging over the edge of the page."""
    w, h = 40, 20
    p = Pic(w + L + R, h + T + B, seed)
    col = (68, 119, 136) if not on else RED
    x0, x1, ym = L, L + w, T + h / 2
    q = [(x0, T), (x1, T), (x1 - 5.5, ym), (x1, T + h), (x0, T + h)]
    m = p.area(scissors(q, seed, .12, 14))
    p.shadow(m, .7, 1.5, 1.0, .42, False)
    p.sheet(m, col, .5, .16)
    lines = [[(x0, y), (x1, y)] for y in np.arange(T + 1.5, T + h, 1.5)]       # the weave
    p.over(p.lines(*lines, width=.45) * m, mix(col, (255, 255, 255), .5), .22)
    p.over(p.lines([(x0, T + 1.9), (x1, T + 1.9)], [(x0, T + h - 1.9), (x1, T + h - 1.9)], width=.6) * m, mix(col, (255, 255, 255), .55), .8)
    return p


def ticket():
    """The player at the foot of the other pages is a bus ticket: a stub, a row of holes, notches where it is torn"""
    w, h, cut = 120, 32, 71
    p = Pic(w + L + R, h + T + B, 80)
    col = SLATE
    m = p.area(scissors(box(L, T, L + w, T + h, 2.4), 6, .15, 18))
    for y in (T, T + h):
        m = np.clip(m - p.area(ring(L + cut, y, 3.6)), 0, 1)
    m = np.clip(m - p.area(*[ring(L + cut, y, .75, n=8) for y in np.arange(T + 6.2, T + h - 4, 3.4)]), 0, 1)
    p.shadow(m, .9, 1.9, 1.3, .44, False)
    p.sheet(m, col, .55, .18)
    pale = mix(col, (255, 255, 255), .30)
    p.ink(m * np.clip(p.area(box(L + 2.4, T + 2.4, L + w - 2.4, T + h - 2.4, 1.4)) - p.area(box(L + 3.1, T + 3.1, L + w - 3.1, T + h - 3.1, 1)), 0, 1), pale, .2, .2, .7)
    return p


def clip_corners():
    """Corners that hold the small cover on the ticket"""
    p = Pic(32, 32, 9)
    m = p.area([(1, 1), (8, 1), (1, 8)], [(31, 1), (24, 1), (31, 8)], [(1, 31), (8, 31), (1, 24)], [(31, 31), (24, 31), (31, 24)])
    p.shadow(m, .3, .6, .4, .3, False)
    return p.sheet(m, (240, 226, 196), .5, .2)


def knob(col, r=12):
    n = 2 * (r + 3)
    p = Pic(n, n, 11)
    m = p.area(scissors(ring(n / 2, n / 2 - .5, r - .3), 5, .12, 5))
    p.shadow(m, .7, 1.5, 1.0, .42, False)
    p.sheet(m, col, .6, .16)
    p.ink(np.clip(p.area(ring(n / 2, n / 2 - .5, r - 2.0)) - p.area(ring(n / 2, n / 2 - .5, r - 2.7)), 0, 1), mix(col, NOTE, .35), 0, 0, .7)
    return p


def stop_mark(kind):
    """A stop on the map of the line"""
    p = Pic(16, 16, 12)
    if kind == 'past':
        m = p.area(ring(8, 8, 3.4))
        return p.sheet(m, (206, 192, 168), .3, .1)
    m = p.area(scissors(ring(8, 8, 5.6), 5, .1, 4))
    p.shadow(m, .4, .9, .6, .36, False)
    p.sheet(m, (253, 249, 240), .3, .14)
    p.ink(np.clip(p.area(ring(8, 8, 4.7)) - p.area(ring(8, 8, 2.9)), 0, 1), RED if kind == 'stop' else (232, 152, 48), .15, -.1)
    return p


def line(col, seed=13):
    """The line of the bus on the map, printed; repeats downwards"""
    p = Pic(8, 24, seed)
    p.over(p.area(box(1.6, -2, 6.4, 26)), col)
    p.ink(p.area(box(1.6, -2, 2.5, 26)), mix(col, (255, 255, 255), .4), 0, 0, .7)
    return p


def grip():
    """Where a stop is taken to be moved: three stitches"""
    p = Pic(14, 12, 14)
    q = [[(2, y), (12, y + .3)] for y in (2.4, 5.8, 9.2)]
    p.shadow(p.lines(*q, width=1.5), .2, .7, .3, .3, False)
    return p.over(p.lines(*q, width=1.5), (190, 160, 130))


def flag():
    """`next` on the map: a pennant on the stop"""
    p = Pic(36 + 6, 20, 15)
    m = p.area(scissors([(2, 2), (38, 2), (34, 9), (38, 16), (2, 16)], 5, .1, 12))
    p.shadow(m, .6, 1.1, .8, .38, False)
    return p.sheet(m, YELLOW, .6, .16)


def callout():
    """The time under the finger, with a point down to the line"""
    p = Pic(76, 37, 28)
    m = p.area(scissors([(6, 3), (66, 3), (69, 6), (69, 23), (66, 26), (43, 26), (37.5, 31.5), (32, 26), (6, 26), (3, 23), (3, 6)], 5, .14, 12))
    p.shadow(m, 1, 2.2, 1.6, .44, False)
    return p.sheet(m, RED, .6, .16)


def slot():
    """A place in the page where a card could lie: pressed into the paper"""
    p = Pic(24, 20, 29)
    m = p.area(box(1, 1, 23, 19, 2.6))
    p.over(m, (172, 140, 110), .13)
    p.over(np.clip(m - shift(m, .5, .9), 0, 1), (120, 86, 66), .36)
    return p.over(np.clip(m - shift(m, -.4, -.7), 0, 1), (255, 255, 250), .9)


def slit():
    """Cut through the page: what slides along it hangs in the dark behind"""
    p = Pic(12, 26, 37)
    m = p.area(scissors(box(3, 2, 9, 24, 3), 6, .1, 10))
    p.over(shift(m, .6, .8), (255, 254, 246), .9)                       # the edge that the light meets
    p.over(m, (119, 85, 68))
    return p.over(np.clip(m - shift(m, .7, 1.1), 0, 1), (56, 38, 38), .8)      # the shadow of the other


def puller():
    """A piece of card that is pulled along a slit. Coloured when it is drawn"""
    w, h, c = 26, 16, 3.4
    p = Pic(w + L + R, h + T + B, 38)
    q = [(L + c, T), (L + w - c, T), (L + w, T + c), (L + w, T + h - c), (L + w - c, T + h), (L + c, T + h), (L, T + h - c), (L, T + c)]
    m = p.area(scissors(q, 9, .12, 14))
    p.shadow(m, .9, 1.9, 1.3, .44, False)
    p.sheet(m, CREAM, .6, .16)
    for x in (L + 3.6, L + 5.8, L + w - 5.8, L + w - 3.6):               # ridges for the finger
        p.over(p.lines([(x, T + 4.6), (x, T + h - 4.6)], width=.7), (150, 126, 106), .8)
        p.over(p.lines([(x + .7, T + 4.6), (x + .7, T + h - 4.6)], width=.5), (255, 255, 250), .8)
    return p


def pin():
    """The round head of a paper fastener: it holds the card and goes through the slit"""
    p = Pic(12, 12, 39)
    m = p.area(ring(5.6, 5.4, 4.1))
    p.shadow(m, .5, 1.0, .7, .5, False)
    p.over(m, (214, 168, 92))
    p.over(np.clip(m - shift(m, -.9, -1.1), 0, 1), (140, 96, 48), .85)
    p.over(np.clip(m - shift(m, .8, 1.0), 0, 1), (250, 226, 164), .9)
    return p.over(p.area(ring(4.5, 4.1, 1.3, .9)), (255, 247, 218), .95)


def stamp():
    """In place of a cover: a stamp with its row of teeth, 4 points from one to the next. White, coloured when it is drawn"""
    w = 28
    p = Pic(w + L + R, w + T + B, 32)
    m = p.area(box(L, T, L + w, T + w))
    teeth = [q for i in range(8) for q in ((L + 4 * i, T), (L + 4 * i, T + w), (L, T + 4 * i), (L + w, T + 4 * i))]
    m = np.clip(m - p.area(*[ring(x, y, 1.15, n=10) for x, y in teeth]), 0, 1)
    p.shadow(m, .5, 1.1, .8, .40, False)
    p.sheet(m, (255, 253, 248), .3, .16)
    p.over(p.area(box(L + 3, T + 3, L + w - 3, T + w - 3)), (206, 198, 186), .55)
    return p.over(p.area(box(L + 3.7, T + 3.7, L + w - 3.7, T + w - 3.7)), (242, 238, 230))


def gutter():
    """Where the page is sewn into the book; repeats downwards"""
    p = Pic(10, 48, 30)
    p.over(np.ones_like(p.a) * np.clip(1 - np.arange(10 * K) / (10 * K), 0, 1).astype(np.float32)[None] ** 1.6, (150, 116, 88), .42)
    m = p.lines([(4.6, 8), (4.9, 22)], [(4.8, 30), (4.5, 44)], width=1.2)
    p.shadow(m, .4, .8, .4, .4, False)
    p.over(p.area(*[ring(4.7, y, 1.1, n=8) for y in (7.6, 22.4, 29.6, 44.4)]), (120, 92, 78), .7)
    return p.over(m, (204, 96, 78))


def dashes(col):
    """A thin row of stitches; repeats"""
    p = Pic(24, 3, 31)
    return p.over(p.lines(*[[(x + .9, 1.5), (x + 3.9, 1.5)] for x in range(0, 24, 6)], width=1.15), col)


def sheet(seed=43):
    """Paper that is unfolded above everything else"""
    p = Pic(64 + 14, 64 + 16, seed)
    m = p.area(scissors(box(5, 4, 69, 68, 2), seed, .14, 20))
    p.shadow(m, 1.6, 3.4, 3, .5, False)
    return p.sheet(m, (253, 249, 239), .5, .16)


def arrow(kind, col=INK):
    """Signs on the keys, drawn point by point"""
    art = dict(back=('....#.....', '...##.....', '..########', '.#########', '..########', '...##.....', '....#.....'),
               shift=('....#....', '...###...', '..#####..', '.#######.', '#########', '...###...', '...###...', '...###...'),
               lock=('....#....', '...###...', '..#####..', '.#######.', '#########', '...###...', '...###...', '.........', '..#####..'),
               down=('#######', '.#####.', '..###..', '...#...'))[kind]
    return points(art, col)


def points(art, col=INK):
    a = np.zeros((len(art), max(map(len, art)), 4), np.float32)
    a[..., :3] = np.array(col) / 255
    a[..., 3] = [[c != '.' for c in r.ljust(a.shape[1], '.')] for r in art]
    return a


def dots():
    """The dotted line from name to time; repeats"""
    p = Pic(24, 4, 16)
    return p.over(p.area(*[ring(x + 2.5, 2.5, .72, n=8) for x in range(0, 24, 4)]), (188, 164, 138), .95)


def index(h=16):
    """The strip of first letters"""
    p = Pic(17 + L + R, 40 + T + B, 17)
    m = p.area(scissors(box(L, T, L + 17, T + 40, 2), 5, .14, 12))
    p.shadow(m, .4, 1, .8, .34, False)
    p.sheet(m, (204, 221, 204), .6, .15)
    return p


def bubble():
    """The large letter beside the strip: a sign with a point towards the finger"""
    p = Pic(52, 44, 18)
    m = p.area(scissors([(3, 5), (6, 2), (37, 2), (40, 5), (40, 14), (48, 20), (40, 26), (40, 35), (37, 38), (6, 38), (3, 35)], 5, .14, 12))
    p.shadow(m, 1, 2.2, 1.6, .44, False)
    p.sheet(m, RED, .6, .16)
    return p


def broken(p, pts, step=4.2):
    """A broken line along `pts`: cut here"""
    pts = np.asarray(pts, float)
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(pts, axis=0).T))]
    at = lambda d: np.stack([np.interp(d, far, pts[:, 0]), np.interp(d, far, pts[:, 1])], 1)
    n = max(1, round(far[-1] / step))
    return p.lines(*[at(np.linspace(i + .16, i + .80, 5) * far[-1] / n) for i in range(n)], width=.9)


def stands():
    """The empty page: its folds, the feet of what stood there, and the lines it was cut along"""
    w, h = 236, 84
    p = Pic(w, h, 19)
    x, y = w / 2, 62
    wheel = lambda cx: ring(cx, y - 1, 5.5, n=24)[12:]
    bus = [(138, y - 2), (132, y - 5), (132, y - 29), (137, y - 34), (187, y - 34), (192, y - 29), (192, y - 5), (187, y - 2)]
    house = [(34, y), (34, y - 20), (29, y - 18), (47, y - 38), (65, y - 18), (60, y - 20), (60, y), (34, y)]
    tree = [(92, y), (92, y - 8), (82, y - 8), (89, y - 20), (85, y - 20), (94, y - 40), (103, y - 20), (99, y - 20), (106, y - 8), (96, y - 8), (96, y)]
    cloud = np.concatenate([ring(158, 17, 6, n=20)[8:14], ring(166, 11, 7, n=20)[9:18], ring(176, 14, 6, n=20)[13:20], [(182, 19), (156, 19)]])
    inner = p.area(bus, house, tree, cloud)
    p.over(inner, (255, 255, 250), .6)
    p.over(np.clip(inner - shift(inner, .6, .9), 0, 1), (150, 112, 84), .34)
    p.over(p.lines([(169, 0), (169, 5)], width=.7), (190, 160, 130))
    for q in (house, tree, bus, cloud, wheel(147), wheel(178)):
        p.over(broken(p, q), (196, 156, 122))
    for a, b in (((6, y), (w - 6, y)), ((14, y + 13), (w - 14, y + 13)), ((x, 2), (x, h - 2))):
        p.over(p.lines((a, b), width=.8), (176, 142, 112), .75)
        p.over(p.lines((np.add(a, .9), np.add(b, .9)), width=.7), (255, 255, 250), .95)
    for tx, ty, tw in ((40, y, 14), (88, y, 12), (139, y, 14), (171, y, 14), (208, y, 13), (14, y, 11), (58, y + 13, 13), (110, y + 13, 14), (196, y + 13, 13)):
        m = p.area(scissors([(tx, ty), (tx + tw, ty), (tx + tw - 2.4, ty + 6), (tx + 2.4, ty + 6)], tx, .15, 8))
        p.shadow(m, .5, 1.4, .8, .42, False)
        p.sheet(m, (255, 251, 240), .3, .2)
    return p


def underline():
    """A crayon line under the letters that were found; repeats"""
    p = Pic(16, 4, 20)
    q = np.array([(x, 2 + .28 * np.sin(x * np.pi / 4)) for x in np.arange(-1, 18, 1.0)])
    p.over(p.lines(q, width=1.5), RED, .9)
    return p


def tag():
    """A slip that hangs over the edge of the upper screen: clock, battery"""
    p = Pic(28 + 6, 17 + 5, 22)
    m = p.area(scissors(box(2, -8, 30, 16, 2.4), 5, .14, 12))
    p.shadow(m, .9, 1.6, 1.2, .40, False)
    return p.sheet(m, CREAM, .5, .16)


def cell(kind):
    """Battery and small signs, printed point by point: `#` ink, `+` red, `o` green"""
    art = dict(
        battery=('.##############.', '#..............#', '#..............##', '#..............##', '#..............##', '#..............#', '.##############.'),
        plug=('...#####...', '..#.....#..', '.#.......#.', '.#.......#.', '###.....###', '###.....###', '###.....###', '.#.......#.'),
        sleep=('..###...', '.##.....', '##......', '##......', '##.....#', '.##...##', '..#####.', '...###..'),
        bolt=('...##', '..##.', '.####', '..##.', '.##..', '.#...'))[kind]
    return points(art)


def plank(w, h, col, seed, dark):
    """A sign post's board: the end is a point"""
    p = Pic(w + L + R, h + T + B, seed)
    x0, y0, x1, y1, ym = L, T, L + w, T + h, T + h / 2
    m = p.area(scissors([(x0 + 2.4, y0), (x1 - h * .42, y0), (x1, ym), (x1 - h * .42, y1), (x0 + 2.4, y1), (x0, y1 - 2.4), (x0, y0 + 2.4)], seed, .2, 14))
    p.shadow(m, 1.2, 2.2, 1.6, .42, False)
    p.sheet(m, col, .62, .16)
    p.ink(m * p.area(box(x0, y0 + 2.6, x1 - h * .4, y0 + 3.3), box(x0, y1 - 3.3, x1 - h * .4, y1 - 2.6)), mix(col, (255, 255, 255) if dark else (150, 110, 80), .30), .2, .1, .7)
    return p


def plate(col, dark):
    """A larger board: straight at both ends, its corners cut off"""
    w, h = 80, 40
    p = Pic(w + L + R, h + T + B, 93)
    x0, y0, x1, y1, k = L, T, L + w, T + h, 5
    m = p.area(scissors([(x0 + k, y0), (x1 - k, y0), (x1, y0 + k), (x1, y1 - k), (x1 - k, y1), (x0 + k, y1), (x0, y1 - k), (x0, y0 + k)], 93, .2, 14))
    p.shadow(m, 1.2, 2.2, 1.6, .42, False)
    p.sheet(m, col, .62, .16)
    pale = mix(col, (255, 255, 255) if dark else (150, 110, 80), .30)
    return p.ink(m * p.area(box(x0, y0 + 2.6, x1, y0 + 3.3), box(x0, y1 - 3.3, x1, y1 - 2.6)), pale, .2, .1, .7)


def post():
    """What the boards are nailed to; repeats downwards"""
    p = Pic(14, 48, 23)                                     # the ends are cut off: a sheet has bright edges
    m = p.area(box(2, -4, 10, 52))
    p.shadow(m, 1.2, 0, 1.2, .40, False)
    p.sheet(m, (160, 118, 84), .5, .2)
    p.over(p.lines([(4.4, -2), (4.8, 50)], [(7.4, -2), (7.1, 50)], width=.5), (136, 96, 68), .6)
    return p


def nail():
    p = Pic(6, 6, 24)
    p.shadow(p.area(ring(3, 3, 1.6)), .3, .5, .3, .4, False)
    p.sheet(p.area(ring(3, 3, 1.6)), (120, 92, 80), .6, .2)
    return p
