# SPDX-License-Identifier: MIT
"""SilverMix 7. Draw the small parts at pixel centres and pack with tools/pack.py.

The brushed sheet is cut once. Turned aluminium has concentric tool marks,
a polished rim and a reflection of the room across the centre. The green
windows have the same moulding throughout the player.
"""
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import spot
from signs import Big, engraved, starter, star, tint

RIM = (1, 1, 1, 2)
WHITE = 0xfffefa


def clip(v):
    return np.clip(v, 0., 1.)


def rgb(c):
    return np.array([c >> 16, c >> 8 & 255, c & 255], np.float32)


def tones(t, stops):
    return np.stack([np.interp(t, [s[0] for s in stops], c) for c in zip(*(rgb(s[1]) for s in stops))], -1)


def grid(w, h):
    y, x = np.mgrid[:h, :w].astype(np.float32) + .5
    return x, y


def paint(a, colour, mask=1.):
    """Source over, in straight alpha. All materials here use 8-bit screen values."""
    c = rgb(colour) if isinstance(colour, int) else colour
    m = np.asarray(clip(mask), np.float32)[..., None]
    if a.shape[2] == 4:
        alpha = a[..., 3:] / 255.
        next_alpha = m + alpha * (1 - m)
        m = m / np.maximum(next_alpha, .00001)
        a[..., 3:] = 255 * next_alpha
    a[..., :3] += (c - a[..., :3]) * m


def done(a):
    return np.clip(a + .5, 0, 255).astype(np.uint8)


def blank(w, h, alpha=True):
    return np.zeros((h, w, 4 if alpha else 3), np.float32)


def edge(x, y, left, top, right, bottom, r=0., cut=False):
    """Signed distance to a stamping, inside positive."""
    a, b = np.minimum(x - left, right - x), np.minimum(y - top, bottom - y)
    if cut:
        return np.minimum(np.minimum(a, b), (a + b - r) * .7071)
    if not r:
        return np.minimum(a, b)
    return np.maximum(0, np.minimum(a, b)-r) + r - np.hypot(np.maximum(0, r-a), np.maximum(0, r-b))


def stamp(a, x, y, bounds, c, radius=0., cut=False, opacity=1.):
    paint(a, c, clip(edge(x, y, *bounds, radius, cut) + .5) * opacity)


def grain(x, y, seed=7):
    rng = np.random.default_rng(seed)
    # Streaks break up along the length of the extrusion.
    n = rng.normal(size=x.shape)
    fine = sum(np.roll(n, i, axis=1) for i in range(11)) * .3
    return .60 * fine + .62 * rng.normal(size=(len(x), 1)) + .20 * n


def brushed(w, h, seed=7):
    x, y = grid(w, h)
    metal = tones(x / w + y * .00034, [
        (0, 0xc0c4c9), (.17, 0xecebea), (.41, 0xcdcfd0), (.68, 0xb6bac0), (.93, 0xdcdfe3), (1.2, 0xb0b1b6)])
    return metal + (6 * grain(x, y, seed) - y * .045 + 4 * np.cos(y / 26))[..., None]


def lcd(a, x, y, bounds, r=5, slope=.25):
    l, t, w, b = bounds
    d = edge(x, y, *bounds, r)
    paint(a, WHITE, edge(x, y - 1., *bounds, r) + 1.1)
    paint(a, 0x474b4a, d + 1.1)
    paint(a, 0x929580, d + .1)
    # The overhang darkens the fluid for the first few rows.
    h = (y - t) / (b - t)
    c = tones(h, [(0, 0xbec3a5), (.37, 0xe4e8cf), (.8, 0xeff2db), (1, 0xd6dcb9)])
    c += (1.8 * np.sin(np.pi * y) - 29 * np.exp(-np.maximum(d, 0) * .49))[..., None]
    c += (13 * clip(.5 + (h - .42 + (x-l)/(w-l)*slope) * -12))[..., None]
    paint(a, c, d - .7)
    paint(a, WHITE, .38 * clip(d - .6) * clip(2.7 - d) * (y > b-3))


