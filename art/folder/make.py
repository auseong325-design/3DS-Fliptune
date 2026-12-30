# SPDX-License-Identifier: MIT
"""Folder Sky. Nickel, pearl lacquer and a backlit city drawn at four samples per axis."""
from pathlib import Path
import math
import random
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageOps

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, tint

S = 4
WHITE, INK, VIOLET = 'fffefa', '24214f', '513497'
NICKEL = '777696 c8c9e4 f9fbff ffffff bdbdd7 8585a4 5d587c b6b4d6 eceaff'
PEARL = 'fefdfa f3f3fc e6e6f4 dbdbea b8b9d0 d9dbec'
GEM = 'beaee7 9384cb 7362bc 5e4caa 473789 39316f 5b4997'
SHELL = 'e0e0f2 fafbfc e1dfef cdcbe2 b6b7cf dadbea eeedf6'


def size(*a):
    return tuple(round(i*S) for i in a)


def rgb(s):
    return tuple(bytes.fromhex(s))


def light(w, h, colors, ax=0, noise=0):
    # A long softbox and two narrow flags reflected in the turned edges.
    ramp = np.array([rgb(c) for c in colors.split()])
    x, y = np.arange(w*S)[None, :], np.arange(h*S)[:, None]
    k = ((y+.5)/h + ax*((x+.5)/w-S/2))/S
    out = np.stack([np.interp(k, np.linspace(0, 1, len(b)), b) for b in ramp.T], 2)
    if noise:
        out += np.random.default_rng(41).normal(0, noise, (h*S, w*S, 1))
    return Image.fromarray(np.uint8(out.clip(0, 255)))


class Plate:
    def __init__(self, w, h, ground=None):
        self.w, self.h = w, h
        self.im = Image.new('RGBA', size(w, h))
        if ground:
            self.box(0, 0, w, h, ground)

    def box(self, x, y, w, h, color, r=0, ax=0, grain=0):
        a, b, u, v = size(x, y, w, h)
        if ' ' not in color:
            ImageDraw.Draw(self.im).rounded_rectangle((a, b, a+u-1, b+v-1), round(r*S), '#'+color)
            return
        mask = Image.new('L', (u, v))
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, u-1, v-1), round(r*S), 255)
        fill = light(math.ceil(w), math.ceil(h), color, ax, grain).resize((u, v))
        self.im.paste(fill, (a, b), mask)

    def line(self, pts, c, w=1):
        ImageDraw.Draw(self.im).line([size(*p) for p in pts], '#'+c, max(round(w*S), 1), joint='curve')

    def poly(self, pts, c):
        ImageDraw.Draw(self.im).polygon([size(*p) for p in pts], '#'+c)

    def disc(self, x, y, r, c):
        self.box(x-r, y-r, 2*r, 2*r, c, r)

    def end(self):
        return self.im.resize((self.w, self.h), Image.Resampling.LANCZOS)

    def well(self, x, y, w, h, r, fill):
        self.box(x-1, y-1, w+2, h+2, '8685a4 ffffff', r+1)
        self.box(x, y, w, h, '443d68 9493b9', r)
        self.box(x+1, y+1.4, w-2, h-2.4, fill, r-1)

    def star(self, x, y, r, c=WHITE):
        self.poly([(x+r*i, y+r*j) for i, j in ((0,-1),(.2,-.2),(.8,0),(.2,.2),(0,1),(-.2,.2),(-.8,0),(-.2,-.2))], c)


