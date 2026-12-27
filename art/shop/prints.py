# SPDX-License-Identifier: MIT
"""Flat things: signs engraved in metal or printed on paper, stamps, labels. Signs are set point by point at the size they have on
the screen; what is round or turned is drawn eight times as large and brought down."""
import math
import numpy as np
from PIL import Image, ImageDraw

K = 8
INK, RED, AMBER, CREAM = (52, 42, 40), (196, 70, 48), (250, 196, 90), (250, 244, 226)


class Big:
    """A drawing in points of the screen, eight times as large"""
    def __init__(self, w, h):
        self.im = Image.new('L', (w * K, h * K), 0)
        self.d = ImageDraw.Draw(self.im)
        self.w, self.h = w, h

    def _(self, v):
        return [int(round(a * K)) for a in v]

    def poly(self, pts, v=255):
        self.d.polygon([tuple(self._(p)) for p in pts], fill=v)
        return self

    def oval(self, x0, y0, x1, y1, v=255):
        a = self._((x0, y0, x1, y1))
        self.d.ellipse((a[0], a[1], a[2] - 1, a[3] - 1), fill=v)
        return self

    def box(self, x0, y0, x1, y1, v=255):
        a = self._((x0, y0, x1, y1))
        self.d.rectangle((a[0], a[1], a[2] - 1, a[3] - 1), fill=v)
        return self

    def line(self, pts, w, v=255):
        self.d.line([tuple(self._(p)) for p in pts], fill=v, width=int(w * K), joint='curve')
        return self

    def turn(self, a):
        self.im = self.im.rotate(-a, Image.BICUBIC)
        self.d = ImageDraw.Draw(self.im)
        return self

    def done(self):
        return np.asarray(self.im).reshape(self.h, K, self.w, K).mean((1, 3)) / 255


def tint(mask, c):
    return np.concatenate([np.ones((*mask.shape, 3)) * np.array(c) / 255, mask[..., None]], 2)


def lay(a, b):
    """b over a"""
    o = b[..., 3:] + a[..., 3:] * (1 - b[..., 3:])
    return np.concatenate([(b[..., :3] * b[..., 3:] + a[..., :3] * a[..., 3:] * (1 - b[..., 3:])) / np.maximum(o, 1e-6), o], 2)


def moved(m, x, y):
    out = np.zeros_like(m)
    h, w = m.shape
    out[max(y, 0):h + min(y, 0), max(x, 0):w + min(x, 0)] = m[max(-y, 0):h - max(y, 0), max(-x, 0):w - max(x, 0)]
    return out


def points(rows):
    """Signs written down as rows of letters: # full, + half, . a quarter"""
    v = {' ': 0, '#': 1, '+': .55, '.': .25}
    w = max(map(len, rows))
    return np.array([[v[c] for c in r.ljust(w)] for r in rows], np.float32)


def rim(m, n=2):
    return np.pad(m, n)


def engraved(m, deep=(58, 42, 34)):
    """Cut into metal and filled with dark paint: the lower right edge catches the light, the upper left one lies in shadow."""
    light = np.clip(moved(m, 1, 1) - m, 0, 1) * .85
    dark = np.clip(m - moved(m, 1, 1), 0, 1) * .55
    return lay(lay(tint(light, (255, 252, 240)), tint(m, deep)), tint(dark, (16, 9, 6)))


def signs():
    """Play, pause, back, on: for the big buttons"""
    play = Big(34, 40).poly([(6, 4), (31, 20), (6, 36)]).done()
    pause = Big(34, 40).box(6, 6, 14, 34).box(20, 6, 28, 34).done()
    on = Big(32, 26).poly([(3, 4), (14.5, 13), (3, 22)]).poly([(14, 4), (25.5, 13), (14, 22)]).box(26, 4, 29, 22).done()
    return dict(S_PLAY=engraved(play), S_PAUSE=engraved(pause), S_NEXT=engraved(on), S_PREV=engraved(on[:, ::-1]),
                M_PLAY=engraved(rim(points(['#+     ', '###+   ', '#####+ ', '#######', '#######', '#####+ ', '###+   ', '#+     ']))),
                M_PAUSE=engraved(rim(points(['###  ###'] * 9))))


