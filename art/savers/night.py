# SPDX-License-Identifier: MIT
"""Points of light, the moon, hills far away and the roofs of a town at night."""
from paint import *


def dot(w, core, halo):
    return soft(w, w, lambda x, y: np.exp(-((x * x + y * y) / core ** 2)) + halo * np.exp(-((x * x + y * y) / .30)) * (1 - np.hypot(x, y)))


def moon():
    """Full, a little cool, with its seas. The app cuts the phase out of it."""
    w = 26
    f = Field(w, w, -w / 2, -w / 2)
    r = np.hypot(f.x, f.y)
    d = r - 12
    v = .93 - .10 * np.clip(r / 12, 0, 1) ** 3 + noise(f.x.shape, 1.2, 3) * .012
    for x, y, rx, ry, a in ((-4.5, -3.8, 3.8, 3.2, .17), (.8, -4.6, 2.4, 2.0, .15), (3.6, -1.6, 2.9, 2.4, .17), (7.2, -3.6, 1.5, 1.9, .16),
                            (-6.4, 1.5, 3.0, 4.6, .15), (-1.8, 3.8, 2.6, 2.0, .11), (5.6, 2.0, 2.0, 1.8, .12)):
        v -= a * np.exp(-np.maximum(((f.x - x) / rx) ** 2 + ((f.y - y) / ry) ** 2, .35) + .35)
    v += .10 * np.exp(-((f.x + 1.5) ** 2 + (f.y - 8.6) ** 2) / .9)
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(d))
    return l.done()


W, SKY = 416, 74


def line(xs, seed, parts):
    """Height of a ridge: a sum of waves, no two alike."""
    g = np.random.default_rng(seed)
    return sum(a * np.sin(xs / w * 2 * np.pi + g.uniform(0, 6)) for w, a in parts)


def ridge():
    """Far hills, higher at the sides: there the horizon of the wide view bends up."""
    f = Field(W, SKY)
    x = f.x[0]
    side = np.abs(x - 200) / 208
    top = 50 - 40 * side ** 2.0 + line(x, 5, ((150, 4.0), (71, 2.6), (33, 1.2), (13, .5)))
    m = np.clip((f.y - top) * 1.1 + .5, 0, 1)
    v = 1.0 - .30 * np.clip((f.y - top) / 26, 0, 1)                                       # haze lies in the valley
    trees = gaussian_filter(np.random.default_rng(4).standard_normal(W * K), 2.2)
    m = np.maximum(m, np.clip((f.y - top + 1.2 + trees / trees.std() * .8)[..., :] * 1.1, 0, 1) * (side > .35))
    l = Layer(f)
    l.put(np.repeat(v[..., None], 3, 2), m)
    return l.done()


# where a window can be lit: x, y in the picture ROOFS
WINDOWS = []