def ground(page):
    a = Plate(320, 240, '5a547e')
    for x, color in [(1, NICKEL), (4, '79749d'), (5, SHELL)]:
        a.box(x, -20, 320-2*x, 270, color, 8, .15, 4)
    if page == 'PLAY':
        a.well(10, 32, 300, 44, 6, 'dbdcf7 f8f8ff ebeaff')
        # Paired ridges for the thumb, the seam and the microphone.
        for side in (-1, 1):
            x = 160+side*57
            for j in range(5):
                a.well(x-2.5, 121+j*6, 5, 2.6, 1.2, 'a09ac6')
            x = 160+side*117
            a.line([(x-19, 168), (x+19, 168)], 'fffaff')
            for j in range(7):
                a.disc(x-12+j*4, 177, .85, '78739e')
        a.line([(6,193),(104,193),(117,197),(203,197),(216,193),(314,193)], '9690bc')
        a.line([(6,194),(104,194),(117,198),(203,198),(216,194),(314,194)], WHITE)
        # What the keys throw on the metal: they stand two points out of it.
        shade = Image.new('L', a.im.size)
        d = ImageDraw.Draw(shade)
        for x in (56, 264):
            u, v, w, h = size(x-41, 108, 82, 62)
            d.rounded_rectangle((u, v, u+w, v+h), size(12)[0], 120)
        u, v, w, h = size(160-46, 134-42, 92, 96)
        d.ellipse((u, v, u+w, v+h), 135)
        shade = shade.filter(ImageFilter.GaussianBlur(2.2*S))
        a.im.paste(Image.new('RGB', a.im.size, '#352a63'), (0, 0), shade)
        a.well(143, 234, 34, 4, 2, '474269')
        for x in range(146, 176, 3):
            a.box(x, 235, .7, 2, '28203b')
        a.star(31, 92, 5)
        a.star(39, 89, 2)
        a.star(282, 96, 3)
    if page == 'LIST':
        a.well(6, 29, 308, 172, 5, 'f7f6ff eae9fc')
        a.well(6, 204, 308, 31, 7, 'e6e4ff ffffff d4d1f2')
        a.line([(267,206),(267,232)], 'b1aed6')
    if page == 'KEYS':
        a.well(5, 30, 310, 206, 6, 'a6a5d2 c9c9eb 938db4')
    return a.end().convert('RGB')


def bezel(radius, down):
    d = radius*2+6
    a = Plate(d, d)
    m = d/2
    a.disc(m+.5, m+1.6, radius+.4, '74688b')
    a.disc(m, m, radius+.7, '3a345a')
    a.disc(m, m, radius-.3, NICKEL)
    if radius > 20:
        # The alternating bright and dark sectors of spun metal.
        y, x = np.mgrid[:d*S, :d*S]/S-m
        angle = np.arctan2(y, x)
        tone = 200+31*np.cos(4*angle+.8)+14*np.cos(7*angle)+6*np.cos(8*np.hypot(x, y))
        image = Image.fromarray(np.uint8(np.stack([tone, tone, tone+16], 2).clip(0, 255)))
        a.im.paste(image, (0, 0), Image.fromarray(np.uint8(np.hypot(x, y) < radius-3)*255))
        for j in range(60):
            v = j*math.pi/30
            a.line([(m+r*math.cos(v), m+r*math.sin(v)) for r in [radius-6.5, radius-4.5]], '605883', .75)
        for dx, dy in ((0,-1),(1,0),(0,1),(-1,0)):
            a.poly([(m+dx*i+dy*j,m+dy*i-dx*j) for i,j in [(41,0),(38,2.5),(38,-2.5)]], INK)
        radius -= 9
    else:
        radius -= 1
    a.disc(m, m, radius, '4b4066 ffffff')
    a.disc(m, m, radius-1, '2c224c')
    if radius > 20:
        # The key has a wall of its own, which goes into the ring when it is pressed.
        a.disc(m, m+1.8, radius-2.4, '3b2780 170e36')
        go = 1.8 if down else -1.2
        a.disc(m, m+go, radius-2.8, '664aba 281751' if down else GEM)
        a.disc(m, m-.8+go, radius-4.8, '7961dc 4c32a4 7d63d5' if down else 'ac9afb 836be0 6546c1 422490 7657c8')
        a.line([(m+math.sin(v/40)*29, m+go-math.cos(v/40)*29) for v in range(-45, 4)], 'e7dcff', 1)
        # rubbed bright below, where the thumb comes from
        a.line([(m+math.sin(v/40)*32.6, m+go+math.cos(v/40)*32.6) for v in range(8, 33)], '9d86ee' if down else 'c9b9ff', .8)
    else:
        a.disc(m, m+down, radius-2, '664aba 281751' if down else GEM)
    return a.end()


