# SPDX-License-Identifier: MIT
"""Stride. Cut enamel, folded aluminium, split leaves and screen print."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageColor

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, star, tint

N = 4
INK, SEA, RED, SUN, MILK = '#172d37', '#137c70', '#ce482a', '#ecbb4a', '#fcf5df'
STEEL, BLACK = '#94a5a4', '#08161d'
rng = np.random.default_rng(10)


def mix(a, b, t):
    p, q = (np.array(ImageColor.getrgb(c)) for c in (a, b))
    return '#%02x%02x%02x' % tuple(np.rint(p * (1-t) + q*t).astype(int))


def pts(xy):
    return tuple(round(v*N) for v in xy)


class Plate:
    def __init__(self, w, h, c=None):
        self.size = w, h
        self.im = Image.new('RGBA', (N*w, N*h), c)
        self.d = ImageDraw.Draw(self.im)

    def rect(self, x, y, w, h, c, r=0):
        self.d.rounded_rectangle(pts((x, y, x+w-1/N, y+h-1/N)), round(N*r), fill=c)

    def line(self, xy, c, w=1):
        self.d.line(pts(xy), fill=c, width=round(N*w), joint='curve')

    def poly(self, xy, c):
        self.d.polygon(pts(xy), fill=c)

    def dot(self, x, y, r, c):
        self.d.ellipse(pts((x-r, y-r, x+r, y+r)), fill=c)

    def shadow(self, x, y, w, h, blur=2, alpha=145):
        mask = Image.new('L', self.im.size)
        ImageDraw.Draw(mask).rectangle(pts((x, y, x+w, y+h)), fill=alpha)
        self.im.paste((8, 17, 23, 255), mask=mask.filter(ImageFilter.GaussianBlur(N*blur)))

    def screw(self, x, y, k=1):
        for dx, dy, r, c in [(.5, 1, 3.3, BLACK), (0, 0, 3, STEEL), (-.2, -.4, 2.4, MILK),
                             (.3, .6, 2.1, '#8c9389')]:
            self.dot(x+dx, y+dy, r, c)
        self.line((x-1.7, y+k, x+1.7, y-k), INK, 1.2)

    def lip(self, x, y, w, h, c, d=2):
        self.rect(x, y, w, h+d, BLACK, 1)
        self.rect(x+.5, y+.5, w-1, h+d-1, mix(c, BLACK, .56), 1)
        self.rect(x+.5, y+.5, w-1.5, h-1.25, mix(c, 'white', .68), 1)
        self.rect(x+1.5, y+1.5, w-2.75, h-2.5, c, .7)
        if w > 4:
            self.rect(x+2, y+h-2, w-4, .75, mix(c, 'white', .24))

    def finish(self, grain=0, fall=0):
        im = self.im.resize(self.size, Image.Resampling.LANCZOS)
        if not grain and not fall:
            return im
        a = np.array(im)
        y, x = np.mgrid[0:self.size[1], 0:self.size[0]]
        light = (1 - x/self.size[0] - y/self.size[1])*fall + rng.normal(0, grain, x.shape)
        a[:, :, :3] = np.clip(a[:, :, :3]+light[:, :, None], 0, 255)
        return Image.fromarray(a)


def deck(page):
    p = Plate(320, 240, INK)
    p.lip(-4, 26, 328, 214, '#e1e0cf')
    p.rect(0, 28, 320, 2, SEA)
    p.rect(0, 30, 4, 210, RED)
    p.rect(316, 30, 4, 210, SEA)
    if page == 'PLAY':
        p.lip(7, 30, 306, 45, MILK)
        p.lip(-12, 78, 344, 114, INK)
        # Stripes continue below the three throats of the keys.
        for x, c, w in [(0, SUN, 21), (24, SEA, 12), (242, '#205853', 74), (319, SUN, 9)]:
            p.poly((x, 80, x+w, 80, x+w-72, 190, x-72, 190), c)
        for x, y, r in [(56, 134, 35), (160, 134, 48), (264, 134, 35)]:
            p.shadow(x-r+2, y-r+4, 2*r, 2*r, 3, 180)
            for i, c in [(2, '#67767a'), (1, '#b8bfba'), (0, BLACK), (-2, '#041116')]:
                p.rect(x-r-i, y-r-i, 2*r+2*i, 2*r+2*i, c, 2)
        for x in (8, 312):
            for y in (87, 183):
                p.screw(x, y, 1 if x+y < 300 else -1)
        p.rect(8, 198, 304, 36, INK, 1)
        p.rect(8, 234, 304, 1, MILK)
    elif page == 'LIST':
        p.lip(6, 30, 308, 170, MILK)
        p.rect(8, 52, 304, 2, SEA)
        p.lip(6, 202, 308, 34, '#fffbeb')
        p.rect(303, 204, 9, 29, SEA)
        p.poly((303, 204, 312, 204, 303, 221), SUN)
    else:
        p.lip(5, 30, 310, 207, INK)
        p.rect(7, 56, 306, 4, RED)
        p.poly((208, 56, 314, 56, 314, 60, 202, 60), SUN)
    return p.finish(2.1, 9)


def press(size, down, c):
    p = Plate(size+10, size+10)
    x, y = 5, 3+4*down
    p.lip(x, y, size, size-4, c, 6-4*down)
    p.rect(x+2, y+2, size-4, 1.5, mix(c, MILK, .42))
    p.rect(x+2, y+3.5, size-4, 2, mix(c, MILK, .12))
    p.poly((x+2, y+5, size*.86, y+5, x+2, size*.68), mix(c, MILK, .055))
    if down:
        p.rect(x+1, y, size-2, 3, mix(c, BLACK, .45))
    elif size > 30:
        for i in (-1,0,1):
            t=x+size*.5+i*9
            p.rect(t-3,y+size-8,6,1,mix(c,BLACK,.27))
            p.rect(t-3,y+size-7,6,1,mix(c,MILK,.21))
    return p.finish(2, 11)


def desk(g):
    for page in ('PLAY', 'LIST', 'KEYS'):
        g.sprite('G_'+page, deck(page), fmt='etc1')
    for name, c in [('KEY', '#f5f3de'), ('KEY_DOWN', '#b9c6bd'), ('PLATE', MILK), ('DARK', INK),
                    ('SLOT', '#b5c6be'), ('SLIP', '#fffcf0'), ('PICK', SUN), ('TAG', RED)]:
        p = Plate(39, 28)
        if name == 'SLOT':
            p.rect(3, 3, 32, 20, MILK)
            p.rect(3, 3, 32, 19, INK)
            p.rect(4, 5, 30, 16, c)
        elif name in ('SLIP', 'PICK'):
            p.lip(3, 3, 32, 20, c, 0)
            for x in (3, 33):
                p.rect(x, 11, 2, 4, INK)
                p.rect(x, 12, 2, 1, STEEL)
        else:
            d = 1 if name == 'KEY_DOWN' else 0
            p.shadow(5, 5, 31, 20, 1.2)
            p.lip(3, 3+d, 32, 19, c, 2-d)
            if name in ('KEY', 'KEY_DOWN'):
                p.rect(5, 4+d, 28, 1.25, SEA if not d else INK)
        if name in ('SLIP', 'PICK'):
            g.nine(name, p.finish().crop((3, 3, 35, 23)), (4, 4, 4, 4), fmt='rgba8', page='index')
        else:
            g.nine(name, p.finish(), (7, 7, 8, 9), fmt='rgba8')
    for name, r, c in [('BIG', 90, RED), ('SIDE', 64, SEA), ('ROUND', 23, SEA)]:
        for down in (0, 1):
            g.sprite(name+('_DOWN' if down else ''), press(r, down, c), fmt='rgba4')
    for name, c in [('TAB_ON', '#bc2d16'), ('TAB', '#ecebdb'), ('TAB_DOWN', SUN)]:
        p = Plate(64, 28, INK)
        p.lip(0, 0, 64, 27, c)
        if name == 'TAB_ON':
            p.rect(2, 24, 60, 2, SUN)
        g.sprite(name, p.finish(1, 6), fmt='rgba8')
    for name, w in [('KNOB', 10), ('FADER', 21)]:
        p = Plate(w+4, 17)
        p.lip(1, 0, w, 14, RED if w > 10 else INK)
        p.rect(3, 6, w-4, 2, MILK)
        g.sprite(name, p.finish(), fmt='rgba8')
    masks = starter()
    nxt = Big(36, 28).poly([(2, 2), (16, 14), (2, 26)]).poly([(16, 2), (30, 14), (16, 26)]).box(30, 2, 34, 26).done()
    masks.update(S_NEXT=nxt, S_PREV=nxt[:, ::-1],
                 LENS=Big(14, 14).oval(0, 0, 11, 11).oval(2, 2, 9, 9, 0).line([(9, 9), (13, 13)], 2.5).done(),
                 CANCEL=Big(12, 12).line([(1, 1), (11, 11)], 2.5).line([(1, 11), (11, 1)], 2.5).done(),
                 S_PAUSE=Big(40, 42).box(4, 2, 16, 40).box(24, 2, 36, 40).done(),
                 S_PLAY=Big(40, 44).poly([(4, 1), (38, 22), (4, 43)]).done(),
                 PLAYS=Big(13, 12).poly([(0, 1), (5, 1), (12, 6), (5, 11), (0, 11), (6, 6)]).done(),
                 STAR=star(8, 4.3, 17), STAR_OFF=star(8, 4.3, 17)-star(5.2, 2.8, 17),
                 STAR_ROW=star(5.2, 2.7, 11))
    for name in ('PLAYS', 'TICK', 'GRIP', 'STAR_ROW'):
        g.sprite(name, tint(masks.pop(name), (255, 255, 255)), fmt='rgba8', page='index')
    for name, mask in masks.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8', page='index')


def poster():
    p = Plate(128, 128, MILK)
    for x, c in [(0, SUN), (68, RED), (99, INK), (160, SEA), (220, MILK)]:
        p.poly((x, 0, 133, 0, 133, 132, x-132, 132), c)
    # A two-colour railway print on cream stock.
    p.dot(61,61,51,INK)
    p.dot(61,59,49,MILK)
    p.dot(78,41,19,SUN)
    p.poly((19,60,33,40,50,59,59,52,90,67,108,57,103,81,25,81),SEA)
    p.poly((28,47,33,40,40,48,35,46,32,49),MILK)
    for x in (19,23,29,83,91,97):
        p.rect(x,68,2,14,INK)
        p.poly((x-3,74,x+1,58,x+5,74),INK)
    # Perspective along the rails.
    p.poly((20,81,105,81,90,99,72,106,53,107,37,100),INK)
    for out,inner in ((19,4),(101,5)):
        p.line((60+inner if out>60 else 60-inner,80,out,113),MILK,2)
    p.rect(41,39,38,48,INK,8)
    p.rect(44,42,32,41,RED,6)
    p.rect(46,51,28,16,MILK,2)
    p.rect(48,53,24,12,INK,1)
    p.rect(59,52,2,14,MILK)
    p.rect(43,73,34,3,MILK)
    for x in (50,70):
        p.dot(x,73,4,INK)
        p.dot(x,73,2.65,SUN)
    p.rect(54,45,12,3,SUN,1)
    p.rect(49,82,22,4,BLACK)
    for i,c in enumerate([SEA,SUN,RED]):
        p.rect(7+i*8,115,6,6,c)
    return p.finish(2.6, 7)


def drawers(g):
    p = Plate(416, 240, '#528c89')
    for x in range(-20, 416, 104):
        p.lip(x, 1, 104, 116, SEA)
        p.rect(x+4, 3, 96, 20, '#0d6d67')
        p.lip(x+14, 32, 76, 29, '#174b51')
        p.lip(x+21, 38, 62, 9, STEEL)
    p.rect(0, 116, 416, 124, '#9bb5ac')
    p.shadow(0, 111, 416, 10, 7)
    g.sprite('ROOM', p.finish(3, 15), fmt='etc1')
    p = Plate(256, 128, '#144648')
    p.lip(0, 0, 256, 63, SEA)
    p.rect(1, 4, 254, 3, '#87d7c4')
    p.rect(0, 51, 256, 12, '#89c7bc')
    p.rect(0, 53, 256, 4, '#ddf1dd')
    p.rect(0, 58, 256, 4, '#16786c')
    p.rect(4, 68, 248, 4, '#66918c')
    for x in range(18, 248, 34):
        p.rect(x, 76, 6, 49, '#275856')
        p.rect(x, 76, 1.5, 49, '#528580')
    p.shadow(72, 18, 113, 29, 3, 200)
    p.lip(70, 13, 116, 28, STEEL)
    p.rect(79, 20, 98, 16, BLACK, 2)
    p.lip(79, 18, 98, 9, '#d8d9ca')
    for x in (74, 182):
        p.screw(x, 28)
    for x, c in [(50, SUN), (58, RED), (190, MILK), (198, SUN)]:
        p.poly((x, 34, x+6, 18, x+12, 18, x+6, 34), c)
    g.texture('BOX_SIDE', p.finish(3, 9), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh(gloss=.11))
    g.sprite('SPOT', tint(spot(), (9, 33, 38)), fmt='rgba8')


def draw():
    g = pack.Group('stride')
    desk(g)
    drawers(g)
    g.sprite('SLEEVE', poster(), fmt='rgb565')
    upper(g)
    g.save()


def carriage():
    p = Plate(256, 40, '#ecdfbb')
    p.rect(0, 0, 256, 3, INK)
    p.rect(0, 3, 256, 1, '#9aa8a0')
    p.rect(0, 4, 256, 2, MILK)
    p.rect(0, 8, 256, 25, SEA)
    p.rect(0, 33, 256, 2, RED)
    p.rect(0, 37, 256, 3, STEEL)
    for x in (3, 49, 95, 141, 187):
        p.rect(x, 10, 40, 20, INK, 3)
        p.rect(x+2, 11, 36, 16, '#385667', 2)
        p.rect(x+2, 12, 36, 3, '#ffdb83')
        span = 16+(x//46%3)*3
        p.poly((x+span,11,x+span+7,11,x+span-4,27,x+span-11,27),'#627c80')
        p.rect(x+1, 16, 38, 1, INK)
        p.rect(x+19, 11, 1, 17, INK)
        if x == 95:
            p.rect(x+2, 12, 36, 15, '#dba65e', 1)
            p.rect(x+3, 16, 34, 1, '#ae7956')
            p.rect(x+19, 11, 1, 17, INK)
        people = {3: [(9, 25), (31, 23)], 49: [(13, 23)], 141: [(22, 25), (31, 23)], 187: [(6,24)]}
        for dx, dy in people.get(x, []):
            p.dot(x+dx, dy, 3, INK)
            p.rect(x+dx-5, dy+3, 10, 3, INK, 1)
            p.line((x+dx-2, dy-2, x+dx+2, dy-2), '#315064', .6)
        p.rect(x+3, 29, 34, 1, '#7ec4ae')
    p.rect(230, 5, 24, 35, INK, 2)
    for x in (231, 243):
        p.rect(x, 6, 10, 34, RED)
        p.rect(x+1, 10, 8, 17, INK, 2)
        p.rect(x+2, 11, 6, 3, SUN)
    return p.finish(2)


def leaf(n):
    # Tall signwriter's figures, cut into the two halves of each leaf.
    p = Plate(32, 50, BLACK)
    p.rect(1, 1, 30, 48, '#192c36', 2)
    p.rect(1, 1, 30, 24, '#314450', 2)
    p.rect(3, 1, 26, 1, '#53616a')
    p.rect(3, 48, 26, 1, '#384952')
    def loop(y, h):
        p.rect(5, y, 22, h, MILK, 10)
        p.rect(10.5, y+5, 11, h-10, '#253945', 5)
    if n == 0:
        loop(6, 38)
    if n == 1:
        p.poly((7, 13, 16, 6, 20, 6, 20, 44, 14, 44, 14, 14, 7, 19), MILK)
    if n == 2:
        p.d.arc(pts((5, 6, 27, 29)), 180, 390, fill=MILK, width=6*N)
        p.poly((20.5, 20, 26, 22, 12, 39, 27, 39, 27, 44, 5, 44, 5, 39), MILK)
    if n == 3:
        p.poly((5, 6, 26, 6, 26, 11, 16, 22, 9, 22, 19, 11, 5, 11), MILK)
        p.d.arc(pts((4.5, 20, 27, 44)), 230, 534, fill=MILK, width=6*N)
    if n == 4:
        p.poly((16, 6, 22, 6, 10, 30, 28, 30, 28, 35, 4, 35, 4, 30), MILK)
        p.rect(18, 20, 5.5, 24, MILK)
    if n == 5:
        p.poly((6, 6, 26, 6, 26, 11, 11, 11, 10, 24, 5, 24), MILK)
        p.d.arc(pts((4.5, 18, 27, 44)), 218, 534, fill=MILK, width=6*N)
    if n == 6:
        loop(20, 24)
        p.poly((5, 31, 5.5, 26, 16, 6, 22.5, 6, 12, 25), MILK)
    if n == 9:
        loop(6, 24)
        p.poly((27, 19, 26.5, 24, 16, 44, 9.5, 44, 20, 25), MILK)
    if n == 7:
        p.poly((5, 6, 27, 6, 27, 11, 14, 44, 8, 44, 21, 11, 5, 11), MILK)
    if n == 8:
        loop(6, 21)
        loop(22, 22)
    if n == 10:
        for y in (18, 32):
            p.rect(13, y-3, 6, 6, SUN)
    p.rect(2,23.2,28,.85,'#697776')
    p.rect(2,25.5,28,.7,'#0d212a')
    p.rect(0,24,32,1.5,BLACK)
    for x in (1, 29):
        p.rect(x, 22, 2, 6, BLACK)
        p.rect(x, 23, 2, 2, STEEL)
    return p.finish(1)


def lattice(p):
    # North lights and trusses above the platforms.
    p.rect(0, 0, 416, 240, '#b8dacf')
    for x in range(-55, 450, 48):
        p.poly((x, 0, x+42, 0, x+10, 40, x-32, 40), '#fff4d3')
        p.line((x, 0, x-39, 50), '#5b9391', 2)
        p.line((x-20, 23, x+21, 23), '#a4b6a7')
    for x in range(-32, 449, 96):
        p.line((x, 39, x+48, 3, x+96, 39), '#365968', 4)
        p.line((x, 37, x+48, 1, x+96, 37), STEEL)
    for x in (45, 131, 201, 377):
        p.rect(x, 0, 7, 45, INK)
        p.rect(x+1, 0, 2, 45, STEEL)
        p.lip(x-4, 28, 15, 12, '#475d5e')
    p.lip(-5, -6, 426, 29, INK)
    p.rect(0, 21, 416, 2, SUN)
    p.rect(0, 198, 416, 42, '#3c5357')


def baggage():
    # A left suitcase with a leather handle and brass latches.
    p = Plate(128, 88)
    p.shadow(12, 72, 108, 6, 4)
    p.rect(44, 7, 40, 21, INK, 6)
    p.rect(49, 12, 30, 16, (0, 0, 0, 0), 3)
    p.rect(47, 7, 33, 2, '#e1c883')
    p.rect(45, 10, 1, 8, STEEL)
    p.lip(8, 19, 112, 56, SEA, 3)
    p.rect(9, 29, 110, 2, INK)
    for x in (24, 93):
        p.lip(x, 18, 10, 59, '#703b25')
        p.lip(x-1, 24, 12, 13, SUN)
        p.rect(x+3, 29, 4, 4, INK)
    p.poly((80, 36, 100, 46, 89, 67, 70, 57), MILK)
    p.poly((81, 39, 97, 47, 94, 53, 78, 45), RED)
    p.line((77, 48, 90, 55), INK)
    p.line((76, 51, 85, 56), INK)
    p.poly((40, 46, 57, 40, 62, 56, 45, 62), SUN)
    p.dot(51, 51, 5, RED)
    return p.finish(2.2, 13)
def board():
    # Extra eight points at each edge for the shared upper screen.
    p = Plate(416, 240)
    lattice(p)
    p.shadow(148, 44, 270, 160, 4, 205)
    p.lip(142, 36, 280, 159, '#344b50', 5)
    p.lip(146, 38, 274, 154, RED, 2)
    p.lip(162, 44, 161, 60, BLACK, 1)
    p.lip(324, 44, 82, 60, SEA, 1)
    # Destination split leaf, its spindles, the smaller printed legend below.
    p.lip(162, 106, 244, 49, BLACK, 1)
    p.rect(166, 109, 236, 21, '#304350', 1)
    p.rect(166, 131, 236, 21, '#1d3039', 1)
    for x in (165, 399):
        p.rect(x-1, 124, 5, 13, BLACK, 1)
        p.lip(x, 125, 4, 9, STEEL, 1)
    p.lip(161, 157, 245, 34, MILK, 1)
    p.rect(164, 188, 239, 2, SUN)
    for x in (158, 410):
        for y in (41, 189):
            p.screw(x, y, -1 if x+y > 400 else .5)
    p.line((370, 39, 382, 39, 385, 40, 391, 40), '#ffb98b')
    p.line((370, 40, 378, 40), '#a9664f', .6)
    # Glazing bars and the lip of the poster case cast onto the sign.
    p.shadow(-2, 39, 161, 165, 4, 210)
    p.lip(-9, 31, 166, 165, '#516567', 6)
    p.lip(-9, 32, 163, 161, '#c1c6b9', 3)
    p.lip(-8, 35, 159, 155, MILK, 1)
    p.rect(11, 44, 134, 134, INK, 1)
    p.rect(12, 45, 132, 132, '#ceb998')
    for x in range(16, 151, 12):
        p.line((x, 46, x-92, 174), '#b8a582', .6)
    for x in (16, 126):
        p.lip(x, 41, 13, 6, STEEL, 1)
    p.rect(4, 182, 144, 5, SEA)
    p.poly((4, 182, 71, 182, 65, 187, 4, 187), RED)
    p.poly((71, 182, 96, 182, 90, 187, 65, 187), SUN)
    p.lip(149, 143, 7, 22, STEEL)
    p.rect(151, 149, 2, 7, BLACK)
    return p.finish(2.2, 10)


def upper(g):
    g.sprite('WALL', board(), fmt='etc1')
    p = Plate(416, 240)
    lattice(p)
    p.lip(4, 30, 408, 182, INK)
    p.lip(10, 35, 396, 171, SEA)
    p.lip(14, 37, 388, 166, '#173841')
    p.rect(0, 214, 416, 26, MILK)
    g.sprite('HALL', p.finish(1.7, 9), fmt='etc1')
    g.sprite('EMPTY', baggage(), fmt='rgba4')
    g.sprite('TRAIN', carriage(), fmt='rgb565')
    for n in range(12):
        g.sprite(f'LEAF{n}', leaf(n), fmt='rgb565', page='leaves')
    p = Plate(128, 128)
    p.shadow(0, -7, 128, 8, 3, 145)
    p.shadow(-7, 0, 8, 128, 4, 110)
    p.poly((43, 0, 82, 0, 0, 108, 0, 63), (255, 254, 230, 32))
    p.poly((87, 0, 93, 0, 0, 124, 0, 116), (255, 254, 230, 23))
    for x in (3, 113):
        p.lip(x, -5, 12, 9, STEEL, 1)
    g.sprite('GLASS', p.finish(), fmt='rgba4')
    p = Plate(28, 10)
    p.poly((0, 1, 20, 1, 28, 5, 20, 9, 0, 9, 8, 5), BLACK)
    p.poly((1, 0, 19, 0, 26, 4, 19, 8, 1, 8, 8, 4), RED)
    p.line((6, 1, 19, 1), '#ffb572', .7)
    g.sprite('WEDGE', p.finish(), fmt='rgba8')
    p = Plate(12, 40)
    p.poly((0, 7, 11, 0, 11, 33, 0, 40), 'white')
    g.sprite('VANE', p.finish(), fmt='a4')


if __name__ == '__main__':
    draw()
