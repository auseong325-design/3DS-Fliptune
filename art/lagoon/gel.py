# SPDX-License-Identifier: MIT
"""The lower screen: gel, clear plastic, printed paper, drops of water. Light comes from above and a little from the left."""
import numpy as np
from brush import Canvas, rgb, step, noise

BLUE = dict(top=0x37B4D8, mid=0x0F7FAC, low=0x14A0CC, glow=0x8FF0FF, edge=0x075A80)
GREEN = dict(top=0x9ADF3C, mid=0x4FA814, low=0x7CD428, glow=0xE9FF9A, edge=0x2F7A08)
WHITE = dict(top=0xFFFFFF, mid=0xD9EFF6, low=0xEAF8FC, glow=0xFFFFFF, edge=0x7FB4C8)
AQUA = dict(top=0xC9F3FB, mid=0x8FDCEF, low=0xB6F1FA, glow=0xFFFFFF, edge=0x3C9CBE)
GREY = dict(top=0xF1F7F9, mid=0xDCE8EC, low=0xE6F0F3, glow=0xF4FAFB, edge=0xA6C0CA)
DRY = dict(top=0xDCE9EE, mid=0xBFD3DC, low=0xCEDFE6, glow=0xE6F0F4, edge=0x7F9FAE)            # gel whose colour has run out
SEA = 0x0A4A6A                                                      # shadows are deep water, never black


def gel(c, d, y0, y1, k, down=False, cap=.46, shine=.92):
    """Fills an outline with coloured jelly between the heights y0 and y1"""
    m = c.cover(d)
    h = y1 - y0
    t = (c.y - y0) / h
    body = c.ramp([(0, k['top']), (.42, k['mid']), (.62, k['mid']), (1, k['low'])], t)
    c.paint(body * (.90 if down else 1), m)
    mx = (c.x[c.cover(d) > .5].min() + c.x[c.cover(d) > .5].max()) / 2
    w = c.x[c.cover(d) > .5].max() - mx
    glow = np.exp(-np.square((c.x - mx) / (w * .80)) - np.square((c.y - y1 + h * .04) / (h * (.42 if down else .34))))
    c.paint(k['glow'], m * glow, .95 if down else .80)
    c.inner(d, min(4, h * .16), .55, k['edge'], 0, h * (.09 if down else .03))
    # the sky in the upper half, ending in a line that a brush has drawn
    inset = max(1.2, h * .045)
    foot = y0 + h * cap + h * .055 * np.square((c.x - mx) / w) - h * .02 * (c.x - mx) / w
    top = c.cover(d + inset) * c.cover((c.y - foot) * .8)
    c.paint(0xFFFFFF, top * (shine * (1 - .80 * step(y0, y0 + h * cap, c.y))), .55 if down else 1)
    c.rim(d + .4, .9, .55, k['glow'])
    c.paint(k['edge'], np.exp(-np.square((d + .1) / .45)) * m, .55)
    return c


def ball(w, h, k, down, shine=.92):
    """A big round button in its ring of white plastic; w, h without the shadow"""
    c = Canvas(w + 8, h + 10)
    r = min(w, h) / 2
    x0, y0, x1, y1 = 4, 3, 4 + w, 3 + h
    d = c.box(x0, y0, x1, y1, r)
    c.shadow(d, 6, .42, SEA, 0, 3.5)
    c.shadow(d, 1.6, .30, SEA, 0, 1.2)
    c.paint(c.ramp([(0, 0xFFFFFF), (.5, 0xF2F8FA), (.8, 0xC4DAE3), (1, 0xA9C6D2)], (c.y - y0) / h), d)
    c.rim(d, .8, .8, 0xFFFFFF)
    c.paint(0x7FA6B6, np.exp(-np.square((d - .1) / .5)) * step(y0 + h * .3, y1, c.y), .7)
    s = .8 if down else 0
    i = c.box(x0 + 3.4, y0 + 3.4 + s, x1 - 3.4, y1 - 3.6 + s * .4, r - 3.5)
    c.shadow(i, 1.4, .55, k['edge'], 0, -.2)
    gel(c, i, y0 + 3.4 + s, y1 - 3.6, k, down, shine=shine)
    # a little light from the side, where the ring mirrors it
    a = np.arctan2(c.y - (y0 + y1) / 2, c.x - (x0 + x1) / 2)
    c.paint(0xFFFFFF, np.exp(-np.square((i + 2.3) / .7)) * step(.93, 1, np.cos(a - np.radians(38))), .7)
    return c.done()


