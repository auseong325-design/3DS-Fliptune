# SPDX-License-Identifier: MIT
"""Cut glass, the turned bezels and their captive buttons. All dimensions in screen points."""
from math import cos, sin, pi
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

RED = '#fc3453'
N = 4


class Plate:
    def __init__(self, w, h, colour=None):
        self.im = Image.new('RGBA', (w*N, h*N), colour)
        self.pen = ImageDraw.Draw(self.im)

    def box(self, x, y, w, h, fill, r=0):
        self.pen.rounded_rectangle((round(x*N), round(y*N), round((x+w)*N)-1, round((y+h)*N)-1),
                                   round(r*N), fill)

    def oval(self, x, y, a, b, fill):
        self.pen.ellipse(((x-a)*N, (y-b)*N, (x+a)*N-1, (y+b)*N-1), fill)

    def line(self, pts, col, width=1):
        self.pen.line([(x*N, y*N) for x, y in pts], col, max(1, round(width*N)), joint='curve')

    def poly(self, pts, col):
        self.pen.polygon([(x*N, y*N) for x, y in pts], col)

    def paste(self, image, x, y):
        self.im.alpha_composite(image.convert('RGBA'), (round(x*N), round(y*N)))

    def shade(self, xy, blur=3, opacity=160):
        s = Image.new('RGBA', self.im.size)
        ImageDraw.Draw(s).rounded_rectangle(tuple(round(c*N) for c in xy), 3*N, (0, 0, 0, opacity))
        self.paste(s.filter(ImageFilter.GaussianBlur(blur*N)), 0, 0)

    def finish(self):
        return self.im.resize(tuple(d//N for d in self.im.size), Image.Resampling.LANCZOS)


def coords(w, h):
    y, x = np.mgrid[0:h*N, 0:w*N].astype('f')
    return (x + .5)/N, (y + .5)/N


def film(a, mask=None):
    a = np.clip(a, 0, 255).astype('uint8')
    i = Image.fromarray(a)
    if mask is not None:
        i.putalpha(Image.fromarray(np.where(mask, 255, 0).astype('uint8')))
    return i


def chrome(a):
    # The window, its dark mullion, and a red reflection from the button.
    return np.interp(np.cos(a+2.28), [-1, -.96, -.82, -.57, -.52, -.1, .28, .59, .8, .94, 1],
                     [156, 83, 41, 75, 25, 19, 66, 192, 78, 147, 247])


def dial(radius, pushed):
    c = radius+2
    d = Plate(c*2, c*2)
    x, y = coords(c*2, c*2)
    u, v = x-c, y-c
    r, a = np.hypot(u, v), np.arctan2(v, u)
    metal = chrome(a)
    small = radius < 20
    k = radius - r
    face = np.hypot(u, v-int(pushed))
    rim = 2 if small else 4
    cut = radius-rim
    t = (u*.24 + v)/cut
    base = 16 + 7*np.cos(a+2.2) + 5*(r/c)**2 + 3*np.cos(r*5.4)
    base += (t < -.31 + .12*(u/c)**2) * (18 - t*6)
    b = np.select([k < .8, k < 1.4, k < rim-.6, k < rim+.4,
                   face > cut-1, face > cut-2.3],
                  [metal*.64, 13, metal, 7, 13 if pushed else metal*.8, 6], base*(.61 if pushed else 1))
    rgb = b[..., None]*[1.01, .98, 1.08]
    ring = (k >= 1.45) & (k < rim-.52)
    rgb[ring] = np.minimum(255, (np.array([147, 6, 32]) + metal[..., None]*[.79, .34, .31])[ring])
    d.paste(film(rgb, k>=0), 0, 0)
    return d.finish()


def key(w, h, kind):
    # A straight centre between four unscaled corners.
    d = Plate(w+2, h+3)
    slot = kind == 'SLOT'
    down = kind == 'KEY_DOWN'
    red = kind in ('DARK', 'KEY_DOWN')
    plate = kind == 'PLATE'
    d.box(.5, 1, w+1, h+1.5, '#070408', 3)
    d.box(1, 1, w, h, '#0a080e' if slot or down else '#91888d', 2)
    d.box(1.5, 1.6, w-1, h-.7, '#504955' if slot else '#1b151f', 2)
    d.box(2, 2, w-2, h-2, '#0e0a10' if slot else '#7a1124' if red else '#1f1c23', 1)
    if not slot:
        d.box(2, 2, w-2, 3, '#a22339' if red else '#3e3842', 1)
        d.box(2, h-2, w-2, 1, '#ff6265' if red or plate else '#4c434e')
        if plate:
            for x in [3, w-4]:
                d.box(x, 3, 2, h-5, '#0c080b')
                d.box(x, 3, .7, h-5, '#d6796e')
    return d.finish(), (6, 5, 6, 6)


def tab(on, down):
    d = Plate(64, 28, '#0b070b')
    d.box(0, 1, 63.5, 25, '#891527' if on else '#36101b' if down else '#211e26')
    d.box(0, 1, 63.5, 7, '#aa2436' if on else '#39343c')
    d.box(0, 1, 63.5, .6, '#766a74')
    d.box(0, 25, 64, 1.5, RED if on else '#4a3845')
    if on:
        d.box(10, 25, 44, 1, '#ffd4b1')
    return d.finish()


def screw(d, x, y, a=.68):
    for r, k, col in [(2.7, .4, '#6b5d68'), (2.7, 0, '#070509'), (1.9, 0, '#968888'), (1.7, .3, '#53454c')]:
        d.oval(x, y+k, r, r, col)
    u, v = cos(a)*1.8, sin(a)*1.8
    d.line([(x-u, y-v), (x+u, y+v)], '#1a1518', .9)


def chassis(d, y, h):
    d.box(0, y, 320, h, '#060407')
    for x in (1, 313):
        d.box(x, y+1, 6, h-2, '#4a4247')
        d.box(x+1, y+1, 4, h-2, '#19141a')
        d.box(x+1, y+12, 2, h-25, '#89767a')
        d.box(x+1, y+16, 1, h-47, '#d7b2a6')
        d.box(x+4, y+6, 1, h-17, '#94182e')
        screw(d, x+3, y+6)
        screw(d, x+3, y+h-7, 2)
    d.box(8, y, 304, h, '#241f27')
    d.box(8, y, 304, 1, '#96828b')
    d.box(9, y+1, 302, 1, '#433644')
    d.box(9, y+h-2, 302, 1, '#744251')


def lower(page):
    d = Plate(320, 240, '#171319')
    chassis(d, 28, 212 if page == 'KEYS' else 173)
    if page == 'PLAY':
        d.box(9, 30, 302, 45, '#0e0a10')
        d.box(8, 75, 304, 124, '#100c13')
        d.poly([(8, 76), (197, 76), (86, 199), (8, 199)], '#2c2930')
        d.poly([(206, 76), (224, 76), (113, 199), (95, 199)], '#252129')
        d.box(8, 75, 304, 1, '#65535c')
        d.box(8, 77, 304, 1, '#050408')
        d.shade((116, 95, 208, 185), 7)
        for i in range(72):
            a = i*pi/36
            d.line([(160+cos(a)*r, 134+sin(a)*r) for r in [48, 53 if i%6 == 0 else 50]],
                   '#e99888' if i%6 == 0 else '#85737c', .85)
        for x in [56, 264]:
            d.shade((x-31, 107, x+35, 171), 4)
            d.box(x-34, 100, 68, 69, '#9a8e92', 8)
            d.box(x-34, 100, 68, 68, '#080609', 8)
            for j in range(-2, 3):
                d.oval((x+160)/2 - (7 if x < 160 else -7), 134+j*7, 1, 1, RED if not j else '#b8324d')
    else:
        d.poly([(8, 29), (223, 29), (78, 199), (8, 199)], '#2b272f')
        if page == 'LIST':
            d.box(8, 202, 304, 34, '#151116')
            d.box(8, 202, 304, 1, '#73636d')
            d.box(9, 203, 302, 1, '#310815')
    for x in (0, 316):
        d.box(x, 202, 4, 36, '#584953')
        d.box(x+1, 202, 1, 36, '#ba9794')
    d.box(4, 237, 312, 1, '#6b333e')
    return d.finish()


def side(down):
    d = Plate(68, 68)
    y = 3 if down else 1
    d.box(2, y, 64, 65, '#160d14' if down else '#524854', 6)
    d.box(2, y, 64, 63, '#160c13' if down else '#94868b', 6)
    d.box(2.7, y+1, 62.6, 62, '#17141b', 5)
    d.box(3.5, y+1.5, 61, 24, '#24191c' if down else '#35313a', 5)
    d.box(3.5, y+16, 61, 11, '#24191c' if down else '#35313a')
    d.box(19, y+52, 30, 1, RED if down else '#86233c')
    d.box(19, y+53, 30, .6, '#080509')
    return d.finish()
