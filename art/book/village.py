# SPDX-License-Identifier: MIT
"""The village that stands up from the book: sky, sheets of hills, everything on them, in eight paper landscapes."""
import numpy as np
from paper import *

M = 8                       # the sheets reach this far past both sides of the screen
W = 400 + 2 * M
SKY_H = 176                 # the page behind ends where the one in front begins

DAY = dict(sky=((168, 212, 222), (248, 228, 188)), ray=((255, 246, 214), .40), h=((142, 184, 172), (112, 160, 128), (92, 136, 100)),
           road=(206, 188, 160), line=(250, 244, 228), tree=((70, 122, 92), (84, 138, 100), (98, 152, 110)), round=((120, 164, 96), (146, 184, 112)),
           trunk=(134, 92, 66), wall=((250, 236, 208), (236, 196, 120), (196, 218, 222)), roof=((206, 90, 70), (92, 124, 140), (150, 104, 82)),
           glass=(150, 198, 210), door=(134, 92, 66), cloud=((252, 249, 240), (222, 232, 232)), grass=((84, 138, 84), (120, 166, 96)))
EVENING = dict(sky=((96, 92, 146), (250, 178, 126)), ray=((255, 206, 150), .26), h=((146, 116, 150), (108, 92, 132), (80, 74, 108)),
               road=(156, 130, 138), line=(240, 214, 190), tree=((58, 66, 96), (72, 80, 112), (88, 94, 126)), round=((98, 88, 122), (124, 104, 136)),
               trunk=(84, 62, 76), wall=((226, 190, 176), (214, 156, 122), (164, 156, 186)), roof=((160, 74, 82), (70, 72, 112), (112, 72, 86)),
               glass=(255, 214, 118), door=(92, 60, 72), cloud=((246, 206, 186), (206, 156, 168)), grass=((72, 74, 104), (100, 92, 122)))
RAIN = dict(sky=((134, 154, 172), (210, 214, 206)), ray=((226, 232, 228), .20), h=((132, 160, 164), (100, 136, 134), (82, 114, 110)),
            road=(158, 156, 156), line=(226, 226, 218), tree=((62, 100, 92), (76, 116, 104), (92, 130, 114)), round=((104, 138, 104), (126, 156, 116)),
            trunk=(108, 84, 72), wall=((228, 224, 206), (206, 184, 134), (176, 196, 202)), roof=((172, 86, 76), (80, 106, 124), (126, 96, 84)),
            glass=(250, 220, 146), door=(110, 82, 68), cloud=((204, 221, 221), (170, 187, 204)), grass=((78, 118, 94), (104, 140, 104)))
SNOW = dict(sky=((170, 192, 222), (240, 234, 230)), ray=((250, 250, 250), .26), h=((198, 214, 228), (222, 232, 238), (238, 243, 244)),
            road=(206, 210, 216), line=(180, 188, 200), tree=((74, 118, 112), (88, 132, 122), (104, 146, 132)), round=((153, 136, 119), (170, 153, 136)),
            trunk=(122, 94, 82), wall=((240, 224, 202), (222, 178, 126), (184, 204, 216)), roof=((196, 88, 76), (90, 118, 142), (142, 104, 90)),
            glass=(255, 222, 140), door=(126, 90, 72), cloud=((250, 251, 252), (212, 222, 234)), grass=((226, 234, 240), (244, 248, 250)))
KINDS = dict(DAY=DAY, EVENING=EVENING, RAIN=RAIN, SNOW=SNOW)
SPINE = 200 + M


def mix(a, b, t):
    return tuple(np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t)


def spine(p, deep=.26, wide=24, y0=0, y1=None):
    """The fold in the middle of the book: both halves bend down into it"""
    x = np.abs(np.arange(p.w * K) / K - SPINE)
    m = np.clip(1 - x / wide, 0, 1) ** 2
    band = np.zeros_like(p.a)
    band[int(y0 * K):None if y1 is None else int(y1 * K)] = 1
    p.shade(m[None] * band, 1 - deep)
    return p.over(p.area(box(SPINE - .1, y0, SPINE + .9, y1 or p.h)) * p.a, CORE, .3)


