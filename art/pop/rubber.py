# SPDX-License-Identifier: MIT
"""Soft tooling for the headphone set. All distances are in display points."""
from math import cos, sin, pi
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageChops

S = 4
INK, STEEL, JAM, RED, SEA, MINT, EGG, MILK = '142949 647D94 FC3865 B71145 009D91 5AE8C3 FFC436 FFF5D9'.split()


def curve(*p):
    t = np.linspace(0, 1, 48)[:, None]
    a = np.array(p)
    while a.shape[0] > 1:
        a = a[:-1, None] * (1-t) + a[1:, None] * t if a.ndim == 2 else a[:-1] * (1-t) + a[1:] * t
    return list(map(tuple, a[0]))


def shade(color, k):
    return ''.join('%02X' % min(255, round(k * int(color[i:i+2], 16))) for i in (0, 2, 4))


class Mold:
    def __init__(self, w, h, color=None):
        self.size = w, h
        self.mirror = False
        self.im = Image.new('RGBA', (w*S, h*S), '#'+color if color else None)

    def finish(self, grit=0):
        a = self.im.resize(self.size, Image.Resampling.LANCZOS)
        if not grit:
            return a
        ar = np.array(a)
        noise = np.random.default_rng(12).normal(0, grit, ar.shape[:2])
        ar[..., :3] = np.clip(ar[..., :3]+noise[..., None], 0, 255)
        return Image.fromarray(ar)

    def draw(self, shape, box, color, r=0, *, bevel=0, cast=0, fade=1, recessed=False, shine=.52):
        if self.mirror:
            if shape in ('polygon', 'line'):
                box = [(self.size[0]-x,y) for x,y in box]
            else:
                x,y,u,v = box
                box = (self.size[0]-u,y,self.size[0]-x,v)
        mask = Image.new('L', self.im.size)
        d = ImageDraw.Draw(mask)
        if shape in ('polygon', 'line'):
            xy = [(round(x*S), round(y*S)) for x, y in box]
            if shape == 'line':
                d.line(xy, 255, width=round(r*S), joint='curve')
            else:
                d.polygon(xy, 255)
        else:
            x, y, u, v = (round(n*S) for n in box)
            if shape == 'disk':
                d.ellipse((x, y, u-1, v-1), 255)
            else:
                d.rounded_rectangle((x, y, u-1, v-1), round(S*r), 255)
        if not (bevel or cast):
            self.im.paste('#'+color, mask=mask if fade == 1 else mask.point(lambda a: a*fade))
            return
        bounds = mask.getbbox()
        if not bounds:
            return
        x, y, u, v = bounds
        pad = round(S*(max(bevel, cast*2)+2))
        loc = x-pad, y-pad, u+pad, v+pad
        m = mask.crop(loc)
        def shift(m, dx, dy):
            return ImageChops.offset(m, round(dx*S), round(dy*S))
        if cast:
            z = shift(m.filter(ImageFilter.GaussianBlur(S*cast*.55)), cast*.48, cast*.84)
            shadow = Image.new('RGBA', m.size, '#081831')
            shadow.putalpha(z.point(lambda i: .48*i))
            self.im.alpha_composite(shadow, loc[:2])
        part = Image.new('RGBA', m.size, '#'+color)
        if bevel:
            # Lip faces the light on the upper left. A punched hole reverses it.
            for size, strength in ((bevel, .67), (.48, .33)):
                smooth = m.filter(ImageFilter.GaussianBlur(size*S*.43))
                for sign, tint in ((-1, '07152B'), (1, 'FFFFF2')):
                    k = sign*size*(-1 if recessed else 1)
                    edge = ImageChops.invert(shift(smooth, .54*k, .86*k))
                    part.paste('#'+tint, mask=edge.point(lambda i: i*strength*shine))
        part.putalpha(m if fade == 1 else m.point(lambda i: i*fade))
        self.im.alpha_composite(part, loc[:2])

    def rect(self, b, c, r=0, **k):
        self.draw('rect', b, c, r, **k)

    def oval(self, b, c, **k):
        self.draw('disk', b, c, **k)

    def dot(self, x, y, r, c, **k):
        self.oval((x-r, y-r, x+r, y+r), c, **k)

    def line(self, p, w, c, **k):
        self.draw('line', p, c, w, **k)

    def poly(self, p, c, **k):
        self.draw('polygon', p, c, **k)

    def cable(self, points, w, color):
        self.line(points, w, shade(color, .6), cast=w*.58)
        self.line([(x-.25, y-.6) for x, y in points], w-.9, color, bevel=w*.29)
        self.line([(x-.45, y-w*.19) for x, y in points], .55, 'FFFFFF', fade=.46)


