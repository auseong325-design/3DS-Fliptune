# SPDX-License-Identifier: MIT
"""Berry Charm. Draw at four samples per axis, pack at the size of the screens."""
from pathlib import Path
import math
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import starter, tint, Big

S = 4
W = '#fffdf7'
PLUM = '#681133'
GOLD = ['#81372b', '#ffba45', '#fff4ac', '#bd632d']
ROSE = ['#7b0738', '#ff6692', '#fff1cc', '#cb064b']


class Plate:
    def __init__(self, w, h, color=None):
        self.im = Image.new('RGBA', (w*S, h*S), color)
        self.d = ImageDraw.Draw(self.im)
        self.w, self.h = w, h

    def oval(self, x, y, a, b, c, edge=None, width=1):
        self.d.ellipse(tuple(round(i*S) for i in (x-a, y-b, x+a, y+b)), c, edge, round(width*S))

    def rect(self, x, y, u, v, c, r=0, edge=None, width=1):
        self.d.rounded_rectangle(tuple(round(i*S) for i in (x, y, u, v)), round(r*S), c, edge, round(width*S))

    def line(self, points, color, width=1):
        self.d.line([(round(x*S), round(y*S)) for x, y in points], color, round(width*S), joint='curve')

    def poly(self, points, color):
        self.d.polygon([(round(x*S), round(y*S)) for x, y in points], color)

    def add(self, p, x=0, y=0, shadow=0):
        if shadow:
            a = p.im.getchannel('A').filter(ImageFilter.GaussianBlur(S*shadow*.6))
            shade = Image.new('RGBA', p.im.size, '#560728')
            shade.putalpha(a.point(lambda v: v*.52))
            self.im.alpha_composite(shade, (round((x+shadow*.6)*S), round((y+shadow)*S)))
        self.im.alpha_composite(p.im, (round(x*S), round(y*S)))

    def done(self):
        return self.im.resize((self.w, self.h), Image.Resampling.LANCZOS)


def spark(p, x, y, r, color=W):
    p.poly([(x+r*a, y+r*b) for a, b in [(0,-1.2),(.2,-.22),(.86,0),(.18,.2),(0,1.2),(-.18,.2),(-.86,0),(-.2,-.22)]], color)


def heart(p, x, y, r, color):
    pts = []
    for t in np.linspace(0, math.tau, 96):
        v = 13*math.cos(t)-5*math.cos(2*t)-2*math.cos(3*t)-math.cos(4*t)
        pts.append((x+r*math.sin(t)**3, y-r*(v+2)/16))
    p.poly(pts, color)


def glass(p, x, y, r, color=ROSE):
    a, b, c, d = color
    p.oval(x, y+.3, r, r, a)
    p.oval(x, y, r*.9, r*.9, b)
    p.oval(x-.08*r, y-.14*r, .83*r, .72*r, d)
    p.oval(x-.21*r, y-.39*r, .6*r, .4*r, b)
    p.oval(x-.35*r, y-.48*r, .32*r, .2*r, W)
    p.oval(x+.36*r, y+.52*r, .25*r, .12*r, c)