def cap(kind, w=26, h=20):
    """A compact stamping. The radii, the two lips and their cast shadow are fixed."""
    down, blue = kind in ('KEY_DOWN', 'DEPTH'), kind in ('DARK', 'DEPTH')
    x, y = grid(w + 2, h + 3)
    a = blank(w + 2, h + 3)
    cut = kind in ('LETTER', 'SHIFT_KEY', 'DEPTH', 'DARK', 'KEY', 'KEY_DOWN')
    r = 4. if cut else 2.5
    d = edge(x, y, 1, 1, w + 1, h + 1, r, cut)
    paint(a, 0x202632, clip(edge(x-.35, y-1.3, 1, 1, w+1, h+1, r, cut) + 1.) * .30)
    paint(a, 0x154782 if blue else 0x656b77, d + .5)
    if kind == 'SLOT':
        paint(a, 0x6b727e, d-.4)
        paint(a, 0xfcfdff, d-1.35)
        paint(a, 0xe4e9ee, (y < 4) * clip(d-1.4))
        return done(a)
    if kind == 'HOLDER':
        # Rolled aluminium lip around the insert, with a cut at each end to let the thumb in.
        paint(a, 0xf7fafb, d-.5)
        paint(a, 0x8e99a3, d-1.4)
        paint(a, 0x4a535b, d-2.5)
        paint(a, 0xf7f9ed, d-3.35)
        for u in (3, w-1):
            stamp(a, x, y, (u-1, 5, u+1, h-3), 0x49596f, .8)
            stamp(a, x, y, (u, 6, u+1, h-4), WHITE, .4)
        return done(a)
    if kind == 'PLATE':
        paint(a, 0xf8fafc, d-.5)
        paint(a, 0xced5dc, clip(d-.48)*clip(3.4-d))
        paint(a, 0xffffff, clip(d-.45)*clip(1.6-d))
        return done(a)
    if kind == 'GLASS':
        lcd(a, x, y, (2, 2, w, h), 3)
        return done(a)
    ramp = {
        'LETTER': [0xffffff, 0xf8faff, 0xe4e9f0, 0xf3f5f8],
        'SHIFT_KEY': [0xd8dce2, 0xbcc4d1, 0xacb4bf, 0xcad1db],
        'DARK': [0x487ec1, 0x2e61a5, 0x174988, 0x2159a5],
        'DEPTH': [0x112e56, 0x163b69, 0x174680, 0x1e5390],
        'KEY_DOWN': [0x8c9eaf, 0xabb8c5, 0xb6bfc8, 0xcbd2d7],
        'KEY': [0xf7f8fb, 0xd5d8db, 0xbfc4c8, 0xe4e7e9],
    }[kind]
    col = tones((y-1)/h, list(zip([.05, .42, .56, .98], ramp)))
    paint(a, col, d-.5)
    paint(a, 0x14253a if down else WHITE, clip(d-.5)*clip(1.55-d) * (.4 if down else .87) * (y < h-1))
    paint(a, WHITE if down else 0x212e38, clip(d-.5)*clip(2.-d)*(y >= h-1)*.29)
    return done(a)


def tab(kind):
    x, y = grid(64, 28)
    a = blank(64, 28)
    k = {'TAB': 'KEY', 'TAB_ON': 'DARK', 'TAB_DOWN': 'DEPTH'}[kind]
    a[:] = cap(k, 62, 25)
    return done(a)


