# SPDX-License-Identifier: MIT
"""Wheel Classic. Orthographic sections through the bezel, ring and keys.
The profiles are in screen points. Sample the edges more finely in the final print.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import starter, tint, Big, star

BLUE = '#165799'
RIM = (3, 3, 4, 5)
S = 3 if len(sys.argv) < 2 or int(sys.argv[1]) >= 1000 else 2


def rgb(c):
    return np.array(list(bytes.fromhex(c[1:])), np.float32)


def ramp(t, anchors):
    at, colours = zip(*anchors)
    return np.stack([np.interp(t, at, chan) for chan in zip(*map(rgb, colours))], -1).astype('f')


class Surface:
    def __init__(self, w, h, base='#ffffff'):
        self.w, self.h = w, h
        self.y, self.x = (np.indices((h*S, w*S), dtype='f') + .5) / S
        self.a = np.empty((*self.x.shape, 3), 'f')
        self.a[:] = rgb(base)
        self.alpha = np.ones_like(self.x) if base != '#000000' else np.zeros_like(self.x)

    def coat(self, mask, colour, opacity=1):
        f = (mask * opacity).astype('f')
        value = rgb(colour) if isinstance(colour, str) else colour
        self.a += (value - self.a) * f[..., None]
        self.alpha += f * (1-self.alpha)

    def grain(self, mask, size):
        rng = np.random.default_rng(2217)
        self.a += (rng.normal(size=self.x.shape) * size * mask)[..., None]

    def image(self, alpha=False):
        a = np.dstack([self.a, 255*self.alpha]) if alpha else self.a
        return Image.fromarray(np.clip(a, 0, 255).astype('uint8')).resize((self.w, self.h), Image.Resampling.LANCZOS)

    def bezel(self, x, y, w, h):
        dx = abs(self.x-x-w/2)-w/2
        dy = abs(self.y-y-h/2)-h/2
        r = np.maximum(dx, dy)
        self.coat(r < 3, ramp(r, [(-1, '#455465'), (0, '#29313d'), (.8, '#515865'),
                                  (1.3, '#a8b7bf'), (2, '#fdfefe'), (3, '#ced6dc')]))
        lcd = ramp(self.y, [(y, '#dbe4e9'), (y+4, '#f3f8fa'), (y+h*.45, '#fffefd'), (y+h, '#e1ebf3')])
        self.coat(r < 0, lcd)
        self.coat((r < 0) & (r > -2), '#355572', .16*np.maximum(0, 1+r/2))

    def wheel(self, cx, cy, radius, seat=False):
        x, y = self.x-cx, self.y-cy
        d = np.hypot(x, y)
        k = d-radius
        light = -(y*.81 + x*.58) / np.maximum(d, 1)
        # Depth cast on the backing by the clear edge. A bright crescent catches the opposite side.
        self.coat(k > 0, '#647482', .29*np.exp(-(k/4.6)**2)*(.83+.5*light))
        lip = ramp(k, [(-5, '#adb4bb'), (-3.3, '#c0c6cc'), (-1.7, '#dbe0e2'),
                       (-.85, '#909ba7'), (0, '#2c3645'), (1., '#718396'),
                       (2., '#eeeef0'), (2.9, '#ffffff'), (4., '#c3ced5')])
        self.coat(k < 4, lip, soften(4-k))
        self.a += ((np.exp(-((k+1)/1.7)**2)*48 - np.exp(-((k-1.7)/1.3)**2)*58)*light)[..., None]
        if seat:
            return
        face = ramp(.45*x+y, [(-110, '#dfe1e3'), (-32, '#c8ccd0'), (69, '#b6bac0'), (150, '#adb1b8')])
        self.coat(k < -1.6, face, soften(-1.6-k))
        self.coat(k < -1, '#475362', np.exp(-((k+2)/3)**2)*.45*np.maximum(0,light))
        self.grain(k < -1.2, 3.1*S)
        # Thumbs polish the lower right arc first.
        worn = np.exp(-((d-radius*.73)/12)**2)*np.clip((x+y*.8)/75, 0, 1)
        self.coat(k < -2, '#fdfdfc', .21*worn)


def soften(d):
    t = np.clip(d, 0, 1)
    return t*t*(3-2*t)


def casing(p, x, width, foot, inset):
    # Distance to the rolled return. Both sides reflect the same sill at different angles.
    y = p.y
    rad = 33 if foot is not None and inset == 1 else 21
    dx = abs(x-width/2)-width/2+rad
    dy = 33-y if foot is None else y-foot+rad
    d = rad - np.minimum(np.maximum(dx, dy), 0) - np.hypot(dx.clip(0), dy.clip(0))
    s = d / inset
    light = (x < width/2)
    sky = y + np.where(light, 0., -38.) + .15*x - 3.8*d
    if foot is None:
        sky = 190 - sky * .88
    lamp = soften((sky-57)/6)*soften((83-sky)/8) + .8*soften((sky-119)/9)*soften((157-sky)/8)
    p.a[:] = ramp(s, [(-1., '#374b5d'), (0, '#18202d'), (.65, '#607080'),
                      (1.4, '#e7f6fe'), (2.5, '#8a9ca8'), (3.4, '#2a3444'),
                      (4.3, '#d8e2e4'), (5., '#ffffff'), (5.7, '#384854'),
                      (6.8, '#b6c1c8'), (7.9, '#ffffff'), (9., '#f8fcfe'),
                      (10., '#c0cdd5'), (14., '#efefea')])
    p.a += ((lamp-.32)*soften(5.4-s)*soften(s)*(83 if foot is None else 100))[...,None]
    # Small nicks where the player is set down.
    for base, slope in [(148, 1.4), (154, 1.8), (151, 1.65)]:
        nick = y + slope*d - base
        p.coat(light & (s>1) & (s<5) & (abs(nick)<.6), '#ffffff', .65)
    # Window and mullion in the clear skin, refracted twice at the roll.
    q = x + .48*y - 6*soften((16-s)/7)
    p.coat(s>10, ramp(.5*x+y, [(30,'#fffef8'), (174,'#eeeef0'), (390,'#d7dce0')]), soften((s-10)/5))
    pane = soften((q-71)/2)*soften((128-q)/3) + .76*soften((q-134)/2)*soften((144-q)/2)
    pane += .44*soften((q-width-9)/6)*soften((width+24-q)/2)
    p.coat(s>5.8, '#ffffff', pane*.93)
    p.coat((s>6) & (s<12), '#ffffff', .74*soften((q-61)/5)*soften((110-q)/3))
    p.coat(d<0, '#35475a', .55)


def imprint(p):
    # Screen-printed type number on the white layer, slightly lost at the W.
    letters = ('10001 000 111 111', '10001 000 001 001', '10101 111 111 111',
               '10101 000 100 100', '01010 000 111 111')
    u, v = p.x-37, p.y-173
    for j, row in enumerate(letters):
        for i, c in enumerate(row):
            if c == '1':
                p.coat((abs(u-1.25*i)<.59) & (abs(v-1.25*j)<.6), '#5f7183', .81 if i>3 else .58)
    d = np.hypot(p.x-27, p.y-175)
    p.coat((d<4.7) & (d>2.), '#728393', .76)
    p.coat((abs(p.x-27)<1.3) & (abs(p.y-172)<.48), '#fffefe')
    # Scuff following the turn of a thumb just below the cut.
    k = np.hypot(p.x-154, p.y-108)
    for radius, left, right in [(100, 216, 245), (102, 225, 239)]:
        fade = soften((p.x-left)/10)*soften((right-p.x)/6)
        line = (abs(k-radius)<.48) & (p.y>136)
        p.coat(line, '#748798', .60*fade)
        p.coat(np.roll(line,S,0), '#ffffff', fade)


def body(page):
    p = Surface(320, 240)
    x, y = p.x, p.y
    edge = np.minimum(x, 320-x)
    casing(p, x, 320, 211 if page == 'WHEEL' else 242, 1 if page == 'WHEEL' else .67)
    if page == 'PLAY':
        p.bezel(10, 33, 300, 41)
        for cx, r in [(56, 35), (160, 47), (264, 35)]:
            p.wheel(cx, 134, r, seat=True)
    elif page == 'WHEEL':
        p.wheel(160, 115, 83)
        imprint(p)
    elif page == 'LIST':
        p.bezel(8, 30, 304, 170)
    elif page == 'KEYS':
        p.bezel(7, 31, 306, 204)
        p.coat((y > 58) & (y < 235) & (edge > 7), '#d3dee6')
    if page in ('WHEEL', 'LIST'):
        p.coat(y >= 203, ramp(y, [(203, '#778898'), (204, '#ffffff'), (211, '#f6fbfe'),
                                   (233, '#c4d0db'), (236, '#838e9e'), (237, '#ffffff'), (240, '#c3cad1')]))
    return p.image()


def button(r, down=False, side=False):
    p = Surface(2*r+10, 2*r+10, '#000000')
    x, y = p.x-r-5, p.y-r-5
    d = np.hypot(x, y)-r
    p.a[:] = rgb('#273043')
    p.alpha = np.clip((2-d+.7*y/r)/2, 0, .7)
    p.coat(d < .6, '#52565d')
    face = ramp(.45*x+y, [(-r, '#ffffff'), (-r*.2, '#f8faf9'), (r, '#d7dfe5')])
    if side:
        face = ramp(.45*x+y, [(-r, '#fffefa'), (-r*.12, '#f3f4f4'), (r, '#ced7dd')])
    p.coat(d < 0, face)
    p.a -= ((d < 0) * (np.exp(-((d+.48)/1.05)**2)*(19+41*(x*.5+y)/r) +
                       np.exp(-((d+2.4)/1.0)**2)*(-5+9*(x*.5+y)/r)))[..., None]
    if down:
        p.coat(d < 0, '#3d5566', .19+.44*np.exp(-((d+1.5)/1.5)**2))
        p.coat(abs(d+2.8)<.75, '#ffffff', .62*soften((x*.48+y)/r+.1))
    return p.image(True)


def cap(w, h, kind):
    p = Surface(w+7, h+8, '#000000')
    x, y = p.x-3, p.y-3
    dx, dy = np.minimum(x, w-x), np.minimum(y, h-y)
    d = np.minimum(dx, dy)
    dark = kind == 'DARK'
    down = kind in ('KEY_DOWN', 'SLOT')
    p.a[:] = rgb('#19324a')
    p.alpha = np.clip((d+2.5)/3, 0, .45)
    p.coat(d >= 0, '#485560' if not dark else '#063c73')
    face = ramp(y, [(0, '#ffffff'), (h-4, '#e8edf1'), (h-2, '#a4aeb9'), (h-1, '#788895')])
    if kind == 'PLATE':
        face = ramp(y, [(0, '#b5c4d0'), (2, '#ffffff'), (h-2, '#f1f7fb'), (h, '#a9b9c9')])
    if dark:
        face = ramp(y, [(0, '#5099d9'), (h*.5, '#1e68ab'), (h, '#0b478b')])
    if down:
        face = ramp(y, [(0, '#4b5c71'), (3, '#c2ced8'), (h-1, '#f4f8fa')])
    p.coat(d > .8, face)
    return p.image(True)


def tabs(kind):
    p = Surface(64, 28)
    x, y = p.x, p.y
    rows = {
        'TAB': ['#fdfefe', '#e9edf0', '#cdd3da', '#9ea6b0', '#586574'],
        'TAB_ON': ['#5aa6ea', '#2578c6', '#1462ac', '#104f90', '#073260'],
        'TAB_DOWN': ['#0c3256', '#16467c', '#23598a', '#35649e', '#0a2d4b']}
    p.a[:] = ramp(y, list(zip([0, 13, 14, 26, 27], rows[kind])))
    p.coat((x < 1) | (y < 1), '#ffffff', .62)
    p.coat(x > 63, '#283440', .64)
    return p.image()


def marks():
    masks = starter()
    pair = Big(24, 16).poly([(1, 1), (11, 8), (1, 15)]).poly([(10, 1), (20, 8), (10, 15)]).box(20, 1, 23, 15).done()
    masks.update(S_PLAY=Big(28, 28).poly([(4, 1), (25, 14), (4, 27)]).done(),
                 S_PAUSE=Big(24, 28).box(2, 2, 9, 26).box(15, 2, 22, 26).done(),
                 S_NEXT=pair, S_PREV=pair[:, ::-1],
                 BOTH=Big(24, 16).poly([(1, 1), (11, 8), (1, 15)]).box(13, 1, 16, 15).box(19, 1, 22, 15).done(),
                 CHEV=Big(10, 14).line([(2, 2), (7, 7), (2, 12)], 2.2).done(),
                 DOT=Big(12, 14).oval(1, 9, 7, 13).box(5, 2, 7, 11).poly([(6, 2), (11, 1), (11, 4), (6, 5)]).done(),
                 PLAYS=Big(13, 12).poly([(1, .5), (12, 6), (1, 11.5)]).done(),
                 STAR=star(8, 4.18, 17), STAR_OFF=np.clip(star(8, 4.18, 17)-star(5.3, 2.6, 17), 0, 1))
    return masks


def wall():
    p = Surface(416, 240)
    x, y = p.x-8, p.y
    casing(p, x, 392, None, 1.34)
    p.bezel(32, 28, 344, 189)
    p.coat((x > 24) & (x < 368) & (y > 28) & (y < 217) & (x+.45*y < 180), '#d6e6f6', .24)
    # Upper lip of the thumb ring disappearing below the hinge.
    k = np.hypot(x-196, y-376)-148
    p.coat(k < 3., ramp(k, [(-10, '#c7ced3'),(-1, '#e1e6ea'), (0, '#424959'),
                             (1, '#a3afb5'),(2, '#ffffff'),(3, '#f4f4f5')]))
    # White lead and one earphone, with a soft cast shadow on the casing.
    cord = np.where(x<360, y-231-.0026*(x-360)**2, np.hypot(x-360,y-215)-16)
    stem = (x-387)*.982+(y-164)*.19
    along = (y-164)*.982-(x-387)*.19
    head = np.hypot(stem, along*.88)
    wire = (x > 238) & (x < 381) & (y > 214)
    line = cord
    a = (along > 7) & (along < 55)
    profile = np.interp(along, [8,16,21,40,41,43,45,48,49,52,55], [9,7,6,6,5,6,5.6,5.6,4.6,4.6,3.6])
    delta = np.minimum(np.where(a,abs(stem)-profile,100),np.where(wire,abs(line)-4.,100))
    delta = np.minimum(delta,head-17)
    shadow = Image.fromarray((255*(delta<0)).astype('uint8'))
    for offset, blur, opacity in [(5, 4, .37), (2, 1.5, .4)]:
        m = np.asarray(shadow.filter(ImageFilter.GaussianBlur(blur*S)), 'f')/255
        m = np.roll(m, (offset*S, int(.6*offset*S)), (0,1))
        m[:offset*S] = 0
        p.coat(x>200, '#192331', m*opacity)
    tube = [(-1, '#8a959c'),(-.83, '#eef1ef'),(-.44, '#ffffff'),(.1, '#ebece9'),
            (.75, '#abb4bb'),(.94, '#87939c'),(1, '#c2c8c7')]
    p.coat(wire & (abs(line)<4), ramp(line/4,tube))
    p.coat(a & (abs(stem)<profile), ramp(stem/profile,tube))
    for q in (41, 44, 49, 52):
        p.coat((abs(along-q)<.65) & (abs(stem)<profile),'#64727c',.62)
    p.coat(head<17, ramp(np.hypot(stem+5,along+6),[(5,'#ffffff'),(15,'#e9eae8'),(21,'#9aa6b0'),(25,'#e0e3e1')]))
    grille = np.hypot((stem+2)*1.15, along+2)
    p.coat(grille<14, ramp(grille, [(0,'#617080'),(9,'#35404b'),(10,'#151e28'),(11,'#87939b'),
                                    (12,'#fbfefa'), (13,'#d4dcd9'),(14,'#7c8891')]))
    p.coat((grille<9.3) & (np.hypot((stem+along*.3)%2.6-1.3,along%2.6-1.3)<.65),'#111722')
    p.coat((abs(along-19)<1) & (abs(stem)<3.6), '#5b6974')
    return p.image()


def print_player():
    # Print of this player, including the three lines of its menu.
    p = Surface(128, 128)
    x, y = p.x, p.y
    p.a[:] = ramp(x*.36+y, [(0,'#eff7fa'),(105,'#97b1ca'),(168,'#536984')])
    p.coat((x+.62*y)%31 < .7, '#fcfcff', .16)
    d = np.hypot(np.maximum(0, abs(x-64)-24), np.maximum(0, abs(y-63)-45))-9
    p.coat(d<11, '#132231', .58*np.exp(-((d-1)/4)**2)*np.clip(y/78,0,1))
    p.coat(d<1, ramp(d, [(-3,'#fdfdfc'),(-2,'#ecf1f2'),(-1,'#ffffff'),(0,'#748290'),(1,'#37455a')]))
    p.bezel(37, 17, 54, 38)
    p.coat((x>37) & (x<91) & (y>17) & (y<22),'#526980')
    p.coat((x>37) & (x<91) & (y>28) & (y<34),BLUE)
    for i, w in enumerate([21, 30, 24, 17, 22]):
        p.coat((x>40) & (x<40+w) & (abs(y-25-6*i)<1), '#ffffff' if i==1 else '#56657a')
    p.wheel(64, 85, 24)
    r = np.hypot(x-64,y-85)
    p.coat(r<10, ramp(r, [(8,'#f9fbfd'),(9,'#e4e9ee'),(10,'#6c747d')]))
    p.coat((abs(x-64)<5) & (abs(abs(y-85)-17)<1), '#525c6e')
    p.coat((abs(abs(x-64)-17)<2.2) & (abs(y-85)<2), '#525c6e')
    p.coat((abs(y-86+np.where(x<63,-(x-63),x-63))<1) & (x>60) & (x<69), '#4f6175')
    return p.image()


def plug():
    # The loose lead doubles back on itself. The other end is an earbud.
    p = Surface(212, 64, '#000000')
    x, y = p.x, p.y
    p.a[:] = rgb('#314055')
    lead = np.where(x<32, np.hypot(x-32,y-29)-15, abs(y-29)-15)
    wire = (x < np.where(y>29, 101, 77)) & (abs(lead)<3.3)
    tube = [(-1, '#657688'),(-.62, '#ffffff'),(-.23, '#f9faf9'),(.65, '#bdc8cd'),(1, '#626e7e')]
    p.coat(wire, ramp(lead/3.3, tube))
    stem = (y-14)+.08*(x-77)
    p.coat((x>59) & (x<96) & (abs(stem)<5), ramp(stem/5, tube))
    for k in (62,66,70):
        p.coat((abs(x-k)<.65) & (abs(stem)<5), '#586c80', .71)
    head = np.hypot((x-100)*.88,y-16)
    p.coat(head<13, ramp(head, [(0,'#ffffff'),(8,'#eff2f2'),(10,'#fdfdfd'),(12,'#a1acb5'),(13,'#536071')]))
    grille = np.hypot((x-102)*.95,y-15)
    p.coat(grille<9, ramp(grille, [(0,'#39434e'),(7,'#243244'),(8,'#c0cad0'),(9,'#ffffff')]))
    p.coat((grille<7) & ((x+y*.35)%2.5<1.) & (y%2.3<1.), '#758696')
    x, y = x-137, y-44
    h = np.interp(x, [-42,-41,-39,-38,-22,-21,13,14,17,18,55,57,63,66],
                   [3.3,6,6,7,8,10,10,8,8,5,5,4,5,0])
    inside = (abs(y)<h) & (x>=-42) & (x<66)
    t = y/np.maximum(h,1)
    p.coat(inside, ramp(t, tube))
    p.coat(inside & (x>16),ramp(t,[(-1,'#67391e'),(-.7,'#efbc5a'),(-.4,'#fffcdd'),
                           (.35,'#b17633'),(.52,'#764828'),(.87,'#e3a34c'),(1,'#674124')]))
    for q in (30,44,54):
        p.coat(inside & (abs(x-q)<1.25),'#1d2530')
    for q in (-38,-34,-30,-26,-21,13):
        p.coat(inside & (abs(x-q)<.6),'#788797')
    shadow = Image.fromarray((p.alpha*255).astype('uint8')).filter(ImageFilter.GaussianBlur(2*S))
    p.alpha += (1-p.alpha)*.43*np.roll(np.asarray(shadow,'f')/255,(3*S,S),(0,1))
    return p.image(True)


def box():
    p = Surface(256, 128)
    x, y = p.x, p.y
    p.a[:] = ramp(y, [(0,'#bec5c9'),(3,'#fffefd'),(47,'#f3f2ec'),(49,'#c4bfb6'),
                      (51,'#e8e5df'),(52,'#fffdf6'),(61,'#eee9e0'),(64,'#c6c4bb'),(124,'#dedcd4')])
    for k in (48, 208):
        p.coat((abs(x-k)<1) & (y<52),'#bbb8ad')
        p.coat((abs(x-k-1.5)<.6) & (y<52),'#ffffff')
    # Printed wheel pictogram, stock code and folded ends.
    d = np.hypot(x-72, y-24)
    p.coat((d<15) & (d>6),'#92a0b0')
    p.coat((abs(x-72)<3) & (abs(y-14)<1), '#fafafa')
    for i in range(10):
        p.coat((abs(x-163-3*i)<.45+.32*(i%3)) & (y>17) & (y<32), '#788596')
    p.grain(y>0, 6*S)
    return p.image()


def carton():
    p = Surface(416, 240)
    x, y = p.x, p.y
    p.a[:] = ramp(y, [(0,'#c8d2df'),(112,'#edf0f4'),(116,'#a3afbf'),(118,'#f0f3f8'),
                      (120,'#b8babb'),(134,'#e1dfd9'),(239,'#fbfbfa')])
    # The lid stands behind the line of boxes. An ink drawing folded over the spine.
    u, v = x-313, y-94
    d = np.hypot(u, v)
    p.coat((d<65) & (d>27) & (y<116),'#a9b8c9')
    p.coat((abs(u)<10) & (abs(v+46)<2), '#f4f6f9')
    p.coat((abs(abs(u)-48)<6) & (abs(v)<5),'#f4f6f9')
    for k in range(3):
        p.coat((abs(y-54-8*k)<1.3) & (x>29) & (x<141-27*k),'#8ea1b7')
    p.coat((y>=24) & (y<31),'#637f9d')
    p.coat((abs(x-18)<1)|(abs(x-394)<1),'#858d93',.38)
    p.grain(y>0, 4*S)
    return p.image()


def draw():
    g = pack.Group('wheel')
    for page in ('PLAY', 'WHEEL', 'LIST', 'KEYS'):
        g.sprite('G_'+page, body(page), fmt='etc1')
    for name in ('KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'SLOT'):
        g.nine(name, cap(24, 20, name), (7, 8, 8, 10), fmt='rgba8')
    for name, r in [('BIG', 44), ('HUB', 31), ('ROUND', 11), ('SIDE', 32)]:
        for down in (False, True):
            g.sprite(name + ('_DOWN' if down else ''), button(r, down, name == 'SIDE'), fmt='etc1a4')
    g.sprite('CONTACT', button(4), fmt='rgba8')
    g.sprite('KNOB', button(6), fmt='rgba8')
    g.sprite('FADER', button(8), fmt='rgba8')
    for tab in ('TAB', 'TAB_ON', 'TAB_DOWN'):
        g.sprite(tab, tabs(tab), fmt='rgba8')
    for name, mask in marks().items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (30, 32, 36)), fmt='rgba8')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')
    g.sprite('WALL', wall(), fmt='etc1')
    g.sprite('ROOM', carton(), fmt='etc1')
    g.sprite('EMPTY', plug(), fmt='etc1a4')
    g.texture('BOX_SIDE', box(), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())
    g.sprite('SLEEVE', print_player(), fmt='rgb565')
    g.save()


if __name__ == '__main__':
    draw()
