# SPDX-License-Identifier: MIT
"""The water clock: two glasses on a stand of wood, a brass spout between them. All of it seen from a little above, so every round
opening is an ellipse of the same shape. Glass is what it does to the light behind it: a bright and a dark line at its outline,
two reflections of the window, a thick bottom. Water is painted full; the app cuts it off at the level."""
import sys
from record import letters
from paint import *

TILT = .135                                                  # height of an ellipse to its width
WALL = 2.4
# half the width, and the height of the inside from 0 minutes to 90, rim above that, room around in the picture
UPPER = (38, 90, 10)
LOWER = (53.7, 45, 11)
PAD = 3


def grey(v):
    return np.repeat(np.clip(v, 0, 1)[..., None], 3, 2)


def field(g):
    half, high, rim = g
    w = 2 * (int(half + .99) + PAD)
    up = int(half * TILT + 1.99) + PAD - 1
    down = int(half * TILT + 1.99) + PAD + 2
    return Field(w, up + rim + high + down, -w // 2, -up - rim), up


def body(f, half, y0, y1):
    """Outline of a round thing that stands upright, from y0 to y1; both ends are ellipses."""
    ry = half * TILT
    return np.minimum(f.box(-half, y0, half, y1), np.minimum(f.oval(0, y0, half, ry), f.oval(0, y1, half, ry)))


def streak(f, x, wide, y0, y1, soft_):
    m = np.exp(-(np.abs(f.x - x) / wide) ** 4)
    return m * np.clip((f.y - y0) / soft_, 0, 1) * np.clip((y1 - f.y) / soft_, 0, 1)


def glass(g, scale):
    half, high, rim = g
    ry = half * TILT
    f, _ = field(g)
    out = body(f, half, -rim, high)
    white = (1., 1., 1.)
    back = Layer(f)
    back.put(white, inside(out) * .055)
    top = f.oval(0, -rim, half - .5, ry - .4)
    back.put(white, inside(np.abs(top) - .55) * np.where(f.y < -rim, .62, 0))
    back.put((.1, .12, .2), inside(np.abs(top + 1.5) - .5) * np.where(f.y < -rim, .30, 0))
    floor = f.oval(0, high, half - WALL, (half - WALL) * TILT)
    back.put(white, inside(np.abs(floor) - .5) * np.where(f.y < high, .22, 0))

    l = Layer(f)
    edge = np.clip(np.abs(f.x) / half, 0, 1)
    # thick at the sides, where one looks along the wall
    l.put((.06, .08, .15), inside(out) * np.clip((edge - .93) / .07, 0, 1) * .34)
    l.put(white, inside(np.abs(out + .7) - .45) * (.40 + .25 * (f.x < 0)) * np.clip((f.y + rim) / 3 + .4, 0, 1))
    l.put((.06, .08, .15), inside(np.abs(out + 2.0) - .45) * .30 * np.clip((f.y + rim) / 3, 0, 1))
    # the bottom: a lens
    low = np.clip((f.y - high + 1.0) / 3.0, 0, 1) * inside(out + 1.4)
    l.put(white, low * (.10 + .42 * np.exp(-((f.x - half * .42) / (half * .34)) ** 2)))
    l.put(white, inside(np.abs(f.oval(0, high + .4, half - 4, ry - .6)) - .55) * (f.y > high) * .55)
    # the window of the room, twice: on the near wall and on the far one
    s = streak(f, -half * .66, half * .085, -rim + 8, high - 7, 2.2)
    s *= 1 - .85 * np.exp(-((f.y - high * .36) / 1.3) ** 4)                # its crossbar
    l.put(white, s * .50)
    l.put(white, streak(f, -half * .47, half * .022, -rim + 11, high - 12, 3) * .26)
    l.put(white, streak(f, half * .80, half * .040, -rim + 7, high - 5, 5) * .30)
    near = f.oval(0, -rim, half - .5, ry - .4)
    l.put(white, inside(np.abs(near) - .65) * (f.y >= -rim) * (.66 + .30 * np.exp(-((f.x + half * .6) / 9) ** 2)))
    l.put((.08, .1, .18), inside(np.abs(near + 1.5) - .5) * (f.y >= -rim) * .22)
    if scale:                                                # white enamel, five minutes a line
        m = np.zeros(f.x.shape, np.float32)
        for t in range(0, 91, 5):
            # the lines follow the round of the glass
            bow = high - t + ry * np.sqrt(np.clip(1 - (f.x / half) ** 2, 0, 1)) * .55
            long = 15 if t % 30 == 0 else 10 if t % 15 == 0 else 6
            m = np.maximum(m, inside(np.abs(f.y - bow) - .42) * inside(np.abs(f.x - 3 - long / 2) - long / 2))
        for t in (30, 60, 90):
            a = letters(str(t))
            x0, y0 = 20 - f.x[0, 0] + .5 / K, high - t + ry * .5 - 6 - f.y[0, 0] + .5 / K
            r, c = int(round(y0)) * K, int(round(x0)) * K
            a = np.repeat(np.repeat(a, K, 0), K, 1)
            m[r:r + a.shape[0], c:c + a.shape[1]] = np.maximum(m[r:r + a.shape[0], c:c + a.shape[1]], a)
        l.put((.96, .96, .92), m * .92)
    return back.done(), l.done()


def water(g):
    """All of it from the level of 90 minutes down."""
    half, high, rim = g
    f, up = field(g)
    inner = half - WALL
    d = body(f, inner, 0, high - 1.0)
    x = f.x / inner
    # a round body of water is a lens: the light from the upper left goes slanting through it and gathers at the lower right
    up_ = np.clip((high - f.y) / 45, 0, 2)                   # measured from the floor, so both glasses look alike
    band = .52 - .30 * up_
    wide = .16 + .16 * up_
    v = .70 + .07 * x - .30 * np.abs(x) ** 6
    v += .30 * np.exp(-((x - band) / wide) ** 2) * (1 - .35 * np.clip(up_, 0, 1))
    v += .14 * np.exp(-((x - .86) / .045) ** 2) + .10 * np.exp(-((x + .88) / .05) ** 2)
    v -= .07 * np.exp(-((x - band - wide * 1.7) / .16) ** 2)
    v += .014 * noise(f.x.shape, 6, 31, (3, 1))
    a = .60 + .22 * np.abs(x) ** 4 + .06 * np.exp(-((x - band) / wide) ** 2)
    # a glow on the floor of the glass
    glow = np.exp(-((x - .46) / .34) ** 2 - ((f.y - high) / 4.5) ** 2)
    v, a = v + .30 * glow, a + .16 * glow
    l = Layer(f)
    l.put(grey(v), inside(d) * np.clip(a, 0, 1) * (f.y >= 0))
    n = up + rim
    return l.done()[n:]


def surface(g):
    half, _, _ = g
    r = half - WALL
    ry = r * TILT
    w, h = 2 * int(r + 1.99), 2 * int(ry + 1.99)
    f = Field(w, h, -w / 2, -h / 2)
    d = f.oval(0, 0, r, ry)
    x = f.x / r
    v = .80 + .10 * x + .24 * np.exp(-((x + .52) / .20) ** 2 - ((f.y + ry * .22) / (ry * .42)) ** 2)
    v -= .10 * np.clip(f.y / ry, 0, 1)                       # under the near wall one looks deeper into it
    l = Layer(f)
    l.put(grey(v), inside(d) * .66)
    l.put((1, 1, 1), inside(np.abs(d + .5) - .45) * np.where(f.y > 0, .80, .34))
    l.put((.1, .13, .2), inside(np.abs(d + 1.5) - .45) * np.where(f.y > 0, .22, .10))
    return l.done()


def board(wide, deep, thick, seed):
    """A board of the stand from a little above: its top, its front edge. Takes the colour of the wood."""
    f = Field(wide + 4, deep + thick + 4, -2, -1)
    l = Layer(f)
    grain = noise(f.x.shape, .9, seed, (16, 1)) * .035 + noise(f.x.shape, 3.5, seed + 1, (12, 1)) * .03
    slant = 5 * (1 - np.clip(f.y / deep, 0, 1))
    top = np.maximum(f.box(0, 0, wide, deep + 2, 2), np.maximum(slant - f.x, f.x - wide + slant))
    front = f.box(0, deep - .6, wide, deep + thick, 2.2)
    l.put(grey(.80 + grain - .10 * f.x / wide), inside(top))
    n = normals(front, 1.6)
    l.put(grey(lit(n, .36, .42, .10) * .74 + grain), inside(front))
    l.add((.16, .16, .16), inside(np.abs(f.y - deep + .1) - .45) * inside(front + .8))
    return l.done()


def rod():
    f = Field(8, 16, -4, 0)
    l = Layer(f)
    x = np.clip(f.x / 2.6, -1, 1)
    v = .30 + .42 * np.exp(-((x + .35) / .34) ** 2) + .20 * np.exp(-((x - .75) / .16) ** 2)
    l.put(grey(v), inside(np.abs(f.x) - 2.6))
    return l.done()


def nut():
    """The round head on the end of a rod."""
    f = Field(16, 13, -8, -6)
    l = Layer(f)
    d = np.minimum(f.box(-5.8, 0, 5.8, 5, 1.6), f.oval(0, 0, 5.0, 4.6))
    l.put(grey(lit(normals(d, 3.4), .30, .56, .6, 16) * .86), inside(d))
    return l.done()


def spout():
    """Funnel, tap and tip, hanging from the board. The lever is a picture of its own."""
    f = Field(28, 26, -14, 0)
    l = Layer(f)
    cone = f.shape([(-8.5, 0), (8.5, 0), (3.6, 8), (-3.6, 8)]) - .6
    tap = f.box(-5.4, 7, 5.4, 15, 2.4)
    tip = f.shape([(-2.8, 14), (2.8, 14), (1.5, 22), (-1.5, 22)]) - .4
    round_ = lambda d, r, k: grey(lit(normals(d, r) * np.array([1, .45, 1]), .26, .60, .60, 14) * k)
    for d, r, k in ((cone, 5, .82), (tip, 2.4, .86), (tap, 3.4, .92)):
        l.shadow(d, .3, 1.0, .7, .5)
        l.put(np.clip(round_(d, r, k), 0, 1), inside(d))
    l.mul(.5, inside(np.abs(f.y - 1.6) - .4) * inside(cone))
    return l.done()


def lever():
    f = Field(20, 9, -4.5, -4.5)
    l = Layer(f)
    arm = np.minimum(f.line(0, 0, 12, 0, 1.7), f.disc(12.4, 0, 2.5))
    hub = f.disc(0, 0, 3.4)
    for d, r in ((arm, 1.8), (hub, 2.8)):
        l.put(grey(np.clip(lit(normals(d, r), .30, .62, .7, 14) * .92, 0, 1)), inside(d))
    return l.done()


def drop():
    """Hanging and falling: the light is gathered at its lower right."""
    f = Field(10, 14, -5, -8)
    r = 3.4
    d = np.minimum(f.disc(0, 1.0, r), f.shape([(0, -6.6), (2.7, -.9), (-2.7, -.9)]) - .25)
    l = Layer(f)
    v = .60 + .40 * np.exp(-(((f.x - 1.2) / 1.7) ** 2 + ((f.y - 2.4) / 1.8) ** 2))
    l.put(grey(v), inside(d) * .86)
    l.put((.08, .10, .18), inside(np.abs(d + .4) - .35) * .34)
    l.put((1, 1, 1), inside(f.disc(-1.2, -.3, .75)) * .95)
    return l.done()


def ring():
    w, h = 64, 12
    f = Field(w, h, -w / 2, -h / 2)
    d = f.oval(0, 0, 29, 29 * TILT)
    a = np.exp(-(d / .9) ** 2) * (.55 + .45 * (f.y > 0)) + .35 * np.exp(-((d + 4.2) / 1.1) ** 2)
    return np.clip(a, 0, 1).reshape(h, K, w, K).mean((1, 3))


def light():
    """What the water makes of the lamp on the table: a bright bow with two horns, softer beyond."""
    w, h = 128, 40
    f = Field(w, h)
    a = np.zeros(f.x.shape, np.float32)
    # rays through a round glass meet in a bow (the caustic of a circle), drawn out to the right
    for t in np.linspace(-1.25, 1.25, 260):
        x = 18 + 46 * (1.5 * np.cos(t) - .5 * np.cos(3 * t)) * .92
        y = 20 + 15 * (1.5 * np.sin(t) - .5 * np.sin(3 * t))
        a += np.exp(-(((f.x - x) / 1.6) ** 2 + ((f.y - y) / .8) ** 2)) * np.cos(t) ** .6
    a = np.clip(a / a.max() * 1.7, 0, 1)
    soft_ = np.exp(-(((f.x - 52) / 34) ** 2 + ((f.y - 20) / 9) ** 2))
    a = .62 * a + .46 * soft_
    a = gaussian_filter(a, K * .5) * np.clip((w - f.x) / 20, 0, 1) * np.clip(f.x / 8, 0, 1)
    return np.clip(a, 0, 1).reshape(h, K, w, K).mean((1, 3))


def add(g):
    for n, v in (('UPPER', UPPER), ('LOWER', LOWER)):
        back, front = glass(v, n == 'UPPER')
        g.sprite(n + '_BACK', back, fmt='la4')
        g.sprite(n + '_FRONT', front, fmt='la8')
        g.sprite(n + '_WATER', water(v), fmt='la8')
        g.sprite(n + '_TOP', surface(v), fmt='la8')
    g.sprite('SHELF', board(156, 9, 9, 41), fmt='la8')
    g.sprite('FOOT', board(172, 14, 10, 51), fmt='la8')
    g.sprite('ROD', rod(), fmt='la8')
    g.sprite('NUT', nut(), fmt='la8')
    g.sprite('SPOUT', spout(), fmt='la8')
    g.sprite('LEVER', lever(), fmt='la8')
    g.sprite('WATERDROP', drop(), fmt='la8')
    g.sprite('RIPPLE', ring(), fmt='a8')
    g.sprite('THROUGH', light(), fmt='a8')


if __name__ == '__main__':
    parts = []
    for v, n in ((UPPER, 1), (LOWER, 0)):
        b, fr = glass(v, n)
        parts += [b, water(v), surface(v), fr]
    parts += [board(156, 9, 9, 41), board(172, 14, 10, 51), rod(), nut(), spout(), lever(), drop()]
    parts += [np.concatenate([np.ones(a.shape + (3,)), a[..., None]], 2) for a in (ring(), light())]
    out = np.zeros((270, 560, 4), np.float32)
    x = y = 4
    tall = 0
    for a in parts:
        if x + a.shape[1] > 556:
            x, y, tall = 4, y + tall + 4, 0
        out[y:y + a.shape[0], x:x + a.shape[1]] = a
        x, tall = x + a.shape[1] + 6, max(tall, a.shape[0])
        print(a.shape)
    show(out, sys.argv[1], 3, (92, 66, 54))
