# SPDX-License-Identifier: MIT
"""Small things: marks in rows, keys, fields, strips, what the upper screen says in its corners."""
import numpy as np
from brush import Canvas, rgb, step, noise
from gel import SEA, BLUE, GREEN, WHITE, AQUA, gel, tri, mark
from case import LIME

INK = 0x0E4E6E


def bead(size, k, down=False):
    """A round button of gel without a ring"""
    c = Canvas(size + 4, size + 5, 6)
    m = size / 2
    d = c.ball(m + 2, m + 1.5, m)
    c.shadow(d, 3, .45, SEA, 0, 1.4)
    c.paint(0xFFFFFF, d, .95)
    gel(c, d + 1.2, 2.7, size + .3, k, down)
    return c.done()


def pearl(w, h):
    """Water with a white heart: a letter or a time on it stays easy to read. The size it is used at, or a `Nine`"""
    c = Canvas(w + 10, h + 12, 6)
    r = min(w, h) / 2
    d = c.box(5, 4, 5 + w, 4 + h, r)
    m = c.cover(d)
    t = (c.y - 4) / h
    c.shadow(d, 6, .50, SEA, .5, 3)
    c.cut(1 - m)
    c.paint(c.ramp([(0, 0x8ADCF0), (.3, 0xD0F2FA), (.7, 0xF2FCFE), (1, 0xFFFFFF)], t), m, .97)
    c.inner(d, min(6, r * .3), .65, 0x1887B4, .8, 2)
    c.paint(0xFFFFFF, m * np.exp(-np.square((d + r * .17) / (r * .07))) * step(.55, .95, t), .95)
    c.paint(0x0E7CA8, np.exp(-np.square((d + .1) / .5)), .85)
    hx, hy = 5 + r * .78, 4 + r * .50
    c.paint(0xFFFFFF, c.cover(c.ball(hx, hy, r * .34, r * .16)), .95)
    c.paint(0xFFFFFF, c.cover(c.ball(hx + r * .52, hy - r * .10, r * .09, r * .07)), .9)
    return c.done()


def key(k, down=False):
    """For `Nine` with corners (9, 10, 9, 13)"""
    w, h = 24, 32
    c = Canvas(w, h + 2)
    s = 1.2 if down else 0
    d = c.box(1, 1, w - 1, h - 1, 5.5)
    c.shadow(d, 2.4, .42, SEA, 0, 1.0)
    c.paint(k['edge'], d, .85)                                                            # the side of the key
    f = c.box(1.6, 1.4 + s, w - 1.6, h - 3.6 + s, 5)
    y0, y1 = 1.4 + s, h - 3.6 + s
    t = (c.y - y0) / (y1 - y0)
    c.paint(c.ramp([(0, k['top']), (.5, k['mid']), (1, k['low'])], t) * (.92 if down else 1), f)
    c.paint(k['glow'], c.cover(f) * step(.55, 1, t), .8)
    c.paint(0xFFFFFF, c.cover(f + 1.3) * c.cover(c.y - y0 - (y1 - y0) * .46) * (1 - .6 * step(0, .46, t)), .35 if down else .85)
    c.rim(f, .9, .9 if not down else .5, 0xFFFFFF)
    if down:
        c.inner(f, 3, .4, k['edge'], 0, 1.4)
    return c.done()


def here():
    """Behind the letter the list stands at"""
    c = Canvas(20, 13)
    d = c.box(1, 1, 19, 11.5, 5)
    c.shadow(d, 1.6, .5, 0x063A56, 0, .8)
    c.paint(c.fade(0xFFFFFF, 0xCDEFF9, 1, 11.5), d)
    return c.done()


def field():
    """Where letters are typed: a groove. For `Nine` with corners (9, 8, 9, 8)"""
    c = Canvas(28, 26)
    d = c.box(1, 1, 27, 25, 6)
    c.paint(0xFFFFFF, c.cover(d - 1), .75)
    c.paint(c.fade(0xE6F6FA, 0xFFFFFF, 1, 25), d)
    c.inner(d, 2.6, .55, 0x1E6E90, .2, 1.3)
    c.paint(0x2B7E9F, np.exp(-np.square((d - .1) / .5)), .6)
    return c.done()


def sheet():
    """A plate that slides out over the page: milky, so that nothing behind it disturbs. `Nine` with corners (12, 10, 12, 14)"""
    c = Canvas(36, 40)
    d = c.box(4, 1, 32, 35, 5)
    c.shadow(d, 7, .55, SEA, 0, 2.2)
    c.paint(c.fade(0xF7FDFE, 0xDCF2F8, 1, 35), d, .985)
    c.rim(d, 3, .6, 0xFFFFFF)
    c.paint(0x7CC6DE, np.exp(-np.square((d + 3.1) / .5)), .55)
    c.rim(d, 1.1, 1, 0xFFFFFF)
    c.paint(0x1F7FA4, np.exp(-np.square((d - .15) / .5)), .75)
    return c.done()