def turned(r, down=False):
    """The lathe grain and the chamfer see different parts of the room."""
    w = r * 2 + 10
    x, y = grid(w, w)
    a = blank(w, w)
    dx, dy = x-w/2, y-w/2
    u, v = dx/r, (dy - (1 if down else -1))/r
    rad = np.hypot(u, v)
    angle = np.arctan2(v, u)
    beam = -(u*.58 + v*.81) / np.maximum(rad, .02)
    back = r - np.hypot(dx, dy)
    paint(a, 0x383d47, clip(back*.42 + 1.3) * (.50 if down else .34))
    paint(a, 0x363940, back + 1.8)
    paint(a, 0x82868a, back + .6)
    d = r - rad * r
    paint(a, 0x545b65, d+.46)
    paint(a, rgb(0xabb0b6) + (85*beam + 25*np.cos(4*angle))[..., None], d-.45)
    paint(a, 0x848a93, d-1.55)
    body = tones(v, [(-1., 0xf4f6f6), (-.43, 0xfdfcf9), (.09, 0xe9eaec), (.62, 0xbcbfc5), (1, 0xe3e6ea)])
    body += (np.cos(2*angle+1.) * 8 * rad + 2.2 * np.sin(d*2.6) + grain(x, y)*2 - 4*u)[..., None]
    if down:
        body = body*.84 + rgb(0x648cc2)*.12 - (53 * np.exp(-np.maximum(0., d - 2.) * .24))[..., None]
    paint(a, body, d-2.2)
    paint(a, WHITE, clip(d-2.25)*clip(3.55-d)*.66*clip(beam+.45))
    return done(a)


def diamond(w, held=False):
    x, y = grid(w, w)
    a = blank(w, w)
    u, v = x-w/2, y-w/2
    d = (w/2-1-np.abs(u)-np.abs(v)) * .707
    paint(a, 0x171e24, clip(d+1.3)*(v>0)*.38)
    paint(a, 0x172631, d+.78)
    paint(a, (rgb(0xe6ebf2 if not held else 0x518adb) - (76*(v>0)+33*(u>0))[..., None]), d-.2)
    paint(a, 0xffffff if not held else 0xb0e2ff, d-1.1)
    paint(a, 0xadb7c2 if not held else 0x315b9e, d-1.6)
    return done(a)


def screw(a, x, y, u, v, tilt):
    p, q = x-u, y-v
    d = 2.55 - np.hypot(p, q)
    paint(a, WHITE, .85*clip(d+1.1)*(q>0))
    paint(a, 0x616772, d+.45)
    paint(a, rgb(0xc9cdd1) - (18*(p+q))[..., None], d-.3)
    paint(a, 0x535966, clip(1 - np.abs(p*np.cos(tilt)+q*np.sin(tilt)))*clip(d-.12))


def ground(which):
    x, y = grid(320, 240)
    a = brushed(320, 240)
    if which == 'G_PLAY':
        lcd(a, x, y, (10, 33, 310, 76))
        for u, r in [(56, 33), (160, 46), (264, 33)]:
            radius = np.hypot(x-u, y-134)
            b = radius - r
            paint(a, WHITE, clip(4.9 - b)*.93)
            paint(a, 0x797d82, 4.-b)
            paint(a, rgb(0x555964) + (48 * (y-134)/r)[..., None], 3.-b)
            paint(a, 0x343940, 1.-b)
        for v in (83, 190):
            for u in (8, 312):
                screw(a, x, y, u, v, u+v)
        # Air slots punched in the sheet to the left and right of the transport.
        for u in (6, 314):
            for i in range(-5, 6):
                v = 134 + i * 4
                n = 4 - .07*i*i
                stamp(a, x, y, (u-n, v, u+n, v+2), WHITE, 1)
                stamp(a, x, y, (u-n, v-.7, u+n, v+1), 0x656972, .8)
        stamp(a, x, y, (0, 195, 320, 196), 0x848993)
        stamp(a, x, y, (0, 196, 320, 197), WHITE)
    elif which == 'G_KEYS':
        stamp(a, x, y, (5, 58, 315, 201), 0x656d76, 4)
        stamp(a, x, y, (6, 59, 314, 200), 0xc0c6d0, 4)
        lcd(a, x, y, (7, 204, 314, 235), 3)
    else:
        stamp(a, x, y, (7, 28, 313, 201), 0x6c7481, 1)
        stamp(a, x, y, (8, 29, 312, 200), 0xfafcff)
        lcd(a, x, y, (7, 204, 314, 235), 3)
    return done(a)


