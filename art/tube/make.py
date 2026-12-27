# SPDX-License-Identifier: MIT
"""Glass Tube. Face-on sections of the moulding, spun collar and tube, in screen points.
The bevels use the normals of the cut itself. No ray sampling is needed.
"""
import sys
from pathlib import Path
from math import sin, cos, pi
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, tint, points, star

CY, GOLD = '#78ffe2', '#ffc45c'


def rgb(a):
    return Image.fromarray(np.clip(a, 0, 255).astype('uint8'))


def grid(w, h):
    y, x = np.mgrid[:h, :w] + .5
    return x, y


def noise(x, seed=202):
    return np.random.default_rng(seed).normal(size=x.shape)


def frame(d, xy, colours, radius=4):
    x, y, r, b = xy
    for i, c in enumerate(colours):
        d.rounded_rectangle((x+i, y+i, r-i, b-i), max(0, radius-i), fill=c)


def window(d, xy):
    frame(d, xy, ['#606769', '#05070b', '#000002', '#081215'], 5)
    x, y, r, b = xy
    d.line((x+6, y, r-7, y), '#14171a')
    for j in range(y+5, b-3, 3):
        d.line((x+5, j, r-5, j), '#0a1718')
    d.line((x+5, y+3, r-5, y+3), '#172025')


def plate(w, h):
    x, y = grid(w, h)
    raw = 14 + 21*np.exp(-((x+1.7*y-110)/215)**2) + 8*(y+.32*x < 151) + 1.6*noise(x)
    a = rgb(raw[..., None]*[.96, 1., 1.12])
    d = ImageDraw.Draw(a)
    for i, c in enumerate(('#000103', '#52565b', '#272a32', '#17191f')):
        d.line((0, h-5+i, w, h-5+i), c)
    return a, d


def lower(page):
    a, d = plate(320, 240)
    if page == 'PLAY':
        window(d, (8, 32, 311, 76))
        # The centre casting stands above the joints of both cheeks.
        for x in (5, 212):
            frame(d, (x, 100, x+102, 167), ['#787d80', '#060609', '#14171a'], 10)
            for j in range(18):
                k = x + 6 + j*5
                for y in (88, 92, 175, 179):
                    d.line((k, y+1, k+2, y+1), '#474950')
                    d.line((k, y, k+2, y), '#060609')
        # Angled volume graduation marks, little speaker, IR receiver and its smoked lens.
        d.ellipse((110, 84, 210, 184), '#070709', outline='#51545a')
        for i in range(33):
            t = (-130 + 260*i/32)*pi/180
            pt = lambda k: (160+k*sin(t), 134-k*cos(t))
            d.line([pt(51), pt(56 if i%4 == 0 else 53)], '#c8cdd4' if i%4 == 0 else '#777e86')
        d.polygon([(155,185),(158,185),(161,182),(161,191),(158,188),(155,188)], '#c8cdd4')
        d.arc((157,183,164,190), -54, 54, '#abb2b7')
        d.arc((155,181,166,192), -54, 54, '#abb2b7')
        frame(d, (248, 184, 293, 195), ['#44444a','#050507','#160f16','#29121a'])
        d.ellipse((268,186,275,193), '#14090d', outline='#49262b')
        d.line((253,186,281,186), '#66454b')
        d.line((257,187,264,187), '#835862')
        # Remnants of the polished lip on the oft-used back key.
        d.line((17,166,73,166),'#616970')
        d.line((23,166,42,166),'#93999f')
        for i in range(3):
            d.arc((23-i*2,185-i*2,31+i*2,193+i*2),-54,54,'#8d9295')
        for x in range(41,84,5):
            d.line((x,188,x,191),'#626569')
            d.line((x+1,188,x+1,191),'#090b0e')
        for x in (14, 306):
            d.ellipse((x-3,185,x+3,191), '#070709',outline='#52565e')
            d.line((x-1,189,x+1,187),'#757b82')
    elif page == 'LIST':
        window(d, (5, 27, 314, 201))
        window(d, (5, 202, 314, 236))
    else:
        window(d, (6, 30, 313, 57))
        window(d, (5,58,314,201))
        window(d, (5,202,314,236))
    return a