def wing(right, down):
    # The inner curve follows the central bezel. Each key has its own lip and a sunken keyway.
    a = Plate(88, 64)
    for inset, dy, col in [(0,1,'827a99'),(.6,0,'373053'),(1.5,0,NICKEL),(3,0,'534b77'),
                           (4.6,2,'8f88bb 5f5689'),(4.6,2 if down else -1,'a7a7d1 e3dfff' if down else PEARL)]:
        pad = size(2+inset)[0]
        m = Image.new('L', size(88, 64))
        b = ImageDraw.Draw(m)
        b.rounded_rectangle((pad, pad, 88*S-pad, 64*S-pad), size(13-inset)[0], 255)
        b.ellipse(size(79-inset,-26,195+inset,90), 0)
        if right:
            m = ImageOps.mirror(m)
        a.im.paste(light(88, 64, col, .18, 3), size(0,dy), m)
    for x in (38,44,50):
        a.box(x-1.5, 46+3*down, 3, 1.4, '706797 ffffff')
    # The lacquer is worn through to the metal at the corner the thumb leaves by.
    x, y, s = (74, 55.6, -1) if right else (14, 55.6, 1)
    if not down:
        a.line([(x, y), (x+s*17, y)], 'fffdf2', .9)
        a.line([(x+s*3, y-1.2), (x+s*10, y-1.2)], 'c3bdd6', .6)
    return a.end()


def key(kind):
    a = Plate(26, 23)
    if kind == 'SLOT':
        a.well(1, 1, 24, 20, 3, 'b9b3de efedff')
    elif kind == 'PLATE':
        a.box(1, 2, 25, 21, '635980', 2)
        a.box(1, 1, 24, 20, '6b6296', 2)
        a.box(2, 2, 22, 18, 'fcfbff', 1)
        a.box(3, 3, 20, 16, 'f1efff', 1)
    else:
        down = kind == 'KEY_DOWN'
        a.box(1, 2, 24, 21, '736991', 4)
        a.box(1, 1, 24, 20, '514975', 4)
        a.box(2, 1.7+down, 22, 18, GEM if kind == 'DARK' else ('bcb8e0 f5f2ff' if down else PEARL), 3)
        a.line([(5, 3+down), (21, 3+down)], 'c8adff' if kind == 'DARK' else WHITE, .75)
    return a.end()


def tab(kind):
    a = Plate(64, 28, '61577f')
    a.box(.4, -5, 63, 32, NICKEL, 5)
    a.box(1, -5, 62, 30, [PEARL,GEM,'352480 7355cb'][kind], 4)
    a.box(24, 21, 16, 1, 'f6d672' if kind else '9895bc')
    return a.end()


def controls(g):
    for kind in ['PLAY', 'LIST', 'KEYS']:
        g.sprite('G_'+kind, ground(kind), fmt='etc1')
    for i, n in enumerate(['TAB', 'TAB_ON', 'TAB_DOWN']):
        g.sprite(n, tab(i), fmt='rgba8')
    for n in ['SLOT','PLATE','KEY','KEY_DOWN','DARK']:
        g.nine(n, key(n), (5,5,5,6), fmt='rgba8')
    for d, tail in enumerate(['','_DOWN']):
        for n,r in [('BIG',46),('ROUND',12)]:
            g.sprite(n+tail, bezel(r,d), fmt='rgba8')
        for i,n in enumerate(['SIDE','RIGHT']):
            g.sprite(n+tail, wing(i,d), fmt='rgba8')
    a = Plate(14, 15)
    a.box(1,0,12,15,'413577',3)
    a.box(2,1,10,13,NICKEL,2)
    for x in (5,7,9):
        a.box(x, 4, .7, 7, VIOLET)
    g.sprite('KNOB', a.end(), fmt='rgba8')
    a = Plate(23, 14)
    a.well(0, 0, 23, 14, 4, NICKEL)
    a.box(3, 5, 17, 4, VIOLET, 1)
    a.box(4, 6, 15, 1, 'f5d478')
    g.sprite('FADER', a.end(), fmt='rgba8')
    g.sprite('BLANK', np.ones((4,4,4)),fmt='rgba8')
    masks = starter()
    arrow = Big(32,24).poly([(4,4),(15,12),(4,20)]).poly([(15,4),(26,12),(15,20)]).box(27,4,30,20).done()
    masks.update(FIND=Big(15,15).oval(1,1,11,11).oval(3,3,9,9,0).line([(9,9),(14,14)],2).done(),
                 S_NEXT=arrow, S_PREV=arrow[:, ::-1],
                 S_PAUSE=Big(30,30).round(6,3,13,27,1.4).round(17,3,24,27,1.4).done(),
                 S_PLAY=Big(30,30).poly([(4,2),(26,15),(4,28)]).done(),
                 PLAYS=Big(12,12).box(1,7,3,11).box(5,4,7,11).box(9,1,11,11).done(),
                 MAIL=Big(17,13).round(1,1,16,12,1.5).box(2,2,15,11,0).line([(1,2),(8.5,7),(16,2)],1.5).done(),
                 DOT=Big(11,13).oval(1,7,7,12).box(5,1,7,10).poly([(6,1),(10,3),(10,6),(6,4)]).done())
    for n,m in masks.items():
        g.sprite(n,m,fmt='a4')
    for n,c in [('SLIP','fffdf8'), ('LIFT','ffdf97'), ('LOG','eeebff'), ('ENTRY','fffdf8'), ('MARK','ffdf97')]:
        a = Plate(48,24)
        a.poly([(0,0),(43,0),(48,5),(48,23),(0,23)], 'aeabd1')
        a.poly([(1,0),(42,0),(47,5),(47,22),(1,22)], c)
        a.poly([(41,0),(47,6),(41,6)], 'c5b6da' if n!='LIFT' else 'ce893e')
        if n in ('SLIP','LIFT'):
            a.box(1,0,18,22, 'dcd6f8' if n!='LIFT' else '6446b8')
            a.line([(19,0),(19,22)], 'a098c6')

        g.nine(n,a.end(),(22,7,12,4),fmt='rgba8')