def pimples(m, x, y, count, step, radius, color):
    for i in range(count):
        m.dot(x+i*step, y, radius, color, bevel=radius*.76, recessed=True)


def remote(page):
    m = Mold(320, 240, 'C7F0E3')
    m.rect((-4, 0, 324, 29), '064A56', bevel=3, recessed=True)
    if page == 'PLAY':
        m.rect((-7, 78, 327, 194), '063A48', 6, bevel=3, recessed=True)
        m.rect((-7, 81, 327, 190), '009889', 6, bevel=6)
        for x, y, r, c in [(-4, 110, 21, EGG), (18, 176, 9, MINT), (75, 92, 4, MILK),
                            (100, 105, 9, JAM), (100, 158, 6, EGG), (78, 178, 14, '15CCAE'),
                            (222, 95, 11, MINT), (216, 154, 4, MILK), (234, 173, 7, JAM),
                            (300, 98, 6, EGG), (322, 159, 18, EGG)]:
            m.dot(x, y, r, c, bevel=min(3, r*.4), cast=2)
        for x, radius in [(56, 34), (160, 47), (264, 34)]:
            for j, c in [(4, '6DE3B8'), (2, '074753'), (0, INK)]:
                m.rect((x-radius-j, 134-radius-j, x+radius+j, 134+radius+j), c, radius*.66+j,
                       bevel=2, recessed=j != 4)
        for x in (16, 276):
            for i, c in enumerate([JAM, EGG, SEA]):
                m.rect((x+i*11, 196, x+i*11+9, 199), c, 1)
    elif page == 'LIST':
        m.rect((5, 28, 315, 202), 'F5FFF7', 5, bevel=2.7, recessed=True)
        for x in (0, 317):
            m.rect((x, 32, x+3, 197), SEA, 1, bevel=1)
        m.rect((-5, 202, 325, 246), '075862', bevel=3)
        m.rect((6, 204, 314, 235), 'D7F6E8', 4, bevel=2, recessed=True)
        for i, c in enumerate([JAM, EGG, SEA]):
            m.dot(306, 212+i*7, 2, c, bevel=1)
    else:
        m.rect((-5, 28, 325, 244), '14998E', bevel=4)
        m.rect((-5, 29, 325, 58), MINT, bevel=2)
    return m.finish(1.8)


def pad(r, down):
    m = Mold(2*r+10, 2*r+10)
    c = JAM if r != 32 else MILK
    corner = r*.66
    for z, tint in [(4, shade(c, .45)), (2, shade(c, .8)), (0, c)]:
        dy = z*(.25 if down else 1)+(3 if down else 0)
        m.rect((5, 3+dy, 5+2*r, 3+dy+2*r), tint, corner, bevel=max(1, r*.22), cast=1 if z else 0)
    m.line([(r*.74, 6+3*down), (r*1.18, 6+3*down)], 1, 'FFFFFF', fade=.62)
    if r > 15:
        pimples(m, r-2, 2*r-5+3*down, 3, 7, 1.5, shade(c, .85))
    return m.finish(2)