def rubber(w, h, down=False, round_key=False, slot=False):
    x, y = grid(w, h)
    u, v = x-w/2, y-h/2-down
    radius = min(w/2, h/2) if round_key else min(6, h*.17)
    dx, dy = np.abs(u)-w/2+radius, np.abs(v)-h/2+radius
    edge = radius-(np.hypot(np.maximum(dx,0), np.maximum(dy,0))+np.minimum(np.maximum(dx,dy),0))
    gy, gx = np.gradient(edge)
    light = gx*.42 + gy*.84
    e = edge-1.8
    val = 47-12*down-6*u/w-18*v/h+noise(x)*1.45
    val += 13*np.exp(-((u+.9*v+w*.25)/(.45*w))**2)
    val += (55*light+5)*np.exp(-((e-.65)/.77)**2)
    val += 12*light*np.exp(-((e-2)/2)**2)
    val = np.where(e < 0, 5, np.maximum(17, val))
    val = np.where(edge < .75, 15-45*light, val)
    if not down:
        val = np.where((v>0)&(e>=0)&(e<2), 14+noise(x), val)
    colour = val[..., None]*[.94, .99, 1.09]
    if down and w>60:
        colour[edge<4.5]=[6,7,9]
        colour[(v<0)&(edge>4.5)&(edge<6.)]=[20,22,24]
    if slot:
        colour = np.where((e > .8)[..., None], [5,17,18], colour)
    return rgb(np.dstack((colour, 255*np.clip(edge+.4,0,1))))


def collar(down):
    x, y = grid(98, 98)
    u, v = x-49, y-49
    r = np.hypot(u,v)
    a = np.arctan2(v,u)
    light = np.cos(a+2.22)
    shine = (np.cos(4*a-.25)+1)/2
    metal = 51 + 44*light+99*shine**3+25*np.sin(2*a+1.3)+5*noise(x)
    val = np.where(r<47, metal, 18+13*light)
    val = np.where((r>39)&(r<45), 43+14*light+(1+np.cos(112*a))*metal*.48, val)
    val = np.where((r>45)&(r<46), 24, val)
    val = np.where((r>37)&(r<38), 220-85*light, val)
    base = np.maximum(12,val)[...,None]*[.93,.975,1.03]
    base[(r<37)&(r>=35)] = [31,94,89] if down else [67,194,168]
    base[r<35] = [4,8,9]
    a = rgb(np.dstack((base, 255*np.clip(48-r,0,1))))
    a.alpha_composite(rubber(68,68,down,True),(15,15))
    return a


def window_top():
    a,d = plate(416,240)
    frame(d,(8,19,407,234),['#030507','#56595d','#151b20','#080a0c','#262929','#070c0e','#050f11'],11)
    d.rectangle((0,0,415,21),'#15181e')
    d.line((0,21,415,21),'#606264')
    d.line((0,22,415,22),'#090b0c')
    for x in range(24,400,9):
        for j,c in enumerate(['#342f2a','#8e8574','#554c41','#201e1a']):
            d.line((x+j,228,x+j,238),c)
        d.line((x+1,233,x+2,233),'#c2b9a9')
    for x in range(21,396,3):
        d.line((x,31,x,222),'#091517')
    for y in range(32,226,3):
        d.line((19,y,396,y),'#061011')
    # Three wire anchors on the seal.
    for y in (58,115,181):
        for x in (14,396):
            frame(d,(x,y-3,x+5,y+3),['#17191a','#967e65','#3b322c'],1)
    # Pinched exhaust tip, getter deposit and bright rim of the frit.
    for x,y,r in [(20,32,8),(395,222,6)]:
        for i,c in enumerate(['#343d41','#6a787b','#242f35','#10161a','#485359','#172124']):
            if r>i:
                d.ellipse((x-r+i,y-r+i,x+r-i,y+r-i), c)
    d.arc((13,25,27,39),181,266,'#c6dad5')
    for i,c in enumerate(['#1b252a','#444e54','#687678','#828682','#c5c6b8']):
        d.polygon([(367+5*i,26),(399,26),(399,52-5*i),(395,40-2*i)],c)
    d.line((28,25,365,25),'#70767a')
    d.line((36,26,117,26),'#a4a7a9')
    d.line((27,230,389,230),'#69716e')
    d.line((40,3,297,3),'#2a2d32')
    return a


def rack():
    room,d = plate(416,240)
    for i in range(12):
        y = 25+i*8
        d.line((0,y,415,y),'#0b0e11',4)
        d.line((0,y+2,415,y+2),'#44474a')
    d.rectangle((0,122,416,240),'#414750')
    for i in range(6):
        d.line((10+79*i,122,79*i-26,240),'#222830',4)
    d.line((0,120,415,120),'#74787b')
    box=Image.new('RGB',(256,128),'#272a30')
    d=ImageDraw.Draw(box)
    for x in range(0,256,8):
        d.rectangle((x,0,x+3,51),'#181a1e')
        d.line((x+4,1,x+4,51),'#575c65')
        d.rectangle((x,65,x+4,127),'#0f1c20')
    for j,c in enumerate(['#626970','#13171a','#7cc4b6','#19302f','#0e1215','#666b74']):
        d.line((0,51+2*j,255,51+2*j),c,2)
    frame(d,(75,23,181,46),['#101317','#71757a','#070e10'])
    # Recessed handle and a spring catch on either side.
    d.line((86,29,170,29),'#8f989c',3)
    d.line((86,32,170,32),'#475362',3)
    d.line((88,35,168,35),'#151a1c',3)
    for x in (61,186):
        frame(d,(x,22,x+9,46),['#0d1214','#778088','#494c51'],1)
        d.line((x+2,39,x+7,39),'#c48640',2)
    return room,box