def case():
    a = Plate(416,240,'3d325c')
    # The clock and battery flank a woven earpiece. x is measured from the left of the visible 400.
    a.box(2,-8,412,233,SHELL,22,.15,5)
    a.well(161,6,94,14,7,'292438')
    for j in range(4):
        for x in range(168+j%2,250,3):
            a.disc(x,9+2.4*j,.72,'07071a')
            a.disc(x,8.5+2.4*j,.35,'928daa')
    a.line([(168,18),(246,18)],'a298c3',.7)
    for x in (138,278):
        a.well(x-7,9,14,7,3,'554e6b 948ca5')
    for x,col in [(11,'72698e'),(12,NICKEL),(15,'393054'),(16,'0d0921 4b4275')]:
        a.box(x,14+x*.63,416-2*x,203-x,col,10,.16)
    # Glass rim and the coloured interference line at its lower edge.
    a.box(21,29,374,180,'060721',5)
    a.line([(28,210),(384,210)],'9383c0')
    a.line([(42,211),(135,211)],'f1cfec',.6)
    a.line([(273,211),(362,211)],'85c3e4',.6)
    for x in (13,403):
        a.well(x-5,211,10,7,3,'201f37')
    # Two pieces of the strap pass under the bridge.
    for i in (0,3):
        a.line([(402+i,214),(397+i,219),(391+i,223),(388+i,239)],'291e47',2.6)
        a.line([(401+i,214),(396+i,219),(390+i,223),(387+i,239)],'b785cf',.8)
    for x,w in [(22,54),(78,260),(340,44)]:
        a.box(x,217,w,28,'2a2347',6)
        a.box(x+1,218,w-2,26,NICKEL,5,.02,4)
        for xx in [x+4,x+w-5]:
            a.box(xx,219,1,22,'68638b')
            a.box(xx+1,219,1,22,'efedff')
    a.well(155,223,106,11,5,'49407e 9278e2 544294')
    a.line([(162,225),(248,225)],'ddd4ff',.75)
    for i in range(3):
        a.line([(43+i*2,238),(46+i*2,236)],'9f96bc',.7)
    return a