def strip():
    """A line that says something: deep water, white letters. `Nine` with corners (12, 10, 12, 10)"""
    c = Canvas(34, 28)
    d = c.box(2, 2, 32, 25, 7)
    c.shadow(d, 3, .45, SEA, 0, 1)
    c.paint(c.ramp([(0, 0x3AA9CC), (.45, 0x167FA8), (.5, 0x0E6E96), (1, 0x1B8DB6)], (c.y - 2) / 23), d, .96)
    c.rim(d, 1.1, .75, 0xBFF1FF)
    c.paint(0x06425F, np.exp(-np.square((d - .1) / .5)), .7)
    return c.done()


def veil():
    """Behind the words of a song on the upper screen: clear, a little milk in the middle. `Nine` with corners (20, 16, 20, 18)"""
    c = Canvas(56, 52)
    d = c.box(4, 2, 52, 46, 12)
    c.shadow(d, 5, .32, 0x064A72, 0, 2)
    c.cut(1 - c.cover(d) * .9)
    c.paint(c.fade(0xFFFFFF, 0xDDF4FA, 2, 46), d, .92)
    c.rim(d, 3.6, .30, 0xFFFFFF)
    c.paint(0x5FB6D6, np.exp(-np.square((d + 3.8) / .5)), .35)
    c.rim(d, 1.2, .97, 0xFFFFFF)
    return c.done()


def front():
    """A closed case seen from the front, without what lies in it. `Nine` with corners (18, 8, 8, 10), its middle repeats;
    the picture lies 14, 4, 5, 6 points from the edges."""
    w, h = 44, 39
    c = Canvas(w, h)
    out = c.box(2, 1, w - 2, h - 3, 2.5)
    c.shadow(out, 6, .50, 0x064A72, .6, 2)
    c.cut(1 - c.cover(out))
    inside = c.box(14, 4, w - 5, h - 6, .5)
    c.paint(c.ramp([(0, 0xF0FBFE), (8, 0xCBEAF4), (h - 10, 0xCBEAF4), (h, 0x9FD2E3)], c.y), c.cover(out) * (1 - c.cover(inside)), .94)
    c.paint(0x2B7E9F, np.exp(-np.square((inside - .3) / .5)), .55)
    for y in np.arange(5, h - 7, 3):
        c.paint(0x5FA9C2, c.box(5, y, 10, y + 1.2), .55)
        c.paint(0xFFFFFF, c.box(5, y + 1.2, 10, y + 2), .85)
    c.paint(0x4C9DBB, np.exp(-np.square((c.x - 12) / .5)) * c.cover(out + 1), .55)
    c.rim(out, 1.1, 1, 0xFFFFFF)
    c.paint(0x2B7E9F, np.exp(-np.square((out - .15) / .5)), .65)
    return c.done()


def glare(w=96, h=96):
    """The window mirrored in the lid of a case, over the picture"""
    c = Canvas(w, h, 2)
    a = c.x + c.y * .62
    m = step(18, 19.5, a) * step(62, 60, a) * .20 + step(68, 69.5, a) * step(80, 78.5, a) * .16
    m *= 1 - .75 * step(0, h, c.y)
    c.paint(0xFFFFFF, m + .10 * step(h * .35, 0, c.y))
    return c.done()