def signs():
    a=starter()
    skip=Big(32,24).box(27,2,30,22)
    for x in (2,14):
        skip.poly([(x,2),(x+11,12),(x,22)])
    a.update(LEFT=points(['##     ']*9+['#######']*2),
             RIGHT=points(['###### ','#######','##   ##','##   ##','#######','###### ','## ##  ','## ### ','##  ## ','##  ###','##   ##']),
             S_PLAY=Big(32,32).poly([(4,2),(27,16),(4,30)]).done(),
             S_PAUSE=Big(28,30).box(4,2,11,28).box(17,2,24,28).done(),
             S_NEXT=skip.done(), S_PREV=skip.done()[:,::-1],
             STAR=star(8,4.3,18),STAR_OFF=star(8,4.3,18)-star(5.1,2.55,18),
             STAR_ROW=star(5.1,2.6,12),
             FISH=points(['       ##','      ####','#   #### ##','# # #### ### #','## #### #######','# # #### ####','#   #### ###','      ###']),
             FOAM=Big(14,16).oval(2,10,5,13).oval(5,4,10,9).oval(6,5,9,8,0).oval(11,1,13,3).done(),
             GRIP=points(['### ### ###','### ### ###','','### ### ###','### ### ###','','### ### ###','### ### ###']))
    return a


def lit(mask, strength=.52):
    """Light scattered in the glass, only from phosphor that's on."""
    src=Image.fromarray((mask*255).astype('uint8'))
    haze=np.asarray(src.filter(ImageFilter.GaussianBlur(1.5)))/255
    return np.maximum(mask,haze*strength)


def fish():
    # Split tail, banner fin, luminous stripes and black eye.
    a=Big(46,34)
    a.poly([(4,9),(14,16),(14,18),(4,25),(6,17)])
    a.poly([(15,17),(21,12),(19,20)])
    a.poly([(20,21),(23,11),(27,10),(24,24)])
    a.poly([(26,24),(29,10),(34,12),(31,23)])
    a.poly([(33,22),(36,13),(42,17)]).oval(36,15.5,38,17.5,0)
    a.poly([(20,6),(28,7),(32,10),(24,9)])
    a.poly([(22,24),(29,25),(23,29)])
    return a.done()


