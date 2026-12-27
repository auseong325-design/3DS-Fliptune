# SPDX-License-Identifier: MIT
"""The upper screen: disc, card, bubbles."""
import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates
from brush import Canvas, rgb, step, noise

R = 88                                                              # radius of the disc on the screen
HOLE, HUB, DATA, EDGE = .15, .385, .43, .965                        # rings of the disc, 1 is its edge


def polar(c, cx, cy, r):
    return np.hypot(c.x - cx, c.y - cy) / r, np.arctan2(c.y - cy, c.x - cx)


def disc():
    """What turns: the silver with its rings, and in the mirror near the hub the marks a pressing plant leaves"""
    c = Canvas(256, 256)
    r, a = polar(c, 128, 128, 125)
    g = np.full(r.shape, .89, np.float32)
    k = np.random.default_rng(3)
    ring = gaussian_filter(k.standard_normal(2048), 5) * 3 + gaussian_filter(k.standard_normal(2048), 60) * 14
    g += np.interp(r, np.linspace(0, 1, 2048), ring) * .008
    g += step(.855, .862, r) * .04                                 # behind the last song
    for q in (.523, .611, .668, .742, .803):                        # gaps between songs
        g -= .035 * np.exp(-((r - q) / .0035) ** 2)
    g = np.where(r < DATA, .95 - .06 * np.exp(-((r - DATA) / .006) ** 2), g)
    # a bar code bent round the hub
    bars = np.repeat(k.random(90) > .45, 1)
    t = (a / (2 * np.pi)) % 1
    n = np.floor((t - .06) / .16 * 90).astype(int)
    inside = (n >= 0) & (n < 90) & (np.abs(r - .4085) < .0095)
    g = np.where(inside & bars[np.clip(n, 0, 89)], g - .13, g)
    c.paint(np.repeat(g[..., None], 3, 2), (r > HUB - .02).astype(np.float32))
    return c.done()


def hub():
    """Clear plastic in the middle: does not turn to the eye, the light on it stays where the light is"""
    s = int(np.ceil(R * (HUB + .02))) * 2 + 2
    c = Canvas(s, s, 8)
    m = s / 2
    r, a = polar(c, m, m, R)
    lit = .5 + .5 * np.cos(a - np.radians(-128))                    # from above left
    ball = lambda q: (r - q) * R
    body = c.cover(ball(HUB + .012)) * c.cover(-ball(HOLE))
    c.paint(c.fade(0xF2FBFF, 0xBFE0EE, 0, s), body, .50)
    c.paint(0x4E9DBC, body * np.exp(-((r - HUB) / .012) ** 2), .55)                      # foot of the silver
    c.paint(0xFFFFFF, body * np.exp(-((r - HUB + .028) / .012) ** 2) * (.35 + .65 * lit), .9)
    ring = np.exp(-((r - .272) / .03) ** 2)                                              # the raised ring
    c.paint(0x3F8FB0, np.exp(-((r - .272 - .03 * (1 - 2 * lit)) / .026) ** 2) * body, .40)
    c.paint(0xFFFFFF, ring * body * (.25 + .75 * step(.35, 1, lit)), .95)
    c.paint(0xFFFFFF, np.exp(-((r - .272) / .012) ** 2) * body * step(.6, .1, lit), .5)
    c.paint(0x2D7FA2, body * np.exp(-((r - HOLE) / .011) ** 2), .65)                     # wall of the hole
    c.paint(0xFFFFFF, body * np.exp(-((r - HOLE - .024) / .012) ** 2) * step(.3, 1, 1 - lit), .95)
    return c.done()


def rim():
    """Across the clear edge, inside to outside: 16 points for 6 of the screen"""
    y = (np.arange(16) + .5) / 16
    q = np.stack([np.interp(y, (0, .16, .30, .44, .62, .74, .86, 1), v) for v in
                  ((.60, .62, .74, .86, .98, 1, .95, .9), (.0, .62, .80, .46, .85, .95, .30, 0))], -1)
    q = np.repeat(q[:, None], 8, 1)
    return np.concatenate([np.repeat(q[..., :1], 3, 2), q[..., 1:]], 2)


def spectrum():
    """The rainbow: half a turn from left to right (the other half is the same), hub above, edge below"""
    w, h, k = 256, 32, 4
    y, x = np.mgrid[:h * k, :w * k].astype(np.float32)
    x, y = (x + .5) / (w * k), (y + .5) / (h * k)
    hue = [(0, 0x8C7BE8), (.16, 0x6FA4F4), (.32, 0x5FD8EE), (.46, 0x6BE88A), (.6, 0xC6F062), (.72, 0xFFD65A), (.86, 0xFF9A66), (1, 0xF77FA8)]
    rgbs, alpha = np.zeros(x.shape + (3,), np.float32), np.zeros(x.shape, np.float32)
    ramp = Canvas(1, 1, 1).ramp
    for at, wide, turn, a in ((.27, .105, 1, .92), (.42, .045, 1, .42), (.76, .075, -1, .80), (.90, .035, 1, .30)):
        t = ((x - at + .5) % 1 - .5) / wide + (y - .5) * .30 * turn                       # leans a little, as a disc is a spiral
        c = ramp(hue, np.clip(.5 + t * .5 * turn, 0, 1))
        m = np.exp(-np.abs(t) ** 2.6 * 1.7) * a * (.72 + .28 * np.sin(y * 3.1))
        rgbs = rgbs * (1 - m[..., None]) + c * m[..., None]
        alpha = alpha + m - alpha * m
    c = np.concatenate([rgbs / np.maximum(alpha, 1e-5)[..., None], alpha[..., None]], 2)
    return np.clip(c.reshape(h, k, w, k, 4).mean((1, 3)), 0, 1)