def marks():
    least, most = np.minimum, np.maximum
    r = {}
    # the song that plays
    c = Canvas(11, 12, 8)
    d = tri(c, 1.5, 10, 5.5, 5, .7)
    c.shadow(d, 1.2, .35, SEA, 0, .8)
    c.paint(c.fade(0x58C6E4, 0x0E7CA8, 0, 11), d)
    c.paint(0xFFFFFF, c.cover(d + 1.0) * c.cover(c.y - 5), .55)
    r['PLAYING'] = c.done()
    # pushed in: a drop that hangs
    c = Canvas(11, 14, 8)
    q = np.clip((c.y - 1) / 6.4, 0, 1)
    d = np.where(c.y < 7.4, (np.abs(c.x - 5.5) - 4.3 * q ** 1.45) * .8, c.ball(5.5, 8.0, 4.3))
    d = least(d, c.ball(5.5, 8.0, 4.3))
    c.shadow(d, 1.6, .4, SEA, 0, 1)
    c.paint(c.fade(0x2FA6CE, 0x9FEBFA, 1, 12.5), d)
    c.inner(d, 1.4, .6, 0x075A80, .2, .5)
    c.paint(0xFFFFFF, c.ball(4.1, 6.8, .8, 1.5), .95)
    c.paint(0x075A80, np.exp(-np.square((d + .1) / .35)), .6)
    r['DROPLET'] = c.done()
    # handle to move a row
    c = Canvas(14, 13, 8)
    for y in (1.5, 5.5, 9.5):
        c.paint(0x8FB9C8, c.box(1, y, 13, y + 1.6, .8))
        c.paint(0xFFFFFF, c.box(1, y + 1.6, 13, y + 2.5, .4), .9)
    r['GRIP'] = c.done()
    # there is more under a tab
    r['MORE'] = mark(9, 6, lambda c: c.poly([(1.2, 1.2), (7.8, 1.2), (4.5, 4.8)], .4), INK)
    # what the corners of the upper screen say, white over water
    k = 0x0A5C86
    r['CELL'] = mark(24, 14, lambda c: least(most(c.box(1, 1, 20, 11, 2.2), -c.box(2.3, 2.3, 18.7, 9.7, 1.1)), c.box(20.4, 4, 22, 8, .7)), 0xFFFFFF, k)
    r['BOLT'] = mark(9, 13, lambda c: c.poly([(5.4, .8), (1.4, 6.6), (4.2, 6.6), (3.2, 11), (7.6, 4.9), (4.8, 4.9)], .25), 0xFFFFFF, k)
    def phones(c):
        q = np.hypot(c.x - 7, c.y - 6.6)
        arch = most(np.abs(q - 5.2) - .75, c.y - 6.8)
        return least(arch, least(c.box(.9, 6, 4, 11, 1.2), c.box(10, 6, 13, 11, 1.2)))
    r['PHONES'] = mark(14, 14, phones, 0xFFFFFF, k)
    r['MOON'] = mark(11, 13, lambda c: most(c.ball(5.4, 6, 4.8), -c.ball(8.2, 4.4, 4.3)), 0xFFFFFF, k)
    r['LENS'] = mark(13, 14, lambda c: least(np.abs(np.hypot(c.x - 5.5, c.y - 5.5) - 3.8) - .8, c.line(8.4, 8.4, 11, 11, 1.0)), 0xFFFFFF, k)
    # tick for a choice, sign for a file that cannot be played
    r['BROKEN'] = mark(11, 11, lambda c: least(np.abs(np.hypot(c.x - 5.5, c.y - 5.5) - 4) - .55, c.line(2.9, 8.1, 8.1, 2.9, .55)), 0x8FAFBB)
    r['ALL'] = mark(9, 10, lambda c: tri(c, 1, 8, 5, 4.2, .5), INK)
    def mix(c):
        a = least(c.line(.9, 2.6, 3, 2.6, .65), least(c.line(3, 2.6, 7.2, 7.6, .65), c.line(7.2, 7.6, 9, 7.6, .65)))
        b = least(c.line(.9, 7.6, 3, 7.6, .65), least(c.line(3, 7.6, 7.2, 2.6, .65), c.line(7.2, 2.6, 9, 2.6, .65)))
        return least(least(a, b), least(tri(c, 8.4, 12, 2.6, 2.4, .2), tri(c, 8.4, 12, 7.6, 2.4, .2)))
    r['MIX'] = mark(13, 11, mix, INK)
    r['BACK'] = mark(17, 13, lambda c: most(c.poly([(1, 6), (6, 1.2), (15.5, 1.2), (15.5, 10.8), (6, 10.8)], .5), -least(c.line(8, 4, 12, 8, .7), c.line(12, 4, 8, 8, .7))), INK)
    r['UP'] = mark(11, 11, lambda c: least(c.poly([(5.5, .8), (10, 5.6), (1, 5.6)], .3), c.box(4.2, 5, 6.8, 10, .3)), INK)
    # in front of songs that have no number: a disc, very small
    r['DOT'] = mark(9, 9, lambda c: most(c.ball(4.5, 4.5, 3.6), -c.ball(4.5, 4.5, 1.1)), 0x7CC0D8)
    r['SHIFT'] = mark(13, 13, lambda c: least(c.poly([(6.5, 1), (12, 6.6), (1, 6.6)], .3), c.box(4.4, 6, 8.6, 11, .4)), INK)
    return r


def cover(kind, size=64):
    """A song without a cover: a disc in the colours of the theme, for the small square of the player"""
    c = Canvas(size, size)
    c.paint(c.fade(0xBFEFF9, 0x4FBCDB, 0, size), np.ones_like(c.x))
    y = size * .70 + size * .05 * np.sin(c.x / size * 5 + .4)
    c.paint(c.fade(0xB4E653, 0x5FB030, size * .66, size), c.cover(y - c.y))
    m = size / 2
    r = size * .36
    d = c.ball(m, m, r)
    q, a = np.hypot(c.x - m, c.y - m) / r, np.arctan2(c.y - m, c.x - m)
    c.shadow(d, size * .06, .45, SEA, size * .01, size * .03)
    sheen = .5 + .5 * np.cos(2 * (a - np.radians(-118)))
    c.paint(rgb(0xAEB9C6) * (1 - sheen[..., None]) + rgb(0xFAFCFE) * sheen[..., None], d)
    hue = [(0, 0xB49CF4), (.25, 0x7CC4F6), (.5, 0x7DECA8), (.72, 0xF2F080), (1, 0xF9A0B4)]
    for at in (-38, 142):
        t = np.angle(np.exp(1j * (a - np.radians(at)))) / .55
        c.paint(c.ramp(hue, t * .5 + .5), c.cover(d) * np.exp(-np.abs(t) ** 2.4 * 1.6) * step(.36, .55, q), .85)
    c.paint(0xD9F1F8, c.cover((q - .36) * r), .95)
    c.paint(0x7FA3B4, np.exp(-np.square((q - .36) * r / .5)), .7)
    c.paint(0x3FA9C9, c.cover((q - .14) * r))
    c.rim(d, .8, .9, 0xFFFFFF)
    return c.done()
