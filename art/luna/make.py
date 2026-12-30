# SPDX-License-Identifier: MIT
"""The summer desktop. Draw and pack with python art/luna/make.py.

All coordinates are LCD points. The scenery and the enamel on the keys are
sampled more finely, while the seams and the little file drawings stay on the grid.
"""
import math
import random
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, tint


def rgb(c):
    return tuple(bytes.fromhex(c))


def ramp(size, stops):
    """Pigment along a vertical section, given at selected rows."""
    y = np.arange(size[1])
    a = np.stack([np.interp(y, list(stops), column) for column in zip(*map(rgb, stops.values()))], 1)
    return Image.fromarray(a[:, None].astype('uint8')).resize(size, Image.Resampling.NEAREST).convert('RGBA')


def painted(size, colours, radius=0):
    im = ramp(size, colours)
    if radius:
        mask = Image.new('L', size)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0]-1, size[1]-1), radius, 255)
        im.putalpha(mask)
    return im


def cloud(seed, w, h):
    """Wind shears the base into wisps. Each tower has a sunlit rim and a blue foot."""
    rng = random.Random(seed)
    W, H = 3*w, 3*h
    im = Image.new('RGBA', (W, H))
    d = ImageDraw.Draw(im)
    for x, y, a, b in [(0.53, .77, .45, .105), (.69, .68, .22, .19),
                       (.29, .64, .22, .17), (.53, .51, .17, .35), (.39, .49, .10, .22)]:
        for i in range(42):
            angle = rng.random()*6.28
            s = rng.uniform(.58, .95)
            cx = (x+a*math.cos(angle)*s)*W
            cy = (y+b*math.sin(angle)*s)*H
            r = rng.uniform(.20, .38)*b*H
            d.ellipse((cx-r*1.4, cy-r, cx+r*1.4, cy+r), (255, 255, 255, rng.randint(165, 245)))
        d.ellipse(((x-a)*W, (y-b)*H, (x+a)*W, (y+b)*H), 'white')
    for i in range(16):
        x, y = rng.randrange(W//12, W*2//3), rng.randrange(int(.72*H), int(.96*H))
        d.ellipse((x, y, x+rng.randint(W//14, W//4), y+rng.randint(1, 5)), (255, 255, 255, rng.randint(80, 190)))
    mask = im.getchannel('A').filter(ImageFilter.GaussianBlur(1.45))
    im = ramp((W, H), {0:'ffffff', H*.38:'fffffb', H*.7:'d6eafe', H*.84:'afcff4', H:'ebf4ff'})
    im.putalpha(mask)
    # Smaller lobes sit in front. Each has a soft, broken edge.
    for x, y, r in [(.44, .47, .26), (.64, .62, .22), (.26, .69, .15), (.51, .72, .13), (.77, .76, .11)]:
        layer = Image.new('L', im.size)
        d = ImageDraw.Draw(layer)
        for i in range(25):
            cx, cy = x*W+rng.uniform(-.85,.85)*r*H, y*H+rng.uniform(-.55,.6)*r*H
            rad = rng.uniform(.26,.64)*r*H
            d.ellipse((cx-rad, cy-rad, cx+rad, cy+rad), rng.randint(120,210))
        light = ramp(im.size, {(y-r)*H:'ffffff', y*H:'f9fcff', (y+r)*H:'c3d9f3'})
        light.putalpha(layer.filter(ImageFilter.GaussianBlur(2.4)))
        im.alpha_composite(light)
    return im.resize((w, h), Image.Resampling.LANCZOS)


def field(w, h, seed):
    """An orchard on the far side, a patchwork of hay fields and a nearer slope."""
    rng = random.Random(seed)
    n = 3
    im = Image.new('RGBA', (w*n, h*n))
    d = ImageDraw.Draw(im)
    def ridge(x):
        return .43 + .075*math.sin(x*9-.65) + .053*math.sin(x*22)
    def middle(x):
        return .43 + .15*math.sin(4.6*x+.25) + .04*math.sin(9*x)
    def near(x):
        return .38 - .16*math.cos(4.25*x-.53) + .03*math.sin(7*x)
    for fn, colours in [(ridge, ('97b986','76a163','648b61')),
                        (middle, ('cedd77','9db958','64953c')),
                        (near, ('b2d952','79ac35','427825'))]:
        c0,c1,c2 = (np.array(rgb(c)) for c in colours)
        y,x = np.mgrid[:n*h, :n*w]
        x = x/(w*n)
        t = (y/(h*n) - np.vectorize(fn)(x[0]))
        shade = 0.06*np.sin(x*11+t*4) - .16*np.cos(x*6+t*3)
        if fn is middle:
            shade += .04*np.sin(78*x+t*7) + .045*np.cos(33*x+t*6)
        if fn is near:
            shade += .05*np.sin(16*x-t*5) - .055*np.cos(24*x+t*4)
        a = np.clip(t*2.2 + shade, 0, 1)[...,None]
        b = np.clip(t*2.5-.74 + shade, 0, 1)[...,None]
        c = ((1-a)*c0 + a*c1)*(1-b) + b*c2
        c += np.random.default_rng(seed).normal(0, 4., t.shape)[...,None]
        layer = Image.fromarray(np.dstack([c.clip(0, 255), (t >= 0)*255]).astype('uint8'))
        im.alpha_composite(layer)
        if fn is middle:
            for i in range(w//7):
                x = rng.choice([.06, .56, .88]) + rng.gauss(0, .035)
                X, Y = x*w*n, middle(x)*h*n
                r = rng.uniform(.006,.055)*h*n
                d.ellipse((X-r*.5,Y-r,X+r*.5,Y+.2*r), rng.choice(['#50824c','#528c35','#669b43']))
                d.ellipse((X-r*.5,Y-r,X,Y-r*.3), '#94b650')
    # Layers of seed heads grow denser towards the front.
    for i in range(w*h//4):
        x = rng.random()
        y = rng.uniform(near(x),1.03)
        X, Y = x*w*n, y*h*n
        height = (y-near(x))**2 * rng.uniform(3,17)+1
        c = rng.choice(['#92bd41','#87b846','#5e9c30','#bad259','#cfdf7b'] if y < .7 else
                       ['#437624','#78ab39','#679629','#8fb642','#9fbe47','#508428'])
        d.line((X, Y, X+height*rng.uniform(-.25,.95), Y-height), c, rng.randint(1,2))
    for i in range(w//6):
        x, y = rng.random(), rng.uniform(.54,.98)
        if y < near(x)+.06:
            continue
        X, Y = x*w*n, y*h*n
        r = (y-.3)*rng.uniform(.5,1.8)*n
        d.ellipse((X-r,Y-r*.8,X+r,Y+r*.8), rng.choice(['#ffed73','#fffdf4','#f4f5ba']))
    return im.resize((w,h), Image.Resampling.LANCZOS)


def meadow(w, h, seed):
    im = ramp((w,h), {0:'0753c9', h*.37:'439af5', h*.67:'bce5fe', h:'ffffdc'})
    for i, (x,y,a) in enumerate([(-.21,.21,.5),(.39,.14,.25),(.74,.24,.37),(.17,.39,.22)]):
        im.alpha_composite(cloud(seed+i, int(w*a), int(h*a*.72)), (int(w*x),int(h*y)))
    im.alpha_composite(field(w, h//2, seed), (0,h-h//2))
    return im


def windprint():
    # A small print from the same hillside, low down beside the fence.
    im = meadow(384,384,36)
    d = ImageDraw.Draw(im)
    d.line([(0,359),(75,357),(186,307),(244,294),(248,282),(203,263),(207,254)],
           '#b49f59',7)
    d.polygon([(20,384),(171,314),(242,294),(243,283),(201,264),(206,251),
               (209,251),(205,262),(257,281),(256,297),(188,322),(114,384)],'#edd584')
    for x,y,w in [(217,248,6),(235,257,9),(260,268,12),(281,289,16),(266,320,23),(223,354,31)]:
        d.line((x+w*.4,y-w*.35,x+w*1.5,y+w*.15),'#56812b',3)
        d.rectangle((x,y-w,x+w//3,y),'#ac8755')
        d.line((x,y-w,x,y),'#fff8db',max(1,w//8))
    d.line([(218,245),(236,252),(262,261),(283,281),(269,308),(222,337)],'#ffeeba',3)
    d.line([(218,246),(236,254),(262,265),(283,288),(269,317),(222,350)],'#92743f',2)
    # A white windmill above the path. Compose at threefold scale for the smallest index cards.
    d.polygon([(163,248),(174,155),(201,155),(215,250)], '#b6bac0')
    d.polygon([(163,248),(174,155),(189,155),(185,247)], '#fffbed')
    d.polygon([(167,160),(187,137),(208,160)], '#943823')
    d.rectangle((179,220,192,246),'#585551')
    d.rectangle((182,191,189,202),'#6d6a65')
    for a in range(4):
        sn,cs=math.sin(a*math.pi/2+.47),math.cos(a*math.pi/2+.47)
        def at(x,y):
            return (187+cs*x-sn*y,155+sn*x+cs*y)
        d.polygon([at(19,0),at(25,-7),at(78,-16),at(78,0)], '#faf3d8')
        d.line([at(0,0),at(80,0)],'#786453',4)
        d.line([at(73,0),at(73,-15)],'#d0643f',4)
    d.ellipse((180,148,194,162),'#853d29')
    return im.resize((128,128),Image.Resampling.LANCZOS)


def play_page():
    im = Image.new('RGBA', (320,240), '#edead8')
    im.alpha_composite(meadow(320, 118, 719), (0,76))
    d = ImageDraw.Draw(im)
    for y,c in [(28,'fffef7'),(75,'ffffff'),(76,'ada98f'),(77,'2860ac'),(193,'386309'),
                (194,'aba389'),(195,'ffffff'),(234,'ffffff'),(235,'bbb9a8'),(236,'2452b7'),(237,'427fed'),(239,'003080')]:
        d.line((0,y,319,y), '#'+c)
    # Pair of unpolished spots in the ivory ledge, near the thumb.
    for i in range(3):
        x = 306+i*4
        d.line((x,234,x+2,232),'#cbc6ae')
        d.line((x+1,234,x+3,232),'#fffff5')
    return im.convert('RGB')


def key(w, h, kind):
    sections = {
        'ivory': ('143c79', 'ffffff', 'fbfbf7', 'efefe9', 'd4d1c4', 'b0b0a4'),
        'held': ('133c78', '6689bd', 'b3c9eb', 'ccdef4', 'f4f8ff', 'ffffff'),
        'blue': ('073892', '94caff', '3e8cf3', '1653be', '1046ae', '397be3'),
        'slot': ('7186a9', 'd9dfe8', 'fffefc', 'fffefc', 'ffffff', 'ffffff'),
        'menu': ('07358f', '689bfa', 'fffef9', 'fffef9', 'fffef9', '2b67d3'),
        'tag': ('8c5d1f', 'fff7cd', 'fffefa', 'fffdeb', 'fff6cc', 'd59335'),
        'task': ('1b58b6', 'ffffff', 'f4fbff', 'e3f0ff', 'c6ddfa', '86b1f2'),
    }
    line, shine, a, b, c, foot = sections[kind]
    radius = 1 if kind in ('slot','tag','menu') else 3
    im = painted((w,h), {1:shine, 2:a, h*.5:b, h-3:c, h-2:foot}, radius)
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0,0,w-1,h-1),radius,outline='#'+line)
    d.line((1,2,1,h-3),'#'+shine)
    d.line((w-2,2,w-2,h-3),'#'+foot)
    if kind=='menu':
        d.rectangle((1,1,w-2,h-2),outline='#316be4')
        d.rectangle((2,2,w-3,h-3),outline='#cddffd')
    return im


def tab(active, down):
    im = Image.new('RGBA',(64,28),'#164cbb')
    d = ImageDraw.Draw(im)
    top = 1 if active else 5
    face = key(63,29-top,'held' if down else 'blue' if active else 'ivory')
    im.alpha_composite(face,(0,top))
    if active:
        d.line((3,top+1,59,top+1),'#ffcf72')
        d.line((2,top+2,60,top+2),'#ff9c24')
        d.line((1,27,61,27),'#063b9c')
    return im


def button(r, green, down):
    """A spun rim, a lip below the rim and a coloured, domed cap."""
    w = 2*r+10
    y,x = (np.mgrid[:4*w,:4*w]+.5)/4 - w/2
    d = np.hypot(x,y)
    light = .5-.5*(x*.6+y*.8)/np.maximum(1,d)
    a = np.zeros((*x.shape,4))
    def stop(mask, c, opacity=1.):
        a[mask] = np.broadcast_to(np.dstack([np.broadcast_to(c,(*x.shape,3)),np.broadcast_to(opacity,x.shape)*255]),a.shape)[mask]
    def blend(a,b,t):
        q = np.clip(t,0,1)[...,None]
        return (1-q)*rgb(a)+q*rgb(b)
    shadow = np.hypot(x-1.5,y-2.1)
    stop(shadow<r+3, rgb('092452'), np.clip((r+3-shadow)*.14,0,.47))
    stop(d<=r, rgb('103b83'))
    stop(d<=r-.95, blend('5f82b0','ffffff',light))
    stop(d<=r-2.2, blend('fcffff','5b709d',light))
    stop(d<=r-3.1, rgb('196201' if green else '062c7b'))
    yy = y-(1.3 if down else -.65)
    xx = x+.3
    rad = np.hypot(xx,yy)
    tone = np.clip(.48-.46*yy/r-.19*xx/r,0,1)
    if green:
        c = blend('2f7c16','8ed02c',tone)
    else:
        c = blend('113f94','2881eb',tone)
    # The crescent at the lower edge is reflected skylight.
    c += np.clip((yy/r-.35)*1.6,0,1)[...,None] * (np.array([38,59,12]) if green else [5,38,64])
    c += np.clip((rad-r+6)/2,0,1)[...,None] * (light[...,None]*110-53)
    shine = np.clip((r*.64-np.hypot(xx*.78,yy+r*.64))/2.,0,1)
    c += (255-c)*((.105+np.clip((-yy/r)*.36,0,.4))*shine)[...,None]
    mask = (d<=r-3.7)&(rad<=r-3.85)
    stop(mask, (c*(.78 if down else 1)).clip(0,255))
    im = Image.fromarray(a.astype('uint8'))
    return im.resize((w,w),Image.Resampling.LANCZOS)


def knob():
    im = key(14,17,'task')
    d = ImageDraw.Draw(im)
    d.rectangle((3,3,10,13),'#387b0b')
    d.rectangle((4,4,9,12),'#86d322')
    d.rectangle((4,4,9,6),'#bcf456')
    d.line((5,4,5,11),'#d8ff9a')
    return im


def folder():
    """Open tab, a label, two folds of paper and a red paper clip."""
    im = Image.new('RGBA',(112,80))
    d = ImageDraw.Draw(im)
    d.ellipse((6,65,107,76),(86,58,21,44))
    d.polygon([(9,12),(17,8),(48,8),(54,15),(92,15),(96,19),(90,67),(16,70)],
              '#fac04a','#8c5821')
    d.line([(11,14),(18,10),(47,10),(53,17),(91,17)],'#ffeb95',2)
    d.line([(16,30),(88,27),(91,33)],'#c98025',5)
    d.polygon([(15,66),(9,23),(44,23),(50,28),(86,28),(100,22),(86,68),(17,69)],
              '#e89726','#a76116')
    d.polygon([(16,67),(24,29),(62,29),(68,23),(104,23),(92,65),(89,68),(18,70)],
              '#ffda55','#986125')
    d.line([(18,66),(26,31),(63,31),(69,25),(102,25)],'#fff7bf',2)
    d.polygon([(19,66),(23,49),(98,36),(91,65),(88,67),(20,69)],'#fbc440')
    d.line((20,65,89,63),'#eca536',2)
    d.line((19,69,89,67),'#ffe988')
    d.polygon([(33,36),(62,36),(59,49),(30,49)],'#fffdf4','#dda240')
    d.line((36,40,56,40),'#91add0')
    d.line((35,44,52,44),'#9fb9d2')
    d.line([(81,24),(82,19),(87,19),(82,39),(78,39),(81,27)],'#b44520',3)
    d.line([(81,24),(83,18),(87,18),(82,38),(79,38),(82,27)],'#ff7942')
    return im


def icon(kind):
    """File manager drawings. All glyphs share a 16-point square."""
    im = Image.new('RGBA',(16,16))
    d = ImageDraw.Draw(im)
    if kind in ('folder','up'):
        d.polygon([(1,2),(6,2),(8,4),(14,4),(14,13),(1,13)],'#ffcc54','#95621b')
        d.line((2,3,6,3),'#fff2a6')
        d.polygon([(1,13),(3,6),(15,6),(13,13)],'#ffdc65','#ac6919')
        d.line((4,7,14,7),'#fffbb8')
        d.line((3,12,12,12),'#f9b63e')
        if kind=='up':
            d.polygon([(6,9),(11,4),(15,9),(13,9),(13,14),(9,14),(9,9)],'#3d9e16','#2a6611')
            d.line((11,7,11,12),'#b4f068')
    elif kind=='album':
        d.rounded_rectangle((1,1,13,13),1,'#569fed','#1d497b')
        d.line((2,2,12,2),'#c2f3ff')
        d.rectangle((3,4,11,10),'#e7f5fd')
        d.polygon([(3,10),(7,6),(11,10)],'#65b333')
        d.ellipse((6,6,15,15),'#c8dcf2','#546b8d')
        d.arc((7,7,14,14),180,270,'#ffffff',2)
        d.rectangle((10,10,11,11),'#34477e')
    elif kind=='artist':
        d.ellipse((2,7,13,15),'#498ee1','#1a4c86')
        d.arc((3,8,12,16),160,330,'#b2eafa')
        d.ellipse((4,0,11,8),'#fac07d','#904624')
        d.arc((5,1,10,7),165,270,'#ffefba')
    elif kind=='pin':
        d.line((3,13,11,5),'#455f89',2)
        d.line((2,14,8,8),'#97aace')
        d.polygon([(3,5),(7,5),(11,1),(14,4),(10,8),(10,12)],'#e65529','#953811')
        d.line((11,1,15,5),'#a13619',2)
        d.line((8,6,11,3),'#ffad82')
    elif kind=='lens':
        d.line((9,10,14,15),'#95531c',4)
        d.line((10,10,14,14),'#ffc147',2)
        d.ellipse((0,0,11,11),'#c5ecfd','#104681')
        d.arc((1,1,10,10),5,145,'#5088b9',2)
        d.line((2,5,5,2),'#ffffff',2)
    else:
        d.polygon([(2,0),(9,0),(13,4),(13,15),(2,15)],'#ffffff','#6e86a3')
        d.line([(9,1),(9,4),(12,4)],'#829fc0')
        d.line((3,14,12,14),'#bad7ef')
        if kind=='played':
            d.line([(4,9),(6,12),(11,5)],'#347c19',2)
        elif kind=='playing':
            d.polygon([(4,4),(12,9),(4,13)],'#42ac14','#165605')
            d.line((5,6,5,11),'#aff45f')
        else:
            d.line([(5,10),(6,10),(6,6),(10,5),(10,10)],'#0a53ba',2)
            d.ellipse((3,10,6,12),'#0e59c9')
            d.ellipse((8,9,10,11),'#0e59c9')
    return im


def star(n, on):
    m = n*4
    im = Image.new('RGBA',(m,m))
    d = ImageDraw.Draw(im)
    points = []
    for i in range(10):
        a, r = i*math.pi/5, (.48 if i%2==0 else .235)*m
        points.append((round(m*.5+math.sin(a)*r),round(m*.53-math.cos(a)*r)))
    d.polygon(points,'#ffc413' if on else '#faf8ee')
    if on:
        d.polygon([points[i] for i in (8,9,0,1,2,3,7)],'#ffe957')
    d.line(points+[points[0]],'#a5570e' if on else '#466498',4,joint='curve')
    return im.resize((n,n),Image.Resampling.LANCZOS)


def marks(g):
    masks = starter()
    for name in ('TICK','SHIFT','BACK','BATTERY','BOLT','PHONES','MOON'):
        g.sprite(name,masks[name],fmt='a4')
    for name,kind in dict(DOT='song', TICK_DOC='played', PLAYS='playing', UP='up',
                          K_FOLDER='folder', K_ALBUM='album', K_ARTIST='artist',
                          PIN='pin', LENS='lens').items():
        g.sprite(name,icon(kind),fmt='rgba8')
    for name, n, on in [('STAR_ROW',12,True), ('STAR',18,True), ('STAR_OFF',18,False)]:
        g.sprite(name,star(n,on),fmt='rgba8')
    grip = Image.new('RGBA',(12,12))
    d = ImageDraw.Draw(grip)
    for y in (1,5,9):
        for x in (1,5,9):
            d.rectangle((x+1,y+1,x+2,y+2),'#ffffff')
            d.rectangle((x,y,x+1,y+1),'#506f9e')
    g.sprite('GRIP',grip,fmt='rgba8')
    for tag,s in [('S',1.),('M',.34)]:
        w,h = int(round(36*s)),int(round(40*s))
        p = Big(w,h).poly([(w*.17,h*.075),(w*.94,h*.5),(w*.17,h*.925)]).done()
        q = Big(w,h).round(w*.14,h*.095,w*.4,h*.905,1.5*s).round(w*.60,h*.095,w*.86,h*.905,1.5*s).done()
        g.sprite(tag+'_PLAY',p,fmt='a4')
        g.sprite(tag+'_PAUSE',q,fmt='a4')
    ff = Big(34,28).poly([(2,2),(17,14),(2,26)]).poly([(17,2),(32,14),(17,26)]).done()
    g.sprite('S_NEXT',ff,fmt='a4')
    g.sprite('S_PREV',ff[:,::-1],fmt='a4')


def desk(g):
    g.sprite('G_PLAY',play_page(),fmt='etc1')
    for name,kind in dict(KEY='ivory', KEY_DOWN='held', DARK='blue', SLOT='slot',
                          PLATE='menu', TAG='tag', TASK='task').items():
        g.nine(name,key(24,22,kind),(4,4,4,4),fmt='rgba8')
    for name in ('TAB','TAB_ON','TAB_DOWN'):
        g.sprite(name,tab(name=='TAB_ON',name=='TAB_DOWN'),fmt='rgba8')
    for name,r in [('BIG',46),('SIDE',33),('ROUND',12)]:
        for down in (False,True):
            g.sprite(name+('_DOWN' if down else ''),button(r,name!='SIDE',down),fmt='rgba8')
    g.sprite('KNOB',knob(),fmt='rgba8')
    g.sprite('FADER',knob().transpose(Image.Transpose.ROTATE_90),fmt='rgba8')
    g.sprite('EMPTY',folder(),fmt='rgba8')
    g.sprite('BLANK',Image.new('RGB',(4,4),'white'),fmt='rgba8')
    marks(g)



def daisy(seed, w, h, heads):
    """Wild grass with white daisies and yellow buttercups. All roots meet the lower edge."""
    rng = random.Random(seed)
    n = 5
    im = Image.new('RGBA',(w*n,h*n))
    d = ImageDraw.Draw(im)
    def shape(points, c):
        d.polygon([(round(x*n),round(y*n)) for x,y in points], '#'+c)
    def ball(x,y,rx,ry,c):
        d.ellipse(((x-rx)*n,(y-ry)*n,(x+rx)*n,(y+ry)*n),'#'+c)
    for _ in range(w*3):
        x = rng.uniform(4,w-5)
        y = h*rng.uniform(.52,.99)
        dx = rng.uniform(-3.6,6)
        shape([(x-1,h),(x+dx*.42,y+(h-y)*.42),(x+dx,y),(x+.7,h)],
              rng.choice(['6caa11','488518','255c13','88bb15','b7d72c','8bbf22']))
    for x,y,r in heads:
        dx = rng.uniform(-4,4)
        shape([(x+dx-1,h),(x-.5,y),(x+.6,y),(x+dx+.6,h)],'457116')
        shape([(x+dx,h-r),(x+dx+8,h-2.4*r),(x+dx+5,h-r),(x+dx,h-.6*r)],'8cbc15')
        shape([(x+dx,h-.8*r),(x+dx-6,h-2.8*r),(x+dx-5,h-1.4*r),(x+dx,h-.3*r)],'4e8d09')
        for i in range(9):
            a = i*math.pi*2/9 + x
            px,py = x+math.cos(a)*r*.62, y+math.sin(a)*r*.48
            ball(px+.35,py+.65,r*.34,r*.29,'869534')
            ball(px,py,r*.33,r*.29,'fffdf6' if r>3.4 else 'ffe381')
        ball(x,y,r*.38,r*.33,'dd7c15')
        ball(x-.37,y-.42,r*.28,r*.19,'ffce1c')
    return im.resize((w,h), Image.Resampling.LANCZOS)


def kite():
    """Two spars under torn red tissue. A patched tip and a narrow strip of yellow."""
    im = Image.new('RGBA',(192,224))
    d = ImageDraw.Draw(im)
    A, B, C, D, O = (111,9), (181,86), (80,215), (9,66), (100,76)
    for p,c in [([A,B,O],'#fb6b30'),([B,C,O],'#cd311a'),([C,D,O],'#fa451d'),([D,A,O],'#fff1b9')]:
        d.polygon(p,c)
    d.polygon([(47,141),(39,122),(136,143),(124,157)],'#ffbd29')
    d.polygon([(41,128),(37,122),(136,143),(132,148)],'#fff19d')
    d.line([A,B,C,D,A],'#b33716',4,joint='curve')
    d.line([D,A,B],'#fff8d1',3)
    d.line([D,O,B],'#863710',4)
    d.line([A,C],'#8e421e',4)
    d.line([(110,12),(79,211)],'#ffe5b6',2)
    d.line([(12,65),(99,75),(180,85)],'#ffe7ad',2)
    d.polygon([(140,55),(151,45),(163,59),(152,70)],'#ffe9af')
    # Folded seams and the thread over the repair.
    d.line([(14,72),(78,208),(174,90)],'#cb4923',3)
    for x,y in ((143,54),(151,49),(154,66),(158,60)):
        d.line((x-1,y-2,x+2,y+1),'#aa5230',2)
    d.ellipse((94,71,105,82),'#734622')
    d.line([(98,76),(108,78)],'#ffde8c',3)
    return im.resize((48,56),Image.Resampling.LANCZOS)


def bow():
    im = Image.new('RGBA',(60,36))
    d = ImageDraw.Draw(im)
    d.polygon([(3,5),(26,14),(55,2),(53,31),(30,22),(7,34)],'#ffffff')
    d.rectangle((24,12,33,23),'#b3906e')
    return im.resize((15,9),Image.Resampling.LANCZOS)


def moon():
    im = Image.new('RGBA',(128,128))
    d = ImageDraw.Draw(im)
    d.ellipse((3,3,124,124),'#e5dcbb')
    d.ellipse((3,3,117,119),'#fff9cf')
    for x,y,r in [(27,41,8),(41,23,4),(93,80,10),(69,93,6),(78,84,4),(27,57,3)]:
        d.ellipse((x-r,y-r,x+r,y+r),'#eee5c0')
        d.arc((x-r,y-r,x+r,y+r),15,148,'#fffbe6',3)
    return im.resize((32,32),Image.Resampling.LANCZOS)


def sunshine():
    y,x = np.mgrid[:70,:70]+.5-35
    d = np.hypot(x,y)
    op = np.clip(1-d/35,0,1)**2*.74
    op = np.maximum(op,np.clip(12.3-d,0,1))
    return tint(op,(255,253,222))


def sky_art(g):
    g.sprite('CUMULUS',cloud(19,154,50),fmt='etc1a4')
    g.sprite('WISP',cloud(82,103,29),fmt='etc1a4')
    g.sprite('BANK',cloud(7,125,37),fmt='etc1a4')
    g.sprite('HILL',field(416,120,19),fmt='etc1a4')
    g.sprite('GRASS',daisy(30,98,25,[]),fmt='rgba4')
    g.sprite('DAISIES',daisy(16,109,40,[(16,17,4),(42,30,3),(79,8,6),(89,14,3.8)]),fmt='rgba4')
    g.sprite('BUTTERCUPS',daisy(493,71,33,[(23,20,3),(43,15,2.7),(53,6,4)]),fmt='rgba4')
    g.sprite('KITE',kite(),fmt='rgba8',page='wind')
    g.sprite('BOW',bow(),fmt='rgba8',page='wind')
    g.sprite('FULL_MOON',moon(),fmt='rgba8',page='wind')
    g.sprite('SUN',sunshine(),fmt='rgba4')
    g.sprite('TWINKLE', Big(7,7).poly([(3.5,0),(4.3,2.6),(7,3.5),(4.3,4.4),(3.5,7),(2.7,4.4),(0,3.5),(2.7,2.6)]).done(),fmt='a4')


def title_bar():
    # Two highlights along the rolled shoulder. Flutes at the right are a painted grip.
    im = painted((58,22),{0:'0437a5',1:'60a7ff',2:'559dff',4:'2676f3',7:'1762e0',
                         13:'1156cd',17:'1051c7',20:'2772f1',21:'0e46b1'},5)
    d = ImageDraw.Draw(im)
    d.rectangle((0,13,1,21),'#1042a8')
    d.rectangle((56,13,57,21),'#0b3696')
    d.line((1,6,1,20),'#428aff')
    d.line((56,6,56,20),'#1c61d0')
    d.line((57,5,57,21),'#05277e')
    d.line((0,21,57,21),'#093891')
    for x in (41,45,49):
        d.line((x,7,x,16),'#073d9e')
        d.line((x+1,7,x+1,16),'#5d99eb')
    return im


def shelf():
    """A desk in front of the same hill. A moulded lip and a narrow channel for hanging files."""
    im = meadow(416,240,27)
    im.alpha_composite(ramp((416,122),{0:'af9573',2:'ffedbf',3:'eacdaf',8:'b99672',10:'68503a',
                                       11:'d4a67c',60:'e1ba89',110:'f3d3a0',115:'feebca',117:'976d3f',121:'6f512d'}),(0,118))
    d = ImageDraw.Draw(im)
    rng = random.Random(19)
    for _ in range(280):
        x,y = rng.randrange(416),rng.randrange(132,228)
        d.line((x,y,x+rng.randrange(5,60),y),rng.choice(['#d8b387','#ecce9e','#e1bf91']))
    return im


def card_index():
    """The front and back folders have raised tabs, closed on all six sides."""
    base, indices = crate_mesh(gloss=.018)
    corners, tris = list(base), list(indices)

    def tab(x,y,z,w,h,colour):
        # The clipped corners make a file tab distinct from a handle.
        outline = [(x,y), (x+w,y), (x+w-.03,y+h-.025), (x+w-.06,y+h),
                   (x+.06,y+h), (x+.03,y+h-.025)]
        n = len(outline)
        for sign in (1,-1):
            start = len(corners)
            for a,b in outline:
                corners.append([a,b,z+sign*.012, 0.,0.,sign,
                                .22+(a-x)/w*.28, .37-(b-y)/h*.21, *colour, .008])
            for k in range(1,n-1):
                i,j = (k,k+1) if sign==1 else (k+1,k)
                tris.append([start,start+i,start+j])
        for i,(a,b) in enumerate(outline):
            c,d = outline[(i+1)%n]
            length = math.hypot(d-b,c-a)
            start = len(corners)
            for px,py,side in [(a,b,-1),(c,d,-1),(c,d,1),(a,b,1)]:
                corners.append([px,py,z+side*.012, (d-b)/length,(a-c)/length,0.,
                                .25,.45,*colour,.012])
            tris.extend([[start,start+1,start+2],[start,start+2,start+3]])

    tab(-.56,.493,.751,.49,.109,(1.,1.,.85))
    tab(.06,.795,-1.018,.49,.105,(1.,.86,.5))
    return np.array(corners,np.float32),np.array(tris)


def files(g):
    side = ramp((256,128),{0:'fff5c3',3:'ffd965',7:'d4962f',10:'ffe486',23:'ffdd6c',48:'ffcc44',
                           50:'bc7721',52:'ffc445',56:'ffe673',61:'fff4ae',63:'d79928',
                           64:'f4b939',68:'e3a132',80:'eac158',113:'f7ce69',127:'ae641d'})
    d = ImageDraw.Draw(side)
    d.rectangle((12,13,243,46),outline='#c78626',width=2)
    d.rectangle((8,6,245,11),'#ffe676')
    d.rectangle((32,18,218,43),'#fff2bb','#b68220',2)
    d.line((42,28,171,28),'#a49a7d',2)
    d.line((42,34,137,34),'#beaa79',2)
    d.rectangle((224,10,234,37),'#dc4517','#a93110')
    d.line((226,14,226,34),'#ffab6e',2)
    d.rectangle((14,15,241,44),outline='#ffe998',width=2)
    for i in range(5):
        y = 69+i*9
        d.line((5,y,250,y),'#bf7e1f',3)
        d.line((5,y+2,250,y+2),'#ffeb8d',2)
    for x in (5,248):
        d.line((x,7,x,49),'#bf781d',2)
        d.line((x+2,7,x+2,49),'#ffeeb1',2)
    g.texture('BOX_SIDE',side,fmt='etc1',mips=True)
    g.mesh('BOX',*card_index())
    g.sprite('SPOT',tint(spot(),(73,42,16)),fmt='rgba4')
    g.sprite('ROOM',shelf(),fmt='etc1')
    meter = Image.new('RGBA',(16,16))
    d = ImageDraw.Draw(meter)
    d.rectangle((0,0,15,15),'#00247a','#a9d5ff')
    for i,level in enumerate((2,4,3)):
        for j in range(level):
            d.rectangle((3+i*4,12-j*3,4+i*4,13-j*3),'#abef56' if j<level-1 else '#ffffff')
    g.sprite('METER',meter,fmt='rgba8',page='window')
    g.sprite('DESKTOP',meadow(416,240,41),fmt='etc1')

    g.nine('CAPTION',title_bar(),(7,7,19,8),fmt='rgba8',page='window')
    g.nine('BAR',ramp((12,24),{0:'5699fc',2:'2878ef',8:'1c60d6',19:'1048b4',22:'0c409c',23:'0a307a'}),(3,4,3,5),
           fmt='rgba8',page='window')

def draw():
    g = pack.Group('luna')
    desk(g)
    files(g)
    sky_art(g)
    g.sprite('SLEEVE',windprint(),fmt='rgb565')
    g.save()


if __name__ == '__main__':
    draw()
