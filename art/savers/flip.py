# SPDX-License-Identifier: MIT
"""The clock with falling leaves. A radio-corner clock of the seventies: a fat shell of plastic, a black window, two drums of leaves."""
import numpy as np
import figures
from paint import *

W, H = 316, 176                                              # shell with its feet and the wheel at the right side
SHELL = (2, 2, 306, 168)
WINDOW = (22, 17, 286, 131)
LEAF = (122, 52)                                             # one half
LIP = (22, 141, 286, 159)


def shell():
    """White plastic, takes the colour of the theme; the light on it is a picture of its own."""
    f = Field(W, H)
    body, win = f.box(*SHELL, 24), f.box(*WINDOW, 9)
    l = Layer(f)
    # wheel for setting the time, behind the right edge
    wheel = f.box(303, 58, 312.5, 92, 3)
    n = normals(wheel, 4)
    ridges = .5 + .5 * np.cos((f.y - 58) * np.pi / 1.7)
    l.put(np.full(3, .17), inside(wheel)).mul(lit(n, .5, .6) * (.55 + .8 * ridges))
    for x in (44, 244):                                      # feet
        l.put(np.full(3, .10), inside(f.box(x, 158, x + 26, 173, 3)))
    grain = noise(f.x.shape, 5, 3, (3, 1)) * .010 + noise(f.x.shape, 26, 4) * .012
    n = normals(body, 14)
    v = lit(n, .40, .74) + grain
    v = v - .07 * np.clip((f.y - 90) / 80, 0, 1)             # the lower part turns away from the lamp
    l.put(np.repeat((.90 * v)[..., None], 3, 2), inside(body))
    l.mul(.80, inside(np.abs(body + .7) - .7) * .7)          # painted outline
    # a groove where front and back shell meet the bezel
    ring = np.abs(body + 10.5) - .5
    l.mul(.72, inside(ring) * .8)
    l.mul(1.10, np.roll(inside(ring), K, 0) * .5 * inside(-ring))
    # the rim of the window falls in
    rim = f.box(WINDOW[0] - 4, WINDOW[1] - 4, WINDOW[2] + 4, WINDOW[3] + 4, 12)
    n = normals(-win, 5)
    fall = lit(-n * np.array([1, 1, -1]), .30, .62)
    l.mul(fall, inside(rim) * inside(-win))
    l.mul(1.25, inside(np.abs(win - 4.4) - .5) * inside(-win) * np.clip((f.y - 60) / 70, 0, 1) * .6)
    room = window(f)                                         # black, so it hardly takes the colour of the shell
    m = inside(win)
    l.c, l.a = l.c * (1 - m[..., None]) + room.c * m[..., None], np.maximum(l.a, m[..., None])
    return l


def light():
    """What shines on the shell: along the upper edge and around the left corner."""
    f = Field(W, H)
    body, win = f.box(*SHELL, 24), f.box(*WINDOW, 9)
    n = normals(body, 14)
    h = norm(LIGHT + np.array([0, 0, 1]))
    m = np.clip(n @ h, 0, 1) ** 38 * .75
    m = m * (1 + .10 * noise(f.x.shape, 9, 8, (4, 1))) * inside(body + 1.2) * inside(-win)
    return np.clip(m, 0, 1).reshape(H, K, W, K).mean((1, 3))[:40]


def window(f):
    """The black room behind the leaves, with the axle, its bearings and the edges of the waiting leaves."""
    win = f.box(WINDOW[0] - 2, WINDOW[1] - 2, WINDOW[2] + 2, WINDOW[3] + 2, 10)
    l = Layer(f)
    l.put(hexa(0x121215), inside(win))
    l.put(hexa(0x1d1c20), inside(f.box(22, 69, 286, 79)))
    for x in (28, 158):
        x1 = x + LEAF[0]
        for i in range(4):                                   # leaves that wait above and lie below
            l.put(hexa(0x3a3a3a) * (1 - .17 * i), inside(f.box(x + 3 + i, 20.2 - .7 * i, x1 - 3 - i, 21.0 - .7 * i)))
            l.put(hexa(0x2c2c2c) * (1 - .15 * i), inside(f.box(x + 3 + i, 127.6 + .7 * i, x1 - 3 - i, 128.4 + .7 * i)))
    deep = gaussian_filter(1 - inside(f.box(WINDOW[0], WINDOW[1] + 3, WINDOW[2] + 8, WINDOW[3] + 8, 9)), 2.2 * K)
    l.mul(1 - np.clip(deep * 1.5, 0, .85))
    return l