def pill(k, down=False, off=False, h=28, r=9):
    """The small white buttons and all that are made like them, for `Nine` with corners (12, h * .43, 12, h * .5)"""
    c = Canvas(28, h + 6)
    d = c.box(2, 1, 26, 1 + h, r)
    if not off:
        c.shadow(d, 3, .34, SEA, 0, 1.8 if not down else .8)
    y1 = 1 + h
    c.paint(c.ramp([(0, k['top']), (.48, k['mid']), (1, k['low'])], (c.y - 1) / h) * (.93 if down else 1), d)
    if not off:
        if down:
            c.inner(d, 3, .50, k['edge'], 0, 1.6)
        c.paint(k['glow'], c.cover(d) * step(y1 - h * .42, y1, c.y), .85 if not down else .5)
        c.paint(0xFFFFFF, c.cover(d + 1.6) * c.cover(c.y - (1 + h * .47)) * (1 - .55 * step(1, 1 + h * .47, c.y)), .85 if not down else .25)
        c.rim(d, 1.0, .9, 0xFFFFFF)
    c.paint(k['edge'], np.exp(-np.square((d - .1) / .5)), .30 if off else .62)
    return c.done()


def plate():
    """The clear plate behind title and time: like the card above"""
    c = Canvas(36, 47)
    d = c.box(2, 1, 34, 44, 9)
    c.shadow(d, 3.5, .26, SEA, 0, 1.5)
    c.cut(1 - c.cover(d) * .8)
    c.paint(c.fade(0xFFFFFF, 0xDDF4FA, 1, 44), d, .86)
    c.paint(0xFFFFFF, c.cover(d + 2) * step(30, 44, c.y), .5)
    c.rim(d, 3.2, .45, 0xFFFFFF)
    c.paint(0x7CC6DE, np.exp(-np.square((d + 3.3) / .5)) * step(4, 40, c.y), .5)
    c.rim(d, 1.2, 1, 0xFFFFFF)
    c.paint(0x3D97B8, np.exp(-np.square((d - .2) / .5)), .38)
    return c.done()


def trough():
    """A groove for a line of progress, 9 high"""
    c = Canvas(16, 9)
    d = c.box(.5, 1, 15.5, 8, 3.5)
    c.paint(c.fade(0x7DB9CF, 0xB4DEEB, 1, 8), d)
    c.inner(d, 1.6, .55, 0x1E6E90, 0, 1.0)
    c.paint(0xFFFFFF, np.exp(-np.square((d - .35) / .4)) * step(4, 8, c.y), .9)
    return c.done()


def slot():
    """A groove for a slider that goes up and down, 9 wide"""
    c = Canvas(11, 16)
    d = c.box(1, .5, 10, 15.5, 4)
    c.paint(0xFFFFFF, c.cover(d - 1), .75)
    c.paint(0xA6D3E2, d)
    c.inner(d, 2, .6, 0x1E6E90, 1.0, .6)
    c.paint(0x2B7E9F, np.exp(-np.square((d - .1) / .45)), .5)
    return c.done()


def juice(k, w=5):
    """What stands in the groove, upright"""
    c = Canvas(w, 12)
    d = c.box(0, 0, w, 12, 1.5)
    t = c.x / w
    c.paint(c.ramp([(0, k['mid']), (.4, k['top']), (1, k['mid'])], t), d)
    c.paint(k['glow'], c.box(1.2, 1, 2.3, 11, .5), .8)
    return c.done()


def slider(k=AQUA):
    """Shows which part of a list is seen, 5 wide"""
    c = Canvas(5, 14)
    d = c.box(0, 0, 5, 14, 2.4)
    c.paint(c.ramp([(0, k['top']), (.55, k['mid']), (1, k['mid'])], c.x / 5), d)
    c.paint(0xFFFFFF, c.box(1.1, 1.6, 2.3, 12.4, .6), .9)
    c.paint(k['edge'], np.exp(-np.square((d + .35) / .4)), .85)
    return c.done()


