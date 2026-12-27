# SPDX-License-Identifier: GPL-3.0-only
"""What is flat on the long desk: the figures of displays and counters, the print of the dial that turns, hands, small stickers, the
clear red band over the day of today."""
import math
import cv2
import numpy as np
from lie import Print


def small(p):
    """The print at the size of the screen, floats"""
    a = np.asarray(p.im).astype(np.float32) / 255
    k, (H, W) = p.K, a.shape[:2]
    a = a[:H // k * k, :W // k * k].reshape(H // k, k, W // k, k, 4)
    o = a[..., 3:].mean((1, 3))
    c = (a[..., :3] * a[..., 3:]).sum((1, 3)) / np.maximum(a[..., 3:].sum((1, 3)), 1e-4)
    return np.dstack([c, o[..., 0]])


def mask(p):
    return small(p)[..., 3]


def figure(s, w, h, size, f='bold'):
    p = Print(w, h)
    p.text(w / 2, h / 2, s, 0xFFFFFF, f, size, at='mm')
    return mask(p)


# a b c d e f g
SEGMENTS = {'0': 'abcdef', '1': 'bc', '2': 'abged', '3': 'abgcd', '4': 'fgbc', '5': 'afgcd', '6': 'afgedc', '7': 'abcf', '8': 'abcdefg', '9': 'abcdfg', 'E': 'afged', 'MINUS': 'g'}


def segments(which, w, h, t):
    """Seven strokes of a display, leaning a little to the right; `t`: how thick"""
    p, lean = Print(w, h), .09
    x0, x1, y0, ym, y1 = 1.2, w - 3.6, 1., h / 2, h - 1.
    s, g = t / 2, .45
    H = lambda y: [(x0 + s + g, y), (x0 + t + g, y - s), (x1 - t - g, y - s), (x1 - s - g, y), (x1 - t - g, y + s), (x0 + t + g, y + s)]
    V = lambda x, a, b: [(x, a + g), (x + s, a + s + g), (x + s, b - s - g), (x, b - g), (x - s, b - s - g), (x - s, a + s + g)]
    a, d, m = y0 + s, y1 - s, ym
    shapes = dict(a=H(a), g=H(m), d=H(d), f=V(x0 + s, a, m), b=V(x1 - s, a, m), e=V(x0 + s, m, d), c=V(x1 - s, m, d))
    for k in which:
        p.poly([(x + (h - y) * lean, y) for x, y in shapes[k]], 0xFFFFFF)
    return mask(p)


def tiny(which):
    """The same for the smallest display, on whole points: leaning ones of this size fall to pieces"""
    o = np.zeros((15, 9))
    for k in which:
        y, x, h, w = dict(a=(0, 2, 2, 4), g=(6, 2, 2, 4), d=(12, 2, 2, 4), f=(1, 1, 5, 2), b=(1, 5, 5, 2), e=(8, 1, 5, 2), c=(8, 5, 5, 2))[k]
        o[y:y + h, x:x + w] = 1
    return o


def scale():
    """The print of the dial: sixty minutes against the clock, because it is turned with it"""
    p, m = Print(172, 172), 86
    at = lambda r, a: (m + r * math.sin(a), m - r * math.cos(a))
    for i in range(60):
        a = -i * math.pi / 30
        p.line([at(82, a), at(73 if i % 5 == 0 else 77, a)], 0x2B2724, 2. if i % 5 == 0 else .8)
        if i % 5 == 0:
            x, y = at(62.5, a)
            p.text(x, y, str(i), 0xB8342A if i == 0 else 0x2B2724, 'bold', 1.3, at='mm', turn=math.degrees(a))
    return small(p)


def hand(w, h, shape, c, pin=None):
    """Points upwards, its pivot at the middle of the picture. `shape`: half its width at places of its length, seen from the pivot"""
    p, x, y = Print(w, h), w / 2, h / 2
    side = [(x + a, y - b) for b, a in shape]
    p.poly(side + [(2 * x - a, b) for a, b in reversed(side)], c)
    if pin:
        p.disc(x, y, pin, c)
    a = small(p)
    # its left half catches the light
    k = np.linspace(1.18, .86, w)[None, :, None]
    a[..., :3] = np.clip(a[..., :3] * k, 0, 1)
    return a


def sticker(draw, w=16, h=16):
    """Cut out along its outline with a white edge"""
    p = Print(w, h)
    draw(p)
    a = np.asarray(p.im).astype(np.float32) / 255
    k = p.K
    disc = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * k + 5, 2 * k + 5))
    o = cv2.GaussianBlur(cv2.dilate(a[..., 3], disc), (0, 0), 1.5)
    c = a[..., :3] * a[..., 3:] + np.float32([.99, .985, .96]) * (1 - a[..., 3:])
    fall = cv2.GaussianBlur(np.roll(o, (k * 3 // 4, k // 2), (0, 1)), (0, 0), k * .55) * .45
    alpha = o + (1 - o) * fall
    c = (c * o[..., None] + np.float32([.2, .15, .1]) * ((1 - o) * fall)[..., None]) / np.maximum(alpha, 1e-4)[..., None]
    H, W = a.shape[:2]
    m = alpha.reshape(H // k, k, W // k, k)
    c = c.reshape(H // k, k, W // k, k, 3)
    s = m.mean((1, 3))
    return np.dstack([(c * m[..., None]).sum((1, 3)) / np.maximum(m.sum((1, 3)), 1e-4)[..., None], s])


def memo(p):
    p.box(3.5, 2.5, 8.5, 10.5, 0xF6EBC4, .8)
    p.box(3.5, 2.5, 8.5, 2.4, 0x2F7D6C, .6)
    for y in (7, 9, 11):
        p.line([(5, y), (10.6, y)], 0x7F93A0, .7)


def sticky(p):
    p.poly([(3, 3), (13, 3), (13, 9.5), (9.5, 13), (3, 13)], 0xFFD95C)
    p.poly([(13, 9.5), (9.5, 13), (9.5, 9.5)], 0xDDAE30)


def paint(p):
    p.poly([(3, 12.6), (3.6, 9), (9.6, 3), (12.8, 6), (6.6, 12)], 0xE0603A)
    p.poly([(3, 12.6), (3.6, 9), (6.6, 12)], 0xF4DDB4)
    p.poly([(8.2, 4.4), (9.6, 3), (12.8, 6), (11.4, 7.4)], 0x3C6FA6)


def diary(p):
    p.disc(8, 8, 3.1, 0xF6B52E)
    for i in range(8):
        a = i * math.pi / 4
        p.line([(8 + 4.4 * math.cos(a), 8 + 4.4 * math.sin(a)), (8 + 5.6 * math.cos(a), 8 + 5.6 * math.sin(a))], 0xF08A2C, 1.1)


def flip(p):
    p.box(2.6, 4, 10.8, 8.2, 0x3D7FC0, .8)
    p.box(4.4, 5.4, 7.8, 5.6, 0xF7F2E2, .4)
    p.disc(7, 7.2, 1, 0x2B2F36)
    p.line([(7, 8), (7.6, 10), (9.6, 9)], 0x2B2F36, .9)


def voice(p):
    p.box(6, 2.4, 4, 7, 0xC63F36, 2)
    p.line([(4.2, 7.4), (4.8, 10), (8, 11.2), (11.2, 10), (11.8, 7.4)], 0x4A4F55, .9)
    p.line([(8, 11.2), (8, 13.2)], 0x4A4F55, 1.)


def photo(p):
    p.box(2.6, 4.6, 10.8, 7.8, 0x3B4650, 1.2)
    p.box(5.6, 3.2, 4.6, 2.4, 0x3B4650, .6)
    p.disc(8, 8.6, 2.7, 0xD9E6EC)
    p.disc(8, 8.6, 1.5, 0x4C86A8)


def file(p):
    p.poly([(4, 2.6), (10, 2.6), (12.4, 5), (12.4, 13.2), (4, 13.2)], 0xD9DEE0)
    p.poly([(10, 2.6), (12.4, 5), (10, 5)], 0x9AA5AB)


def star(p):
    v = [(8 + r * math.sin(i * math.pi / 5), 8.4 - r * math.cos(i * math.pi / 5)) for i, r in enumerate([5.8, 2.6] * 5)]
    p.poly(v, 0xE4503C)


def band(w=46, h=30):
    """Clear red plastic, bent round the page: open in its middle, brighter at the edge where the light goes along it"""
    y, x = np.mgrid[:h, :w] + .5
    q = np.maximum(np.abs(np.stack([x - w / 2, y - h / 2])) - np.array([w / 2 - 6., h / 2 - 6.])[:, None, None], 0)
    d = np.hypot(*q) - 4.
    solid, hole = np.clip(.5 - d, 0, 1), np.clip(.5 - (d + 3.4), 0, 1)
    o = solid * (1 - hole) * .80 + hole * .10
    lit = np.exp(-(d + .9) ** 2 / .5) * np.clip((w / 2 - x) / w + (h / 2 - y) / h + .5, 0, 1)
    c = np.zeros((h, w, 3)) + np.array([.84, .16, .13])
    c = c + lit[..., None] * np.array([.5, .55, .5])
    return np.clip(np.dstack([c, np.clip(o + lit * .3 * solid, 0, 1)]), 0, 1)


def drum():
    """The light on a wheel behind its window: dark above and below"""
    y = (np.arange(34) + .5) / 34
    a = np.clip(.95 * np.abs(y * 2 - 1) ** 2.6 + .10 * (1 - y), 0, 1)
    return np.repeat(a[:, None], 8, 1)


MONTHS = 'JANUARY FEBRUARY MARCH APRIL MAY JUNE JULY AUGUST SEPTEMBER OCTOBER NOVEMBER DECEMBER'.split()


def all_():
    # the days of the month
    o = {f'DATE{i}': (figure(str(i), 11, 17, 1.1), 'a8') for i in range(10)}
    for i in range(10):
        o[f'DAY{i}'] = figure(str(i), 14, 22, 1.45), 'a8'
        o[f'WHEEL{i}'] = figure(str(i), 24, 34, 2.1), 'a8'
    for n, s in SEGMENTS.items():
        o[f'LCD_{n}'] = segments(s, 16, 26, 3.), 'a8'
    # and the head of the sheet
    for i, s in enumerate(MONTHS):
        p = Print(math.ceil(Print(1, 1).width(s, 'bold', 1.1)) + 2, 17)
        p.text(1, 8.5, s, 0xFFFFFF, 'bold', 1.1, at='lm')
        o[f'DATE_M{i}'] = mask(p), 'a8'
    p = Print(17, 17)
    p.word(8.5, 8.5, '월', 0xFFFFFF, .95)
    o['DATE_WOL'] = mask(p), 'a8'
    # what is printed on the dark keys of the calculator
    for n, s in dict(DIVIDE='÷', TIMES='×', LESS='–', PLUS='+', EQUALS='=', PERCENT='%', CLEAR='C').items():
        o[f'ON_{n}'] = figure(s, 18, 22, 1.45), 'a8'
    for n, s in dict(MR='MR', M_PLUS='M+', M_LESS='M–', SIGN='+/–').items():
        o[f'ON_{n}'] = figure(s, 32, 16, 1.), 'a8'
    for i in range(10):
        o[f'SMALL_{i}'] = tiny(SEGMENTS[str(i)]), 'a8'
    o['SCALE'] = scale(), 'rgba4'
    o['NEEDLE'] = hand(12, 164, [(-26, 2.4), (-22, 2.6), (-12, 1.1), (40, .9), (76, .45)], 0x23282E, 4.6), 'rgba4'
    o['NEEDLE_SMALL'] = hand(8, 36, [(-6, .8), (0, 1.), (15, .4)], 0xB8342A, 2.2), 'rgba4'
    o['HOUR'] = hand(16, 92, [(-10, 1.8), (0, 2.6), (22, 3.4), (40, .4)], 0x2B2E31, 5.), 'rgba4'
    o['MINUTE'] = hand(14, 134, [(-12, 1.6), (0, 2.2), (34, 2.6), (62, .4)], 0x2B2E31, 4.4), 'rgba4'
    o['SECOND'] = hand(10, 140, [(-18, 1.4), (-10, .7), (66, .35)], 0xC2392B, 3.), 'rgba4'
    o['ALARM'] = hand(10, 76, [(-7, 1.), (0, 1.4), (24, 1.8), (33, .3)], 0xD08A2E, 3.2), 'rgba4'
    o['HAMMER'] = hand(20, 84, [(0, 1.5), (30, 1.4), (30.1, 6.), (39, 6.)], 0xB9B6AC, 3.), 'rgba4'
    for n, f in dict(MEMO=memo, STICKY=sticky, PAINT=paint, DIARY=diary, FLIP=flip, VOICE=voice, PHOTO=photo, FILE=file, STAR=star).items():
        o[n] = sticker(f), 'rgba8'
    o['TODAY'] = band(), 'rgba8'
    o['DRUM'] = drum(), 'a8'
    return o