def reef():
    a=Big(150,48)
    for x,h,bend in [(5,27,1),(11,42,1),(17,24,1),(29,14,-1),(40,9,1),(109,24,-1),(118,16,1),(130,36,-1),(142,44,-1)]:
        for i in range(h//5):
            u=x+sin(i*.85)*3*bend
            y=46-i*5
            v=x+sin((i+1)*.85)*3*bend
            a.line([(u,y),(v,y-4)],1.4)
            if i%2:
                k=1 if i%4==1 else -1
                a.poly([(u+k,y),(u+6*k,y-7),(u+4*k,y-1)])
    for i in range(19):
        x=3+i*8
        y=44-2*sin(i*.7)
        a.oval(x,y,x+5,y+2)
    return a.done()


def tube(g):
    masks={'SWIM':lit(fish(),.38),'TURN':lit(fish()[:,::-1],.38),'WEED':lit(reef()),
           'BUBBLE':lit(Big(10,10).oval(2,2,8,8).oval(3.3,3.3,6.7,6.7,0).done()),
           'BEAD':lit(Big(6,6).oval(1.5,1.5,4.5,4.5).done()),
           'SHELL':Big(7,7).poly([(0,2),(3.5,0),(7,2),(5,6),(2,6)]).done()}
    # Each digit including its unlit strokes and their saw cuts.
    digits=['abcdef','bc','abged','abgcd','fgbc','afgcd','afgecd','abc','abcdefg','abfgcd']
    def digit(letters):
        a=Big(24,34)
        for k,x,y in [('a',5,3),('g',5,17),('d',5,31)]:
            if k in letters:
                a.poly([(x,y),(x+2,y-1.8),(x+12,y-1.8),(x+14,y),(x+12,y+1.8),(x+2,y+1.8)])
        for k,x,y in [('f',4,4),('b',20,4),('e',4,18),('c',20,18)]:
            if k in letters:
                a.poly([(x,y),(x+1.8,y+2),(x+1.8,y+10),(x,y+12),(x-1.8,y+10),(x-1.8,y+2)])
        return a.done()
    for i,v in enumerate(digits):
        masks['D'+str(i)]=lit(digit(v),.8)
    masks['COLON']=lit(Big(9,34).box(2.5,9,6.5,13).box(2.5,21,6.5,25).done())
    x,y=grid(152,140)
    mesh=np.where((np.mod(y,3)<1)|(np.mod(x,3)<1),.14,0.)
    edge=np.maximum(abs(x-77),abs(y-62))
    masks['MESH']=mesh
    masks['VIGNETTE']=.91*np.clip((edge-42)/19,0,1)**2
    # A strip may be read from any whole rung. The soft border belongs to that rung.
    for w,k in [(9,'LADDER'),(15,'WIDE')]:
        z=np.ones((6,w))
        z[[0,5],:]=.24
        z[:,[0,-1]]*=.26
        z[1,:]*=.95
        z[4,:]*=.84
        masks[k]=np.tile(z,(18,1))
    masks['AURA']=np.asarray(Image.fromarray((fish()*255).astype('uint8')).filter(ImageFilter.GaussianBlur(2.5)))/255
    masks['TRAIL']=masks['AURA'][:,::-1]
    x,y=grid(216,62)
    masks['DOTS']=np.where((np.mod(y,2)<1)&(np.mod(x,2)<1),.13,0.)
    x,y=grid(145,208)
    v=x+y*.41
    masks['GLASS']=np.where(((v>86)&(v<125))|((v>130)&(v<139)),.08,0.)
    for k,mask in masks.items():
        page='clock' if k.startswith('D') and k[1:].isdigit() or k=='COLON' else 'lamp'
        g.sprite(k,mask,fmt='a4',smooth=k in ('SWIM','TURN','WEED'),page=page)


def draw():
    g=pack.Group('tube')
    for name in ('PLAY','LIST','KEYS'):
        g.sprite('G_'+name,lower(name),fmt='etc1')
    g.sprite('WALL',window_top(),fmt='etc1')
    room,box=rack()
    g.sprite('ROOM',room,fmt='etc1')
    g.texture('BOX_SIDE',box,fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh(gloss=.17))
    small=dict(fmt='rgba8')
    for k in ('KEY','KEY_DOWN','DARK','PLATE','SLOT'):
        im=rubber(22,20,k=='KEY_DOWN',slot=k in ('DARK','PLATE','SLOT'))
        if k=='PLATE':
            d=ImageDraw.Draw(im)
            d.line((4,1,17,1),'#767e81')
            d.line((5,2,16,2),'#384146')
            d.line((4,17,17,17),'#25333a')
            for x in (3,18):
                d.rectangle((x,3,x+1,4),'#6c746f')
                d.point((x,3),'#c6b89a')
                d.line((x,7,x,13),'#253835')
        g.nine(k,im,(6,6,6,6),**small)
    for pressed in (False,True):
        suffix='_DOWN' if pressed else ''
        g.sprite('BIG'+suffix,collar(pressed),page='dial',**small)
        g.sprite('SIDE'+suffix,rubber(88,58,pressed),page='dial',**small)
        g.sprite('ROUND'+suffix,rubber(39,27,pressed),**small)
    for name,c in [('TAB_ON',CY),('TAB','#303339'),('TAB_DOWN',GOLD)]:
        a=Image.new('RGB',(64,28),'#101217')
        d=ImageDraw.Draw(a)
        d.line((0,2,0,24),'#292c32')
        d.line((1,2,1,24),'#050609')
        d.line((0,26,63,26),'#454a52')
        d.rectangle((13,24,50,25),c)
        g.sprite(name,a,page='tabs',**small)
    for k,mask in signs().items():
        g.sprite(k,mask,fmt='a4')
    g.sprite('SPOT',tint(spot(),(4,8,10)),**small)
    g.sprite('BLANK',np.ones((4,4,4)),**small)
    a=Image.new('RGB',(64,64),'#0b1d1f')
    d=ImageDraw.Draw(a)
    for u in range(5,61,5):
        for v in range(3,int(5+5*(4+3*sin(u/8))),5):
            d.rectangle((u,58-v,u+3,60-v),CY if v<27 else GOLD)
    g.sprite('SLEEVE',a,fmt='rgb565')
    tube(g)
    g.save()


if __name__ == '__main__':
    draw()