def fader(k, down=False):
    """The gel lens on the slider of a groove, lying across it, in white plastic; 23 x 15 without the shadow"""
    c = Canvas(27, 21, 6)
    d = c.box(2, 2, 25, 17, 5)
    c.shadow(d, 3.2, .55, SEA, 0, 1.6 if not down else .8)
    c.paint(c.fade(0xFFFFFF, 0xB9D3DE, 2, 17), d)
    c.rim(d, .9, .9, 0xFFFFFF)
    i = c.box(4.2, 4, 22.8, 14.8, 3.4)
    gel(c, i, 4, 14.8, k, down, shine=.85)
    # the line that is read against the scale
    c.paint(0xFFFFFF, c.box(6, 9.0, 21, 10.0, .4), .95)
    c.paint(k['edge'], c.box(6, 10.0, 21, 10.8, .3), .75)
    c.paint(0x5E93A8, np.exp(-np.square((d - .1) / .45)), .7)
    return c.done()


def fill(k):
    """What fills the groove, 7 high"""
    c = Canvas(16, 7)
    d = c.box(.5, 0, 15.5, 7, 3.5)
    c.paint(c.ramp([(0, k['top']), (.5, k['mid']), (1, k['low'])], c.y / 7), d)
    c.paint(k['glow'], c.cover(d + .8) * step(4, 7, c.y), .7)
    c.paint(0xFFFFFF, c.box(2.4, 1, 13.6, 2.9, .95), .62)
    c.rim(d, .6, .55, k['edge'])
    return c.done()


def knob(size=17, k=GREEN):
    c = Canvas(size + 4, size + 5, 8)
    m = size / 2
    d = c.ball(m + 2, m + 1.5, m - .5)
    c.shadow(d, 3, .5, SEA, 0, 1.6)
    c.paint(c.fade(0xFFFFFF, 0xBBD8E2, 1, size), d)
    i = d + 1.5
    gel(c, i, 3, size, k, cap=.44)
    c.paint(k['edge'], np.exp(-np.square((d - .1) / .4)), .5)
    return c.done()


# ---- marks, point by point at their size

def mark(w, h, draw, colour=0xFFFFFF, shade=None, k=8):
    c = Canvas(w, h, k)
    d = draw(c)
    if shade is not None:
        c.shadow(d, 1.2, .75, shade, 0, 1)
    return c.paint(colour, d).done()


def tri(c, x0, x1, y, r, soft=.7):
    """Pointing from x0 to x1"""
    s = np.sign(x1 - x0) * soft
    return c.poly([(x0 + s, y - r + soft), (x0 + s, y + r - soft), (x1 - s * 1.7, y)], soft)


def signs():
    e = 0x064A6C
    least = np.minimum
    return dict(
        PLAY=mark(28, 30, lambda c: tri(c, 4, 25, 14, 12.2, 1.4), 0xFFFFFF, 0x2F7A08),
        PAUSE=mark(26, 30, lambda c: least(c.box(4, 2, 10.5, 26, 1.4), c.box(15.5, 2, 22, 26, 1.4)), 0xFFFFFF, 0x2F7A08),
        PREV=mark(28, 22, lambda c: least(c.box(2, 2, 5, 18, .8), least(tri(c, 15.5, 5.2, 10, 8), tri(c, 26, 15.7, 10, 8))), 0xFFFFFF, e),
        NEXT=mark(28, 22, lambda c: least(c.box(23, 2, 26, 18, .8), least(tri(c, 12.5, 22.8, 10, 8), tri(c, 2, 12.3, 10, 8))), 0xFFFFFF, e),
        PLAY_S=mark(12, 13, lambda c: tri(c, 1.5, 10.5, 6, 5.4, .7), 0xFFFFFF, 0x2F7A08),
        PAUSE_S=mark(12, 13, lambda c: least(c.box(1.5, 1, 4.5, 11, .7), c.box(7.5, 1, 10.5, 11, .7)), 0xFFFFFF, 0x2F7A08),
    )


def star(on, size=13):
    c = Canvas(size + 2, size + 2, 8)
    m = size / 2 + 1
    p = [(m + np.sin(i * np.pi / 5) * m * (.95 if i % 2 == 0 else .44), m + .5 - np.cos(i * np.pi / 5) * m * (.95 if i % 2 == 0 else .44)) for i in range(10)]
    d = c.poly(p, .35)
    if on:
        c.shadow(d, 1.4, .4, 0x8A4A00, 0, .8)
        c.paint(c.fade(0xFFD24A, 0xF08A1C, 1, size + 1), d)
        c.paint(0xFFF3B0, c.cover(d + 1.1) * c.cover(c.y - m * .92), .75)
        c.paint(0xC25E08, np.exp(-np.square((d + .15) / .4)), .7)
    else:
        c.paint(0xFFFFFF, d, .75)
        c.paint(0x5AA7C2, np.exp(-np.square((d + .35) / .5)), .95)
    return c.done()
