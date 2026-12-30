# SPDX-License-Identifier: MIT
"""Diner 45. Paint the cabinet and its moving parts at four samples along each axis."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import spot
from signs import Big, starter, tint

S = 4
MILK, CORN, CHERRY, HIDE = '#fff4d6', '#f2c47c', '#be1033', '#921431'
INK, DARK, MINT = '#371926', '#1f1422', '#47bbae'
STEEL = [DARK, '#a3afb1', '#fffce4', '#b2cdd1', '#647583', '#483039', '#c2ab92', '#fff4ce', '#51434b']
rng = np.random.default_rng(45)


class Paint:
    def __init__(self, w, h, colour=None):
        self.w, self.h = w, h
        self.im = Image.new('RGBA', (S*w, S*h), colour)
        self.d = ImageDraw.Draw(self.im)

    def box(self, x, y, w, h, c, r=0):
        self.d.rounded_rectangle((x*S, y*S, (x+w)*S-1, (y+h)*S-1), r*S, fill=c)

    def dot(self, x, y, r, c):
        self.d.ellipse(((x-r)*S, (y-r)*S, (x+r)*S-1, (y+r)*S-1), fill=c)

    def line(self, points, c, w=1):
        self.d.line([(x*S, y*S) for x, y in points], c, round(w*S), joint='curve')

    def poly(self, points, c):
        self.d.polygon([(x*S, y*S) for x, y in points], c)

    def chrome(self, y, h, x=0, w=None):
        for i, c in enumerate(STEEL):
            self.box(x, y+h*i/9, w or self.w, h/9+.25, c)

    def screw(self, x, y):
        for r, c in zip([3, 2.5, 2, 1.5], [DARK, '#fffbe2', '#72767a', '#cccbc0']):
            self.dot(x, y, r, c)
        self.line([(x-1, y+1), (x+1, y-1)], '#38303b', .75)

    def check(self, y, step, n):
        for j in range(n):
            for i in range(self.w//step+1):
                self.box(i*step, y+j*step, step, step, MILK if (j+i)%2 else '#2d1b25')

    def leather(self, y, h):
        self.box(0, y, self.w, h, HIDE)
        for i in range(0, self.w+1, 32):
            self.box(i-2, y+1, 31, h-3, '#ba243b', 4)
            self.box(i, y+2, 26, h/3, '#cf3b49', 3)
            self.box(i+26, y+4, 1, h-9, '#941330')
        for i in range(1, self.w, 5):
            self.box(i, y+h-5, 3.5, .75, '#f59a76')

    def done(self, grain=0):
        im = self.im.resize((self.w, self.h), Image.Resampling.LANCZOS)
        if not grain:
            return im
        a = np.array(im)
        a[:, :, :3] = np.clip(a[:, :, :3]+rng.normal(0, grain, (self.h, self.w, 1)), 0, 255)
        return a


def lower(page):
    p = Paint(320, 240, INK)
    p.leather(24, 216)
    p.chrome(26, 7)
    if page == 'PLAY':
        p.box(0, 31, 320, 48, CORN)
        for i, c in enumerate([INK, '#cab293', MILK]):
            p.box(8+i, 32+i, 304-i*2, 45-i*2, c, 3-i)
        p.chrome(78, 8)
        p.box(0, 86, 320, 106, CHERRY)
        p.check(112, 11, 4)
        for y in (89, 104, 156, 171):
            p.chrome(y, 8)
        for x in (14, 306):
            p.screw(x, 185)
        # The seat's topstitch disappears under the collar of the centre key.
        for x in range(24, 300, 6):
            p.box(x, 184, 4, 1, '#83102c')
            p.box(x, 185, 4, .65, '#f48368')
        p.chrome(191, 8)
        p.box(8, 200, 304, 34, DARK, 4)
        p.chrome(234, 7)
    else:
        p.box(5, 29, 310, 173, INK, 4)
        for x in (2, 312):
            for i, c in enumerate(STEEL[1:7]):
                p.box(x+i, 30, 1, 172, c)
        p.box(8, 30, 304, 170, MILK)
        p.box(0, 204, 320, 32, INK)
        p.check(204, 8, 4)
        p.box(9, 203, 295, 32, DARK, 4)
        p.box(11, 205, 290, 28, MILK, 2)
        p.chrome(199, 6)
        p.chrome(233, 7)
    return p.done(3)


def jewel(r, down):
    # Convex glass button with a rolled chrome collar. The reflection is fixed to the cabinet.
    d = r+5
    y, x = np.mgrid[-d*S:d*S, -d*S:d*S]/S+.125
    length = np.hypot(x, y)
    a = np.arctan2(y, x)
    side = (x+y)/r
    edge = length-r
    reflect = np.interp(np.sin(2*a+.34)+.15*np.cos(7*a)-edge*.14,
                        [-1.5, -.85, -.76, -.62, -.04, .12, .42, .69, 1.5],
                        [112, 180, 255, 248, 142, 62, 53, 179, 254])
    reflect += np.interp(edge, [-5, -3, -1, .5, 1.6, 2.4, 3], [-100, 29, -16, -58, 32, 24, -96])
    rgb = np.stack([reflect, reflect+3, reflect+6], -1)
    def fill(mask, c):
        rgb[mask] = c
    fill(edge>2.6, (49, 23, 32))
    fill(edge < -min(r*.18, 4.3), (60, 6, 31))
    inner = min(r*.22, 5.6)
    h = y-int(down)*1.8
    u = np.hypot(x, h)/(r-inner)
    value = np.interp(u, [0, .72, .86, .95, 1], [.91, .88, .97, .77, .5])
    value -= .19*side+.18*down
    value += .17*np.exp(-((h/r+.46+.13*(x/r)**2)/.25)**2)
    red = np.stack([207*value, 26*value, 49*value], -1)
    red += (np.maximum(0, value-1.05)*125)[:, :, None]
    face = (u<1) & (edge < -inner+.5)
    fill(face, red[face])
    fill((u>.91) & (u<.935) & (side<-.55) & face, (254, 166, 119))
    fill((u>.89) & (u<.925) & (side>.65) & face, (254, 53, 56))
    alpha = np.where(edge<3.65, 255, np.clip((d-np.hypot(x-1, y-1.6))*67, 0, 130))
    return Image.fromarray(np.clip(np.dstack([rgb, alpha]), 0, 255).astype('uint8')).resize((2*d, 2*d), Image.Resampling.LANCZOS)


def cap(w, h, colour, down=False, rim=0):
    p = Paint(w+2*rim, h+2*rim)
    x, y = rim, rim
    p.box(x, y, w, h, DARK, 3)
    p.box(x+1, y+1, w-2, h-1.5, '#9d664c' if colour == MILK else '#70112c', 2)
    z = 2 if down else 0
    p.box(x+1, y+1+z, w-2, h-4, colour, 2)
    p.box(x+2, y+1+z, w-4, 1, '#ff9a82' if colour == CHERRY else '#ffffff')
    p.box(x+1, y+3+z, 1, h-8, '#ffd788' if colour == MILK else '#f85059')
    p.box(x+w-2.5, y+3+z, 1.25, h-8, '#e8bd86' if colour == MILK else '#8b1731')
    p.box(x+3, y+h-4+z, w-6, .75, '#f2ca98' if colour == MILK else '#ec4951')
    return p


def bank(on, down):
    p = cap(45, 57, '#ffdb7d' if on else MILK, down)
    z = 2*down
    p.box(4, 5+z, 37, 43, '#c78957', 3)
    p.box(5, 6+z, 35, 41, '#ffec9f' if on else '#fff9e7', 2)
    p.box(7, 7+z, 28, 1.5, '#ffffff')
    for i in range(3):
        p.box(10, 49+z+i, 25, 1, ['#edc182', '#fff4d4', '#d6a973'][i])
    for r, c in [(3.7, INK), (3, '#ffc859'), (2.4, '#ff341a' if on else '#8d3830'), (1, '#ffdcc0')]:
        p.dot(22.5, 41+z, r, c)
    return p.done()


def plate(slot):
    p = Paint(32, 24)
    for i, c in enumerate([INK, '#e9ae65', '#ffefb5', '#976448', MILK] if not slot else [INK, '#cb925a', MILK]):
        p.box(i, i, 32-2*i, 24-2*i, c, max(0, 3-i))
    return p.done()


def rack(chosen):
    p = Paint(24, 20, '#ffe691' if chosen else MILK)
    p.box(0, 0, 24, 1, '#fffced')
    p.box(0, 17, 24, 1, '#d3a676')
    p.box(0, 18, 24, 1, '#886453')
    p.box(0, 19, 24, 1, '#c7bbaa')
    for x in (0, 21):
        p.box(x, 0, 3, 18, '#9e8068')
        p.box(x+1, 0, 1, 18, '#f7edd5')
    return p.done()


def parts(g):
    for name in ('PLAY', 'LIST'):
        g.sprite('G_'+name, lower(name), fmt='etc1')
    for down in (False, True):
        suffix = '_DOWN' if down else ''
        g.nine('KEY'+suffix, cap(24, 20, MILK, down).done(), (5, 5, 5, 6), fmt='rgba8')
        for name, r in [('BIG', 45), ('SIDE', 32), ('ROUND', 10)]:
            g.sprite(name+suffix, jewel(r, down), fmt='rgba8')
        g.sprite('BANK'+suffix, bank(down, down), fmt='rgba8')
        g.nine('STRIP'+suffix, rack(down), (4, 3, 4, 4), fmt='rgba8')
    bed = Paint(304, 144, DARK)
    bed.check(0, 9, 16)
    for y in (8, 69):
        bed.leather(y, 61)
        bed.box(0, y, 304, 6, INK)
        bed.chrome(y-3, 6)
    bed.chrome(133, 7)
    for x in (8, 296):
        bed.screw(x, 103)
    g.sprite('KEYBED', bed.done(3), fmt='etc1')
    p = Paint(32, 20)
    for i, c in enumerate([DARK, '#997c68', '#f2dbac', '#492633']):
        p.box(i*.65, i*.65, 32-i*1.3, 20-i*1.3, c, 2.4-i*.6)
    g.nine('SOCKET', p.done(), (4, 4, 4, 4), fmt='rgba8')
    g.sprite('BANK_ON', bank(True, False), fmt='rgba8')
    g.nine('DARK', cap(24, 20, CHERRY).done(), (5, 5, 5, 6), fmt='rgba8')
    g.nine('PLATE', plate(False), (5, 5, 5, 5), fmt='rgba8')
    g.nine('SLOT', plate(True), (3, 3, 3, 3), fmt='rgba8')
    g.sprite('KNOB', jewel(5, False), fmt='rgba8')
    f = cap(22, 14, CHERRY)
    f.chrome(5, 5, 1, 20)
    g.sprite('FADER', f.done(), fmt='rgba8')
    for name in ('TAB', 'TAB_ON', 'TAB_DOWN'):
        p = cap(64, 28, CHERRY if name == 'TAB_ON' else MILK, name == 'TAB_DOWN')
        p.chrome(25, 3)
        g.sprite(name, p.done(), fmt='rgba8')
    signs = starter()
    skip = Big(32, 26).poly([(3, 13), (16, 3), (16, 23)]).poly([(16, 13), (29, 3), (29, 23)]).done()
    signs.update(S_PREV=skip, S_NEXT=skip[:, ::-1],
                 S_PLAY=Big(32, 36).poly([(3, 1), (30, 18), (3, 35)]).done(),
                 S_PAUSE=Big(32, 36).box(4, 3, 12, 33).box(20, 3, 28, 33).done(),
                 M_PLAY=Big(9, 11).poly([(0, .5), (8.5, 5.5), (0, 10.5)]).done(),
                 M_PAUSE=Big(10, 11).box(1, 1, 4, 10).box(6, 1, 9, 10).done(),
                 DOT=Big(11, 11).oval(0, 0, 11, 11).oval(4, 4, 7, 7, 0).done())
    del signs["GRIP"]
    for name, mask in signs.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (45, 15, 22)), fmt='rgba8')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')


def basket():
    # Four leather boards rolled over chrome rods. Each board is a closed
    # extrusion, with the high end of each cheek tucked under the back.
    vertices, faces = [], []

    def face(q, uv, brightness, gloss):
        p = np.array(q, float)
        n = np.cross(p[1]-p[0], p[-1]-p[0])
        n /= np.linalg.norm(n)
        start = len(vertices)
        for v, (u, w), b in zip(q, uv, brightness):
            vertices.append((*v, *n, u/256, w/128, b, b, b, gloss))
        for k in range(1, len(q)-1):
            faces.append((start, start+k, start+k+1))

    def board(a, b, normal, thick, heights):
        def end(x, z, h):
            return [(x+normal[0]*d, y, z+normal[1]*d) for d, y in [
                (0, 0), (thick, 0), (thick, h-.045), (.76*thick, h-.005),
                (.32*thick, h), (0, h-.018)]]
        start, stop = end(*a, heights[0]), end(*b, heights[1])
        # Cap the rolled ends. The inner face has the darker red lining.
        cap = [(80, 47), (94, 47), (94, 7), (91, 4), (85, 3), (80, 6)]
        face(start, cap, [.85]*6, .08)
        face(stop[::-1], cap[::-1], [.85]*6, .08)
        strips = [(47, 45), (48, 1), (62, 58), (58, 53), (53, 51), (65, 97)]
        for i, (v0, v1) in enumerate(strips):
            j = (i+1) % 6
            shade = [.99, .99, .68, .68] if i == 5 else [1.]*4
            face([start[i], stop[i], stop[j], start[j]], [(2, v0), (254, v0), (254, v1), (2, v1)],
                 shade, .22 if 2 <= i <= 4 else .06)

    board((-.61, .725), (.61, .725), (0, 1), .065, (.50, .50))
    board((.61, -.985), (-.61, -.985), (0, -1), .065, (.80, .80))
    board((.553, .725), (.553, -.985), (1, 0), .057, (.50, .76))
    board((-.553, -.985), (-.553, .725), (-1, 0), .057, (.76, .50))
    base = [(-.553, .725), (.553, .725), (.553, -.985), (-.553, -.985)]
    bottom, top = [[(x, h, z) for x, z in base] for h in [0, .012]]
    floor = [(2, 126), (254, 126), (254, 101), (2, 101)]
    face(top, floor, [.73, .73, .48, .48], .02)
    face(bottom[::-1], floor, [.3]*4, 0)
    for i in range(4):
        j = (i+1) % 4
        face([bottom[i], bottom[j], top[j], top[i]], floor, [.35]*4, 0)
    return np.array(vertices, np.float32), np.array(faces)


def crate_parts(g):
    p = Paint(256, 128, '#73112a')
    p.leather(0, 49)
    # Rolled edge, folded corner bindings, and the recessed carrying grip.
    for x in (0, 228):
        for i, c in enumerate(STEEL):
            p.box(x+i*3, 0, 3, 50, c)
        for y in (13, 37):
            p.screw(x+13, y)
    p.box(85, 8, 86, 24, INK, 9)
    p.box(87, 10, 82, 20, '#ecd79a', 8)
    p.box(90, 12, 76, 15, DARK, 7)
    p.chrome(12, 6, 94, 68)
    p.line([(92, 23), (95, 27), (161, 27), (164, 23)], '#f9aa65', 2)
    p.screw(81, 19)
    p.screw(175, 19)
    p.chrome(0, 8)
    p.chrome(42, 8)
    p.chrome(50, 14)
    # The bright fold of the inner lining and its stitched pockets share
    # the cabinet's leather. The floor has soft ribs across the slots.
    p.leather(64, 35)
    p.chrome(64, 6)
    for x in range(12, 256, 24):
        p.line([(x-8, 72), (x+7, 92)], '#e45d4a', 1.4)
        p.line([(x+7, 72), (x-8, 92)], '#821430', 1.2)
    p.box(0, 100, 256, 28, '#b02f3d')
    for y in range(102, 128, 4):
        p.box(0, y, 256, 2, '#6f1628')
        p.box(0, y+2, 256, 1, '#da5543')
    g.texture('BOX_SIDE', p.done(3), fmt='etc1', mips=True)
    g.mesh('BOX', *basket())

    for name, w, h in [('FRAME', 40, 34), ('TAG', 48, 25)]:
        p = Paint(w, h, DARK)
        p.chrome(0, 6)
        p.chrome(h-6, 6)
        p.box(2, 3, w-4, h-7, CHERRY)
        p.box(3, 4, w-6, h-9, MILK)
        for x in (0, w-7):
            if name == 'FRAME':
                for i, c in enumerate(STEEL[1:8]):
                    p.box(x+i, 2, 1, h-5, c)
                p.screw(x+3.5, 8)
                p.screw(x+3.5, h-9)
            else:
                p.box(x+1, 2, 5, 3, CORN)
        g.nine(name, p.done(), (8, 12, 8, 12), fmt='rgb565')


def shelf(g):
    p = Paint(416, 240, CHERRY)
    p.leather(0, 116)
    valance(p)
    p.chrome(114, 9)
    p.check(123, 24, 5)
    g.sprite('ROOM', p.done(4), fmt='etc1')
    crate_parts(g)
    p = Paint(124, 64)
    for i in (0, 1, 2):
        x, y = 6-i*2, 4+i*6
        for j, c in enumerate([INK, CORN, '#fff8d9', '#bd8446', DARK]):
            p.box(x+j, y+j, 116-j*2, 38-j*2, c, 4)
    for x in (12, 108):
        p.screw(x, 35)
    p.box(22, 34, 76, 3, '#b88348')
    p.box(23, 35, 74, 2, '#f8d393')
    g.sprite('EMPTY', p.done(), fmt='etc1a4')


def sleeve():
    p = Paint(112, 112, '#68cabb')
    p.check(96, 8, 2)
    for i, c in enumerate([INK, MILK, '#727c86', CHERRY, CORN, '#fffcad', '#ff9639', INK, MILK, DARK]):
        d = i*1.8
        p.box(16+d, 6+d, 80-2*d, 125, c, 40-d)
        p.box(16+d, 46, 80-2*d, 52, c)
    p.dot(56, 46, 22, '#473041')
    for i in range(21, 7, -3):
        p.dot(56, 46, i, DARK)
        p.dot(56, 46, i-1, '#49304a')
    p.dot(56, 46, 8, CHERRY)
    p.dot(56, 46, 2, MILK)
    p.box(33, 66, 46, 31, INK)
    for x in range(34, 80, 11):
        for s in [-1, 1]:
            p.line([(x, 68), (x+s*6, 81), (x, 94)], CORN, 1.4)
    p.chrome(65, 5, 31, 50)
    p.chrome(93, 6, 12, 88)
    for x, y in [(12, 32), (30, 10), (101, 54), (94, 19)]:
        p.poly([(x-5, y), (x-1, y-1), (x, y-9), (x+1, y-1), (x+5, y), (x+1, y+1), (x, y+9), (x-1, y+1)], MILK)
    return p.done(3)



def valance(p):
    # A folded welt and two returns. Leave the clock and indicators clear.
    p.box(0, 0, 416, 22, '#87122a')
    p.box(0, 1, 416, 18, '#9e112f')
    for x in range(4, 416, 6):
        p.box(x, 1, 4, 1.25, '#e97e60')
        p.box(x, 2, 4, .7, '#65162b')
    # A single buckle where the strip was joined.
    p.box(195, 0, 23, 21, '#5e1624')
    p.box(196, 0, 20, 20, '#b72c38')
    p.screw(206, 11)
    for x in (197, 213):
        p.box(x, 0, 2, 20, '#db8566')
    p.chrome(21, 5)


def cabinet():
    p = Paint(416, 240, '#74132d')
    p.leather(19, 203)

    # The semicircular returns of the moulding lead straight into the two vertical tubes.
    for d, c in enumerate([DARK, '#8e7773', '#c9d8d2', MILK, '#fff', '#828996', INK, CHERRY,
                           '#ff9060', '#ffdb7a', '#fff7a9', '#ffea85', '#ee992a', '#ad4023', DARK,
                           '#92a1ab', '#f4fcff', '#859095', INK, '#2c1922', '#13625f']):
        k = d*1.6
        p.box(7+k, 5+k, 402-2*k, 346, c, 123-k)
    # Cut flutes under the brow. Amber light grazing from the left picks up the
    # top of each rib. The right tube reflects off the outside of the picture clip.
    for x in range(61, 356, 5):
        h = max(0, abs(x-208)-78)
        y = 40+int(.008*h*h)
        for u, colour in enumerate(['#0f4e4c', '#196461', '#439783', '#28807a', '#195c60']):
            p.box(x+u, y, 1, 166-y, colour)
    y, x = np.ogrid[:240*S, :416*S]
    x, y = x/S, y/S
    brow = np.hypot(np.maximum(0, abs(x-208)-78), np.maximum(0, 128-y))
    fall = np.clip((brow-34)/56, 0, 1)**2
    light = np.where((brow < 90) & (y < 166), fall * (1.1-(x-60)*.0014), 0)
    a = np.array(p.im)
    a[:,:,:3] = np.clip(a[:,:,:3] + light[:,:,None]*[104, 58, 13], 0, 255)
    p.im = Image.fromarray(a)
    p.d = ImageDraw.Draw(p.im)
    for x in (32, 384):
        for i, c in enumerate([DARK, '#a3b9be', '#f7fff5', '#81737a', INK, '#ad3029',
                               '#d06c27', '#df8c2c', '#efb74d']):
            p.box(x-19+i, 95+i, 38-2*i, 116, c, 10-i)
        # The lamps lose heat behind both collars of the tube.
        for y in range(106,192):
            u=min(1,(y-106)/17,(192-y)/15)
            p.box(x-10,y,20,1,(int(204+39*u),int(125+74*u),int(50+38*u)))
        p.box(x-10, 104, 3, 90, '#ffe4a4')
        p.box(x-9, 104, 1.5, 90, '#fffde1')
        p.box(x+6, 104, 3, 90, '#ffc13d')
        p.box(x+9, 104, 1, 90, '#fff9b6')
        for y in (89, 192):
            p.chrome(y, 14, x-20, 40)
            p.chrome(y+13, 5, x-17, 34)
        # Metal sockets cast in a strip, with a red glass lens.
        for i in range(6):
            bulb(p, x+(24 if x<100 else -24), 100+i*14, i%3==0)
    # The card clip and the lip of the light over the title.
    p.box(229, 51, 128, 123, '#113738', 7)
    for i, c in enumerate([DARK, '#a07757', '#ffdc91', MILK, '#986642', INK, '#ffebc7']):
        p.box(225+i, 46+i, 126-i*2, 126-i*2, c, 6-i)
    p.box(232, 53, 112, 112, '#2f202b')
    # With no picture, the perforated cloth and the sprung coin retainer show.
    for y in range(55, 164, 4):
        for x in range(234+(y//4%2)*2, 342, 4):
            p.dot(x, y, 1.4, '#66504a')
            p.dot(x, y-.5, 1.1, '#20141c')
    for side in (-1, 1):
        for i in range(6):
            x = 288+side*(i*7+3)
            p.line([(x, 107), (x+side*9, 98)], '#bc8647', 1.25)
            p.line([(x, 110), (x+side*9, 119)], '#bc8647', 1.25)
    for r, c in [(25, INK), (23, '#d89345'), (21, '#ffe39a'), (20, '#ad6c35'), (18, '#ffdb83')]:
        p.dot(288, 108, r, c)
    # Face value stamped into the coin in the return.
    for dx, dy, ink in [(1, 1, '#fff1ac'), (0, 0, '#9a4626')]:
        p.line([(x+dx, y+dy) for x, y in [(294, 98), (283, 98), (282, 106),
                (291, 106), (294, 109), (294, 114), (291, 117), (284, 117), (281, 114)]], ink, 3.25)
    p.chrome(124, 7, 258, 60)
    p.box(258, 130, 60, 3, INK, 1)
    for x in (239, 337):
        p.screw(x, 157)
    p.chrome(43, 9, 250, 76)
    p.chrome(166, 14, 45, 326)
    for i,c in enumerate([DARK, '#b57c4b', '#fdcf77', '#fff1a7', '#a55833', MILK]):
        p.box(39+i, 171+i, 338-2*i, 56-2*i, c, 7-i)
    for x in [48, 368]:
        p.screw(x, 199)
    p.chrome(224, 5)
    p.check(229, 6, 2)
    p.chrome(213, 11, 0, 40)
    p.chrome(213, 11, 376, 40)
    # Repaired carriage with an unpainted brass screw and a worn edge.
    p.box(58, 57, 12, 110, DARK, 5)
    p.box(59, 58, 9, 105, '#a6c4c1', 4)
    p.box(61, 60, 5, 100, '#42323c', 2)
    p.dot(63.5, 64, 3.5, '#ebaa56')
    p.line([(62, 63), (65, 65)], INK)
    p.line([(59, 77), (59, 90), (60, 94)], '#f2cc88', 1.5)
    p.line([(59, 106), (59, 128)], '#ffe2b3')
    p.line([(358, 176), (367, 176), (372, 180)], '#d4a873', 1.5)
    # Rubber rest catches the pickup while the fork moves.
    p.box(196, 118, 12, 21, '#15272a', 3)
    p.chrome(119, 7, 196, 12)
    p.screw(202, 134)
    valance(p)
    for x in range(150, 272, 14):
        bulb(p, x, 30, False)
    return p.done(3)


def bulb(p, x, y, on):
    for r, c in [(5, DARK), (4, '#d4ab70'), (3.3, '#ff5934' if on else '#97243a'),
                 (2.3, '#ffe578' if on else '#a93c34')]:
        p.dot(x, y, r, c)
    p.dot(x-1, y-1, 1, MILK)


def record():
    p = Paint(126, 126)
    for r in range(61, 20, -1):
        p.dot(63, 63, r, ['#15131c', '#211e28', '#1b1824', '#2c2733', '#191820', '#221e2a', '#18161d'][r%7])
    for radius in (25, 39, 57):
        d = (63-radius)*S
        p.d.ellipse((d,d,126*S-d,126*S-d),outline='#443a45',width=S//2)
    # Runout, two bands and a worn ring of rim marks travelling with the cut.
    for start, end, radius in [(36, 113, 54), (155, 208, 43), (266, 297, 51), (252, 310, 30)]:
        d = (63-radius)*S
        p.d.arc((d, d, 126*S-d, 126*S-d), start, end, '#80768b', 4)
    for a in range(9, 354, 12):
        p.d.arc((4*S, 4*S, 122*S, 122*S), a, a+5, '#9d9090' if 26 < a < 100 else '#665865', 5)
    p.d.arc((6*S, 6*S, 120*S, 120*S), 198, 237, '#beab90', 6)
    for r, c in [(22, DARK), (21, MILK), (20, '#f4c993'), (11, '#ffbc60'), (9, INK)]:
        p.dot(63, 63, r, c)
    p.poly([(50, 48), (58, 43), (68, 43), (76, 48), (67, 52), (57, 52)], '#612537')
    for i in range(2):
        p.box(55+i*2, 47+i*2, 14-i*4, 1, MILK)
    p.dot(63, 79, 4, INK)
    p.poly([(59, 79), (63, 75), (67, 79), (63, 83)], MILK)
    return p.done()


def glass():
    # Fixed streaks of arch and window light across the turning grooves.
    y, x = (np.mgrid[:126, :126]+.5)-63
    r = np.hypot(x, y)
    a = np.arctan2(y, x)
    stripe = np.sin(a-.99) + .002*(r-40) + .013*np.cos(r*2)
    light = 65*np.exp(-(stripe/.32)**2) + 73*np.exp(-((stripe+.16)/.062)**2)
    light += 100*np.exp(-((r-60)/1.1)**2)*np.maximum(0, -(x+y)/68)
    light += 74*np.exp(-((r-56)/1.8)**2)*np.maximum(0, -x/65)
    alpha = np.where((r < 61) & (r > 22), light*(.78+.22*np.cos(r*2)), 0)
    c = np.where((x < 0)[:, :, None], [255, 213, 133], [167, 226, 216])
    return np.dstack([c, np.clip(alpha, 0, 255)]).astype('uint8')


def organ(g):
    # The glass pipes follow the crown of the arch. The two larger ones
    # outside it measure the left and right channels.
    p = Paint(416, 240, HIDE)
    p.leather(0, 160)
    for k, c in enumerate([DARK, '#a3bcc5', MILK, '#828996', INK, CHERRY, '#ffb43d',
                           '#fff7a9', '#ffa231', DARK, '#77a9aa', MILK, '#2b1421']):
        d = k*1.5
        p.d.ellipse(((4+d)*S, (13+d)*S, (412-d)*S, (224-d)*S), c)
    valance(p)
    # A punched brass fan fills the space between the arch and the sockets.
    for x in range(-126, 127, 6):
        y = 50+round(25*(x/149.5)**2)
        p.line([(208+x, y+3), (208+x*.82, 76)], '#6b392a', 3)
        p.line([(208+x, y+3), (208+x*.82, 76)], '#ec9d57', 1)
    p.chrome(74, 7, 51, 314)
    for i in range(24):
        x = 58.5+13*i
        p.line([(x, 82), (x, 152)], '#150f19', 12)
        p.box(x-5.5, 80, 11, 68, '#996243', 4)
        p.box(x-4.5, 81, 9, 67, '#453139', 4)
        p.box(x-3, 83, 1, 64, '#b99377')
        p.box(x+3, 84, .75, 63, '#935948')
        p.chrome(147, 8, x-6, 12)
        bulb(p, x, 45+round(25*((i-11.5)/11.5)**2), False)
    for x in [32, 384]:
        for k, c in enumerate([DARK, '#f9ebc9', '#879297', DARK, '#ba792d', '#633533']):
            p.box(x-17+k, 70+k, 34-2*k, 91-k, c, 7-k)
        p.box(x-10, 79, 2, 72, '#db9a63')
        p.box(x+9, 79, 1, 72, '#af723f')
        for y in [68, 150]:
            p.chrome(y, 11, x-19, 38)
        for j in range(7):
            p.box(x+10, 85+j*10, 4 if j%3 else 6, 1, MILK)
    p.chrome(155, 10)
    p.box(0, 165, 416, 63, CHERRY)
    for y in [167, 197]:
        for k, c in enumerate([DARK, '#f4d5a6', '#b2764d', '#391b24', '#102c31']):
            p.box(18+k, y+k, 380-2*k, 30-2*k, c, 9-k)
        p.box(44, y+4, 2, 22, '#fed194')
        p.box(48, y+5, 339, 1, '#27504d')
        p.screw(11, y+15)
        p.screw(405, y+15)
    p.chrome(227, 6)
    p.check(233, 8, 1)
    g.sprite('ORGAN', p.done(2), fmt='etc1')
    for name, w in [('PIPE', 9), ('LEVEL', 23)]:
        p = Paint(w, 8)
        for i, c in enumerate(['#c4531d', '#fff9b0', '#ffd64c', '#ffb226']):
            p.box(i, 0, w-2*i, 8, c)
        if name == 'LEVEL':
            p.box(4, 0, 3, 8, '#ffed84')
            p.box(17, 0, 2, 8, '#fe8f21')
        g.sprite(name, p.done(), fmt='rgba8')


def changer(g):
    y, x = np.mgrid[:74, :74] + .5
    shadow = np.clip((36.5-np.hypot(x-37, y-37))/4.5, 0, 1)
    g.sprite('CAST', shadow, fmt='a4')
    g.sprite('SHEEN', glass(), fmt='etc1a4')
    g.sprite('WALL', cabinet(), fmt='etc1')
    g.sprite('VINYL', record(), fmt='rgba4', dither=False, page='motor')
    p = Paint(160, 36)
    for i in range(24):
        x = 6+i*6+(i*3 % 5)-2
        y = (i*83%11)+3
        lean = [3, 2, 4, 0, -2, -1][i//4]
        for dx, c in [(3, '#120e18'), (1, '#636072'), (0, '#393140')]:
            p.line([(x+dx, y), (x+dx+lean, 33)], c, 3)
        p.line([(x-1, y+1), (x-1+lean*.5, y+12)], '#aaa195', 1)
        p.box(x+lean-.5, 20+i%3, 4, 9, [CORN, MINT, CHERRY, MILK, INK][i%5])
        if i in (3, 9, 18):
            p.box(x-2, y-2, 8, 4, CORN if i == 9 else CHERRY, 1)
    p.chrome(28, 8)
    g.sprite('MAGAZINE', p.done(), fmt='etc1a4')
    p = Paint(128, 24)
    p.box(4, 5, 69, 15, '#311625', 6)
    p.chrome(6, 11, 3, 61)
    p.box(12, 9, 44, 4, CHERRY)
    for r, c in [(11, DARK), (10, '#ddeded'), (8, '#583946'), (6, CORN), (4, '#775947')]:
        p.dot(64, 12, r, c)
    p.d.arc((54*S, 2*S, 74*S, 22*S), 160, 298, '#fffbe0', 7)
    p.d.arc((55*S, 3*S, 73*S, 21*S), 0, 137, '#684652', 7)
    p.screw(64, 12)
    p.dot(6, 12, 6, INK)
    p.dot(6, 12, 5, '#9db2b1')
    p.screw(6, 12)
    g.sprite('FORK', p.done(), fmt='rgba4', dither=False, page='motor')
    p = Paint(38, 126)
    for w, c in [(9, INK), (7, '#82999e'), (5, '#dde9dc'), (3, '#847378'), (1, '#442732')]:
        p.line([(19, 53), (19, 102), (14, 118)], c, w)
    p.line([(10, 119), (8, 124), (5, 124)], '#ffe197', 2)
    p.poly([(8, 103), (22, 105), (20, 118), (15, 122), (4, 118)], '#240e1d')
    p.poly([(9, 104), (21, 107), (17, 118), (5, 115)], '#8c1429')
    p.poly([(9, 104), (20, 107), (16, 115), (5, 113)], '#dd1836')
    p.line([(6, 112), (10, 104), (19, 106)], '#ffbd82', 1.5)
    p.line([(8, 115), (16, 117)], '#bf814e', 1)
    p.dot(13, 109, 1.5, '#63122f')
    for r, c in [(15, DARK), (13, '#d1ac75'), (11, INK), (10, '#c6e1de'), (7, '#6c7074')]:
        p.dot(19, 63, r, c)
    p.d.arc((6*S, 50*S, 32*S, 76*S), 159, 292, '#fffcd4', 8)
    p.d.arc((6*S, 50*S, 32*S, 76*S), 7, 125, '#5e4140', 7)
    p.screw(19, 63)
    g.sprite('PICKUP', p.done(), fmt='rgba4', dither=False, page='motor')
    p = Paint(13, 13)
    for r, c in [(6, '#c25b22'), (5, '#fffaab'), (4, '#f38019'), (3, '#ffb831')]:
        p.dot(6.5, 6.5, r, c)
    p.dot(4.5, 4, 2, '#fff')
    p.dot(8.5, 9, 1.25, '#fff7a4')
    g.sprite('BEAD', p.done(), fmt='rgba8')
    p = Paint(30, 8)
    p.chrome(0, 8)
    p.box(4, 2, 22, 1, '#fff7cd')
    g.sprite('CLIP', p.done(), fmt='rgb565')


def slips(g):
    # The pin of the rotating selection rack, with two knuckles for each leaf.
    p = Paint(14, 54)
    for i, c in enumerate(STEEL):
        p.box(2+i, 0, 1, 54, c)
    for y in [0, 36]:
        for i, c in enumerate(STEEL):
            p.box(.5+i*1.4, y+2, 1.5, 15, c)
        p.box(1, y+2, 11, 1, MILK)
        p.box(1, y+16, 11, 2, DARK)
    g.nine('PIN', p.done(), (3, 18, 3, 18), fmt='rgba8')
    for name, c in [('REQUEST', MILK), ('REQUEST_ON', '#ffe58b')]:
        p = Paint(36, 24, '#481b26')
        p.box(0, 0, 36, 22, '#aa5942')
        p.box(1, 0, 34, 21, c)
        p.box(2, 0, 32, 1, '#fffdf3')
        p.box(0, 21, 36, 1, '#cb865c')
        for y in [3, 9, 15]:
            p.dot(35.5, y+1.5, 1.55, '#431929')
        g.nine(name, p.done(), (4, 4, 4, 7), fmt='rgba8')


def fittings(g):
    # A pierced coin return with its lamp and fluted rolled edge.
    for on in (False, True):
        p = Paint(20, 20)
        for r,c in [(10, DARK), (9, '#a8b9bc'), (8, MILK), (7, '#8a7465'), (6, CHERRY if on else '#553136')]:
            p.dot(10, 10, r, c)
        if on:
            p.poly([(8, 6), (14, 10), (8, 14)], MILK)
        else:
            p.box(8, 5, 4, 10, DARK, 1)
            p.box(9, 5, 1, 9, '#b98a5f')
        g.sprite('COIN_ON' if on else 'COIN', p.done(), fmt='rgba8')
    p = Paint(10, 10)
    for r,c in [(5, '#775040'), (4, '#ffab38'), (3.25, '#ffee80'), (2, '#fffbd6')]:
        p.dot(5, 5, r, c)
    g.sprite('BULB', p.done(), fmt='rgba8')
    p = Paint(16, 14)
    p.box(0, 1, 16, 13, '#512427', 3)
    p.box(1, 1, 14, 11, '#a4613c', 2)
    for y in (3, 6, 9):
        p.box(3, y, 10, 1, '#ffca84')
        p.box(3, y+1, 10, 1, '#70142a')
    g.sprite('PULL', p.done(), fmt='rgba8')
    p = Paint(12, 13)
    p.dot(4, 9, 3.5, '#fff')
    p.box(5, 1, 2.5, 8, '#fff')
    p.poly([(6, 1), (11, 3), (11, 6), (6, 4)], '#fff')
    g.sprite('NOTE', np.asarray(p.done())[:, :, 3], fmt='a4')
    p = Paint(16, 16)
    p.dot(6, 6, 5, '#fff')
    p.dot(6, 6, 3.5, (0, 0, 0, 0))
    p.line([(9, 9), (14, 14)], '#fff', 2.5)
    g.sprite('LENS', np.asarray(p.done())[:, :, 3], fmt='a4')



if __name__ == '__main__':
    group = pack.Group('jukebox')
    parts(group)
    shelf(group)
    changer(group)
    organ(group)
    fittings(group)
    slips(group)
    group.sprite('SLEEVE', sleeve(), fmt='rgb565')
    group.save()