def cloth(w=416, h=240, step=16, tilt=.17):
    y, x = np.mgrid[:h*S, :w*S].astype(np.float32)/S
    u, v = x+tilt*y, y-tilt*x
    check = lambda a: ((a // step) % 2)*.39 + ((a % step) < 1)*.08
    k = check(u) + check(v)
    light = 1.03 - .13*x/w - .06*y/h + .045*np.sin((x+y*.6)/24) + .018*np.cos(u*3.4)*np.sin(v*2.3)
    rgb = np.stack([255-16*k, 232-120*k, 230-63*k], -1)
    p = Plate(w, h)
    p.im = Image.fromarray(np.clip(rgb*light[..., None], 0, 255).astype('uint8')).convert('RGBA')
    p.d = ImageDraw.Draw(p.im)
    return p


def stitch(p, x, y, end, color):
    for i in range(x, end-3, 7):
        p.line([(i, y+.5), (i+3.7, y+.5)], '#ca7487', 1.3)
        p.line([(i, y), (i+3.5, y)], color, .85)


def lace(p, y, side=1):
    for x in range(0, p.w+10, 10):
        p.oval(x, y+side, 5.8, 5, '#c76380')
        p.oval(x, y, 5.6, 5, W)
        p.oval(x, y+side*2.3, 1.3, 1.2, '#dc7995')


def lower(page):
    p = cloth(320, 240, 10, -.06)
    p.rect(-4, 0, 324, 27, '#992044')
    if page == 1:
        p.rect(7, 32, 314, 80, '#be5073', 8)
        p.rect(7, 31, 313, 78, '#fff8f8', 8, W, 2)
        p.rect(10, 34, 310, 75, None, 6, '#f4becd', .8)
        lace(p, 107, -1)
        lace(p, 162)
        p.rect(-5, 106, 325, 162, '#e85180')
        p.rect(-5, 115, 325, 156, '#f6779b')
        for y in (109, 159):
            stitch(p, 0, y, 320, W)
        for i, (x, y) in enumerate([(8,127),(15,145),(97,133),(103,121),(215,143),(224,127),(307,142)]):
            spark(p, x, y, 3+i%3)
        for x, r in ((56, 34), (160, 47), (264, 34)):
            p.oval(x+1, 137, r+2, r+2, '#b4416b')
            p.oval(x, 134, r+2, r+2, '#fff4f8', '#db6790', .6)
            p.oval(x, 134, r+.5, r+.5, '#7b1740')
        for x, y, r in [(21,179,5),(32,184,3),(286,90,4),(295,94,2)]:
            heart(p, x, y, r+1.7, W)
            heart(p, x, y, r, '#e32361')
        # The missing flakes are on the side where the thumb rests.
        for x,y in [(42,181),(278,94),(202,178),(106,92)]:
            spark(p, x, y, 5, '#d78a46')
            spark(p, x, y-.6, 3.5)
        for x,y in [(190,180),(193,184),(204,188),(211,174),(214,179),(213,184),(205,183),(217,176),
                    (99,95),(101,91),(96,89),(112,90),(115,88),(99,87),(116,95)]:
            p.oval(x,y,1.1,.9,'#d39137')
            p.oval(x-.4,y-.4,.7,.6,W)
        p.rect(-2, 197, 324, 246, '#f599b7', 8, W, 2)
        stitch(p, 2, 235, 318, W)
    if page == 2:
        p.rect(5, 27, 315, 201, '#fff5f3', 5, '#cf5078')
        p.rect(6, 203, 314, 236, '#fffaf8', 8, '#cd426b')
        for x in [2, 317]:
            for y in range(35, 200, 8):
                p.line([(x,y), (x,y+4)], W, 1.2)
        for i in range(3):
            glass(p, 303, 214+i*5, 1.6, GOLD)
    if page == 3:
        lace(p, 60)
        p.rect(-2, 26, 322, 60, '#f899b1')
        stitch(p, 0, 58, 320, W)
        film = Plate(320,240)
        film.rect(3,62,317,199,'#fff4ec67',8)
        p.add(film)
        p.rect(6, 203, 314, 236, '#fffaf8', 8, '#cd426b')
    return p.done()


def cap(r, live, down):
    p = Plate(2*r+8, 2*r+8)
    x = r+4
    y = x+(1 if down else -1)
    def ring(dr, dy, c):
        p.oval(x, y+dy, r-dr, r-dr, c)
    ring(0, 0 if down else 2, '#8f123b')
    ring(.4, 0, '#ff95ad')
    ring(1.4, -.4, '#fff9ef')
    ring(2.6, 0, '#bd174a' if live else '#e8769b')
    ring(3.5, 0, '#ff7494' if live else '#ffb5cc')
    ring(4.2, -1, ('#a0043f' if down else '#da004c') if live else ('#ffcad9' if down else '#fff1f7'))
    q = r-5
    p.oval(x-1, y-q*.4, q*.88, q*.54, '#f02864' if live else W)
    p.oval(x-2, y-q*.58, q*.74, q*.34, '#ff6991' if live else '#fff8f1')
    p.oval(x-q*.45, y-q*.69, q*.21, q*.105, W)
    if r > 16:
        p.oval(x-q*.68, y-q*.42, q*.065, q*.056, W)
        a = np.linspace(.48, 1.4, 20)
        p.line([(x+q*.94*math.cos(t),y+q*.92*math.sin(t)) for t in a], '#ffb9d2' if live else W, 1.5)
        if live:
            spark(p, x+23, y+14, 5)
            spark(p, x+28, y+6, 2)
    return p.done()


def tile(name):
    p = Plate(39, 30)
    dark = name == 'DARK'
    down = name in ('KEY_DOWN','SLOT')
    tag = name in ('TAG','PICK','PLATE','TICKET')
    r = 2 if tag else 5
    y = 4 if down else 3
    c = dict(KEY='#ffeff3', KEY_DOWN='#ffc5d6', PLATE='#fffaf2', DARK='#ad0b46', SLOT='#fff7fb',
             TAG='#fffdf7', PICK='#ffb4cc', TICKET='#fff0e2')[name]
    p.rect(4, 5, 36, 27 if not tag else 26, '#70214380', r)
    p.rect(3, y, 35, 25, '#ab365e' if not tag else '#df879c', r)
    p.rect(3, y, 35, 24 if down else 23.5, c, r, '#be5478' if not dark else PLUM, .75)
    if name in ('TAG','PICK','TICKET'):
        p.rect(3, y, 35, 24, c, 1, '#c86e85' if name=='PICK' else '#efc6bd', .65)
    elif tag:
        p.rect(5,5,33,22,None,1,'#ec9ab3',.7)
        for x in (6.5,31.5):
            for y in (6.5,20.5):
                glass(p,x,y,2.1,GOLD)
    elif not down:
        p.rect(4, y+1, 34, 11, '#d52a61' if dark else W, 4)
        p.line([(7,5),(12,5)], '#ff92b6' if dark else '#ffe1e6')
    else:
        p.line([(6,5),(32,5)], '#ee94aa', 1.2)
    return p.done()


def tab(on, down):
    p = Plate(64,28)
    y = 1 if on else 5
    p.rect(1,y,63,31,'#f6a6bf' if down else '#ffe4e8',6,'#b64172')
    p.rect(2,y+1,62,15,'#fff6f5',5)
    if on:
        p.rect(1,y,63,30,'#b00848',6,'#ffbdd3')
        p.rect(2,2,62,13,'#d4235f',5)
        stitch(p, 6, 4, 60, W)

    return p.done()


def draw():
    g = pack.Group('berry')
    for i, n in enumerate(('G_PLAY','G_LIST','G_KEYS'), 1):
        g.sprite(n, lower(i), fmt='etc1')
    for n in ('TAG','PICK','TICKET','PLATE','KEY','KEY_DOWN','DARK','SLOT'):
        g.nine(n, tile(n), (10,10,11,12), fmt='rgba8')
    lining = Plate(39,30)
    lining.rect(3,3,35,25,'#6c1a40',3,'#ffe2a5')
    lining.rect(5,5,33,23,'#881b4c',2,'#561936')
    g.nine('VELVET',lining.done(),(9,9,10,11),fmt='rgba8')
    pull = Plate(18,16)
    pull.rect(1,2,17,14,'#ca4667',4,'#8b2846')
    pull.rect(2,3,16,12,'#fdcfbc',3,'#ffe6bb')
    for x in (5,9,13):
        pull.line([(x,5),(x,10)],'#932847',1.4)
    g.sprite('PULL',pull.done(),fmt='rgba8')
    for n, r in [('BIG',45),('SIDE',32),('ROUND',11)]:
        for down in (False,True):
            g.sprite(n+('_DOWN' if down else ''), cap(r, n!='SIDE', down), fmt='rgba8')
    for n in ('TAB','TAB_ON','TAB_DOWN'):
        g.sprite(n, tab(n=='TAB_ON', n=='TAB_DOWN'), fmt='rgba8')
    for n,r in [('KNOB',6), ('PEARL',4), ('FADER',8)]:
        p = Plate(2*r+4,2*r+4)
        glass(p,r+2,r+2,r,GOLD if n=='PEARL' else ROSE)
        g.sprite(n,p.done(),fmt='rgba8')
    p = Plate(18,18)
    for r,y,c in [(8,9,PLUM),(7.4,8,GOLD[2]),(6.2,8,'#e10d50'),(5,7,'#fc3468')]:
        heart(p,9,y,r,c)
    p.oval(6,5,1.6,.9,W)
    g.sprite('LOVE',p.done(),fmt='rgba8')
    signs = starter()
    del signs['GRIP']
    signs['LENS'] = Big(16,16).oval(1,1,11,11).oval(2.7,2.7,9.3,9.3,0).line([(9,9),(14.5,14.5)],2.4).done()
    signs['S_PLAY'] = Big(32,34).poly([(5,2),(29,17),(5,32)]).done()
    signs['S_PAUSE'] = Big(32,34).box(5,4,13,30).box(19,4,27,30).done()
    for n, mask in signs.items():
        g.sprite(n, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (80, 10, 35)), fmt='rgba8')
    g.sprite('BLANK', np.ones((4,4,4)), fmt='rgba8')
    upper(g)
    g.save()


def ring(p, x, y, a=5, b=6):
    for offset, c, width in [(.7, GOLD[0], 2.8), (0, GOLD[1], 2), (-.45, GOLD[2], .8)]:
        p.oval(x, y+offset, a, b, None, c, width)


def chain(p, x, y, n):
    for i in range(n):
        ring(p,x,y+6*i,3.8 if i%2==0 else 2.3,5)


def winged():
    p = Plate(128, 102)
    chain(p,64,8,5)
    for sign in [1,-1]:
        for j in range(3):
            x, y = 64+sign*(39+5*j), 61-8*j
            for dy, color in [(2,'#9b3e61'),(0,'#eba4bf'),(-1,W)]:
                path = [(x+sign*(13*math.cos(t)-5*math.sin(t)), y+dy-7*math.cos(t)-7*math.sin(t))
                        for t in np.linspace(0, math.tau, 36)]
                p.poly(path, color)
            p.line([(x-9*sign,y+2),(x+5*sign,y-4)],'#ffe1db',1.4)
    for size, dy, c in [(36,3,'#741329'),(36,1,'#ba5a25'),(36,0,'#fff7cc'),(35,0,'#f5a526'),
                        (33,0,'#fff2ad'),(31,0,'#9b123b'),(30,0,'#ff9cba'),(29,0,'#e20050'),
                        (26,1,'#ff447d'),(25,0,'#d80450'),(22,-2,'#f81860')]:
        heart(p,64,56+dy,size,c)
    p.oval(51,42,10,6,'#ff91b7')
    p.oval(49,40,6,2.6,W)
    p.oval(42,46,1.5,1.4,W)
    p.oval(76,41,8,4,'#ff79a3')
    p.line([(65,77),(80,63)],'#ff7e9a',2)
    spark(p,79,55,8)
    spark(p,71,64,3)
    spark(p,32,45,2.5)
    glass(p,64,29,4.4,GOLD)
    return p


def cherry():
    p = Plate(62,86)
    chain(p,31,8,4)
    # The lower edge passes the light of the cloth. The core stays dark.
    for x, y in [(17,64),(43,57)]:
        p.oval(x+3, y+4, 13, 13, '#ffa21e66')
        path = [(31,29),(31+(x-31)*.63,38),(x,y)]
        p.line(path, '#66401b',3.4)
        p.line(path, '#ffca42',1.7)
        glass(p,x,y,14)
        p.oval(x-1,y-1,10,10,'#bb0038')
        p.oval(x-1,y+2,9,8,'#e90435')
        p.oval(x+1,y+6,9,6,'#ff4c44ad')
        p.oval(x+3,y+8,6,2,'#ffb16b')
        p.oval(x-5,y-6,5,3,'#ffa0ab')
        p.oval(x-6,y-7,3,1.6,W)
        p.oval(x-9,y-3,1,1,W)
        for u,v in [(3,4),(-5,4),(0,8),(6,-2)]:
            p.oval(x+u,y+v,.8,.8,'#ffd8a5')
        spark(p,x+6,y+4,3.3)
    for dx, dy in [(-1,1),(1,-1)]:
        p.poly([(31,29),(31+dx*9,24),(31+dx*22,26+dy*5),(31+dx*13,34),(31+dx*6,33)], '#0a655c')
        p.poly([(31,29),(31+dx*10,25),(31+dx*21,26+dy*5),(31+dx*9,30)], '#86e6af')
    glass(p,31,29,3,GOLD)
    return p


def bell():
    p = Plate(60, 90)
    chain(p,30,8,8)
    for r, c in [(18,GOLD[0]),(17,GOLD[2]),(15,GOLD[1])]:
        p.poly([(30+r*k*math.sin(i*math.pi/5+.25),31-r*k*math.cos(i*math.pi/5+.25))
                for i in range(10) for k in [1 if i%2==0 else .52]], c)
    spark(p,26,27,5)
    glass(p,30,65,16,GOLD)
    p.line([(14,67),(23,69),(38,69),(46,67)],GOLD[0],3)
    p.line([(14,66),(23,68),(38,68),(46,66)],GOLD[2],1.4)
    p.oval(28,73,2.5,2.5,PLUM)
    p.line([(28,73),(28,80)],PLUM,1.6)
    return p


def clasp():
    p = Plate(136,76)
    for i in range(13):
        a = math.pi*(i/14-.9)
        ring(p,61+48*math.cos(a),27-31*math.sin(a),7,5)
    ring(p,16,23,10,13)
    ring(p,115,34,12,14)
    p.line([(102,26),(105,31)],'#a15239',4)
    p.line([(102,26),(105,31)],'#ffdc78',2)
    for x,y in [(33,58),(127,57),(108,66)]:
        glass(p,x,y,4,ROSE)
    return p


def locket():
    p = Plate(188,190)
    # The folded lid and the three barrels of its hinge at the left edge.
    for x in (-154, 16):
        for i,c in enumerate(('#842641','#cd6927','#ffeda1','#ffaa41','#ffe99b','#911934','#ff759d','#bb104f')):
            p.rect(x+i,14+i,x+162-i,176-i,c,24-i)
        p.rect(x+11,25,x+151,165,'#fff7df',14,'#ffba53',2)
        p.rect(x+15,29,x+147,161,'#86243c',4,'#be6829',1.3)
        p.rect(x+17,31,x+145,159,'#f7c1c2')
        for j in range(9):
            for y in (22,168):
                glass(p,x+33+j*12,y,2.1,GOLD)
    for y in (48,80,112):
        p.rect(3,y,21,y+32,'#8f362a',4)
        p.rect(4,y+1,19,y+30,'#e1963d',3)
        p.rect(6,y+2,11,y+29,'#fffecb',2)
        p.line([(15,y+1),(15,y+29)],'#ffc863',2)
    for y in (82,100):
        p.rect(170,y,183,y+12,'#d9913d',3,GOLD[0])
        p.rect(171,y+1,182,y+4,GOLD[2],2)
    ring(p,97,12,11,10)
    glass(p,97,17,5,GOLD)
    return p


def ribbon(p, y, h):
    q = Plate(249,h+12)
    for i in range(14,249,9):
        q.oval(i,h+3,5,5,W)
        q.oval(i,h+5,1.5,1.5,'#e592af')
    q.rect(7,3,249,h+3,'#fffaf0',4,'#edaf9a',1.4)
    for i in (8,h-2):
        stitch(q,13,i,249,'#f4879d')
    for i in range(11,h-5,7):
        q.line([(12,i),(12,i+3)],'#e97594',1)
    p.add(q,181,y,3)


def case():
    p = cloth()
    for i in range(-2,23):
        x, y = i*22, 185+i*3
        p.oval(x,y,14,14,'#bf3153')
        p.oval(x,y-1,14,14,W)
        for j in range(5):
            p.oval(x+9*math.cos(j*math.pi/4),y-1+9*math.sin(j*math.pi/4),1.6,1.6,'#e4809b')
    p.poly([(0,142),(416,199),(416,239),(0,182)],'#b12457')
    for y in [146,177]:
        for x in range(0,416,7):
            p.line([(x,y+x*.137),(x+4,y+(x+4)*.137)], '#ffc4bc',1)
    for x in range(7,416,16):
        heart(p,x,162+x*.137,4,'#f7829d')
    return p


def hang(p):
    for x in (214,286,372):
        ring(p,x,142,5,6)
        glass(p,x,138,3.5,GOLD)


def upper(g):
    p = case()
    p.add(locket(),0,25,5)
    ribbon(p,33,104)
    hang(p)
    for x,y,r in [(191,41,3),(199,43,1.8)]:
        heart(p,x,y,r+1.5,W)
        heart(p,x,y,r,'#ec3971')
    # Frayed corners on the old foil seal, far from the lettering.
    for x,y in [(185,55),(188,48),(200,44),(194,43),(194,40),(197,47)]:
        p.oval(x,y,.8,.8,GOLD[1])
    g.sprite('WALL',p.done(),fmt='etc1')
    p = case()
    g.sprite('ROOM',p.done(),fmt='etc1')
    for n, q in [('PENDANT',winged()),('CHERRY',cherry()),('BELL',bell())]:
        pad = Plate(q.w+12,q.h+12)
        pad.add(q,6,6,3.5)
        g.sprite(n,pad.done(),fmt='rgba4')
    for n, color in [('BEAD',ROSE),('MILK', ['#8d4965','#ffe6e6',W,'#e9bcca'])]:
        p = Plate(14,14)
        glass(p,7,7,5.6,color)
        g.sprite(n,p.done(),fmt='rgba8')
    p = Plate(128,128,'#ffd9e1')
    p.rect(2,2,126,126,'#fff5ec',0,'#fbbfab')
    for i in range(4):
        p.poly([(0,0),(24,0),(0,24)],'#ec989c')
        p.line([(0,21),(21,0)],W)
        p.im=p.im.transpose(Image.Transpose.ROTATE_90)
        p.d=ImageDraw.Draw(p.im)
    p.line([(23,92),(103,92)],'#eca59d',1)
    ring(p,63,91,6,7)
    p.add(clasp(),-4,9,2)
    g.sprite('WAITING',p.done(),fmt='etc1')
    p = cloth(128,128,12)
    p.add(winged(),0,10,3)
    chain(p,64,0,3)
    for i in range(5):
        spark(p, [14,106,26,111,89][i],[23,34,91,96,15][i], 4+i%3)
    g.sprite('SLEEVE',p.done(),fmt='rgb565')
    g.sprite('EMPTY',clasp().done(),fmt='etc1a4')
    p = cloth(256,128,11,0)
    p.rect(0,0,256,56,'#c31548')
    lace(p,9)
    p.rect(0,0,256,9,'#fff4df')
    for y in (1,49,56):
        p.rect(0,y,256,y+5,'#e49147')
        p.rect(0,y+1,256,y+3,'#ffeba9')
    for x in range(6,256,18):
        heart(p,x,31,6,'#ffe3ab')
        heart(p,x,31,4,'#ff7492')
    lace(p,73)
    p.rect(0,64,256,72,'#ffdc9b')
    g.texture('BOX_SIDE',p.done(),fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh(gloss=.15))



if __name__ == '__main__':
    draw()