def town(a):
    rng = random.Random(905)
    a.box(23,31,370,176,'161838 262753 39376b 625386 b1779e ffc798')
    for i in range(69):
        x,y = rng.randrange(26,391),rng.randrange(32,150)
        if x<175 or (y<71 and (x>266 or y<42)) or x>386:
            a.star(x,y,rng.choice([.8,1,1.3,2,2.8]),rng.choice(['b6beef','ffeda9','e1d2fe']))
    for y,col in [(166,'b687c0'),(176,'7f66a6'),(189,'55487f'),(204,'292453')]:
        x=23
        while x<393:
            h=rng.randint(6,29)
            w=min(rng.randint(9,26),393-x)
            if w<3:
                break
            a.box(x,y-h,w,207-y+h,col)
            a.box(x,y-h,w,.75,'d3a2cf' if y<190 else '8e75ac')
            if w>15:
                a.box(x+4,y-h-3,6,3,col)
                if rng.randrange(3)==0:
                    a.line([(x+7,y-h-3),(x+7,y-h-12)],col,.8)
                    a.disc(x+7,y-h-12,1,'ffac91')
            for j in range(y-h+3,205,5):
                for i in range(x+2,x+w-2,4):
                    if rng.random() < (.27 if y<189 else .34):
                        a.box(i,j,2,2.5,rng.choice(['f4c996','ffedbd','f0b990','c3afd4','92b5dd']))
            x+=w+rng.randint(0,3)
    # These attachment curves match cable_y in the controller.
    for y in (147,161):
        a.line([(x+8,y-((x-200)/185)**2*11) for x in range(15,386,5)],'21193e',1.1)
    for x in [31,382]:
        a.line([(x-3,205),(x,137),(x+3,205)],'221e45',2)
        for j in (137,151):
            a.box(x-6,j,12,2,'27234a')
        a.disc(x,135,1.3,'ff896d')


def lcd(im):
    """The town is seen on a display of 2004: its points show, and three lamps light it from below, none of them evenly."""
    a = np.asarray(im).astype(float)
    y, x = np.mgrid[31:207, 23:393]
    glow = .9 + .035*np.cos((x-208)/46)
    for at, power in ((70, .17), (205, .21), (338, .15)):
        glow += power*np.exp(-((x-at)/62.)**2 - ((y-216)/64.)**2)
    glow *= np.where(y % 3 == 0, .95, 1.01)*np.where(x % 3 == 0, .97, 1.01)
    a[31:207, 23:393] = a[31:207, 23:393]*glow[..., None] + 3*(y % 3 != 0)[..., None]
    return Image.fromarray(np.uint8(a.clip(0, 255)))


def closed_case():
    a = Plate(128,128)
    # Closed, with the outside clock, camera mirror and notification light.
    a.box(35,8,61,114,'241e47',12)
    a.box(36,8,58,111,NICKEL,11)
    a.box(38,9,54,106,'bfaeef 7862ba 483577 8773c8',10,.3)
    a.box(41,12,48,74,'3a315c 171332',8)
    a.disc(65,26,11,NICKEL)
    a.disc(65,26,9,'14132c')
    a.disc(65,26,6,'504c86 142249')
    a.disc(63,24,1.7,'a3ceff')
    a.well(44,41,42,39,4,'221d4c')
    a.disc(65,60,15,'b6b0fe')
    a.disc(65,60,14,'231e55')
    for j in range(12):
        a.disc(65+math.sin(j*math.pi/6)*12,60+math.cos(j*math.pi/6)*12,.8,WHITE)
    # The two hands follow the status clock in the view.
    a.box(54,95,22,4,'e6d6ff 8564dd',2)
    a.box(37,107,56,9,NICKEL,3)
    a.im=a.im.rotate(-13,resample=Image.Resampling.BICUBIC)
    return a.end()


