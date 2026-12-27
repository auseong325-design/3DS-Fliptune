# SPDX-License-Identifier: MIT
"""The cassette recorder, seen from above: plate with well, loudspeaker and slots, spindle, keys, signs. The cassette itself is
the model of the drawer. Measures as in scene/saver/tape.rs."""
from paint import *

W, H = 416, 240
OFF = -8                                                     # the picture begins so far left of the screen
WELL = (44, 6, 348, 208)
KEYS = [(357, 12 + 48 * i, 393, 54 + 48 * i) for i in range(4)]
STRIP = (283, 213, 392, 234)
COUNT = (226, 213, 273, 234)


def grey(v):
    return np.repeat(np.clip(v, 0, 1)[..., None], 3, 2)


def sunk(l, f, d, deep, floor, seed):
    """A hole with walls: the wall towards the lamp is dark, the opposite one catches light."""
    n = normals(-d, 2.4)
    edge = inside(np.abs(d + .6) - 1.5)
    up = np.clip(-(np.gradient(gaussian_filter(d, K * .4), axis=0) + .6 * np.gradient(gaussian_filter(d, K * .4), axis=1)) * K, -1, 1)
    l.put(floor, inside(d))
    # shadow that the rim throws on the floor
    lies = 1 - np.roll(inside(d), (round(deep * 1.25 * K), round(deep * .8 * K)), (0, 1))
    l.mul(.30, gaussian_filter(lies, deep * .35 * K) * inside(d))
    l.mul(.42, edge * np.clip(up, 0, 1))
    l.add((.26, .26, .26), edge * np.clip(-up, 0, 1) * inside(d - .8))


def plate():
    f = Field(W, H, OFF, 0)
    l = Layer(f)
    # moulded plastic: a fine even grain, a little uneven over the whole
    v = .800 + .012 * noise(f.x.shape, .8, 3) + .010 * noise(f.x.shape, 40, 4)
    l.put(grey(v), np.ones(v.shape))
    # a groove all around, where the lid would close
    for d in (f.box(3, -6, 397, 246, 9),):
        l.mul(.55, inside(np.abs(d) - .6))
        l.add((.13, .13, .13), inside(np.abs(d + 1.4) - .5))
    # the raised frame around the well
    frame = f.box(WELL[0] - 5, WELL[1] - 5, WELL[2] + 5, WELL[3] + 3.6, 10)
    l.shadow(frame, .8, 1.4, 1.6, .55)
    n = normals(frame, 2.6)
    l.put(grey(lit(n, .30, .56, .22, 20) * .82 + .010 * noise(f.x.shape, .8, 5)), inside(frame))
    well = f.box(*WELL, 6)
    floor = .200 + .012 * noise(f.x.shape, .8, 6)
    sunk(l, f, well, 4.2, grey(floor), 7)
    # on the floor: ribs that carry the shell, bars that hold it at its corners
    for y in (30, 46, 176, 190):
        l.add((.045, .045, .045), inside(f.line(60, y, 332, y, .7)) * inside(well + 6))
        l.mul(.6, inside(f.line(60, y + 1.4, 332, y + 1.4, .5)) * inside(well + 6))
    for x in (134.4, 257.6):                                 # collars round the spindles
        d = f.disc(x, 98.6, 15)
        l.put(grey(lit(normals(d, 2.2), .12, .26, .2) * .8), inside(d))
        l.mul(.5, inside(np.abs(d + 4) - .5))
    # loudspeaker: holes in rows, half a step apart
    g = 6.4
    row = np.floor(f.y / (g * .866) + .5)
    cx = (np.floor(f.x / g - .5 * (row % 2) + .5) + .5 * (row % 2)) * g
    cy = row * g * .866
    holes = np.hypot(f.x - cx, f.y - cy) - 1.75
    field = (np.abs(cx - 21.0) < 13.0) & (np.abs(cy - 107) < 92)
    m = inside(holes) * field
    l.add((.10, .10, .10), inside(np.hypot(f.x - cx - .35, f.y - cy - .55) - 2.0) * field)
    l.put((.055, .055, .06), m)
    # slots for the keys
    for x0, y0, x1, y1 in KEYS:
        sunk(l, f, f.box(x0 - 1.6, y0 - 1.6, x1 + 1.6, y1 + 1.6, 4), 1.5, (.06, .06, .06), 8)
    # window of the clock and of the counter
    for r in (STRIP, COUNT):
        rim = f.box(r[0] - 2, r[1] - 2, r[2] + 2, r[3] + 2, 3.4)
        l.shadow(rim, .5, .9, .9, .45)
        l.put(grey(lit(normals(rim, 1.6), .16, .30, .3) * .8), inside(rim))
        sunk(l, f, f.box(*r, 2), 1.4, (.05, .05, .055), 9)
    return l.done()


