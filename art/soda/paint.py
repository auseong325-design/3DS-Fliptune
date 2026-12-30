# SPDX-License-Identifier: MIT
"""Artwork at four samples per axis. Units are points on the two LCDs."""
import math
from random import Random
import numpy as np
from PIL import Image, ImageDraw, ImageColor, ImageFilter

S = 4
rng = Random(16)
rand = rng.uniform
white = 'fffef1'
ink = '06394b'
chrome = ['29647a', 'edffff', 'ffffff', '8dbbc7', '366477', '133748', 'aee5e6', 'ffffff', '7d9ea7']


def rgb(c):
    return ImageColor.getrgb('#' + c)


def blend(t, colors):
    colors = np.array([rgb(c) for c in colors])
    return np.stack([np.interp(t, np.linspace(0, 1, len(channel)), channel) for channel in colors.T], axis=-1)


def image(a):
    return Image.fromarray(np.uint8(np.clip(a, 0, 255)))


def coords(*p):
    return tuple(round(v*S) for v in p)


class Art:
    def __init__(self, w, h, color=None):
        self.im = Image.new('RGBA', (w*S, h*S), rgb(color) if color else None)
        self.d = ImageDraw.Draw(self.im)

    def box(self, x, y, w, h, c, r=0):
        if w <= 0 or h <= 0:
            return
        b = coords(x, y, x+w-.25, y+h-.25)
        if isinstance(c, str):
            self.d.rounded_rectangle(b, int(r*S), '#'+c)
            return
        a = image(blend(np.linspace(0, 1, b[3]-b[1]+1), c)[:, None]).resize((b[2]-b[0]+1,b[3]-b[1]+1))
        mask = Image.new('L', a.size)
        ImageDraw.Draw(mask).rounded_rectangle((0,0,a.width-1,a.height-1), int(r*S), 255)
        self.im.paste(a, b[:2], mask)

    def oval(self, x, y, rx, ry, c):
        self.d.ellipse(coords(x-rx, y-ry, x+rx, y+ry), '#'+c)

    def poly(self, c, *xy):
        self.d.polygon(coords(*xy), '#'+c)

    def line(self, c, w, *xy):
        self.d.line(coords(*xy), '#'+c, max(1,round(w*S)), joint='curve')

    def paste(self, a, x, y):
        self.im.alpha_composite(a.im, coords(x,y))

    def done(self, noise=0):
        im = self.im.resize((self.im.width//S, self.im.height//S), Image.Resampling.LANCZOS)
        if noise:
            a = np.array(im, float)
            a[:,:,:3] += np.random.default_rng(102).normal(size=(*a.shape[:2], 1))*noise
            im = image(a)
        return im


def screw(a,x,y,r=2):
    for k,c in [(1.25,'efffff'),(1.12,'285262'),(.84,'86adb3'),(.68,'d9eeec')]:
        a.oval(x,y+.25,k*r,k*r,c)
    a.line('204758',.7,x-.56*r,y+.55*r,x+.56*r,y-.55*r)


def sparkle(a,x,y,r):
    a.poly('ffffff',x-r,y,x-.16*r,y-.14*r,x,y-r*1.3,x+.16*r,y-.14*r,x+r,y,x+.16*r,y+.13*r,x,y+r*1.3,x-.16*r,y+.13*r)


def lens(w,h,down=False,orange=False):
    """Edge reflection, reflected horizon and two caustics in cast clear resin."""
    Y,X = np.mgrid[:h*S,:w*S]+.5
    x = (X/S-w/2)/(w/2-5)
    y = (Y/S-h/2)/(h/2-5)
    scale = h/2-5
    d = np.hypot(x,y)
    lip = (1-d)*scale
    lit = -.6*x-.8*y
    t = np.clip(1.1+lip*.23,0,1)
    metal = blend((lit+1)*.5,chrome)
    edge = np.where((lip < -2.2)[...,None],(74-48*lit)[...,None]*[.5,.96,1.16],metal)
    edge[lip>-.75] = [11,49,58]
    y -= (.07 if down else -.045)
    d = np.hypot(x,y)
    k = (1-d)*scale
    tint = ['ffe696','f9b844','ef8b20','f2a835','f9d073'] if orange else ['e3fff7','88eade','30beb2','52d2bf','b6f5e6']
    body = blend(.5+.5*y,tint)
    body *= (.79+.21*np.minimum(1,k/4)+lit*.06)[...,None]
    body += (np.exp(-((k-1)/.7)**2)*78 + 55*np.exp(-((k-3)/1.2)**2)*np.maximum(-lit,0))[...,None]
    shine = np.clip((-.17-y-.23*x+.22*x*x)*12,0,1)*np.clip((.91-d)*20,0,1)
    shine *= .14 + .35*np.maximum(0,-y)
    shine += .73*np.exp(-((x+.45)/.25)**2-((y+.65+.47*(x+.45))/.07)**2)
    shine += .72*np.exp(-((x-.58)/.17)**2-((y-.56+.64*(x-.58))/.044)**2)
    body += (255-body)*np.minimum(shine,1)[...,None]
    body *= (.87 if down else 1.)
    out = np.where((k>.2)[...,None],body,edge)
    out[lip < -3.1] = [1,51,68]
    alpha = np.where(lip >= -3.1,1,t*.48)
    return image(np.dstack((out,255*alpha))).resize((w,h),Image.Resampling.LANCZOS)


def ground(play,keyboard):
    a = Art(320,240)
    a.box(0,0,320,240,['105970','3fc2bd','b9fff0','71e5d9','4ac6c5','098595'])
    a.box(0,27,320,211,['e3fff9','baffef','a2f9e5','8debdc','5acec6'])
    a.box(0,28,320,2,white)
    for x in (0,317):
        a.box(x,30,3,208,'68d1c9')
        a.box(x+1,30,1,208,'d4ffef')
    if play:
        a.box(8,32,304,47,'238e97',5)
        a.box(9,33,302,45,['86c7c6','dcfff5','f6fffa','ccfff4'],4)
        a.box(13,76,294,1,'ffffff')
        # An enamel wave printed across the front, below the clear keys.
        for i,c in enumerate(['fffef1','50bdbf','2396a9','17687c','f2bc61','fce9b2']):
            xy=[]
            for x in range(0,322,2):
                y=[110,113,128,143,165,169][i]+math.sin(x*.027+i*.9)*8
                xy.extend([x,y])
            a.poly(c,*xy,320,193,0,193)
        for _ in range(44):
            x,y=rand(4,316),rand(110,160)
            r=rand(.7,4.8)
            a.oval(x,y,r,r,'cbfffa')
            a.oval(x,y+.2,r*.76,r*.76,'46cdd2')
            a.oval(x-r*.4,y-r*.54,.6,.45,'ffffff')
        for _ in range(180):
            a.oval(rand(1,319),rand(177,193),rand(.2,1),.36,rng.choice(['edbb6c','fffef8']))
        for x in (8,312):
            screw(a,x,185,2.5)
        a.box(0,193,320,7,chrome)
        a.box(0,200,320,34,['046277','22b1b1','12667b'],3)
    elif keyboard:
        a.box(4,30,312,204,['076478','279b9c','096278'],6)
    else:
        a.box(5,29,310,172,'187788',4)
        a.box(6,30,308,170,['b6f6ed','f5fff6','ebfff5','c7fde9'],3)

        a.box(6,202,310,34,'034a61',6)
        a.box(7,203,308,32,['8fc7c0','e5fff5','c4ffed'],5)
    a.box(0,236,320,4,chrome)
    return a.done(1.65).convert('RGB')


def key(style):
    a=Art(43,32)
    colors = dict(KEY=['ffffff','e8fff7','b3fae7','71e6ce','bffff6'],
                  KEY_DOWN=['46b6ac','85e5d6','affff3'],
                  PLATE=['ffffff','eafffa','eafffa','eafffa','c6f7e9'],
                  DARK=['058598','065c70','033d53'], SLOT=['84bab5','d1fcf1','f5fff2'],
                  LATCH=['fff9b4','ffe184','ffb22b','ffed92'])
    down=style in ('SLOT','KEY_DOWN')
    a.box(4,5,36,24,'00385275',4)
    a.box(3,3,36,24,'02506a',4)
    a.box(4,4,34,22,'388f98' if down else '50b5ac',3)
    a.box(4,5 if down else 4,34,21 if down else 20,colors[style],3)
    if not down:
        a.line('fffde3' if style!='DARK' else '48bac2',.75,6,5,35,5)
    return a.done()


def strip(selected,queue):
    a=Art(58,23)
    a.box(0,0,58,23,'0c6074',2)
    a.box(1,1,56,21,'5bb8bd' if not queue else '02839a',2)
    a.box(2,1,54,20,(['fff9ac','ffeaa3','ffce67'] if selected else
                     ['bdefef','f4fffd','d1f8f2'] if not queue else ['fffdf1','fff6d5','ffefbd']),1.5)
    if not queue:
        x=50 if not selected else 48
        a.box(x,0,58-x,23,'0c6174',2)
        a.box(x+1,1,56-x,20,['fff9b1','ff9f12','fb6216'] if selected else ['bcfff6','67ece4','209998'],1.6)
        for y in range(7,17,3):
            a.line('884516' if selected else '00717a',.65,x+2,y,55,y)
    else:
        for y in (5,17):
            a.oval(4,y,1.3,1.3,'2d8c90')
    return a.done()