def postcard(index):
    """Four small travel prints from the cable line, each legible at list size."""
    skies = ['172750 384882 b66c89 f4ae86', '45688c 9dc4cb f1d7ac fbd5a0',
             '28234e 423877 866498 f4b4a1', '623a68 b85c74 f99170 ffd591']
    bays = ['ac778e 544e7d 272e56', '80afbe 508399 24435f',
            '776293 443c74 26214b', 'bf717a 664770 382d55']
    slopes = [('725580','433967','252341'), ('72949c','466f81','24425e'),
              ('5e5487','393262','1b1d40'), ('975072','603963','2c2648')]
    a=Plate(128,128)
    a.box(0,0,128,97,skies[index],ax=.09,grain=5)
    rng=random.Random(1959+index)
    x,y=[(86,40),(34,32),(90,30),(57,48)][index]
    sun=['ffeac8','fff6d4','ffefc7','ffdf9d'][index]
    if index in (0,2):
        for _ in range(36):
            u,v=rng.randrange(128),rng.randrange(43)
            if (u-x)**2+(v-y)**2>410:
                a.disc(u,v,rng.choice([.4,.65,1]),'fff4da')
        a.star(23,24,3.2)
        a.star(71,10,1.8)
    a.disc(x,y,[17,13,12,23][index],sun)
    for bx,by,w in [(x-32,y+9,27),(x+5,y+11,25),(x+8,y+14,34),(x+21,y-1,12)]:
        a.line([(bx,by),(bx+w,by)],sun,.75)
    for j,c in enumerate(slopes[index][:2]):
        pts=[(-3,94)]
        for i in range(-4,138,7):
            h=62+12*j+11*math.sin(i*.05+1.1*index+1.8*j)+rng.uniform(-4,4)
            pts.append((i,h))
        a.poly(pts+[(133,94)],c)
    dark=slopes[index][2]
    if index in (0,3):
        for x0 in range(-1,128,6):
            h=82-rng.randrange(1,11)
            a.box(x0,h,5,86-h,dark)
            if x0%5:
                a.box(x0+1,h+1,1.5,1.5,sun)
    a.box(0,85,128,43,bays[index],grain=5)
    for j in range(38):
        v=rng.randrange(86,128)
        u=x+rng.gauss(0,4+(v-86)*.32)
        a.line([(u,v),(u+rng.uniform(1,11),v)],rng.choice([sun,sun,'f3b38d']),rng.uniform(.4,1.15))
    for i in range(6):
        x0,y0,w= [(0,91,44),(0,95,28),(0,109,68),(87,100,45),(98,99,32),(-4,113,140)][i]
        a.poly([(x0,y0),(x0+w,y0+6),(x0+w+11,130),(x0-3,130)],dark)
    if index in (0,2):
        # Car silhouette with a transom and warm windows, above the horizon.
        for v in [19,21]:
            a.line([(-2,v),(130,v+21)],dark,1.25)
        a.line([(35,26),(49,28),(42,30),(42,37)],dark,2.2)
        a.box(26,36,32,20,dark,5)
        for j in range(3):
            a.box(29+9*j,39,7,8,sun,1)
        a.line([(29,50),(55,50)],'c67575',1)
        a.box(32,56,20,1.7,dark)
    else:
        # Two towers and a gentle catenary in silhouette.
        for u in [17,104]:
            a.box(u,52,3,47,dark)
            a.box(u-1,58,5,3,dark)
            a.disc(u+1.4,51.5,.95,sun)
        for u in range(-1,130,5):
            v=77-24*((u-61)/44)**2
            v=max(v,57) if 17<u<106 else 55+abs(u-(17 if u<18 else 105))*.9
            a.line([(u,v),(u,79)],dark,.65)
        a.line([(0,70),(18,54)]+[(u,77-23*((u-61.5)/43.5)**2) for u in range(18,106,3)]+[(105,54),(130,76)],dark,1.5)
        a.box(0,79,128,2.4,dark)
    # Handrail and two enamel route marks at the foot of the print.
    a.line([(0,113),(128,113)],dark,2)
    for u in range(6,128,14):
        a.line([(u,113),(u,126)],dark,1.2)
    a.box(7,119,12,1.5,sun)
    a.box(21,119,4,1.5,'de8e7e')
    return a.end().convert('RGB')


def cabin(n):
    a = Plate(48,39)
    colors = ['eb8b71 c7484c 883451','99cae0 4d8dbb 40568d','8bd6bb 3f9b89 296274',
              'ffe099 e39c45 b76542','dbb0d7 a160a2 674873','f9eacc f1d2a2 ac8066']
    for x in (15,33):
        a.disc(x,4,2.6,INK)
        a.disc(x,4,.9,'aba5c9')
    a.line([(15,4),(33,4),(24,7),(24,12)],INK,2)
    a.box(2,11,44,26,'211c40',6)
    a.box(3.2,12,41.6,23.2,colors[n],5.6,.1)
    a.box(6,11,36,1.8,'fde8c6',1)
    a.box(5,15,38,13,'232040',3)
    for j,x in enumerate((6,18.5,31)):
        a.box(x,16,11,10,'ffefd2 f4bd81' if (n+j)%3 else 'b8cce7 7979a0',1.65)
        a.line([(x+1,20),(x+4,17)],'fdf4e3',.8)
        if j==(n+1)%3:
            a.disc(x+6,22,1.8,'5e4560')
            a.box(x+3.5,24,5,2,'5e4560',1)
    a.line([(5,29),(43,29)],'ffeac0',.9)
    a.box(7,31,4,1.4,'ffe8aa',.5)
    a.box(37,31,4,1.4,'de5761',.5)
    a.box(13,35,22,2.2,INK,1)
    return a.end()