def bearing():
    """Where the axle of a drum is held."""
    f = Field(6, 16)
    m = f.box(.8, 1, 5.2, 15, 1.4)
    l = Layer(f)
    l.put((0, 0, 0), np.clip(gaussian_filter(inside(m), .6 * K) * 1.3, 0, 1))
    return l.put(np.repeat((.62 * lit(normals(m, 2), .5, .7, .5))[..., None], 3, 2), inside(m)).done()


def leaf(lower):
    """Half a leaf, matt black, with the notch for its hinge."""
    w, h = LEAF
    f = Field(w, h)
    d = f.box(0, -9 if lower else 0, w, h if lower else h + 9, 6)
    for x in (0, w):
        d = np.maximum(d, -f.box(x - 3, -4 if lower else h - 4.5, x + 3, 4.5 if lower else h + 4, 1.5))
    v = np.full(f.x.shape, 1., np.float32)
    t = f.y / h
    v *= (1.22 - .34 * t) if lower else (.80 + .16 * t)      # the upper one leans back, the lower one faces the lamp
    v += noise(f.x.shape, 1.1, 11 + lower) * .012 + noise(f.x.shape, 14, 21 + lower, (3, 1)) * .02
    l = Layer(f)
    l.put(hexa(0x2c2c2c) * v[..., None], inside(d))
    l.mul(1.5, inside(np.abs(d + .5) - .5) * np.clip(1 - f.y / (6 if lower else 9), 0, 1) * .6)      # light on its upper edge
    if lower:
        l.mul(.45, inside(f.box(0, -2, w, .9)))
        l.mul(1.7, inside(f.box(3, 1, w - 3, 1.8)) * .55)
    else:
        l.mul(.4, inside(f.box(0, h - .9, w, h + 2)))
    return l


def tape():
    """Tape of a label maker: glossy plastic, cut with scissors, the letters pressed into it are white. Takes a colour."""
    w, h = 40, 18
    f = Field(w, h)
    cut = 1.2 + .5 * np.sin(f.y * 1.1) * np.sin(f.y * .37)
    d = np.maximum(f.box(1, 1, w - 1, h - 1, .8), np.maximum(cut - f.x, f.x - w + cut + .3))
    v = np.full(f.x.shape, .62, np.float32)
    v += .75 * np.exp(-((f.y - 2.8) / .8) ** 2) - .16 * np.clip((f.y - 11) / 6, 0, 1)
    l = Layer(f)
    l.put(np.repeat(v[..., None], 3, 2), inside(d))
    l.mul(.7, inside(np.abs(d + .4) - .4) * .8)
    l.mul(1.35, inside(np.abs(f.x - 5.5) - .45) * inside(d) * .30)
    return l


def day():
    """A small window with the date: two little leaves."""
    w, h = 74, 20
    f = Field(w, h)
    l = Layer(f)
    out = f.box(.5, .5, w - .5, h - .5, 4)
    l.put(hexa(0x0c0c0e), inside(out))
    for x0, x1 in ((3, 45), (47, 71)):
        d = f.box(x0, 3, x1, h - 3, 1.5)
        l.put(hexa(0x2c2c2c) * (1.08 - .02 * f.y)[..., None], inside(d))
        l.mul(1.4, inside(f.box(x0 + 1, 3, x1 - 1, 3.8)) * .6)
    return l


def add(g):
    a = shell().done()
    g.sprite('FLIP_LEFT', a[:, :248], fmt='la8')
    g.sprite('FLIP_RIGHT', a[:, 248:], fmt='la8')
    g.sprite('FLIP_LIGHT', light(), fmt='a4')
    g.sprite('LEAF_UP', leaf(False).done(), fmt='la8')
    g.sprite('LEAF_DOWN', leaf(True).done(), fmt='la8')
    g.nine('TAPE', tape().done(), (8, 6, 8, 6), fmt='la8')
    g.sprite('BEARING', bearing(), fmt='la8')
    g.sprite('DAY', day().done(), fmt='la8')
    for c in '0123456789':
        # The ivory print belongs to the leaves. Shade the two bevels in its alpha mask,
        # so the hinge continues through each numeral while the halves rotate apart.
        ink = figures.figure(c, 50, 84).copy()
        ink[:41] *= np.linspace(.94, 1., 41)[:, None]
        ink[41] *= .44
        ink[42] *= .80
        g.sprite('BIG_' + c, ink, fmt='a4')
