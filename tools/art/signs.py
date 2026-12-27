# SPDX-License-Identifier: MIT
"""Signs: play, star, battery... Set point by point at the size they have on the screen; what is round or turned is drawn eight times as
large and brought down.

    points(['#+ ', '###', '#+ '])               # a mask from rows of letters: # full, + half, . a quarter
    Big(34, 40).poly([(6, 4), (31, 20), (6, 36)]).done()        # the same from outlines, in points
    engraved(mask, (58, 42, 34))                # cut into something and filled with paint: picture with opacity
    starter()                                   # a mask for every sign a theme needs, plain: begin with these, then draw your own
"""
import math
import numpy as np
from PIL import Image, ImageDraw

K = 8


class Big:
    """A drawing in points of the screen, eight times as large; `v=0` cuts out"""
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

    def round(self, x0, y0, x1, y1, r, v=255):
        a = self._((x0, y0, x1, y1))
        self.d.rounded_rectangle((a[0], a[1], a[2] - 1, a[3] - 1), int(r * K), fill=v)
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


def points(rows):
    v = {' ': 0, '#': 1, '+': .55, '.': .25}
    w = max(map(len, rows))
    return np.array([[v[c] for c in r.ljust(w)] for r in rows], np.float32)


def tint(mask, c):
    """A mask in one colour, 0 to 255"""
    return np.concatenate([np.ones((*mask.shape, 3)) * np.array(c) / 255, mask[..., None]], 2)


def lay(a, b):
    """`b` over `a`"""
    o = b[..., 3:] + a[..., 3:] * (1 - b[..., 3:])
    return np.concatenate([(b[..., :3] * b[..., 3:] + a[..., :3] * a[..., 3:] * (1 - b[..., 3:])) / np.maximum(o, 1e-6), o], 2)


def moved(m, x, y):
    out = np.zeros_like(m)
    h, w = m.shape
    out[max(y, 0):h + min(y, 0), max(x, 0):w + min(x, 0)] = m[max(-y, 0):h - max(y, 0), max(-x, 0):w - max(x, 0)]
    return out


def engraved(m, paint, light=(255, 252, 240), dark=(16, 9, 6), lit=.85, deep=.55):
    """The lower right edge catches the light, the upper left one lies in shadow."""
    a, b = np.clip(moved(m, 1, 1) - m, 0, 1) * lit, np.clip(m - moved(m, 1, 1), 0, 1) * deep
    return lay(lay(tint(a, light), tint(m, paint)), tint(b, dark))


def star(r, inner, w):
    c = w / 2
    at = lambda i: (c + math.sin(math.radians(36 * i)) * (r if i % 2 == 0 else inner), c + .4 - math.cos(math.radians(36 * i)) * (r if i % 2 == 0 else inner))
    return Big(w, w).poly([at(i) for i in range(10)]).done()


def starter():
    on = Big(32, 26).poly([(3, 4), (14.5, 13), (3, 22)]).poly([(14, 4), (25.5, 13), (14, 22)]).box(26, 4, 29, 22).done()
    return dict(
        S_PLAY=Big(34, 40).poly([(6, 4), (31, 20), (6, 36)]).done(), S_PAUSE=Big(34, 40).box(6, 6, 14, 34).box(20, 6, 28, 34).done(),
        S_NEXT=on, S_PREV=on[:, ::-1],
        M_PLAY=points(['#+     ', '###+   ', '#####+ ', '#######', '#######', '#####+ ', '###+   ', '#+     ']), M_PAUSE=points(['###  ###'] * 9),
        STAR=star(7.2, 3.3, 17), STAR_OFF=np.clip(star(7.2, 3.3, 17) - star(4.9, 2.2, 17), 0, 1), STAR_ROW=star(4.8, 2.1, 11),
        PLAYS=points(['##     ', '####   ', '######+', '#######', '######+', '####   ', '##     ']),
        TICK=Big(14, 13).line([(2, 6.5), (5.4, 10.6), (12.2, 1.8)], 2.1).done(),
        DOT=points(['+##+', '####', '####', '+##+']),
        GRIP=points(['###########', '           ', '           ', '###########', '           ', '           ', '###########']),
        UP=points(['    #    ', '   ###   ', '  #####  ', ' ####### ', '#########', '   ###   ', '   ###   ', '   ###   ']),
        SHIFT=points(['    #    ', '   ###   ', '  #####  ', ' ####### ', '#########', '   ###   ', '   ###   ', '   ###   ', '   ###   ']),
        BACK=points(['    ##########', '   ###########', '  ####  ##  ##', ' ######    ###', '########  ####', ' ######    ###', '  ####  ##  ##', '   ###########', '    ##########']),
        K_ALBUM=Big(15, 12).oval(4.5, .8, 14.8, 11.2).oval(9, 5.3, 10.4, 6.7, 0).box(0, 0, 11, 12, 0).box(.4, .8, 10, 11.2).box(1.6, 2, 8.8, 10, 0).box(2.8, 6.6, 7.6, 7.8).done(),
        K_ARTIST=points(['   ##   ', '  ####  ', '  ####  ', '  ####  ', '   ##   ', '        ', ' +####+ ', '########', '########']),
        K_FOLDER=points([' ####      ', '######+    ', '########## ', '#        # ', '#        # ', '#        # ', '#        # ', '########## ']),
        BATTERY=points(['################### ', '#                 # ', '#                 ##', '#                 ##', '#                 ##', '#                 ##', '#                 ##', '#                 # ', '################### ']),
        BOLT=points(['   ##', '  ## ', ' ####', '  ## ', ' ##  ', '##   ']),
        PHONES=points(['   #####   ', '  #+   +#  ', ' #+     +# ', ' #       # ', '###     ###', '###     ###', '###     ###', '+##     ##+']),
        MOON=points(['  +###  ', ' ###+   ', '###+    ', '###     ', '###+    ', '####+  +', ' ######+', '  +###+ ']))