def tooling(g):
    for page in ['PLAY', 'KEYS', 'LIST']:
        g.sprite('G_'+page, remote(page), fmt='etc1')
    for key, c in [('KEY', 'FFFAE8'), ('KEY_DOWN', '8EEBCC'), ('PLATE', 'F6FFF6'), ('DARK', '006960'),
                   ('SLOT', 'BBDDCF'), ('STRIP', 'FCFFF6'), ('PICK', '77EBCB'), ('MINT', '77EBCB'), ('QUEUE', 'FFF4D2')]:
        m = Mold(43, 31)
        slot = key == 'SLOT'
        if not slot:
            m.rect((3, 5, 39, 28), shade(c, .58 if key in ('KEY', 'DARK') else .8), 4, cast=1.4)
        m.rect((3, 3+int(key=='KEY_DOWN'), 39, 26), c, 4, bevel=2.7, recessed=slot or key=='KEY_DOWN')
        if key == 'STRIP':
            for x in (6, 36):
                m.rect((x-2, 6, x+2, 23), 'BBDDD7', 2, bevel=1)
        if key == 'PICK':
            for x, sign in [(6, 1), (36, -1)]:
                m.rect((x-3, 6, x+3, 23), JAM, 3, bevel=1.7)
                u = x+sign*2
                m.rect((u-1.5, 5, u+1.5, 24), INK, 1.5, bevel=1)
                m.dot(x-sign, 10, 1, MILK, fade=.8)
        g.nine(key, m.finish(), (11, 8, 12, 9), fmt='rgba8')
    for n, color, side in [('L_EAR', JAM, 1), ('R_EAR', MINT, -1)]:
        m = Mold(30, 32)
        m.mirror = side < 0
        m.rect((3, 3, 22, 29), color, 9, bevel=4, cast=1.5)
        m.rect((14, 2, 26, 30), INK, 6, bevel=3)
        m.oval((20, 7, 26, 25), '061324', bevel=1.75, recessed=True)
        for y in (11,15,19):
            m.dot(9,y,1.25,shade(color,.54),bevel=1)
        g.sprite(n, m.finish(), fmt='rgba8', page='channels')
    m = Mold(14, 26)
    m.cable(curve((6, -4), (6, 9), (15, 4), (12, 13)) + curve((12, 13), (11, 21), (6, 16), (6, 29)), 3.5, INK)
    g.sprite('LOOP', m.finish(), fmt='rgba8')
    m = Mold(22, 22)
    m.rect((3, 3, 19, 19), INK, 5, bevel=3, cast=2)
    m.rect((5, 2, 17, 18), EGG, 4, bevel=2)
    for y in [6, 9, 12]:
        m.rect((8, y, 14, y+1.5), 'BF6923', .5, bevel=.6, recessed=True)
    g.sprite('KEEPER', m.finish(), fmt='rgba8')
    for name, r in [('BIG', 45), ('SIDE', 32), ('ROUND', 11)]:
        for down in (False, True):
            g.sprite(name+('_DOWN' if down else ''), pad(r, down), fmt='rgba8')
    for n, c in [('TAB', 'C2F1DF'), ('TAB_DOWN', '7CC5B1'), ('TAB_ON', '006A65')]:
        m = Mold(64, 28, '074353')
        m.rect((1, 1 if n == 'TAB_ON' else 3, 63, 31), c, 6, bevel=3, recessed=n=='TAB_DOWN')
        m.rect((21, 2 if n == 'TAB_ON' else 4, 43, 4 if n == 'TAB_ON' else 5),
               MINT if n == 'TAB_ON' else 'FBFFEE', 1)
        g.sprite(n, m.finish(1), fmt='rgba8', page='tabs')
    for n, c in [('KNOB', MILK), ('FADER', JAM), ('BEAD', MINT), ('HOT', JAM), ('GOLD', EGG)]:
        m = Mold(18, 18)
        m.dot(9, 9, 7, INK, cast=1)
        m.dot(9, 8.5, 6.2, c, bevel=3)
        m.dot(7, 6, 1.2, 'FFFFFF', fade=.79)
        if n == 'FADER':
            m.rect((4, 8, 14, 9), MILK)
        g.sprite(n, m.finish(), fmt='rgba8')
