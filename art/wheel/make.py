# SPDX-License-Identifier: MIT
"""Wheel Classic and Wheel Black. Orthographic sections through the bezel, ring and keys.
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

NIGHT = False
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
        # A small radius at the corner of the glass, inside a thin gasket.
        dx = abs(self.x-x-w/2)-w/2+4
        dy = abs(self.y-y-h/2)-h/2+4
        r = np.minimum(np.maximum(dx, dy), 0) + np.hypot(dx.clip(0), dy.clip(0)) - 4
        outline = [(0, '#02060a'), (.6, '#070c0e'), (1.3, '#899499'), (2, '#0b1013')] if NIGHT else [
            (0, '#202627'), (.6, '#40454a'), (1.25, '#4f5559'), (2, '#fcfdff')]
        self.coat(r < 2, ramp(r, outline))
        lcd = [(0, '#101920'), (.06, '#17212b'), (1, '#0d131b')] if NIGHT else [
            (0, '#e3e9ef'), (.08, '#ffffff'), (.72, '#ffffff'), (1, '#f5f8fa')]
        self.coat(r < 0, ramp((self.y-y)/h, lcd))
        self.coat((r < 0) & (r > -2), '#040b11', .25*np.maximum(0, 1+r/2))

    def wheel(self, cx, cy, radius, seat=False):
        x, y = self.x-cx, self.y-cy
        d = np.hypot(x, y)
        k = d-radius
        light = -(y*.81 + x*.58) / np.maximum(d, 1)
        # A thin polished seam. The backplate and the centre are flush with the wheel.
        self.coat(k > 0, '#010407' if NIGHT else '#737e8a',
                  (.42 if NIGHT else .18)*np.exp(-(k/3.2)**2)*(.7-.52*light))
        self.coat(k < 1, '#040709' if NIGHT else '#afb3b8', soften(1-k))
        self.a += (np.exp(-((k-.18)/.53)**2)*(.58-light)*(21 if NIGHT else 44))[..., None]
        if seat:
            return
        face = [(-1, '#31363b'), (0, '#242a2d'), (1, '#161c1e')] if NIGHT else [
            (-1, '#dedfe0'), (0, '#d3d6d9'), (1, '#c3c6c9')]
        self.coat(k < 0, ramp((.45*x+y)/radius, face))
        self.coat(k < 0, '#ffffff', np.exp(-((k+.35)/.46)**2)*(.13 if NIGHT else .74)*light.clip(0))
        self.grain(k < -.45, (1.65 if NIGHT else 1.1)*S)


def soften(d):
    t = np.clip(d, 0, 1)
    return t*t*(3-2*t)


def casing(p, x, width, foot, inset):
    # Narrow metal return, then a continuous transparent face. One large window
    # crosses the resin at the same angle on the two halves, never the LCD or dial.
    y = p.y
    rad = 21
    dx = abs(x-width/2)-width/2+rad
    dy = rad-y if foot is None else y-foot+rad
    d = rad - np.minimum(np.maximum(dx, dy), 0) - np.hypot(dx.clip(0), dy.clip(0))
    s = d / inset
    steel = [(0, '#13191d'), (.6, '#283338'), (1.32, '#c0c7c9'), (2, '#626c72'),
             (2.6, '#070c0f' if NIGHT else '#fbfbfb')]
    p.a[:] = ramp(s, steel)
    p.a += (np.sin(.019*y+.014*x)*soften(2.5-s)*32)[..., None]
    v = (y + .37*x) / (p.h + .37*width)
    resin = [(0, '#0b1519'), (.54, '#050c0f'), (1, '#010506')] if NIGHT else [
        (0, '#f3f5f5'), (.5, '#efeff0'), (1, '#d9dcdf')]
    p.coat(s>2, ramp(v, resin), soften(s-2))
    # The lower edge of the reflected window reaches the foot near the right corner.
    q = x - .525*y - width*(.144 if foot is None else .505) + soften((6-s)/3)*2
    f = (.57-.33*(y/240)) if foot is None else (.30-.255*(y/240))
    p.coat(s>2, '#e3f1f6' if NIGHT else '#ffffff', soften(q+.5)*(f if NIGHT else .68))
    p.coat((s>2) & (abs(q)<.52), '#f9ffff', f*.28)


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
    elif page == 'LIST':
        p.bezel(8, 30, 304, 170)
    elif page == 'KEYS':
        p.bezel(7, 31, 306, 204)
        p.coat((y > 58) & (y < 235) & (edge > 7), '#0d1319' if NIGHT else '#d3dee6')
    if page in ('WHEEL', 'LIST'):
        strip = [(203, '#05090d'), (204, '#49545d'), (205, '#27313a'), (236, '#10171e'),
                 (239, '#060b0f')] if NIGHT else [(203, '#7b8894'), (204, '#ffffff'),
                 (205, '#f7f9fb'), (236, '#d5dce2'), (239, '#b0b8bf')]
        p.coat(y >= 203, ramp(y, strip))
    return p.image()


def button(r, down=False, side=False):
    p = Surface(2*r+10, 2*r+10, '#000000')
    x, y = p.x-r-5, p.y-r-5
    d = np.hypot(x, y)-r
    if r == 31:
        p.alpha = (d <= .4).astype('f')
        surface = [(-1, '#0b1317'), (.7, '#050b0e')] if NIGHT else [
            (-1, '#ffffff'), (.7, '#f6f7f8')]
        p.a[:] = ramp((x*.5+y)/r, surface)
        p.coat((d > -.75) & (d <= .4), '#010305' if NIGHT else '#b2b8bd')
        p.coat(d < -.7, '#58a1cc' if NIGHT else '#5d7088',
               (.16 if down else 0) + (.4 if down else .025)*np.exp(-((d+1.5)/2.1)**2))
        return p.image(True)
    if NIGHT and r > 10:
        p.a[:] = rgb('#05090c')
        p.alpha = np.clip((1.35-d+.45*y/r)/1.5, 0, .8)
        p.coat(d < .6, '#06090c')
        p.coat(d < 0, ramp((.36*x+y)/r, [(-1, '#505960'), (0, '#2b343b'), (1, '#151c22')]))
        p.a -= ((d < 0)*np.exp(-((d+.7)/.7)**2)*(x*.35+y)/r*42)[..., None]
        if down:
            p.coat(d < 0, '#05080b', .22+.55*np.exp(-((d+1.5)/1.5)**2))
        return p.image(True)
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
    if NIGHT and not dark:
        p.coat(d >= 0., '#070e14')
        face = ramp(y, [(0, '#7d8994'), (2, '#44505b'), (h-2, '#1c252d'), (h, '#10171e')])
        if kind == 'PLATE':
            face = ramp(y, [(0, '#86929b'), (2, '#26313a'), (h-2, '#17212a'), (h, '#06080a')])
        if down:
            face = ramp(y, [(0, '#050b11'), (3, '#141e28'), (h-1, '#34424e')])
    p.coat(d > .8, face)
    return p.image(True)


def tabs(kind):
    p = Surface(64, 28)
    x, y = p.x, p.y
    rows = {
        'TAB': ['#fdfefe', '#e9edf0', '#cdd3da', '#9ea6b0', '#586574'],
        'TAB_ON': ['#5aa6ea', '#2578c6', '#1462ac', '#104f90', '#073260'],
        'TAB_DOWN': ['#0c3256', '#16467c', '#23598a', '#35649e', '#0a2d4b']}
    if NIGHT:
        rows['TAB'] = ['#56616a', '#343d46', '#283038', '#131b23', '#04080c']
    p.a[:] = ramp(y, list(zip([0, 13, 14, 26, 27], rows[kind])))
    p.coat((x < 1) | (y < 1), '#ffffff', .16 if NIGHT else .62)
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
    # The upper arc exposes the same matte compound on both screens.
    p.wheel(204, 377, 148)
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
    if NIGHT:
        p.coat(d < -.6, '#070f14')
        p.coat((d < -.6) & (x > 39+.53*y), '#f4ffff', .51*(1-y/128))
    p.bezel(37, 17, 54, 38)
    p.coat((x>37) & (x<91) & (y>17) & (y<22),'#526980')
    p.coat((x>37) & (x<91) & (y>28) & (y<34),BLUE)
    for i, w in enumerate([21, 30, 24, 17, 22]):
        p.coat((x>40) & (x<40+w) & (abs(y-25-6*i)<1), '#ffffff' if i==1 else ('#e9eff5' if NIGHT else '#56657a'))
    p.wheel(64, 85, 24)
    r = np.hypot(x-64,y-85)
    p.coat(r<9, '#050c0e' if NIGHT else '#fafafa')
    p.coat((abs(x-64)<5) & (abs(abs(y-85)-19)<1), '#ffffff')
    p.coat((abs(abs(x-64)-19)<2.2) & (abs(y-85)<2), '#ffffff')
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
    if NIGHT:
        p.a[:] = p.a * .21 + rgb('#02080b')
        p.coat((d<15) & (d>6), '#84919d')
    p.grain(y>0, (2 if NIGHT else 6)*S)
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
    if NIGHT:
        p.a[:] = p.a * .14 + rgb('#03090e')
        p.coat((d<65) & (d>27) & (y<116), '#394651', .67)
    p.grain(y>0, (1.3 if NIGHT else 4)*S)
    return p.image()


def draw(name='wheel'):
    g = pack.Group(name)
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
