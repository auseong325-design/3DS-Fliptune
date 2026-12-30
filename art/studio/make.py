# SPDX-License-Identifier: MIT
"""Studio 11. Turned brass, black anodised channel strips and walnut.
All relief here is cut in section or drawn with masks. No ray sampling.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, points, star, starter, tint

rng = np.random.default_rng(117)


def surface(w, h, rgb, kind='metal'):
    y, x = np.mgrid[:h, :w]
    if kind == 'wood':
        z = y + 1.8*np.sin(x/45+y/12) + 2.5*np.sin(x/79-y/19) + .6*np.cos(x/22+y/6)
        z += 3*np.exp(-((x-w*.37)/35)**2)*np.sin(y*.12)
        a = 6*np.sin(3*z+.2*np.sin(x/68)) + 7*np.sin(z*.53) + 4*np.sin(1.66*z) + 2*np.cos(6*z)
        a -= 6*np.maximum(0, np.cos(z*.26+x*.004))**7
        a += 8*np.cos(x/99) + rng.normal(0, 3, x.shape)
    elif kind == 'felt':
        a = rng.normal(0, 8, x.shape) + 3*np.sin(x*3+y)
    else:
        a = rng.normal(0, 3, (h, 1)) + rng.normal(0, 2, x.shape) + 6*np.cos(x/58)
    return pixels(np.array(rgb) + a[..., None])


def pixels(x):
    return Image.fromarray(np.clip(x, 0, 255).astype('uint8')).convert('RGBA')


def screw(d, x, y, flip=1):
    for r, off, col in [(4, 1, '#ad8760'), (4, 0, '#201713'), (3, 0, '#a58b66'), (2, 0, '#ccba9c')]:
        d.ellipse((x-r, y-r+off, x+r, y+r+off), col)
    d.line((x-2, y+flip, x+2, y-flip), '#342d23')
    d.point((x-1, y-2), '#fffadc')


def well(d, box, r=3, fill='#221f1d'):
    x, y, u, v = box
    for i, c in [(1, '#a7967c'), (-1, '#191716'), (0, '#100e0d')]:
        d.rounded_rectangle((x, y+i, u, v+i), r, c)
    d.rounded_rectangle((x+2, y+2, u-2, v-2), max(0, r-1), fill)


def grounds(g):
    for k in ('G_PLAY', 'G_LIST', 'G_KEYS'):
        im = surface(320, 240, (48, 45, 43))
        d = ImageDraw.Draw(im)
        d.line((0, 27, 319, 27), '#13100f')
        d.line((0, 28, 319, 28), '#857b6c')
        if k == 'G_PLAY':
            well(d, (8, 32, 311, 75), 4)
            im.paste(surface(320, 115, (127, 68, 40), 'wood'), (0, 80))
            for y, c in [(78, '#140f0d'), (80, '#e9a574'), (81, '#a26a41'), (193, '#431e0f'), (194, '#180b06'), (195, '#776856')]:
                d.line((0, y, 319, y), c)
            for x in (10, 309):
                screw(d, x, 89, -1)
                screw(d, x, 184)
            for x in (56, 264):
                # The screen print above each key has rubbed off at the corners.
                for i in range(-10,11):
                    px=x+3*i
                    d.line((px,96,px,99 if i%5 else 101),'#eab67a' if abs(i)<9 else '#c48553')
                d.line((x-30,94,x+30,94),'#432113')
                well(d, (x-36, 104, x+35, 168), 6)
                for j in range(5):
                    xx = x-22+j*10
                    d.rectangle((xx, 177, xx+4, 178), '#351907')
                    d.line((xx, 179, xx+4, 179), '#e79d62')
            for i in range(60):
                a = math.pi*i/30
                def pt(r):
                    return round(160+r*math.sin(a)), round(134-r*math.cos(a))
                d.line((*pt(46), *pt(51 if i % 5 == 0 else 48)), '#f8c988' if i % 5 == 0 else '#49210e')
            well(d, (9, 200, 310, 232), 3, '#191716')
        elif k == 'G_LIST':
            well(d, (6, 53, 313, 200))
            well(d, (6, 204, 313, 234), 3, '#292524')
        else:
            well(d, (5, 30, 314, 236))
        for x in (0, 316):
            im.paste(surface(4, 211, (127, 72, 39), 'wood'), (x, 29))
        g.sprite(k, im, fmt='etc1')


def turned(r, down=False, cone=False):
    # Sample the radial profile at four points per axis, with the lathe lines in the face.
    y, x = (np.mgrid[:8*r, :8*r]+.5)/4-r
    a = np.arctan2(y, x)
    rr = np.hypot(x, y)
    light = -np.cos(a-.8)
    rad = rr/r
    shade = 1 + .05*np.sin(rr*5) + .09*np.cos(2*a+1.3)
    face = (219, 148, 61)
    if cone:
        # The paper curves away from the light, with three pressed ribs.
        face = (203, 151, 82)
        shade = .93-.24*light + .03*np.sin(82*a) + .014*np.sin(rr*3)
        shade += np.random.default_rng(114).normal(0,.065,rr.shape)
        shade -= .33*np.exp(-((rad-.26)/.09)**2)
        for lip in (.445,.515,.585):
            shade += .14*np.exp(-((rad-lip)/.012)**2) - .13*np.exp(-((rad-lip-.023)/.012)**2)
    elif down:
        shade *= .8
    col = np.array(face)*shade[..., None]
    def band(limit, tone, shine=0.):
        col[rad >= limit] = (np.array(tone)*(1+light[..., None]*shine))[rad >= limit]
    for args in [(.73, (255, 204, 99), -.4), (.77, (76, 44, 21), .72), (.81, (23, 20, 21)),
                 (.87, (114, 100, 78), .7), (.9, (45, 40, 37)), (.954, (180, 157, 125), .69), (.98, (19, 13, 9))]:
        band(*args)
    if cone:
        # Rolled rubber surround and a convex cloth dust cap sit proud of the cone.
        band(.638,(36,29,25),.12)
        band(.674,(68,58,47),.44)
        band(.703,(36,34,31),-.38)
        band(.75,(45,39,33),.16)
        band(.813,(88,76,64),.4)
        band(.85,(32,28,24),.3)
        band(.958,(100,90,78),.45)
        band(.984,(25,21,19))
        cap = np.sqrt(np.maximum(0, 1-(rad/.265)**2))
        cloth = .56+.48*cap + .38*light*rad/.265
        cloth += .45*np.exp(-((x/r+.095)**2+(y/r+.104)**2)/.008)
        col[rad<.297] = (37,26,18)
        col[rad<.27] = (np.array([54,48,42])*cloth[...,None])[rad<.27]
    else:
        tick = (rad > .835) & (rad < .914) & (np.sin(a*72) > -.1)
        col[tick] *= 1.65
    im = pixels(col)
    im.putalpha(Image.fromarray((rr < r).astype('uint8')*255))
    return im.resize((2*r, 2*r), Image.Resampling.LANCZOS)


def switch(w, h, kind, low=False):
    """`low`: only a thin edge below, for keys on which large letters need the whole face"""
    im = Image.new('RGBA', (w, h))
    d = ImageDraw.Draw(im)
    down = kind == 'down'
    colors = {
        'silver': ('#fff5e1', '#d6cabe', '#a89a8b', '#605851'),
        'amber': ('#fff1af', '#ffca6a', '#e68b24', '#88451e'),
        'black': ('#a39685', '#514c44', '#33312f', '#1c1716'),
        'down': ('#161312', '#332f2b', '#484340', '#655c56'),
    }
    hi, top, foot, lip = colors[kind]
    d.rounded_rectangle((0, 0, w-1, h-1), 3, '#100e0c')
    d.rounded_rectangle((1, 1+down, w-2, h-2), 2, lip)
    d.rounded_rectangle((1, 1+down, w-3, h-(3 if low else 4)+down), 2, top)
    d.line((2, 1+down, w-4, 1+down), hi)
    d.line((1, 3, 1, h-5), hi)
    if low:
        return im
    d.rectangle((2, h-6+down, w-3, h-4+down), foot)
    d.line((3, h-4+down, w-4, h-4+down), hi)
    return im

def controls(g):
    small = dict(fmt='rgba8')
    for name, kind in [('KEY', 'black'), ('KEY_DOWN', 'down'), ('DARK', 'amber')]:
        g.nine(name, switch(26, 20, kind), (5, 5, 5, 7), **small)
        g.nine({'KEY': 'LOW', 'KEY_DOWN': 'LOW_DOWN', 'DARK': 'LOW_DARK'}[name], switch(26, 18, kind, True), (5, 5, 5, 5), **small)
    hole = Image.new('RGBA', (14, 12))
    well(ImageDraw.Draw(hole), (0, 1, 13, 10), 2, '#130f0c')
    g.nine('SLOT', hole, (3, 3, 3, 3), **small)
    for name, kind in [('TAB', 'black'), ('TAB_DOWN', 'down'), ('TAB_ON', 'amber')]:
        im = switch(64, 28, kind)
        d = ImageDraw.Draw(im)
        d.line((21, 3, 42, 3), '#623417' if kind == 'amber' else '#211c19', 2)
        g.sprite(name, im, **small)
    for name, r in [('BIG', 45), ('ROUND', 12)]:
        for down in (False, True):
            g.sprite(name + ('_DOWN' if down else ''), turned(r, down), **small)
    for down in (False, True):
        im = switch(66, 52, 'silver')
        d = ImageDraw.Draw(im)
        # Horizontal tool marks in the two aluminium faces.
        for j in range(11,39):
            level = round(31*math.cos((j-11)/9)+rng.uniform(-4,4))
            d.line((2,j,62,j),tuple(x+level for x in (206,195,178)))
        for j in range(3):
            d.line((12, 39+j*2, 53, 39+j*2), '#877863')
            d.line((12, 40+j*2, 53, 40+j*2), '#f8ecd6')
        d.rectangle((15, 4, 50, 9), '#463528')
        d.rectangle((17, 5, 48, 7), '#ffae29' if down else '#85491c')
        if down:
            im = Image.fromarray((np.array(im)*[.76, .76, .76, 1]).astype('uint8'))
        g.sprite('SIDE_DOWN' if down else 'SIDE', im, **small)
    for name, w, h in [('KNOB', 13, 16), ('FADER', 23, 16)]:
        im = switch(w, h, 'silver')
        d = ImageDraw.Draw(im)
        d.line((2, 7, w-3, 7), '#251808', 3)
        d.line((2, 7, w-3, 7), '#fa7606')
        g.sprite(name, im, **small)
    for name, lit in [('JACK', False), ('PLUG', True)]:
        im = Image.new('RGBA', (18, 18))
        d = ImageDraw.Draw(im)
        d.regular_polygon((8.5, 8.5, 8.5), 6, 30, '#b59971', '#19130e')
        for r, color in [(6, '#fbe4b9'), (5, '#4c3925'), (4, '#160f0c'), (3, '#ff9520' if lit else '#181412')]:
            d.ellipse((8-r, 8-r, 8+r, 8+r), color)
        if lit:
            d.line((6, 7, 9, 6), '#fff2a3', 2)
        g.sprite(name, im, **small)
    signs = starter()
    signs.update(S_PLAY=Big(36, 36).poly([(5, 2), (32, 18), (5, 34)]).done(),
                 S_PAUSE=Big(32, 32).box(4, 1, 13, 31).box(19, 1, 28, 31).done(),
                 STAR=star(8, 4, 18), STAR_OFF=np.clip(star(8, 4, 18)-star(5.4, 2.4, 18), 0, 1),
                 PLAYS=points(['   ##    ', '   ##    ', '   ## ## ', '## ## ## ', '## ## ## ', '## ## ## ', '## ## ## ', '## ## ## ', '## ## ## ']),
                 DOT=Big(12, 13).oval(1, 7, 8, 12).box(6, 2, 8, 10).poly([(6, 1), (11, 3), (11, 6), (6, 4)]).done())
    for name, mask in signs.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('BLANK', np.ones((4, 4, 4)), **small)


def dial(channel):
    # Print on backlit rag paper. The red sector is the last 27 percent of travel.
    w, h = 112, 74
    y, x = np.mgrid[:h, :w]
    light = np.exp(-((x-54)/60)**2-((y-26)/41)**2)
    im = pixels(np.array([169, 104, 47])+np.array([93, 131, 121])*light[..., None])
    k = 4
    im = im.resize((w*k,h*k))
    d = ImageDraw.Draw(im)
    brown, red = '#41200d', '#bd280e'
    def point(angle, r):
        return tuple(round(v*k) for v in (56+r*math.sin(angle),66-r*math.cos(angle)))
    for i in range(41):
        a = -.92 + .046*i
        color = red if i >= 29 else brown
        d.line([point(a, 51),point(a, 58 if i%5 == 0 else 54)], color, 5 if i%5 == 0 else 3)
        if i < 40:
            d.line([point(a, 51),point(a+.046, 51)], color, 8 if i>=29 else 4)
    # Inner reference line on the back of the scale.
    for j in range(34):
        u = -.92 + .046*j
        d.line([point(u, 48), point(u+.046, 48)], '#a26135', 2)
    # Small screen printed figures. Use stems of equal weight all the way round.
    digits = {'0':'abcdef','1':'bc','2':'abged','3':'abgcd','5':'afgcd','-':'g'}
    strokes = [(0,0,3,0),(3,0,3,3),(3,3,3,6),(0,6,3,6),(0,3,0,6),(0,0,0,3),(0,3,3,3)]
    for pos, text in [(0,'-20'), (8,'-10'), (15,'-5'), (23,'-2'), (29,'0'), (34,'1'), (40,'3')]:
        xx, yy = point(-.92+.046*pos,43)
        xx -= k*(len(text)*5-2)//2
        for ch in text:
            for seg in digits[ch]:
                x0,y0,x1,y1 = strokes[ord(seg)-97]
                d.line((xx+x0*k,yy+(y0-3)*k,xx+x1*k,yy+(y1-3)*k), red if pos>=29 else brown,k)
            xx += 5*k
    for path in [[(48,39),(51,46),(54,39)],[(57,39),(57,45),(58,46),(62,46),(63,45),(63,39)]]:
        d.line([(x*k,y*k) for x,y in path],brown,6)
    for path in ([[ (13,54),(13,61),(18,61) ]] if channel=='L' else
                 [[(94,61),(94,54),(98,54),(99,55),(99,57),(98,58),(94,58)],[(96,58),(99,61)]]):
        d.line([(x*k,y*k) for x,y in path],brown,6)
    return im.resize((w,h),Image.Resampling.LANCZOS)


def glass():
    im = Image.new('RGBA',(124,86))
    d = ImageDraw.Draw(im)
    for i,c in enumerate(['#ae8560','#191410','#5d5549','#161313','#312827','#171110','#61361e']):
        d.rounded_rectangle((i,i,123-i,85-i),10-i,c)
    d.rounded_rectangle((7,7,116,78),4,(0,0,0,0))
    d.polygon([(10,8),(58,8),(25,44),(8,45),(8,11)],(255,247,219,23))
    d.arc((1,1,21,21),180,270,'#efe2c8',2)
    d.line((10,1,109,1),'#e8d4b6')
    d.line((12,4,111,4),'#736556')
    d.pieslice((36,58,87,91),180,360,'#271e1b','#130e0c',2)
    d.rectangle((37,74,86,79),'#271e1b')
    screw(d,62,72)
    return im

def receiver(g):
    im = surface(416,240,(118,62,35),'wood')
    d = ImageDraw.Draw(im)
    # Walnut cheeks, rebated alloy face and the shared sill below the records.
    im.paste(surface(416,25,(41,37,32)),(0,0))
    d.line((0,23,415,23),'#100b08',2)
    d.line((0,25,415,25),'#dda46b',2)
    well(d,(139,30,404,235),5)
    im.paste(surface(260,201,(85,76,64)),(142,32))
    d.line((143,32,399,32),'#d6c6a8')
    well(d,(149,137,395,226),5,'#1d1916')
    for x in (147,396):
        screw(d,x,128,1 if x==147 else -1)
    well(d,(-11,34,132,231),3,'#1a1513')
    # Vented baffle, visible only when the sleeve has been put away.
    for x in range(11,125,9):
        well(d,(x,47,x+5,151),2,'#0f0d0b')
    # A recessed headphone socket and a pilot in front of the unused vents.
    d.rounded_rectangle((25,80,109,125),4,'#241c17','#85755f',2)
    for radius,c in [(17,'#150f0c'),(15,'#a58a57'),(13,'#d9b378'),(11,'#5b4f40'),(9,'#0c0a09')]:
        d.ellipse((50-radius,102-radius,50+radius,102+radius),c)
    d.arc((39,91,61,113),15,140,'#f6eacb',2)
    d.ellipse((80,96,92,108),'#1b1511','#9b865e')
    d.ellipse((83,99,89,105),'#c85611')
    d.line((84,101,86,100),'#ffcd84')
    d.rectangle((0,163,131,175),'#482614')
    d.rectangle((0,161,131,164),'#ce8853')
    d.rectangle((0,165,131,168),'#925432')
    for x in (15,118):
        screw(d,x,167)
    g.sprite('WALL',im,fmt='etc1')
    for channel in 'LR':
        g.sprite('DIAL_'+channel,dial(channel),fmt='rgb565')
    g.sprite('GLASS',glass(),fmt='rgba8',page='vu')
    # The cone flexes inside a fixed basket. Keep the edge in the shadow
    # of the basket at the two extremes of excursion.
    cone = turned(62,cone=True).crop((16,16,108,108))
    cone.putalpha(Image.fromarray((np.hypot(*(np.mgrid[-46:46,-46:46]+.5)) < 46).astype('uint8')*255))
    g.sprite('CONE',cone,fmt='rgba8',page='vu')
    cloth = Image.new('RGBA',(134,68))
    d = ImageDraw.Draw(cloth)
    for r,c in [(51,'#1a130f'),(49,'#a68257'),(47,'#221c17'),(45,'#554534'),(42,'#171311'),(40,(0,0,0,0))]:
        d.ellipse((69-r,46-r,69+r,46+r),c)
    weave = Image.new('RGBA',cloth.size)
    d = ImageDraw.Draw(weave)
    for x in range(0,134,3):
        d.line((x,0,x,68),(21,14,10,128))
    for y in range(0,68,3):
        d.line((0,y,134,y),(167,135,91,57))
    cloth.alpha_composite(weave)
    d = ImageDraw.Draw(cloth)
    d.rectangle((0,0,133,3),'#362516')
    d.rectangle((129,0,133,67),'#362516')
    g.sprite('CLOTH',cloth,fmt='rgba8',page='vu')
    cover = Image.new('RGBA',(155,139))
    d = ImageDraw.Draw(cover)
    for i in range(5):
        d.rectangle((i+1,i+1,141+i,130+i),(17,10,6,49+28*(4-i)))
    d.rectangle((0,0,141,129),'#b79f77')
    d.rectangle((1,1,139,127),'#f5e8cc')
    d.rectangle((5,3,130,127),'#312521')
    d.rectangle((7,4,129,126),(0,0,0,0))
    d.line((137,3,137,123),'#b39364')
    d.line((138,3,138,123),'#fff4d6')
    d.line((132,106,132,121),'#a19478')
    d.line((134,112,134,121),'#a19478')
    # A torn bit of masking tape wrapped around the seam.
    d.polygon([(115,1),(136,0),(142,9),(139,11),(140,14),(138,13),(136,16)],'#e7ca87')
    g.sprite('JACKET',cover.crop((0,0,149,137)),fmt='etc1a4')
    needle = Big(6,62).poly([(2.4,2),(3.6,2),(4.3,60),(1.7,60)]).done()
    g.sprite('NEEDLE', needle, fmt='a4')

def patchbay(g):
    # Two rows of unpatched sockets and the lead still resting on the desk.
    im = surface(220,76,(52,49,44))
    d = ImageDraw.Draw(im)
    well(d,(1,1,218,73),4,'#403c35')
    for x in (9,210):
        for y in (10,64):
            screw(d,x,y)
    for i in range(8):
        x = 27+i*24
        d.rectangle((x-9,10,x+9,14),'#b98955' if i in (2,3) else '#dcc99e')
        for y in (27,48):
            d.regular_polygon((x,y,9),6,30,'#968265','#191310')
            for r,c in [(6,'#e2d7bd'),(5,'#615042'),(4,'#151211')]:
                d.ellipse((x-r,y-r,x+r,y+r),c)
    for y,w,c in [(68,5,'#1f1512'),(66,4,'#b74b13'),(65,1,'#ff9b32')]:
        d.line((4,y,40,y,75,y-3,105,y-3),c,w)
    for x,w,h,c in [(97,12,6,'#211a17'),(109,29,10,'#bb5216'),(138,6,10,'#211816'),(144,24,5,'#caae75'),(157,3,5,'#1d1916')]:
        d.rectangle((x,63-h//2,x+w,63+h//2),c)
        d.line((x,64-h//2,x+w,64-h//2),'#efd3a5')
    g.sprite('EMPTY',im,fmt='rgb565')
    # Splice marks and serrations stay in the end caps.
    for name, fill, shadow in [('PAPER','#f5e4bb','#bf9f78'),('SOLO','#ffc357','#df8224')]:
        im = Image.new('RGBA',(36,20))
        d = ImageDraw.Draw(im)
        d.rectangle((1,1,34,19),'#16120f')
        d.rectangle((2,1,33,17),fill)
        d.line((2,1,33,1),'#fff0ca')
        d.line((2,17,33,17),shadow)
        for x,dx in [(2,1),(33,-1)]:
            for y in range(2,18,3):
                d.line((x,y,x+dx,y+1),shadow)
                d.point((x,y+1),'#29231b')
        # the lamp of the solo switch in its slot
        d.rectangle((4,5,6,13),'#7b2513' if name == 'SOLO' else '#b89a70')
        d.rectangle((4,6,6,12),'#e2431c' if name == 'SOLO' else '#d8c092')
        if name == 'SOLO':
            d.line((4,7,4,11),'#ffb48a')
        g.nine(name,im,(7,7,6,7),fmt='rgba8')


def case(g):
    im = surface(416,240,(105,57,35),'wood')
    im.paste(surface(416,26,(43,34,28)),(0,0))
    d = ImageDraw.Draw(im)
    for y,c,h in [(27,'#d89a60',2),(106,'#341709',3),(110,'#955430',6),(115,'#3e2114',6),(121,'#cf9059',2)]:
        d.line((0,y,415,y),c,h)
    for x in range(4,416,14):
        d.rectangle((x,38,x+4,95),'#442519')
        d.line((x+5,38,x+5,94),'#bd845d')
    g.sprite('ROOM',im,fmt='etc1')
    im = surface(256,128,(91,48,27),'wood')
    im.paste(surface(256,64,(46,104,78),'felt'),(0,64))
    d = ImageDraw.Draw(im)
    d.rectangle((0,52,255,62),'#bc884d')
    d.line((0,54,255,54),'#e7c18b',2)
    d.line((0,59,255,59),'#644425',2)
    for x in (48,207):
        d.rectangle((x-7,0,x+7,51),'#b78746')
        d.line((x-4,0,x-4,51),'#f5ce8e',2)
        for y in (8,42):
            screw(d,x,y)
    g.texture('BOX_SIDE',im,fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh(gloss=.035))
    g.sprite('SPOT',tint(spot(),(27,14,7)),fmt='rgba8')
    im = Image.new('RGBA',(40,24))
    d = ImageDraw.Draw(im)
    for i,c in enumerate(['#301e0d','#dfa960','#97703c','#6c451f','#193429']):
        d.rectangle((i,i,39-i,23-i),c)
    for x in (5,34):
        d.ellipse((x-2,3,x+2,7),'#e6bd79')
        d.line((x-1,5,x+1,5),'#392014')
    g.nine('HOLDER',im,(9,9,9,7),fmt='rgba8')
    # The stand for the words: a sheet of music paper on a black ledge that goes down to the case
    im = Image.new('RGBA',(44,40))
    d = ImageDraw.Draw(im)
    d.rectangle((3,1,42,30),(20,12,6,110))
    d.rectangle((4,0,39,28),'#ecd9ac')
    d.line((4,0,39,0),'#fff6da')
    d.line((4,1,4,28),'#fff0ca')
    d.line((39,1,39,28),'#b89a6b')
    d.rectangle((0,24,43,39),'#181412')
    d.line((1,24,42,24),'#e0ad62')
    d.line((1,25,42,25),'#8c6433')
    d.rectangle((1,27,42,31),'#3a332c')
    d.line((1,27,42,27),'#6d6153')
    for x in (12,31):
        d.rectangle((x-3,19,x+3,27),'#241b13')
        d.rectangle((x-2,18,x+2,26),'#c79347')
        d.line((x-2,18,x+2,18),'#ffe3a4')
        d.line((x-2,19,x-2,26),'#efc071')
    g.nine('STAND',im,(18,6,18,22),fmt='rgba8')


def analyzer(g):
    im = surface(416,240,(125,67,36),'wood')
    im.paste(surface(416,26,(42,37,31)),(0,0))
    d = ImageDraw.Draw(im)
    well(d,(17,30,398,230),5)
    im.paste(surface(374,194,(83,74,65)),(21,33))
    well(d,(29,38,386,122),4,'#241e19')
    well(d,(29,123,386,223),4,'#191817')
    for x in (27,389):
        for y in (37,222):
            screw(d,x,y)
    for x in range(59,346,15):
        d.line((x,44,x,117),'#463527')
    for y in range(45,119,8):
        d.line((59,y,344,y),'#463527')
    for y in (61,101):
        d.line((59,y,344,y),'#6d5433')
        well(d,(354,y-16,375,y+16),2,'#17130e')
    for j in range(16):
        for x in (33,380):
            d.line((x,201-5*j,x+4,201-5*j),'#ff6435' if j>=12 else '#dfb770')
    # The model exposes low to high but promises no band frequencies.
    last = None
    for i in range(332):
        p = (42+i,212+round(4*math.sin(.07*i+.00068*i*i)))
        if last:
            d.line((last,p),'#bd9663')
        last = p
    g.sprite('RACK',im,fmt='etc1')


def cabinet(g):
    receiver(g)
    patchbay(g)
    case(g)
    analyzer(g)
    im = surface(96, 96, (129, 67, 40), 'wood')
    d = ImageDraw.Draw(im)
    well(d, (6, 5, 89, 90), 4)
    for x in (12, 83):
        for y in (11, 84):
            screw(d, x, y, -1 if x == 12 else 1)
    im.alpha_composite(turned(36, cone=True), (12, 11))
    # Fastening points are set in the pressed rim, not on the moving cone.
    for x,y in ((26,25),(70,25),(26,69),(70,69)):
        d.ellipse((x-2,y-2,x+2,y+2),'#121314')
        d.line((x-1,y+1,x+1,y-1),'#90785a')
    d.rectangle((36,83,59,87),'#181410')
    d.rectangle((37,84,58,86),'#c9a36b')
    d.line((42,85,54,85),'#735536')
    g.sprite('SLEEVE', im, fmt='rgb565')


if __name__ == '__main__':
    group = pack.Group('studio')
    grounds(group)
    controls(group)
    cabinet(group)
    group.save()