def uneven(m, seed, a=.35):
    """Ink that did not take everywhere"""
    g = np.random.default_rng(seed)
    n = np.asarray(Image.fromarray((g.random((m.shape[0] // 2 + 1, m.shape[1] // 2 + 1)) * 255).astype(np.uint8)).resize(m.shape[::-1], Image.BICUBIC)) / 255.
    return m * np.clip(1.15 - a * 1.6 * n, 0, 1)


def star(r, inner, w, cx=None):
    c = cx or w / 2
    return Big(w, w).poly([(c + math.sin(math.radians(36 * i)) * (r if i % 2 == 0 else inner), c + .4 - math.cos(math.radians(36 * i)) * (r if i % 2 == 0 else inner)) for i in range(10)])


def small():
    out = {}
    full, hole = star(7.2, 3.3, 17).done(), star(4.9, 2.2, 17).done()
    foil = np.stack([np.clip(1.06 - .012 * (np.arange(17)[:, None] + np.arange(17)), 0, 1) * c for c in (.98, .74, .24)], 2)
    out['STAR'] = lay(tint(moved(full, 1, 1) * .35, (60, 34, 16)), np.concatenate([foil, full[..., None]], 2))
    out['STAR'] = lay(out['STAR'], tint(np.clip(star(5.2, 2.3, 17).done() - moved(star(5.2, 2.3, 17).done(), 1, 1), 0, 1) * .7, (255, 250, 214)))
    out['STAR_OFF'] = tint(np.clip(full - hole, 0, 1) * .8, (178, 146, 112))
    out['STAR_ROW'] = tint(star(4.8, 2.1, 11).done(), (222, 156, 52))
    out['PLAYS'] = tint(points(['##     ', '####   ', '######+', '#######', '######+', '####   ', '##     ']), (206, 84, 62))
    # a round mark of a rubber stamp with a tick: heard
    r = Big(22, 18).oval(1, 1, 21, 17).oval(2.6, 2.6, 19.4, 15.4, 0).line([(6.2, 9.4), (9.6, 12.4), (15.6, 5.6)], 2).turn(-9).done()
    out['STAMP'] = tint(uneven(r, 4), (196, 62, 52))
    # a tick in red pencil
    out['TICK'] = tint(uneven(Big(14, 13).line([(2, 6.5), (5.4, 10.6), (12.2, 1.8)], 2.1).done(), 7, .3), (206, 70, 50))
    out['GRIP'] = tint(points(['###########', '           ', '           ', '###########', '           ', '           ', '###########']), (120, 112, 102))
    # signs over the wall: battery, headphones, crescent
    out['BATTERY'] = points([' ################   ', '##################  ', '##              ##  ', '##              ####', '##              ####', '##              ####', '##              ##  ', '##################  ', ' ################   '])
    out['BOLT'] = points(['   ##', '  ## ', ' ####', '  ## ', ' ##  ', '##   '])
    out['PHONES'] = points(['   #####   ', '  #+   +#  ', ' #+     +# ', ' #       # ', '###     ###', '###     ###', '###     ###', '+##     ##+'])
    out['MOON'] = points(['  +###  ', ' ###+   ', '###+    ', '###     ', '###+    ', '####+  +', ' ######+', '  +###+ '])
    lamp = Big(9, 9).oval(1, 1, 8, 8).done()
    for name, c, shine in (('LAMP', (96, 74, 58), .35), ('LAMP_ON', (255, 158, 46), .95)):
        out[name] = lay(lay(tint(Big(9, 9).oval(0, 0, 9, 9).done() * .55, (60, 40, 28)), tint(lamp, c)), tint(Big(9, 9).oval(2.2, 2, 5, 4.6).done() * shine, (255, 246, 214)))
    # what a line is about: a record, a sleeve with its record, somebody, a folder
    rust = (178, 104, 74)
    q = Big(11, 11).oval(.5, .5, 10.5, 10.5).oval(3.4, 3.4, 7.6, 7.6, 0).oval(4.7, 4.7, 6.3, 6.3).done()
    out['GROOVE'] = tint(q * .75, rust)
    out['K_ALBUM'] = tint(Big(15, 12).oval(4.5, .8, 14.8, 11.2).oval(9, 5.3, 10.4, 6.7, 0).box(0, 0, 11, 12, 0).box(.4, .8, 10, 11.2).box(1.6, 2, 8.8, 10, 0).box(2.8, 6.6, 7.6, 7.8).done(), rust)
    out['K_ARTIST'] = tint(points(['   ##   ', '  ####  ', '  ####  ', '  ####  ', '   ##   ', '        ', ' +####+ ', '########', '########']), rust)
    out['K_FOLDER'] = tint(points([' ####      ', '######+    ', '########## ', '#        # ', '#        # ', '#        # ', '#        # ', '########## ']), rust)
    out['UP'] = points(['    #    ', '   ###   ', '  #####  ', ' ####### ', '#########', '   ###   ', '   ###   ', '   ###   ', '   ###   '])
    out['BACK'] = points(['    ##########', '   ###########', '  ####  ##  ##', ' ######    ###', '########  ####', ' ######    ###', '  ####  ##  ##', '   ###########', '    ##########'])
    out['CARET'] = np.ones((14, 1, 4)) * [1, .95, .84, 1]
    out['BLANK'] = np.ones((4, 4, 4))
    return out


def record():
    """What turns, and the paper sleeves of the shop"""
    n = 76
    y, x = np.mgrid[:n, :n] - (n - 1) / 2
    r, a = np.hypot(x, y) / (n / 2), np.arctan2(y, x)
    g = np.random.default_rng(3)
    wave = sum(g.uniform(.3, 1) * np.cos(k * a + g.uniform(0, 6.3) + g.uniform(-3, 3) * r) for k in (1, 2, 3, 5, 7))
    m = np.clip(wave * .35, 0, 1) * np.clip((r - .36) * 12, 0, 1) * np.clip((.97 - r) * 30, 0, 1)
    out = dict(SHEEN=tint(m * .30, (255, 240, 220)))
    d = 56
    out['DISC'] = tint(Big(d, d).oval(1, 1, d - 1, d - 1).done(), (255, 255, 255))
    p = Big(d, d).box(8, 38.5, 24, 40.5).box(32, 38.5, 48, 40.5).box(12, 42.5, 24, 44).box(32, 42.5, 40, 44)
    p.d.arc((4 * K, 4 * K, (d - 4) * K - 1, (d - 4) * K - 1), 0, 360, fill=255, width=K)
    p.d.pieslice((9 * K, 7 * K, (d - 9) * K - 1, (d - 11) * K - 1), 180, 360, fill=255)
    p.box(18, 14.5, 38, 17.5, 0).box(22, 20, 34, 22, 0).oval(24, 24, 32, 32, 0)
    out['PRINT'] = tint(p.done(), (255, 255, 255))
    # rim of the label, a little shade, the pressed ring around the middle; seen from the side like the record, about (28, 18.48)
    def rings(*r):
        q = Big(56, 37)
        for i, r in enumerate(r):
            q.oval(28 - r, 18.48 - r * .62, 28 + r, 18.48 + r * .62, 0 if i % 2 else 255)
        return q.done()
    out['LABEL_RIM'] = lay(tint(rings(26.8, 25.3), (24, 20, 20)), tint(rings(9, 8.2) * .28, (20, 12, 10)))
    out['DOT'] = tint(Big(40, 40).oval(1, 1, 39, 39).done(), (255, 255, 255))
    # a sleeve of the shop: a hole in the middle shows the label, a printed frame
    s = 120
    k = Big(s, s).box(0, 0, s, s).oval(s / 2 - 21, s / 2 - 21, s / 2 + 21, s / 2 + 21, 0).done()
    f = Big(s, s).box(6, 6, s - 6, s - 6).box(8, 8, s - 8, s - 8, 0).oval(s / 2 - 28, s / 2 - 28, s / 2 + 28, s / 2 + 28).oval(s / 2 - 26, s / 2 - 26, s / 2 + 26, s / 2 + 26, 0).done()
    c = np.ones((s, s, 3)) * (1 - .32 * f[..., None])
    c *= 1 - .05 * np.asarray(Image.fromarray((g.random((s // 3, s // 3)) * 255).astype(np.uint8)).resize((s, s), Image.BICUBIC))[..., None] / 255.
    out['KRAFT'] = np.concatenate([c, k[..., None]], 2)
    y, x = np.mgrid[:32, :32] - 15.5
    out['SPOT'] = tint(np.clip(1 - np.hypot(x, y) / 15.5, 0, 1) ** 1.3, (38, 20, 12))
    return out


def scale():
    """The way of a slider in a metal front: a slot, and lines on both sides, 24 half decibels apart from the next, engraved"""
    w, h = 29, 110
    m = Big(w, h)
    for i in range(9):
        y, n = 7 + 12 * i, 11 if i == 4 else 9 if i in (0, 8) else 6.5
        m.box(14.5 - n - 1, y, 14.5 - 4, y + 1).box(14.5 + 4, y, 14.5 + n + 1, y + 1)
    a = engraved(m.done() * .75)
    s = Big(w, h)
    s.d.rounded_rectangle((13 * K, 2 * K, 16 * K, 109 * K), 1.5 * K, fill=255)
    s = s.done()
    a = lay(a, tint(np.clip(moved(s, 1, 1) - s, 0, 1) * .8, (255, 252, 240)))
    return lay(lay(a, tint(s, (34, 24, 19))), tint(np.clip(s - moved(s, 1, 0), 0, 1) * .6, (8, 4, 3)))


def wear():
    """Where the corners and edges of a real sleeve are rubbed"""
    g = np.random.default_rng(3)
    h, w = 108, 120
    y, x = np.mgrid[:h, :w]
    e = np.minimum(np.minimum(x - 1, w - 2 - x), np.minimum(y - 1, h - 2 - y)).astype(float)
    corner = np.minimum(np.minimum(np.hypot(x, y), np.hypot(w - 1 - x, y)), np.minimum(np.hypot(x, h - 1 - y), np.hypot(w - 1 - x, h - 1 - y)))
    z = np.asarray(Image.fromarray((g.random((h // 5 + 1, w // 5 + 1)) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)) / 255. + (g.random((h, w)) - .5) * .5
    m = np.clip(1.4 - e, 0, 1) * np.clip(z * 2.2 - .9, 0, 1) * .45 + np.clip(7 - corner, 0, 4) / 4 * np.clip(z * 1.8 - .5, 0, 1) * .6
    return tint(np.where(e >= 0, np.clip(m, 0, 1), 0), (240, 228, 202))


def boxes():
    """Boxes of a printed form: empty, stamped full; a stroke of a marker; the slot of the time line. With their corners."""
    out = {}
    w, h = 40, 18
    frame = Big(w, h).box(1, 1, w - 1, h - 1).box(2, 2, w - 2, h - 2, 0).done()
    out['FORM_BOX'] = tint(frame * .75, (188, 160, 120)), (4, 4, 4, 4)
    full = Big(w, h)                                        # a stamp: full, a little paler here and there, soft corners
    full.d.rounded_rectangle((K * .7, K * .7, (w - .7) * K, (h - .7) * K), 1.6 * K, fill=255)
    m = uneven(full.done(), 12, .12) * .96
    m[4:-4, 4:-4] = m[4:-4, 4:-4].mean()
    out['FORM_FULL'] = tint(m, (196, 62, 52)), (4, 4, 4, 4)
    g = np.random.default_rng(12)
    m = np.ones((22, 48))
    m[0], m[-1] = .55, .7
    for y in range(22):                                     # the pen starts and stops a little unevenly
        a, b = 2 + 1.4 * math.sin(y * .9) + g.random(), 45 + 1.6 * math.sin(y * .7 + 1) + g.random()
        m[y] *= np.clip(np.arange(48) - a, 0, 1) * np.clip(b - np.arange(48), 0, 1)
    out['MARKER'] = tint(m * .62, (255, 226, 92)), (6, 3, 7, 3)
    s = np.zeros((9, 16, 4))
    q = Big(16, 9)
    q.d.rounded_rectangle((0, K, 16 * K, 8 * K), 3 * K, fill=255)
    m = q.done()
    s = lay(tint(moved(m, 0, 1) * .8, (255, 253, 244)), tint(m, (120, 92, 70)))
    s = lay(s, tint(m * np.clip(moved(1 - m, 0, 2) + (np.arange(9)[:, None] < 3), 0, 1) * .45, (40, 24, 16)))
    out['SLOT'] = s, (4, 4, 4, 4)
    # frame printed on a card, its corners cut in like those of an old label
    q = Big(24, 24)
    e = K // 2
    a, b, r = 2 * K + e, 22 * K - e, 4 * K
    for x0, y0, x1, y1 in ((a + r, a, b - r, a), (a + r, b, b - r, b), (a, a + r, a, b - r), (b, a + r, b, b - r)):
        q.d.line((x0, y0, x1, y1), fill=255, width=K)
    for x, y, t in ((a, a, 0), (b, a, 90), (b, b, 180), (a, b, 270)):
        q.d.arc((x - r - e, y - r - e, x + r + e - 1, y + r + e - 1), t, t + 90, fill=255, width=K)
    out['FRAME'] = q.done(), (8, 8, 8, 8)
    # a dark window let into metal
    w = 24
    glass = np.ones((w, w, 4)) * np.array([.105, .080, .068, 1])
    y, x = np.mgrid[:w, :w]
    near, off = np.minimum(x, y), np.minimum(w - 1 - x, w - 1 - y)
    glass[near < 1] = (.24, .19, .15, 1)
    glass[(near >= 1) & (near < 3)] = (.055, .038, .030, 1)
    glass[off < 1] = (1, .97, .88, .9)
    for i, j in ((0, 0), (0, -1), (-1, 0), (-1, -1)):
        glass[i, j, 3] = 0
    out['GLASS'] = glass, (6, 6, 6, 6)
    out['DASHES'] = tint(points(['####  ']) * .8, (150, 140, 128)), (0, 0, 0, 0)
    return out