def glass():
    """The clock's window: a grey-green display, a little shade of the rim, a touch of light."""
    w, h = STRIP[2] - STRIP[0], STRIP[3] - STRIP[1]
    f = Field(w, h)
    l = Layer(f)
    d = f.box(0, 0, w, h, 2)
    v = .92 + .010 * noise(f.x.shape, .7, 12)
    l.put(grey(v), inside(d))
    edge = np.clip(1 - (f.y / 4.0), 0, 1) * .42 + np.clip(1 - f.x / 3.5, 0, 1) * .30
    l.mul(1 - np.clip(edge, 0, .6), inside(d))
    l.add((.05, .05, .05), inside(f.shape([(62, 0), (84, 0), (66, h), (44, h)])))
    return l.done()


def spindle():
    """What turns the hub: a round shaft with three wings. Turned by the app."""
    f = Field(30, 30, -15, -15)
    l = Layer(f)
    d = f.disc(0, 0, 6.4)
    for i in range(3):
        a = i * 2 * np.pi / 3 + .3
        d = np.minimum(d, f.line(0, 0, 10.6 * np.cos(a), 10.6 * np.sin(a), 1.5))
    l.put((0, 0, 0), np.clip(gaussian_filter(inside(d), 1.2 * K), 0, 1) * .8)
    l.put(grey(lit(normals(d, 1.8), .42, .50, .4) * .86), inside(d))
    c = f.disc(0, 0, 4.0)
    l.put(grey(lit(normals(c, 3.4), .38, .5, .8, 14)), inside(c))
    return l.done()


def key(down):
    """Broad plastic key. Pressed it lies deeper: narrower rim of light, the shade of the slot falls on it."""
    f = Field(40, 46, -2, -2)
    l = Layer(f)
    d = f.box(0, 0, 36, 42, 3)
    if down:
        d = f.box(.8, 1.0, 35.2, 41.2, 3)
    n = normals(d, 2.0 if down else 3.4)
    hollow = np.exp(-((f.x - 18) / 13) ** 2 - ((f.y - 21) / 15) ** 2)
    v = lit(n, .40, .56, .30, 22) * .86 - .055 * hollow + .010 * noise(f.x.shape, .8, 21)
    if down:
        v *= .96 - .40 * np.clip(1 - (f.y - 1) / 5.0, 0, 1) - .22 * np.clip(1 - (f.x - .8) / 4.0, 0, 1)
    l.put(grey(v), inside(d))
    return l.done()


def signs():
    """Back, play, forward, stop, 15 points each side, drawn by hand point by point."""
    tri = lambda f, x, w, h, way: f.shape([(x, 7.5 - h), (x + w * way, 7.5), (x, 7.5 + h)])
    f = Field(15, 15)
    back = np.minimum(tri(f, 7.4, 5.6, 4.4, -1), tri(f, 13.2, 5.6, 4.4, -1))
    play = tri(f, 4.2, 8.0, 5.2, 1)
    on = np.minimum(tri(f, 1.8, 5.6, 4.4, 1), tri(f, 7.6, 5.6, 4.4, 1))
    stop = f.box(3.5, 3.5, 11.5, 11.5)
    out = []
    for d in (play, stop, back, on):
        l = Layer(f)
        l.put((1, 1, 1), inside(d))
        out.append(l.done())
    return out


def wheel():
    """One wheel of the counter: black, rounded away above and below. Lies over the figures."""
    y = (np.arange(18) + .5) / 9 - 1
    a = np.clip(np.abs(y) ** 3.0 * .88, 0, 1)
    return np.repeat(a[:, None], 8, 1).astype(np.float32)


def add(g):
    g.sprite('RECORDER', plate(), fmt='l8')
    g.sprite('LCD', glass(), fmt='la8')
    g.sprite('SPINDLE', spindle(), fmt='la8')
    g.sprite('KEY_UP', key(False), fmt='la8')
    g.sprite('KEY_DOWN', key(True), fmt='la8')
    for n, s in zip(('PLAY', 'STOP', 'BACK', 'ON'), signs()):
        g.sprite('KEY_' + n, s[..., 3], fmt='a8')
    g.sprite('WHEEL', wheel(), fmt='a8')


if __name__ == '__main__':
    import sys
    a = plate()
    show(a, sys.argv[1], 2)