def masks():
    icons = starter()
    for n, s in [('S_PLAY', 34), ('M_PLAY', 10)]:
        icons[n] = Big(s, s).poly([(s*.16, s*.08), (s*.86, s*.5), (s*.16, s*.92)]).done()
    for n, s in [('S_PAUSE', 32), ('M_PAUSE', 10)]:
        icons[n] = Big(s, s).round(.15*s, .08*s, .40*s, .92*s, .07*s).round(.60*s, .08*s, .85*s, .92*s, .07*s).done()
    skip = Big(30, 24)
    for x in (1.1, 14.4):
        skip.poly([(x, 2), (x+14, 12), (x, 22)])
    icons.update(S_NEXT=skip.done(), S_PREV=skip.done()[:, ::-1],
                 STAR=star(8.4, 4.1, 18), STAR_OFF=clip(star(8.4, 4.1, 18)-star(5.4, 2.5, 18)),
                 STAR_ROW=star(5.3, 2.55, 12),
                 DOT=Big(12, 14).oval(.6, 9, 5.3, 13.1).box(4, 2, 5.3, 11).poly([(4, 2), (11, .6), (11, 4), (4, 5.3)]).box(9.7, 3, 11, 10).oval(6.2, 7.7, 11, 11.4).done(),
                 PLAYS=Big(16, 14).poly([(0, 4.5), (3.2, 4.5), (8, .8), (8, 13.2), (3.2, 9.5), (0, 9.5)])
                 .line([(9.3, 4), (11, 6), (11, 8), (9.3, 10)], 1.5).line([(11.3, 1.7), (14, 4.7), (14, 9.2), (11.3, 12.1)], 1.6).done(),
                 LENS=Big(16, 16).oval(0, 0, 11.9, 11.9).oval(2, 2, 9.9, 9.9, 0).line([(9, 9), (15.2, 15.2)], 2.7).done(),
                 GRIP=Big(12, 10).box(0, 1, 12, 2.5).box(0, 4, 12, 5.5).box(0, 7, 12, 8.5).done())
    return icons


def controls(g):
    for name in ('G_PLAY', 'G_LIST', 'G_KEYS'):
        g.sprite(name, ground(name), fmt='etc1')
    for name in ('KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'SLOT', 'LETTER', 'SHIFT_KEY', 'DEPTH', 'GLASS', 'HOLDER'):
        g.nine(name, cap(name), tuple(v+5 for v in RIM), fmt='rgba8')
    for name, r in dict(BIG=45, SIDE=32, ROUND=11).items():
        g.sprite(name, turned(r), fmt='rgba8')
        g.sprite(name + '_DOWN', turned(r, True), fmt='rgba8')
    for name in ('TAB_ON', 'TAB', 'TAB_DOWN'):
        g.sprite(name, tab(name), fmt='rgba8')
    for name, w in dict(KNOB=16, FADER=20, POINTER=12).items():
        g.sprite(name, diamond(w), fmt='rgba8')
        if name != 'POINTER':
            g.sprite(name+'_HELD', diamond(w, True), fmt='rgba8')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')
    # Move the soft shadow to luminance/alpha so all keys, signs and cells
    # share a single RGBA texture even while the list is being dragged.
    g.sprite('SPOT', tint(spot(), (25, 25, 25)), fmt='la8')
    for name, mask in masks().items():
        if name.startswith('S_') or name.startswith('M_'):
            g.sprite(name, engraved(mask, (49, 52, 58), light=(255, 255, 255), deep=.45), fmt='rgba8')
        else:
            g.sprite(name, tint(mask, (255, 255, 255)), fmt='rgba8')