def main_screen(g):
    a=case()
    town(a)
    g.sprite('WALL',lcd(a.end().convert('RGB')),fmt='etc1')
    g.sprite('EMPTY',closed_case(),fmt='rgba4')
    for j in range(4):
        g.sprite('SLEEVE'+str(j),postcard(j),fmt='rgb565')
    a=Plate(38,38)
    a.disc(19,19,17,'fff4bf')
    ImageDraw.Draw(a.im).ellipse(size(10,-3,42,29),(0,0,0,0))
    g.sprite('LUNA',a.end(),fmt='rgba4')
    a=Plate(88,17)
    for x,y,r in [(23,11,5),(38,9,8),(49,10,6),(64,13,3)]:
        a.disc(x,y,r,'c6a7e6')
    a.box(3,12,82,4,'c6a7e6',2)
    g.sprite('WISP',a.end(),fmt='rgba4')
    for j in range(6):
        g.sprite('CAR'+str(j),cabin(j),fmt='rgba4')
    a=Plate(106,13)
    a.box(2,3,102,7,'c1afff ffffff 866cff',3)
    g.sprite('RING',a.end(),fmt='rgba4')
    a=Plate(9,11)
    a.star(4.5,5.5,5)
    g.sprite('SPARK',a.end(),fmt='a4')
    a=Plate(28,20)
    a.line([(3,3),(7,7),(11,3)],'ffda8d',1.5)
    a.line([(7,7),(7,17)],'ffda8d',1.5)
    g.sprite('AERIAL',a.end(),fmt='rgba4')


def address_book():
    a=Plate(114,80)
    for x in (6,55):
        a.box(x,9,53,65,'2b234b',5)
        a.box(x,6,53,65,'9886ce 6b51ac',5)
        a.box(x+2,9,48,58,'a59ec7 f1efff b0a7d2',4)
        a.box(x+3,7,47,56,'fffdf5 f5f1e8',3)
        for y in range(22,60,9):
            a.box(x+10,y,31,.7,'c7bfd8')
    for j,c in enumerate(['eab582','8d89ce','ec9799']):
        a.box(101,11+15*j,9,12,c,2)
    for y in (15,34,53):
        for x in (51,64):
            a.disc(x,y,2.5,INK)
        a.box(50,y-2,15,4,NICKEL,2)
    return a.end()


def directory(g):
    a=Plate(416,240,'c7c4e0')
    a.box(0,0,416,120,'f5f2ff d4d1ec a9a3cb',0,.16,6)
    a.box(0,112,416,12,NICKEL)
    a.box(0,121,416,119,'857da5 cdc7e8 f4f3ff',0,.1,7)
    for x in range(11,416,28):
        a.line([(x,25),(x-28,50),(x,75),(x-28,100)],'e6e4f6',.6)
    g.sprite('ROOM',a.end().convert('RGB'),fmt='etc1')
    a=Plate(256,128,'6657ab')
    a.box(0,0,256,53,'aa98e0 7e69b9 6050a1 8170c5',0,.1,4)
    a.box(0,52,256,12,'4d4473 beb8f4 f4f1ff a79bdd 544a90')
    a.box(0,64,256,64,'554486 9282c2 524572')
    for x in range(6,256,9):
        a.box(x,69,3,56,'776ba8',1)
    for x in (8,238):
        a.box(x,1,10,51,NICKEL,2)
    a.well(49,10,158,34,3,'e6e0fd')
    for i,c in enumerate(['fad88d','decff4','b9dbea','edaab4']):
        a.box(53+38*i,13,36,27,c,2)
        a.line([(60+38*i,35),(80+38*i,35)],'8873a5')
    g.texture('BOX_SIDE',a.end().convert('RGB'),fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh((.94,.91,1.),.13))
    a=Plate(40,26)
    a.box(0,0,40,26,'4b4273',3)
    a.box(1,1,38,24,NICKEL,2)
    a.well(3,3,34,20,1,'fffbf1')
    g.nine('HOLDER',a.end(),(6,6,6,6),fmt='rgba8')


def draw():
    g = pack.Group('folder')
    controls(g)
    directory(g)
    main_screen(g)
    g.sprite('BOOK',address_book(),fmt='rgba4')
    g.sprite('SPOT',tint(spot(), (30,22,62)),fmt='rgba8')
    g.save()


if __name__ == '__main__':
    draw()