def roofs():
    """Houses of a small town, seen from a window under the roof. What faces the moon has a thin light edge."""
    w, h = W, 78
    f = Field(w, h)
    l = Layer(f)
    g = np.random.default_rng(21)
    edge = lambda d, a: np.clip(1 - np.abs(d + .6) / .7, 0, 1) * a

    def body(d, v, light=.20):
        gy, gx = np.gradient(gaussian_filter(d, 1.2), 1 / K)
        n = np.maximum(np.hypot(gx, gy), 1e-3)
        up = np.clip(-(gy * .85 + gx * .35) / n, 0, 1)
        l.put(np.repeat((v + edge(d, light) * up)[..., None], 3, 2), inside(d))

    def house(x, base, wide, tall, roof, kind, v):
        y = base - tall
        wall = f.box(x, y, x + wide, h + 4)
        if kind == 'gable':
            top = f.shape([(x - 3, y + .5), (x + wide / 2, y - roof), (x + wide + 3, y + .5), (x + wide + 3, y + 2.2), (x - 3, y + 2.2)])
        elif kind == 'long':
            top = f.shape([(x - 3, y + .5), (x + 5, y - roof), (x + wide - 5, y - roof), (x + wide + 3, y + .5), (x + wide + 3, y + 2.2), (x - 3, y + 2.2)])
        else:
            top = f.box(x - 1.5, y - 2.5, x + wide + 1.5, y + 1.5)
        body(wall, v)
        body(top, v * .84, .34)
        if kind == 'long':                                                                # rows of tiles
            for k in range(2, int(roof), 2):
                l.mul(1.12, inside(np.abs(f.y - y + k) - .25) * inside(top + .8))
        return y

    def windows(x, y, nx, ny, dx=7, dy=8, ww=3, wh=4):
        for j in range(ny):
            for i in range(nx):
                a, b = round(x + i * dx), round(y + j * dy)
                if b + wh > h - 1:
                    continue
                l.mul(.62, inside(f.box(a, b, a + ww, b + wh)))
                WINDOWS.append((a, b))

    l.put((.30, .30, .30), np.clip((f.y - 53 - line(f.x[0], 9, ((90, 2.5), (37, 1.5)))) * 1.1 + .5, 0, 1))      # gardens and walls between them
    # second row: farther, a little lighter
    for x, base, wide, tall, roof, kind in ((-6, 60, 44, 22, 9, 'gable'), (44, 66, 34, 16, 8, 'long'), (86, 70, 22, 26, 0, 'flat'), (112, 72, 46, 13, 8, 'gable'),
                                            (170, 74, 40, 12, 7, 'long'), (222, 74, 26, 22, 0, 'flat'), (254, 72, 44, 14, 9, 'gable'), (306, 66, 40, 18, 8, 'long'),
                                            (352, 62, 26, 28, 0, 'flat'), (384, 58, 40, 20, 10, 'gable')):
        y = house(x, base, wide, tall, roof, kind, .46)
        windows(x + 6, y + 6, max(1, int((wide - 8) // 9)), 3 if kind == 'flat' else 1, 9 if kind != 'flat' else 7, 7)
    # water tank on a flat roof, aerials, a pole with wires
    body(f.box(90, 37, 99, 44.5, 1.5), .42, .30)
    for a in (91, 98):
        body(f.line(a, 44, a, 46, .5), .40)
    for x, y0, y1 in ((366, 20, 36), (236, 36, 50), (24, 16, 32)):
        body(f.line(x, y0, x, y1, .45), .44, .2)
        for k in range(3):
            body(f.line(x - 4 + k * .8, y0 + 2 + k * 2.4, x + 4 - k * .8, y0 + 2 + k * 2.4, .32), .44, .2)
    # first row, nearly black
    for x, base, wide, tall, roof, kind in ((-12, 78, 58, 15, 13, 'long'), (58, 84, 52, 14, 14, 'gable'), (122, 86, 60, 13, 11, 'long'), (196, 88, 50, 13, 12, 'gable'),
                                            (258, 86, 62, 14, 11, 'long'), (330, 82, 40, 14, 12, 'gable'), (376, 78, 52, 14, 13, 'long')):
        y = house(x, base, wide, tall, roof, kind, .22)
        windows(x + 9, y + 5, max(1, int((wide - 14) // 13)), 1, 13, 8, 4, 5)
    # a pine beside the houses
    for k in range(6):
        body(f.shape([(187.5, 40 + k * 5), (194 + k * .5, 49 + k * 5.6), (181 - k * .5, 49 + k * 5.6)]) - .4, .20, .20)
    body(f.line(316, 30, 316, 80, .8), .20, .22)
    body(f.line(309, 34, 323, 34, .5), .20, .22)
    for a in (-1, 0, 1):
        x0, x1 = 316 + a * 6, 420
        sag = 34 + a * .3 + 9 * ((f.x - x0) / (x1 - x0)) * (1 - (f.x - x0) / (x1 - x0)) * 4 * .5 - (f.x - x0) * .05
        l.put((.18, .18, .18), inside(np.abs(f.y - sag) - .22) * (f.x > x0) * .8)
        sag = 34 + a * .3 + 26 * ((x0 - f.x) / 330) * (1 - (x0 - f.x) / 330) * 1.6 + (x0 - f.x) * .02
        l.put((.18, .18, .18), inside(np.abs(f.y - sag) - .22) * (f.x < x0) * .8)
    return l.done()


def sill():
    """The painted board of the window, seen from above, with its round edge at the window. No joint: letters stand on it."""
    w, h = 416, 28
    f = Field(w, h)
    grain = noise(f.x.shape, .8, 81, (30, 1)) * .022 + noise(f.x.shape, 3.0, 82, (26, 1)) * .024
    v = (.60 + .10 * f.y / h + grain)
    v += .30 * np.exp(-((f.y - 2.0) / .8) ** 2) - .26 * np.exp(-((f.y - 4.2) / .9) ** 2)
    v *= 1 - .8 * np.exp(-f.y / .7)
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), np.ones(v.shape))
    return l.done()


def streak():
    """A shooting star: head at the right."""
    return soft(64, 8, lambda x, y: np.exp(-(y / (.16 + .22 * (x + 1) / 2)) ** 2) * np.clip((x + 1) / 2, 0, 1) ** 2.2 * np.clip((1 - x) / .10, 0, 1))


def add(g):
    g.sprite('DOT_BIG', np.clip(dot(17, .20, .30), 0, 1), fmt='a8')
    g.sprite('DOT', np.clip(dot(9, .30, .16), 0, 1), fmt='a8')
    g.sprite('DOT_SMALL', np.clip(dot(5, .50, 0), 0, 1), fmt='a8')
    g.sprite('MOON', moon(), fmt='la8')
    g.sprite('RIDGE', ridge(), fmt='la8')
    g.sprite('ROOFS', roofs(), fmt='la8')
    g.sprite('SILL', sill(), fmt='l8')
    g.sprite('PANE', soft(9, 11, lambda x, y: np.clip(1.6 - np.hypot(x, y) * 1.6, 0, 1) ** 2), fmt='a8')
    g.sprite('STREAK', streak(), fmt='a8')


if __name__ == '__main__':
    import sys
    a = roofs()
    print(len(WINDOWS), WINDOWS)
    show(a, sys.argv[1], 3, (30, 36, 70))