def sky(c, kind):
    p = Pic(W, SKY_H, 2)
    t = np.linspace(0, 1, SKY_H * K, dtype=np.float32)[:, None, None]
    p.rgb[:] = (np.array(c['sky'][0]) * (1 - t) + np.array(c['sky'][1]) * t) / 255
    p.a[:] = 1
    col, a = c['ray']
    sx, sy = (322 + M, 52) if kind != 'EVENING' else (338 + M, 148)
    if kind == 'RAIN':                                      # slanting stripes, as in an old print
        p.ink(p.area(*[[(x, -4), (x + 5, -4), (x - 65, 190), (x - 70, 190)] for x in range(-10, 500, 17)]), col, full=a)
    elif kind == 'SNOW':                                    # dots like a wrapping paper
        p.ink(p.area(*[ring(x + (y // 11 % 2) * 9 + 3, y, 1.15, n=8) for y in range(5, 190, 11) for x in range(-6, 430, 18)]), (255, 255, 255), full=.55)
    else:
        rays = []
        for i in range(24):
            b = np.radians(i * 15 + 4)
            rays.append([(sx, sy)] + [(sx + 460 * np.cos(b + d), sy + 460 * np.sin(b + d)) for d in (0, .12)])
        p.ink(p.area(*rays), col, full=a*.60)
    spine(p)
    p.shade(np.linspace(0, 1, p.a.shape[0], dtype=np.float32)[:, None] ** 14 * np.ones_like(p.a), .80)      # down into the fold at the foot
    return p.out(tooth=.055)


def crest(f, bottom, seed, x0=-2, x1=W + 2):
    g, xs, x = np.random.default_rng(seed), [], x0
    while x < x1:
        xs.append(x)
        x += g.uniform(5, 11)
    xs.append(x1)
    return np.array([(x0, bottom)] + [(x, f(x - M) + g.uniform(-.28, .28)) for x in xs] + [(x1, bottom)])


# Complete cycles meet at the cut. The scenery passes behind the book spine.
ANGLE = 2 * np.pi / W
F1 = lambda x: 140 + 11 * np.sin(x * ANGLE + 1) + 6 * np.sin(x * ANGLE * 3)
F2 = lambda x: 164 + 10 * np.sin(x * ANGLE * 2 + 3.4) + 1.8*np.sin(x * ANGLE * 5)
F3 = lambda x: 186 + 4 * np.sin(x * ANGLE + .8)
F4 = lambda x: 200 + 2 * np.sin(x * ANGLE * 2 + .8)
TOP = (117, 147, 176, 193)              # first row of each sheet
LOW = (182, 197, 208, 222)              # their feet, just behind the next one


def moved(f, i):
    return lambda x: f(x) - TOP[i]


def hill(c, i, kind):
    f, h = moved((F1, F2, F3)[i], i), LOW[i] - TOP[i]
    p = Pic(W, h, 11 + i)
    m = p.area(crest(f, h + 3, 40 + i))
    col = c['h'][i]
    p.sheet(m, col, edge=.66 if kind != 'SNOW' else .9)
    g = np.random.default_rng(60 + i)
    pale, deep = mix(col, (255, 252, 236), .22), mix(col, (40, 50, 60), .13)
    if i == 0:                                              # printed lines that follow the hill, like fields
        for k in range(1, 6):
            p.ink(p.lines(np.array([(x, f(x - M) + k * 9 + 2.5 * np.sin(x * .05 + k)) for x in range(-4, W + 5, 4)]), width=1.1), pale if k % 2 else deep, .4, .3, .55)
    elif i == 1:                                            # tufts in loose rows
        for y in range(8, h, 9):
            for x in np.arange(4 + y % 2 * 7, W, 15.0):
                x, yy = x + g.uniform(-2.5, 2.5), f(x - M) + y + g.uniform(-1, 1)
                p.ink(p.lines([(x - 1.8, yy - 1.6), (x, yy)], [(x, yy - 2.6), (x, yy)], [(x + 1.8, yy - 1.6), (x, yy)], width=.7), pale if (x + y) % 3 < 1.6 else deep, .3, .2, .75)
    else:                                                   # a hedge: short upright strokes
        for x in np.arange(0, W, 3.4):
            y = f(x - M) + g.uniform(3.5, 7)
            p.ink(p.lines([(x, y), (x + g.uniform(-.6, .6), y + g.uniform(3, 7))], width=.8), pale if g.random() < .5 else deep, 0, 0, .6)
    if kind == 'SNOW' and i == 2:
        p.shade(p.area(crest(lambda x: f(x) + 14, h + 3, 77)), .95)
    # what the sheet in front throws on this one
    nxt = (moved(F2, i), moved(F3, i), moved(F4, i))[i]
    p.shade(np.clip(blur(p.area(crest(lambda x: nxt(x) - 2.5, h + 30, 50 + i)), 2.4), 0, 1), .70)
    return p.out()


def puddle(r, seed):
    p = Pic(2 * r + 4, 9, seed)
    m = p.area(scissors(ring(r + 2, 4.5, r, 3), seed, .3, 5))
    p.over(m, (178, 194, 206))
    p.shade(m * (1 - shift(m, .3, .9)), .74)
    p.over(p.lines([(r * .55, 4.2), (r * 1.3, 4.2)], [(r * 1.5, 5.4), (r * 1.8, 5.4)], width=.7), (236, 242, 242), .8)
    return p


def road(c):
    f, h = moved(F4, 3), LOW[3] - TOP[3]
    p = Pic(W, h, 21)
    p.sheet(p.area(crest(f, h + 3, 44)), c['road'], edge=.7)
    g = np.random.default_rng(8)
    for x in np.arange(6, W, 32):                          # the line in the middle, painted by hand
        y = 212 - TOP[3] - 5.5
        p.ink(p.area(scissors(box(x + g.uniform(-.5, .5), y, x + 16 + g.uniform(-.6, .6), y + 2), int(x) + 9, .2, 4)), c['line'], .2, .2, .92)
    return p.out()


def floor(c):
    """The page that lies in front, seen flat: folds, and the feet of the sheets that stand here on other pages"""
    h = 48
    p = Pic(W, h, 31)
    t = np.linspace(0, 1, h * K, dtype=np.float32)[:, None, None]
    p.rgb[:] = (np.array((226, 210, 182)) * (1 - t) + np.array((247, 238, 217)) * t) / 255
    p.a[:] = 1
    for y, k, feet in ((9, .72, ((38, 13), (92, 11), (148, 14), (246, 12), (288, 15), (352, 11))),
                       (20, .86, ((22, 15), (74, 16), (126, 12), (172, 15), (230, 13), (306, 16), (376, 14))),
                       (33, 1, ((46, 19), (108, 16), (156, 18), (262, 19), (330, 16)))):
        for a, b in ((14, SPINE - 14), (SPINE + 14, W - 14)):
            p.fold((a, y), (b, y), .12, 1.2)
        for x, w in feet:
            d = 4.6 * k
            q = p.area(scissors([(x, y), (x + w, y), (x + w - 2.2, y + d), (x + 2.2, y + d)], x + y, .15, 6))
            p.sheet(q, (252, 246, 232), .5, .16, (.8, 1.2, .8, .26))
            p.over(p.lines([(x, y), (x + w, y)], width=.8), (120, 88, 70), .4)
    p.shade(np.linspace(1, 0, p.a.shape[0], dtype=np.float32)[:, None] ** 5 * np.ones_like(p.a), .78)
    return p.out(tooth=.055)


# things that stand on the hills ----------------------------------------------------------------------------------------

def foot(p, x, y, w=9):
    """The tab with which a thing is glued to the page"""
    p.sheet(p.area(scissors([(x - w / 2, y - 1), (x + w / 2, y - 1), (x + w / 2 + 1.8, y + 2.6), (x - w / 2 - 1.8, y + 2.6)], 3, .1, 9)), (250, 243, 228), .5, .2)


def pine(c, h, seed, snow):
    """Three sheets, folded down the middle"""
    w = round(h * .56) + 4
    p = Pic(w, h + 4, seed)
    x = w / 2
    foot(p, x, h)
    p.sheet(p.area(scissors([(x - 1.7, h * .7), (x + 1.7, h * .7), (x + 2, h), (x - 2, h)], seed, .1)), c['trunk'], .4, .2)
    for i in range(3):
        y1, hw, ht = h * (.80 - i * .215), h * (.27 - i * .055), h * (.36 - i * .02)
        y0 = max(1.0, y1 - ht)
        z = [(x - hw, y1), (x, y0), (x + hw, y1)]
        low = [(x + hw - 2 * hw * k / 6, y1 + (-1.3 if k % 2 else .4)) for k in range(1, 6)]         # a fringed hem
        m = p.area(scissors(z + low, seed + i, .25, 5))
        p.sheet(m, c['tree'][i], .5, .16, (.6, 1.6, .9, .40))
        p.shade(m * p.area([(x, 0), (w, 0), (w, h), (x, h)]), .90)
        p.over(p.lines([(x, y0 + 1.5), (x, y1 - .5)], width=.4) * m, CORE, .28)
        if snow:
            cap = p.area(scissors([(x - hw * .62, y0 + ht * .62), (x, y0), (x + hw * .62, y0 + ht * .62), (x + hw * .3, y0 + ht * .52), (x + hw * .08, y0 + ht * .72), (x - hw * .24, y0 + ht * .54)], seed + 8 + i, .2, 4))
            p.sheet(cap * m, (248, 251, 253), .6, .16, (.3, .6, .5, .25))
    return p


def leafy(c, h, seed, snow):
    w = round(h * .80)
    p = Pic(w, h + 4, seed)
    x, r = w / 2, h * .36
    foot(p, x, h)
    p.sheet(p.area(scissors([(x - 1.6, h * .55), (x + 1.6, h * .55), (x + 2.2, h), (x - 2.2, h)], seed, .1)), c['trunk'], .4, .2)
    a = np.linspace(0, 2 * np.pi, 34, endpoint=False)
    blob = np.stack([x + (r + 1.1 * np.sin(a * 7 + seed)) * np.cos(a), r + 2 + (r + 1.1 * np.sin(a * 7 + seed)) * np.sin(a)], 1)
    m = p.area(scissors(blob, seed, .2, 4))
    p.sheet(m, c['round'][0], .5, .16)
    p.ink(p.area(scissors(ring(x - r * .16, r * .84 + 2, r * .64), seed, .4, 4)), c['round'][1], -.4, -.4, .8)
    g = np.random.default_rng(seed)
    for _ in range(9):                                      # leaves
        b, q = g.uniform(0, 6.28), r * .78 * np.sqrt(g.random())
        lx, ly = x + q * np.cos(b), r + 2 + q * np.sin(b)
        p.ink(p.lines([(lx - 1.2, ly + .8), (lx, ly - .8), (lx + 1.2, ly + .8)], width=.6), mix(c['round'][0], (30, 50, 50), .3), .2, .2, .7)
    p.over(p.lines([(x, 3), (x, 2 * r + 1)], width=.4) * m, CORE, .22)
    if snow:
        cap = [(x - r * .9, r * .72 + 2)] + [(x + r * np.cos(b) * .99, r + 2 + r * np.sin(b) * .99) for b in np.linspace(np.pi * 1.1, np.pi * 1.9, 9)] + [(x + r * .5, r * .5 + 2), (x + r * .15, r * .8 + 2), (x - r * .35, r * .55 + 2)]
        p.sheet(p.area(scissors(cap, seed + 9, .2, 4)) * m, (248, 251, 253), .6, .16, (.3, .7, .5, .25))
    return p


def window(p, c, x, y, w, h, arch=False):
    o = box(x, y, x + w, y + h) if not arch else np.concatenate([[(x + w, y + h), (x, y + h)], ring(x + w / 2, y + w / 2, w / 2, n=16)[8:]])
    m = p.area(o)
    p.over(m, c['glass'], .96)
    p.shade(m * (1 - shift(m, .8, 1)), .72)                 # cut out: the edge above throws its shadow into the hole
    p.over(p.area(box(x + w / 2 - .45, y, x + w / 2 + .45, y + h), box(x, y + h * .48, x + w, y + h * .48 + .9)) * m, (252, 247, 234))
    p.over(p.area(box(x - 1, y + h, x + w + 1, y + h + 1.1)), (252, 247, 234))


def house(c, kind, wall, roof, seed, w, h, side, snow):
    """A front with a gable and a side, one sheet folded at the corner; the roof is a second sheet"""
    p = Pic(w + side + 6, h + 10, seed)
    x0, x1, x2, y1, ye, yt = 3, 3 + w, 3 + w + side, h + 5, 5 + h * .46, 6.5
    xm = x0 + w / 2
    foot(p, xm, y1, w * .6)
    foot(p, x1 + side / 2, y1, side * .5)
    if side:                                                # chimney behind the roof
        p.sheet(p.area(box(x1 + side * .5, yt - 4, x1 + side * .5 + 4.4, yt + 8)), mix(c['roof'][2], (0, 0, 0), .1), .5, .2)
    body = [(x0, y1), (x0, ye), (xm, yt + 1), (x1, ye), (x2, ye), (x2, y1)]
    m = p.area(scissors(body, seed, .15))
    p.sheet(m, c['wall'][wall], .5, .16)
    p.shade(m * p.area(box(x1, 0, x2 + 2, y1 + 2)), .84)
    p.fold((x1, ye), (x1, y1), .14, 1.2)
    g = np.random.default_rng(seed)
    for _ in range(7):                                      # a few printed bricks
        bx, by = g.uniform(x0 + 2, x2 - 6), g.uniform(ye + 3, y1 - 4)
        p.ink(p.area(box(bx, by, bx + 3.2, by + 1.3)), mix(c['wall'][wall], (120, 80, 60), .28), .2, .2, .7)
    d = c['door']
    if kind == 'shop':                                      # one large window with an awning
        window(p, c, x0 + 3, ye + 9, w - 13, 11)
        p.sheet(p.area(scissors(box(x1 - 8.5, y1 - 14, x1 - 3, y1), seed, .1)), d, .5, .2)
        for k in range(int((w + 1) // 4)):
            p.over(p.area(np.array([(x0 + k * 4, ye + 4), (x0 + 4 + k * 4, ye + 4), (x0 + 4 + k * 4, ye + 8.6), (x0 + 2 + k * 4, ye + 10.2), (x0 + k * 4, ye + 8.6)])), c['roof'][roof] if k % 2 else (252, 247, 234))
        p.shadow(p.area(box(x0, ye + 5, x0 + w, ye + 10)), .4, 1.6, .7, .20)
    else:
        window(p, c, x0 + 3.5, y1 - 16, 7, 8)
        p.sheet(p.area(scissors(np.concatenate([[(x1 - 4, y1), (x1 - 11, y1)], ring(x1 - 7.5, y1 - 11, 3.5, n=14)[7:]]), seed, .05)), d, .5, .2)
        p.over(p.area(ring(x1 - 5.5, y1 - 6, .7, n=8)), (250, 220, 140))
        window(p, c, xm - 2.6, ye - 5.5, 5.2, 6.5, True)
    if side > 12:
        window(p, c, x1 + side / 2 - 3, y1 - 16, 6.5, 8)
    r = c['roof'][roof]
    flank = p.area(scissors([(xm, yt - 2.6), (x2 - side * .28, yt - 2.6), (x2 + 2, ye + 2.4), (x1 + .4, ye + 2.4)], seed + 1, .15))
    p.sheet(flank, mix(r, (20, 20, 40), .10), .6, .18, (.4, 1.6, .9, .34))
    for k in range(1, 4):                                   # rows of tiles
        y = yt - 2.6 + (ye + 5 - yt) * k / 4
        p.ink(p.lines([(xm, y), (x2 + 2, y)], width=.7) * flank, mix(r, (40, 20, 40), .34), .2, .2, .8)
    gable = p.area(scissors([(x0 - 2.4, ye + 2.6), (xm, yt - 3.4), (x1 + 2.4, ye + 2.6), (x1 - .4, ye + 3), (xm, yt + 1.6), (x0 + .4, ye + 3)], seed + 2, .1, 20))
    p.sheet(gable, r, .7, .2, (.5, 1.5, .8, .30))
    if snow:
        cap = [(xm - 6, yt + 2), (xm, yt - 4.4), (x2 - side * .28 + 1, yt - 4), (x2 - side * .10, yt + (ye - yt) * .44), (x2 - side * .28, yt + (ye - yt) * .34), (x1 + side * .24, yt + (ye - yt) * .62), (x1 - 2, yt + (ye - yt) * .36), (xm + 1, yt + (ye - yt) * .30)]
        p.sheet(p.area(scissors(cap, seed + 4, .25, 5)), (248, 251, 253), .6, .16, (.3, .8, .6, .25))
    return p


TOWERS = [((250, 236, 208), 0, 'gable'), ((232, 164, 136), 1, 'flat'), ((196, 218, 222), 0, 'lean'), ((236, 200, 130), 2, 'spire'), ((184, 204, 166), 1, 'round')]


def tower(i, h=116):
    """A house of the town that is as high as its band is loud. Only its upper part is ever seen: the foot stays behind the road."""
    col, roof, top = TOWERS[i]
    r = DAY['roof'][roof]
    p = Pic(16, h, 40 + i)
    x0, x1, xm, eave = 2.0, 13.6, 7.8, dict(gable=8, flat=5, lean=8, spire=13, round=9)[top]
    m = p.area(scissors(box(x0, eave - 1, x1, h + 4), 60 + i, .12, 14))
    p.shadow(m, 1.0, .4, .8, .34, False)
    p.sheet(m, col, .5, .2)
    p.shade(m * p.area(box(x1 - 3.4, 0, x1 + 2, h)), .87)   # folded round the corner
    lit = np.random.default_rng(90 + i)
    for k, y in enumerate(np.arange(eave + 5.0, h - 6, 9.0)):
        for x in (x0 + 1.9, x0 + 5.6):
            p.over(p.area(box(x, y, x + 2.4, y + 4.2)), (252, 222, 146) if lit.random() < .3 else (112, 150, 166))
            p.over(p.area(box(x - .3, y + 4.2, x + 2.7, y + 5.0)), (253, 248, 236), .9)
    o = dict(gable=[(x0 - 1.4, eave + 1), (xm, 1), (x1 + 1.4, eave + 1)], lean=[(x0 - 1.2, 2), (x0 + 2.4, 1.4), (x1 + 1.4, eave + 1), (x0 - 1.2, eave + 1)],
             flat=[(x0 - 1.4, 2.4), (x1 + 1.4, 2.4), (x1 + 1.4, eave + .6), (x0 - 1.4, eave + .6)], spire=[(x0 - .8, eave + 1), (xm, .6), (x1 + .8, eave + 1)],
             round=np.concatenate([[(x1 + 1.0, eave + 1), (x0 - 1.0, eave + 1)], ring(xm, eave - .6, 6.8, 7.2, 24)[12:]]))[top]
    return p.sheet(p.area(scissors(o, 80 + i, .08, 20)), r, .7, .2, (.3, 1.3, .7, .32))


def church(c, seed, snow):
    p = Pic(28, 56, seed)
    foot(p, 12, 51, 12)
    p.sheet(p.area(scissors([(10, 51), (10, 33), (24, 33), (24, 51)], seed, .1)), mix(c['wall'][0], (90, 90, 110), .16), .4, .2)
    p.sheet(p.area(scissors([(9, 34.5), (12, 28), (23, 28), (26, 34.5)], seed, .1)), mix(c['roof'][1], (20, 20, 40), .1), .6, .2, (.3, 1, .6, .3))
    p.sheet(p.area(scissors([(4, 51), (4, 20), (15, 20), (15, 51)], seed + 1, .1)), c['wall'][0], .5, .2, (1, .4, .6, .3))
    p.sheet(p.area(scissors([(2.6, 21.5), (9.5, 3), (16.4, 21.5)], seed + 2, .1, 20)), c['roof'][1], .6, .2, (.3, 1.2, .7, .3))
    p.shade(p.area([(9.5, 0), (17, 0), (17, 21.5), (9.5, 21.5)]), .88)
    p.over(p.area(ring(9.5, 27, 3)), (252, 247, 234))
    p.over(p.lines([(9.5, 27), (9.5, 25)], [(9.5, 27), (11, 27.6)], width=.6), (70, 52, 56))
    window(p, c, 7.4, 37, 4.4, 8, True)
    window(p, c, 18, 39, 3.6, 6)
    if snow:
        p.sheet(p.area(scissors([(6.6, 10.5), (9.5, 3), (12.6, 10.5), (10.8, 9.4), (9.4, 11.4)], seed, .1, 4)), (248, 251, 253), .6, .16)
        p.sheet(p.area(scissors([(15.4, 29.5), (15.6, 27.6), (23, 27.6), (24.2, 30.6), (20, 29.6)], seed, .1, 4)), (248, 251, 253), .6, .16)
    return p


def cloud(c, w, seed, dark=False):
    """Two sheets, the lower one a little to the side"""
    k = w / 44
    p = Pic(w + 4, round(26 * k) + 4, seed)
    lump = ((8, 16, 8), (18, 11, 10), (30, 13, 9), (37, 17, 6))
    def shape(dx, dy, s):
        g = np.zeros_like(p.a)
        for a, b, r in lump:
            g = np.maximum(g, p.area(scissors(ring((a + dx) * k + 1, (b + dy) * k + 1, r * k * s), seed + a, .2, 4)))
        return np.maximum(g, p.area(box((8 + dx) * k, (16 + dy) * k, (38 + dx) * k, (23.2 + dy) * k, 2)))
    top, low = c['cloud'] if not dark else ((153, 170, 187), (136, 153, 170))
    p.sheet(shape(2.4, 1.6, 1), low, .5, .16)
    p.sheet(shape(0, 0, .94), top, .5, .14, (.8, 1.2, 1, .26))
    x = 20 * k
    p.sheet(p.area(box(x - 3, 1.6 * k, x + 3, 1.6 * k + 3.4)), (240, 222, 180), .4, .1, (.3, .5, .4, .2))      # tape that holds the thread
    return p


def sun(c, kind):
    p = Pic(68, 68, 3)
    a, b = ((246, 186, 72), (252, 208, 106)) if kind == 'DAY' else ((232, 104, 74), (246, 150, 92))
    p.sheet(p.area(scissors(ring(34, 34, 30), 4, .25, 7)), a, .6, .12)
    p.sheet(p.area(scissors(ring(34, 34, 23.5), 5, .25, 7)), b, .55, .12, (.6, 1.2, .9, .26))
    p.ink(p.lines(*[ring(34, 34, r, n=60) for r in (17, 11.5)], width=.8), mix(a, b, .3), .4, .3, .6)
    return p


def moon():
    p = Pic(44, 44, 5)
    m = np.clip(p.area(scissors(ring(20, 22, 18), 4, .2, 6)) - p.area(scissors(ring(28.5, 17.5, 15.5), 5, .2, 6)), 0, 1)
    p.sheet(m, (252, 226, 158), .6, .14)
    return p


def star(r, seed):
    n = int(np.ceil(r)) * 2 + 4
    p = Pic(n, n, seed)
    q = [(n / 2 + np.sin(i * np.pi / 5) * (r if i % 2 == 0 else r * .46), n / 2 - np.cos(i * np.pi / 5) * (r if i % 2 == 0 else r * .46)) for i in range(10)]
    m = p.area(scissors(turn(q, seed * 13 % 30 - 12, n / 2, n / 2), seed, .1))
    p.sheet(m, (252, 220, 128), .6, .16)
    return p


def flake(r, seed):
    n = int(np.ceil(r)) * 2 + 4
    p = Pic(n, n, seed)
    x = n / 2
    arms = []
    for i in range(6):
        a = i * np.pi / 3 + .1 * seed
        d, s = np.array((np.cos(a), np.sin(a))), np.array((-np.sin(a), np.cos(a)))
        arms.append([(x, x), d * r + x])
        arms += [[d * r * k + x, d * r * (k + .24) + s * e * r * .26 + x] for k in (.46, .70) for e in (-1, 1)]
    m = np.maximum(p.lines(*[np.array(q) for q in arms], width=1.15 if r > 6 else .9), p.area(ring(x, x, r * .22)))
    return p.sheet(m, (252, 253, 255), .5, .2)


def drop():
    p = Pic(9, 14, 6)
    a = np.linspace(-.5 * np.pi, 1.5 * np.pi, 17)[1:-1]
    q = [(4.5, 1)] + [(4.5 + 3.2 * np.cos(b + np.pi / 2 * 0) , 9 + 3.4 * np.sin(b)) for b in np.linspace(-.18 * np.pi, 1.18 * np.pi, 13)]
    p.sheet(p.area(scissors(q, 4, .1, 4)), (98, 146, 178), .7, .2)
    p.over(p.lines([(2.9, 8.6), (3.3, 10.6)], width=.8), (214, 232, 240), .8)
    return p


def snowman():
    p = Pic(26, 38, 7)
    foot(p, 13, 34, 10)
    p.sheet(p.area(scissors(ring(13, 26, 9.4, 8.6), 3, .2, 4)), (250, 252, 253), .4, .16)
    p.sheet(p.area(scissors(ring(13, 13, 6.6), 4, .2, 4)), (252, 253, 254), .4, .16, (.3, 1, .7, .24))
    p.sheet(p.area(scissors([(6.4, 17), (19.4, 17.6), (19.2, 20.4), (16.6, 20.6), (17.6, 27), (14.4, 27.4), (14, 20.4), (6.6, 19.6)], 5, .1)), (206, 76, 58), .6, .2, (.3, .8, .6, .24))
    p.sheet(p.area(scissors([(8.4, 8), (8.8, 1.6), (17, 1.4), (17.4, 8), (20, 8), (20, 9.6), (6, 9.6), (6, 8)], 6, .1)), (74, 60, 74), .5, .2, (.3, .8, .6, .24))
    p.over(p.area(ring(10.8, 12.4, .8, n=8), ring(15.6, 12.4, .8, n=8), ring(13, 24, .8, n=8), ring(13, 29, .8, n=8)), (58, 48, 56))
    p.over(p.area([(13, 13.6), (18.4, 15), (13, 15.6)]), (232, 138, 62))
    return p


def stop():
    """Where the bus goes to"""
    p = Pic(24, 76, 8)
    foot(p, 12, 71, 8)
    p.sheet(p.area(scissors(box(11, 18, 13, 71), 3, .1, 20)), (120, 110, 116), .5, .2)
    p.sheet(p.area(scissors(ring(12, 11.5, 10), 4, .15, 5)), (250, 244, 230), .4, .16)
    p.sheet(p.area(scissors(ring(12, 11.5, 8), 5, .15, 5)), (74, 122, 142), .4, .1)
    p.over(p.area(box(6.6, 7.6, 17.4, 14.4, 1.4)), (252, 247, 234))
    p.over(p.area(box(7.8, 9, 10.4, 11.4), box(11, 9, 13.4, 11.4), box(14, 9, 16.4, 11.4)), (74, 122, 142))
    p.over(p.area(ring(9.4, 14.8, 1.2, n=8), ring(14.8, 14.8, 1.2, n=8)), (252, 247, 234))
    p.sheet(p.area(scissors(box(5, 25, 19, 38), 6, .15)), (250, 244, 230), .4, .16, (.4, 1, .7, .3))
    p.over(p.lines([(7, 28.5), (17, 28.5)], [(7, 31.5), (17, 31.5)], [(7, 34.5), (14, 34.5)], width=.7), (170, 150, 140))
    return p


def grass(c, seed):
    """In front of everything, along the lower edge"""
    p = Pic(208, 18, seed)
    g = np.random.default_rng(5 + seed)
    for i, x in enumerate(np.arange(4, 206, 5.0)):
        h = g.uniform(6, 14) if g.random() < .75 else g.uniform(12, 17)
        q = [(x - 2.4, 18.5), (x + 2.4, 18.5), (x + g.uniform(-4, 4), 18 - h)]
        p.sheet(p.area(q), c['grass'][0] if i % 3 else c['grass'][1], .4, .14)
    return p


def board():
    """A suspended photo mount, fixed to the page above the moving village."""
    p = Pic(84, 84, 9)
    p.sheet(p.area(scissors(box(3, 3, 81, 81), 4, .22, 16)), (170, 119, 85), .55, .2)
    p.sheet(p.area(scissors(box(7, 7, 77, 77), 5, .2, 18)), (255, 255, 252), .4, .14, (.6, 1.2, .9, .34))
    p.over(p.area(box(9.5, 9.5, 74.5, 74.5)), (214, 204, 184))
    for x in (14,70):
        p.sheet(p.area(ring(x,5,2.15)),(221,185,111),.48,.16)
        p.over(p.area(ring(x,5,.94)),(75,58,44))
    return p


def blank():
    """The poster of a song without a cover: the village on a quiet day"""
    p = Pic(64, 64, 14)
    p.over(np.ones_like(p.a), (238, 202, 130))
    p.ink(p.area(ring(45, 19, 8.5)), (212, 78, 62), .4, -.3)
    p.ink(p.area(crest(lambda x: 34 + 5 * np.sin(x * .09 + 1), 70, 3, -2, 66)), (126, 168, 150), .3, .4)
    p.ink(p.area(crest(lambda x: 44 + 3 * np.sin(x * .12 + 3), 70, 4, -2, 66)), (84, 130, 104), -.4, .3)
    p.ink(p.area(box(-1, 54, 66, 66)), (72, 58, 66), 0, .3)
    p.ink(p.area(*[box(x, 58.6, x + 7, 60) for x in range(2, 66, 13)]), (238, 202, 130))
    return p


def bus():
    """At twice its size, because it moves by parts of a point"""
    p = Pic(106, 62, 9)
    red, dk, cr, gl = (212, 78, 62), (56, 48, 56), (250, 238, 214), (188, 224, 232)
    X, Y = 53, 52
    q = lambda *v: [X + v[0], Y + v[1], X + v[2], Y + v[3]]
    p.sheet(p.area(scissors(box(*q(-30, -54, 14, -48), 2), 2, .1)), mix(red, (60, 20, 30), .24), .5, .2)                                 # roof rack
    m = p.area(scissors(box(*q(-49, -51, 49, 1), 9.5, 7), 3, .12, 14))
    p.sheet(m, red, .6, .2)
    p.ink(m * p.area(box(*q(-60, -51, 60, -43))), mix(red, (255, 240, 220), .16), 0, 0, .9)
    p.ink(m * p.area(box(*q(-60, -13.5, 60, -7.8))), cr, .5, .3)
    p.ink(m * p.area(box(*q(-60, -5.2, 60, -4.2))), mix(red, (60, 20, 30), .3), .3, .3)
    holes = [box(*q(-41 + i * 20.5, -41.5, -24.5 + i * 20.5, -22.5), 2.8) for i in range(3)]
    w = p.area(*[scissors(h, 5 + i, .1, 9) for i, h in enumerate(holes)])
    p.over(w, gl)
    # who is on the bus
    hd = lambda x, y, r: p.area(ring(X + x, Y + y, r)) * w
    p.over(np.maximum(hd(-13, -28, 4.6), p.area(box(*q(-19, -23.4, -7, -20), 2)) * w), (92, 104, 128))
    p.over(np.maximum(np.maximum(hd(7.5, -26.8, 4.2), p.area([(X + 3.6, Y - 27), (X + 4.2, Y - 33.6), (X + 7.6, Y - 30)], [(X + 11.4, Y - 27), (X + 10.8, Y - 33.6), (X + 7.4, Y - 30)]) * w), p.area(box(*q(2, -23.6, 13, -20), 2)) * w), (94, 76, 82))
    p.shade(w * (1 - shift(w, .9, 1.3)), .74)
    p.over(w * p.area(*[[(X - 41 + i * 20.5 + 9, Y - 43), (X - 41 + i * 20.5 + 13, Y - 43), (X - 41 + i * 20.5 + 3, Y - 20), (X - 41 + i * 20.5 - 1, Y - 20)] for i in range(3)]), (255, 255, 255), .34)
    # door of two leaves
    d = p.area(scissors(box(*q(23.5, -41.5, 42.5, -3), 2.6), 8, .1, 12))
    p.over(d, gl)
    p.shade(d * (1 - shift(d, .9, 1.3)), .74)
    p.over(d * p.area([(X + 36, Y - 43), (X + 41, Y - 43), (X + 27, Y - 8), (X + 22, Y - 8)]), (255, 255, 255), .30)
    p.over(p.area(box(*q(32.2, -41.5, 33.8, -3))) * d, red)
    p.over(d * p.area(box(*q(20, -14, 46, -3))), mix(red, (255, 255, 255), .08))
    p.over(p.lines([(X + 31, Y - 20), (X + 31, Y - 15)], [(X + 35, Y - 20), (X + 35, Y - 15)], width=.8), cr)
    p.sheet(p.area(scissors(box(*q(20, -49.4, 42, -43.6), 1.2), 9, .1)), cr, .3, .16)                                                     # where it goes to: a note
    p.over(p.area(ring(X + 28.6, Y - 45.2, 1.3, 1, n=10), box(*q(29.3, -48.6, 30, -45)), box(*q(33, -47.2, 39, -46.4)), box(*q(33, -45.8, 37.4, -45))), dk)
    p.over(p.area(scissors(ring(X + 46.6, Y - 10.2, 2.4, 2.7), 4, .1)) * m, (255, 226, 140))
    p.over(p.area(box(*q(-49, -20, -47.2, -15))) * m, (250, 196, 110))
    for x in (-25, 22):                                      # arches
        p.over(p.area(ring(X + x, Y, 11.8)) * p.area(box(0, 0, 106, Y + 1.2)) * m, mix(dk, (0, 0, 0), .2))
    p.sheet(p.area(scissors(box(*q(48.4, -34, 51.6, -26), 1.2), 9, .05)), dk, .4, .1)                                                     # mirror
    return p


def wheel():
    p = Pic(24, 24, 10)
    p.sheet(p.area(scissors(ring(12, 12, 10), 4, .1, 4)), (58, 50, 58), .30, .1)
    p.over(p.area(scissors(ring(12, 12, 4.9), 5, .1, 3)), (250, 238, 214))
    p.over(p.area(*[ring(12 + 3.1 * np.cos(a), 12 + 3.1 * np.sin(a), .75, n=8) for a in np.arange(4) * np.pi / 2 + .4]), (150, 120, 104))
    p.over(p.area(ring(12, 12, 1.2, n=10)), (150, 120, 104))
    p.over(p.lines(*[ring(12, 12, 7.9)[i:i + 4] for i in (0, 6, 12)], width=.6), (104, 94, 104), .8)
    return p


def sign():
    """The board with the title: a stiff card with an eyelet at each end; its middle repeats"""
    w, h = 96, 72
    p = Pic(w, h, 13)
    p.sheet(p.area(scissors(box(2, 2, w - 2, h - 2, 3), 5, .16, 24)), (252, 247, 234), .4, .12)
    for x in (24, w - 24):
        p.sheet(p.area(ring(x, 7.5, 3.1)), (160, 190, 190), .8, .3)
        p.over(p.area(ring(x, 7.5, 1.5)), (92, 74, 72))
    return p


def dot(col):
    p = Pic(6, 6, 3)
    m = p.area(ring(3, 3, 1.75))
    p.shadow(m, .2, .5, .3, .2, False)
    return p.over(m, col)


def strip():
    """The front edge of the book, where the time stands"""
    p = Pic(W, 24, 11)
    p.sheet(p.area(scissors(box(-6, 1, W + 6, 30), 6, .15, 26)), (250, 244, 230), .0, .0)
    p.over(p.area(box(-2, 1, W + 2, 1.7)), (255, 253, 246))
    spine(p, .14, 20, 1.2)
    return p


# New skies are narrow gradient prints in the unused margin of the sheet.
# Their cutouts are at native resolution and cast the same shadows as the originals.
def tint_sky(top, middle, base):
    p = Pic(80, SKY_H, 7)
    y = np.arange(p.h * K)[:, None]/K
    x = np.arange(p.w * K)[None, :]/K
    y = np.clip(y+np.sin(x*.09)*2.,0,p.h)
    for i in range(3):
        p.rgb[:,:,i] = np.interp(y,[0,104,176],[top[i],middle[i],base[i]])/255.
    p.a[:]=1
    p.shade(np.exp(-np.abs(x-40.)*.39)*np.ones_like(p.a),.86)
    return p.out(tooth=.043)


def blossom():
    p=Pic(22,22,76)
    for j in range(5):
        pts=[(10,11),(6.8,5.3),(7.3,2.4),(9,1.6),(10.9,3),(12,1.5),(14.4,3),(14.6,5.6),(11,11)]
        p.sheet(p.area(turn(pts, j*72+15,11,11)), (255,186+j*6,194+j*5),.65,.07,(.3,.8,.4,.16))
    p.sheet(p.area(ring(11,11,2.65,n=9)),(232,139,65),.48,.09)
    return p


def maple():
    p=Pic(26,28,41)
    leaf=[(14,1),(16,8),(19,5),(18,13),(24,10),(22,15),(25,16),(17,20),(18,22),
          (12,21),(6,22),(7,19),(1,14),(5,13),(4,9),(10,12),(8,6),(12,8)]
    p.sheet(p.area(leaf),(208,85,44),.7,.12)
    p.over(p.area(leaf)*p.area([(14,0),(26,0),(26,25),(11,25)]),(247,160,53),.84)
    p.over(p.lines([(14,5),(11,26)],[(5,14),(12,19),(21,14)],width=.85),(147,64,41))
    return p


def kite():
    p=Pic(43,59,17)
    p.over(p.lines([(13,36),(13,42),(20,48),(20,52),(14,57)],width=1),(255,245,210))
    for x,y in [(13,42),(20,50)]:
        p.sheet(p.area([(x-3,y-3),(x+3,y),(x+2,y+3),(x-3,y)]),(229,95,56),.4,.11)
    left,top,right,low,c=(3,12),(30,1.7),(40,25),(13,38),(23,19)
    for a,b,col in [(left,top,(249,210,91)),(top,right,(219,72,53)),(right,low,(245,151,48)),(low,left,(35,127,157))]:
        p.sheet(p.area([a,b,c]),col,.5,.13)
    p.over(p.lines([top,low],[left,right],width=.8),(255,245,220))
    return p


def saturn():
    p=Pic(50,38,34)
    m=p.area(scissors(ring(25,18,14.3),1,.2,6))
    p.sheet(m,(249,194,106),.9,.12)
    for y,w,col in [(10,3,(235,144,94)),(15,2,(255,240,177)),(23,4,(229,119,101)),(28,1.5,(255,235,154))]:
        p.over(p.lines([(8,y+4),(42,y-4)],width=w)*m,col)
    pts=turn(ring(25,19,24,5,n=48),-13,25,19)
    p.over(p.lines(pts,width=3)*np.maximum(1-m,p.area([(0,26),(50,14),(50,38),(0,38)])),(250,233,195))
    return p