def bubble(d):
    """Thin walls, bright where they are seen from the side; the window above in it, and once more, small, below"""
    c = Canvas(d + 2, d + 2, 8)
    m, r = d / 2 + 1, d / 2
    q, a = polar(c, m, m, r)
    body = c.cover((q - 1) * r)
    wall = np.clip(q, 0, 1) ** max(4, r * .55)
    top = .5 + .5 * np.cos(a - np.radians(-122))
    c.paint(0xE8FBFF, body, .07)
    film = c.ramp([(0, 0xFFD9F0), (.3, 0xFFFFFF), (.55, 0xC9F6FF), (.8, 0xFFF6C8), (1, 0xFFFFFF)], (a / np.pi * .5 + .5 + q) % 1)
    c.paint(film, body * wall * (.55 + .45 * np.abs(top * 2 - 1)), .95)
    c.paint(0x0C6C98, body * np.exp(-((q - .80) / .09) ** 2) * step(.25, .9, 1 - top), .16)
    hx, hy = m - .34 * r, m - .40 * r
    spot = ((c.x - hx) * .80 + (c.y - hy) * -.60) / (.27 * r), ((c.x - hx) * .60 + (c.y - hy) * .80 - .10 * r * np.square(((c.x - hx) * .80 - (c.y - hy) * .60) / (.27 * r))) / (.155 * r)
    c.paint(0xFFFFFF, np.clip((1 - np.hypot(*spot)) * r * .8 + .3, 0, 1), .96)
    low = np.exp(-(((q - .74) / .10) ** 2)) * step(.90, .985, .5 + .5 * np.cos(a - np.radians(48)))
    c.paint(0xFFFFFF, low, .75)
    return c.done()


def card():
    """A plate of clear plastic, thicker than glass, 184 x 124, with 8 points around it for its shadow"""
    c = Canvas(200, 142)
    d = c.box(8, 8, 192, 132, 13)
    c.shadow(d, 7, .34, 0x064A72, 1, 4)
    c.cut(1 - c.cover(d) * .75)
    c.paint(c.fade((.985, 1, 1), (.80, .945, .985), 8, 132), c.cover(d), .86)
    # the light that has gone through the plate and collects at its foot
    c.paint(0xFFFFFF, c.cover(d + 2) * step(104, 132, c.y + 5 * np.sin(c.x * .021 + .8)), .38)
    # a broad reflection of the sky, its edge drawn by a hand
    y = 46 + 9 * np.sin((c.x - 30) * .017) - (c.x - 100) * .055
    c.paint(0xFFFFFF, c.cover(d + 4.5) * c.cover((c.y - y) * .5) * (.25 + .75 * step(8, 50, c.y)), .34)
    c.rim(d, 4.2, .30, 0xFFFFFF)
    c.paint(0x5FB6D6, np.exp(-((d + 4.4) / .55) ** 2) * step(20, 132, c.y + c.x * .2), .42)     # inner edge of the bevel
    c.paint(0xFFFFFF, np.exp(-((d + 5.3) / .6) ** 2) * step(90, 0, c.y + c.x * .15), .8)
    c.rim(d, 1.25, .97, 0xFFFFFF)
    c.paint(0x2E88B0, np.exp(-((d - .25) / .5) ** 2) * step(40, 132, c.y), .35)
    return c.done()


def crest():
    """Across a small wave seen from above: its back catches the light, its front lies in the shade. 8 wide, all the same"""
    c = Canvas(8, 11, 8)
    c.paint(0x0A5078, np.exp(-np.square((c.y - 6.9) / 1.5)), .55)
    c.paint(0xD8FAFF, np.exp(-np.square((c.y - 4.2) / 1.7)), .5)
    c.paint(0xFFFFFF, np.exp(-np.square((c.y - 4.7) / .85)), 1)
    return c.done()


def bead_of_water(d):
    """A drop that has left its fountain"""
    c = Canvas(d + 2, d + 3, 8)
    m, r = d / 2 + 1, d / 2
    e = c.ball(m, m, r)
    c.shadow(e, 1.4, .4, 0x0A5078, 0, .9)
    c.paint(c.fade(0xFFFFFF, 0xA9E8F7, 1, d), e, .95)
    c.inner(e, r * .7, .6, 0x1887B4, .2, .5)
    c.paint(0x0E7CA8, np.exp(-np.square((e + .2) / .4)), .7)
    c.paint(0xFFFFFF, c.cover(c.ball(m - r * .3, m - r * .32, r * .30)), 1)
    return c.done()
