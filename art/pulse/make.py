# SPDX-License-Identifier: MIT
"""Pulse. Cut metal, turned rings and light pipes, drawn at quadruple size."""
import sys
from pathlib import Path
from math import pi, sin, cos
import numpy as np
from PIL import Image, ImageDraw
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, star, starter, tint

K = 4
MINT, VIOLET, BLACK = '62ffdb', 'bc92ff', '060822'
RNG = np.random.default_rng(33)


class Plate:
    def __init__(self, w, h, c=None):
        self.w, self.h = w, h
        self.im = Image.new('RGBA', (K*w, K*h), '#' + c if c else None)
        self.d = ImageDraw.Draw(self.im)

    def pts(self, points):
        return [(round(K*x), round(K*y)) for x, y in points]

    def line(self, p, c, w=1):
        self.d.line(self.pts(p), '#' + c, max(1, round(K*w)), joint='curve')

    def poly(self, p, c):
        self.d.polygon(self.pts(p), '#' + c)

    def cut(self, x, y, w, h, c, a=4):
        self.poly([(x+a,y),(x+w,y),(x+w,y+h-a),(x+w-a,y+h),(x,y+h),(x,y+a)], c)

    def oval(self, x, y, a, b, c, stroke=0):
        self.d.ellipse(self.pts([(x-a,y-b),(x+a,y+b)]), None if stroke else '#'+c,
                       '#'+c if stroke else None, round(K*stroke))

    def pin(self, x, y, tilt=.5):
        for i, c in enumerate(['060819','8e92a5','30364e','999fb9']):
            self.oval(x, y+(.3 if i==1 else 0), 3.2-i*.48, 3.2-i*.48, c)
        self.line([(x-1.5,y-tilt),(x+1.5,y+tilt)],'1b1d34',.8)

    def finish(self, grain=0):
        a = self.im.resize((self.w,self.h),Image.Resampling.LANCZOS)
        if not grain:
            return a
        p = np.array(a)
        noise = RNG.normal(0, grain, (self.h,self.w,1)) + RNG.normal(0,grain*.65,(self.h,1,1))
        p[:,:,:3] = np.clip(p[:,:,:3] + noise, 0, 255)
        return Image.fromarray(p)


def plate(w, h, kind, pad=0):
    p = Plate(w+2*pad,h+2*pad)
    down = kind.endswith('DOWN')
    palette = {
        'PLATE': ('101127','9697b5','424976','191c39'),
        'DARK': ('08121e','d2fffc','59e3ce','71ebd1'),
        'SLOT': ('555e89','090b20','050717','101328'),
        'SLIP': ('05071b','7770b5','3d3a69','232445'),
        'ROW': ('080b20','696093','232441','171a34'),
        'LIT': ('061e35','d4fffa','49bcaf','204c54'),
    }
    a,b,c,d = palette.get(kind, ('060819','4c5372','292d50','171b36') if down
                          else ('070920','abb1d8','606796','343961'))
    x,y = pad,pad
    cut = 9 if w>55 else 4
    p.cut(x,y,w,h,a,cut)
    y += 2 if down else 0
    h -= 3 if down else 2
    p.cut(x+.5,y,w-1,h,b,cut)
    p.cut(x+1,y+.8,w-1.5,h-.8,c,cut)
    p.cut(x+1.7,y+1.6,w-3.4,h-2.5,d,cut-1)
    if kind.startswith('SIDE'):
        if not down:
            p.poly([(2,54),(56,54),(64,46),(64,50),(56,58),(2,58)],'171931')
            p.line([(3,54),(55,54),(63,46)],'606084',.9)
            p.line([(10,1),(35,1)],'d5d4f0',.9)
        for i in range(3):
            p.line([(x+19+i*10,y+h-6),(x+25+i*10,y+h-6)],'171835',1.4)
            p.line([(x+19+i*10,y+h-5),(x+25+i*10,y+h-5)],'65698e',.7)
    if kind in ('SLIP','ROW','LIT'):
        for i in range(3):
            p.line([(x+w-6+i*2,y+h-1),(x+w-1,y+h-6+i*2)],MINT if kind=='LIT' else '796ca6',.8)
    return p.finish()


def dial(r, down):
    p = Plate(2*r,2*r)
    big = r > 20
    d = 2 if down and big else int(down)
    for i,c in enumerate(['0b0921','8f86ce','5a4e86','1b1c3d','48436c','0f1023']):
        p.oval(r,r,r-i*.95,r-i*.95,c)
    if big:
        for j in range(144):
            t = 2*pi*j/144
            p.line([(r+v*cos(t),r+v*sin(t)) for v in (r-4,r-1)],
                   'e3dbff' if j%6==0 else '827ca7',1 if j%6==0 else .5)
    step = 1 if big else .39
    for i,c in enumerate(['090a1b','c6d4ed','6c6e9a','332f53','04071c','236575',
                          '51ffdc','c6fff3','48dec9','1d4a59','141325','6c6794','444678','272948']):
        a = r-(6+i)*step
        p.oval(r,r+d,a,a,c)
    if big:
        p.oval(r,r+d,25,25,'131729' if down else '181933',0 if down else .8)
        if down:
            p.oval(r,r+d,30,30,'65bbae',1.8)
        p.oval(r,r+d,24,24,'52547b',.55)
    image = p.finish(.75)
    if big:
        # The cross section faces up on the outer edge, in on the bevel.
        y,x = np.mgrid[:2*r,:2*r] + .5 - r
        radius = np.hypot(x,y)
        facing = (-x-y)/np.maximum(1,radius)
        band = np.where(radius>39, 12, np.where(radius>33, 6, np.where(radius>25, -9, 3)))
        surface = np.array(image)
        surface[:,:,:3] = np.clip(surface[:,:,:3]+(band*facing)[...,None],0,255)
        image = Image.fromarray(surface)
    return image


def panel(page):
    p = Plate(320,240,'252948')
    for y in [26,198,236]:
        p.line([(0,y),(320,y)],'090a1b',2)
        p.line([(0,y+1),(320,y+1)],'505574',.8)
    if page=='PLAY':
        for x in (11,309):
            for y in (87,185):
                p.pin(x,y,1 if y==185 else -.3)
        for x in [56,264]:
            p.cut(x-36,103,72,66,'666987',10)
            p.cut(x-36,101,72,66,'0b0e21',10)
        # Screen-printed pair on the fascia. In and out of the cutouts.
        for i in range(2):
            for j in range(4):
                p.line([(x,134+(1-2*i)*sin(x*.039-.1)*(12+j*2)) for x in range(321)],
                       ['265268','303657','303451','313554'][j] if i==0 else
                       ['544380','453970','3e3765','343058'][j],1)
        p.oval(160,134,54,54,'696687')
        p.oval(160,133,54,54,'09081e')
        for x in [56,264]:
            p.cut(x-35,103,70,62,'07091b',10)
        for x in (8,287):
            for j in range(4):
                p.line([(x,173+j*3),(x+25,173+j*3)],'0e122e',1.6)
        for x,y,w,h in [(9,32,302,46),(7,200,306,33)]:
            window(p,x,y,w,h)
    else:
        window(p,6,28,308,206 if page=='KEYS' else 172)
        if page=='LIST':
            window(p,7,203,306,32)
    return p.finish(2)


def window(p,x,y,w,h):
    for i,c in enumerate(('686a93','06091a','07081a','24244c','14152f')):
        p.cut(x+i,y+i,w-2*i,h-2*i,c,max(1,6-i))


def groove(p,x,y,r,s,label=True):
    p.oval(x,y,r,s*r,'090c24')
    for a in np.arange(r, r*.34, -2.35):
        p.oval(x,y,a,a*s,'464276' if int(a)%7!=2 else '837bb2',.65)
    if label:
        for a,c in [(.39,'090b21'),(.36,MINT),(.29,'33b9b4'),(.27,MINT),(.072,BLACK)]:
            p.oval(x,y,a*r,s*a*r,c)


def draw():
    g = pack.Group('pulse')
    for page in ('PLAY','KEYS','LIST'):
        g.sprite('G_'+page,panel(page),fmt='etc1')
    for key in ['KEY','KEY_DOWN','PLATE','DARK','SLOT','SLIP','ROW','LIT']:
        g.nine(key,plate(30,22,key,2),(8,8,8,8),fmt='rgba8',page='grooves')
    for down in ('','_DOWN'):
        for key,r in [('BIG',50),('ROUND',13)]:
            g.sprite(key+down,dial(r,bool(down)),fmt='rgba8')
        g.sprite('SIDE'+down,plate(66,58,'SIDE'+down),fmt='rgba8')
    for key in ['TAB','TAB_ON','TAB_DOWN']:
        p = Plate(64,28,'0b0e28')
        p.cut(0,1,63,26,'646993')
        p.cut(1,2,62,25,'33365a' if key=='TAB' else '1e2b4a')
        if key!='TAB':
            p.cut(3,23,56,3,MINT,2)
        g.sprite(key,p.finish(),fmt='rgba8')
    for key,w,h in [('KNOB',12,16),('FADER',22,14)]:
        p = Plate(w,h)
        for i,c in enumerate(['080a21','cdcbdf','7f82a5','414262']):
            p.cut(i*.6,i*.6,w-i*1.2,h-i*1.2,c,2)
        p.line([(2,h/2),(w-2,h/2)],MINT,2)
        g.sprite(key,p.finish(),fmt='rgba8')
    p = Plate(64,64,'2a2550')
    groove(p,32,32,31,1)
    for i,c in enumerate([VIOLET,'9390f5',MINT]):
        p.line([(15+i*4,13),(18+i*4,18)],c,2.4)
    p.line([(34,53),(42,50)],'dfdeff',1.5)
    g.sprite('SLEEVE',p.finish(),fmt='rgb565')
    p = Plate(136,76)
    # Empty punched sleeve with an open seam and an inventory strip.
    for x,y,c in [(18,10,'07091d'),(12,6,'61648e'),(14,8,'303356')]:
        p.poly([(x,y+9),(x+96,y),(x+103,y+52),(x+7,y+61)],c)
    p.line([(27,64),(109,56)],'9997c4',.8)
    p.oval(64,38,19,17,'898aad')
    p.oval(64,39,18,16,'101127')
    p.line([(25,23),(41,21)],MINT,3)
    for j in range(5):
        p.line([(88+3*j,46),(92+3*j,51)],'b9a1ed',1.6)
    p.line([(111,12),(117,54)],'080a18',2)
    g.sprite('EMPTY',p.finish(),fmt='etc1a4')
    p = Plate(16,24)
    for k in range(3):
        p.line([(0,23-2*k),(4,23-2*k),(8,22-2*k),(12,20-2*k),(16,16-2*k)],'726999',.7)
    g.sprite('RUNOUT',p.finish(),fmt='rgba8',page='grooves')
    p = Plate(24,22)
    p.line([(23,1),(18,2),(8,14)],'090a21',4)
    p.line([(23,0),(18,1),(8,13)],'a7aecf',2)
    p.line([(8,13),(4,16)],MINT,4)
    p.line([(3,16),(3,20)],'f2fffa',1)
    g.sprite('STYLUS',p.finish(),fmt='rgba8',page='grooves')
    g.sprite('BLANK',np.ones((4,4,4)),fmt='rgba8',page='grooves')
    g.sprite('SPOT',tint(spot(),(6,7,20)),fmt='rgba8')
    marks = starter()
    next_ = Big(36,26).poly([(2,3),(18,13),(2,23)]).poly([(17,3),(33,13),(17,23)]).done()
    marks.update(S_NEXT=next_, S_PREV=next_[:,::-1],
                 S_PLAY=Big(34,36).poly([(4,3),(31,18),(4,33)]).done(),
                 S_PAUSE=Big(32,36).box(5,4,13,32).box(19,4,27,32).done(),
                 PLAYS=Big(14,14).box(1,6,3,10).box(5,1,7,13).box(9,4,11,11).done(),
                 DOT=Big(12,12).oval(1,1,11,11).oval(2,2,10,10,0).oval(4,4,8,8).done(),
                 STAR=star(8,4.3,18),STAR_OFF=star(8,4.3,18)-star(5.6,2.6,18))
    for key,mask in marks.items():
        if key in ('DOT','PLAYS','K_ARTIST','K_FOLDER','K_ALBUM','STAR_ROW','UP','GRIP','TICK'):
            g.sprite(key,tint(mask,(255,255,255)),fmt='rgba8',page='grooves')
        else:
            g.sprite(key,mask,fmt='a4')
    upper(g)
    g.save()


def platter(p,x,y,r,ratio):
    # The specular lobes stay in the light as the record turns.
    for dy,c in [(29,'07091a'),(23,'0c0e22'),(19,'515875'),(18,'0b0c1c'),
                 (16,'898caa'),(15,'181932'),(6,'9898be'),(5,'383754'),(3,'aea7d2'),(2,'121023')]:
        p.oval(x,y+dy,r+4,ratio*r+1,c)
    for i in range(127):
        a = (i+.5)*pi/127
        k = sin(a)
        xx, yy = x+(r+4)*cos(a), y+(ratio*r+1)*k
        for j in (0,1,2):
            bright = xx < 94
            c = ('90fff1' if bright else 'b5afcf') if j==1 else ('54cdbf' if bright else '656788')
            p.oval(xx,yy+7+j*3,k*(1.8 if j==1 else 1.05),1.1 if j==1 else .77,c)
    p.oval(x,y,r,ratio*r,'040516')
    # Concentric lacquer with a separate, quieter lead-out band.
    for j in range(192):
        a = j*pi/96
        power = .7*max(0,cos(2*a+1.45))**5 + max(0,cos(2*a-2.7))**14
        c = '%02x%02x%02x' % (12+int(39*power),13+int(42*power),34+int(68*power))
        p.poly([(x,y)]+[(x+(r-2)*cos(t),y+(r-2)*ratio*sin(t)) for t in (a,a+.035)],c)
    for i in range(58):
        radius = r-5-i*2.1
        if radius < 80 or i in (15,16,31,45):
            continue
        p.oval(x,y,radius,radius*ratio,'6664a0' if i%7==0 else '43416b',.43)
    for radius,c in [(79,'08091b'),(77,'514b7c'),(72,'817f9d'),(70,'25203c'),(68,'a794e0'),(67,MINT)]:
        p.oval(x,y,radius,radius*ratio,c)
    p.oval(x,y,66,66*ratio,'11142f')


def deck():
    p = Plate(416,240,'2b2c4d')
    for y,c in [(0,'0f1027'),(22,'7d76ad'),(23,'313456'),(26,'0e1129'),(29,'505278')]:
        p.cut(0,y,416,24 if y==0 else 4,c,0)
    for x in (43,317):
        for j,c in enumerate(['07091f','8685ae','434564','171831']):
            p.cut(x+j,23+j,54-2*j,12-j*2,c,2)
        for i in range(4):
            p.line([(x+7+i*2,25),(x+7+i*2,33)],'17172e',1)
    for i in range(8):
        p.line([(314,101+i*4),(349,101+i*4)],'101127',2)
        p.line([(314,102+i*4),(349,102+i*4)],'525375',.65)
    # Cue lift and pitch control.
    p.oval(351,151,16,6,'090922')
    p.cut(340,112,23,38,'191832',3)
    p.cut(342,114,18,33,'5e6388',3)
    p.cut(344,114,14,29,'070920',2)
    for x in (341,359):
        p.cut(x,110,4,14,'13162e',1)
        p.cut(x,109,3,11,'b4b7cc',1)
    for x,y in [(325,145)]:
        for k,c in enumerate(['0b0d21','20223d','8f92b2','424466','131532','b9b7d0']):
            p.oval(x,y-k*1.45,13-(k//3)*3,6-(k//3)*1.4,c)
        p.oval(x,y-8,6,2.8,'373953')
        p.line([(x,y-8),(x+6,y-10)],MINT,1)
    window(p,378,78,24,87)
    p.line([(390,85),(390,157)],'050516',3)
    for i in range(13):
        p.line([(382,85+i*6),(385,85+i*6)],'9392b0',.8)
    for j,c in enumerate(['08091e','171932','8f96bd','41435f',MINT]):
        p.cut(378,124-j*2,23,1.5 if j==4 else 7,c,1)
    p.pin(402,39)
    p.pin(301,164,-.6)
    for j,c in enumerate(['06071a','17162e','636384','090a1d','4c5072','807ea5','1b1e38']):
        p.oval(352,66-2*j,38-j,16-j*.5,c)
    platter(p,132,94,184,.38)
    # Hood of the light, above the dots. Silver exposed on one edge.
    for j,c in enumerate(['080a20','111128','4a4b6a','0f1329','908eae','45475f']):
        p.oval(34,175-3*j,22,8,c)
    p.oval(34,159,15,5,'1d2039')
    p.oval(34,159,10,3,MINT)
    p.line([(23,171),(44,171)],'98fff7',2)
    # Acrylic overhang. The corner catches the light along the bevel.
    p.line([(0,175),(365,175),(405,164),(415,164)],'0c0d23',2)
    p.line([(0,175),(365,175),(405,164),(415,164)],'78789e',.8)
    p.line([(20,176),(67,176)],'bfbee4',.8)
    p.line([(365,175),(365,180)],'ada3dd',1)
    # Extruded front lip, inlaid display.
    for y,c in [(180,'060717'),(181,'8284a6'),(182,'3d4167'),(185,'1f2341')]:
        p.cut(0,y,416,60,c,0)
    window(p,16,186,384,51)
    for x in (10,406):
        p.pin(x,210,-1)
    for x,w in [(33,12),(46,2),(115,25),(142,5)]:
        p.line([(x,181),(x+w,181)],'d2cbe8',.65)
    return p.finish(1.75)


def flight():
    p = Plate(416,240,'17162a')
    for y in (23,115,211):
        for j,c in enumerate(['09091c','9798ac','444662','20213a','0c0d20']):
            p.cut(0,y+j*2,416,2,c,0)
    for x in (11,388):
        p.cut(x,30,17,179,'555872',0)
        for i in range(5):
            p.pin(x+8,41+i*39,-.7)
    for x in (48,305):
        for i,c in enumerate(['06091c','7b7e99','25263f','43475c']):
            p.cut(x+i*2,60+i*2,59-4*i,42-4*i,c,4)
        p.cut(x+21,61,16,39,'111122')
        p.cut(x+22,67,14,26,'797b8f')
    for i in range(14):
        p.line([(0,141+i*4),(416,141+i*4)],'20203a',1)
    return p.finish(3)


def case():
    p = Plate(256,128,'141522')
    for y in (0,52,64,121):
        for i,c in enumerate(['444860','aeaebf','565a72','30354d','0c0e1b']):
            p.cut(0,y+i*2,256,2,c,0)
    for x in [0,46,193,240]:
        p.cut(x,0,17,63,'77798e',0)
        p.line([(x+2,1),(x+2,62)],'d3d0df',2)
        for y in (9,47):
            p.pin(x+9,y)
    for i in range(5):
        p.line([(66,13+i*7),(182,13+i*7)],'212539',2)
    p.poly([(74,15),(110,10),(107,20),(115,21),(109,34),(80,39)],'c8bfb7')
    for i in range(3):
        p.line([(83+i*7,19),(88+i*7,31)],'723f55',3)
    p.cut(0,75,256,45,'434359',0)
    for x in range(7,256,9):
        p.line([(x,76),(x,119)],'67617d',3)
    return p.finish(4)


def upper(g):
    g.sprite('WALL',deck(),fmt='rgb565')
    g.sprite('ROOM',flight(),fmt='etc1')
    g.texture('BOX_SIDE',case(),fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh(gloss=.11))
    # The arm is drawn along its axis, then swung about its bearing.
    p = Plate(166,34)
    shaft=[(5,17),(86,17),(92,17),(100,14),(112,11),(126,13),(141,17)]
    for j,c in enumerate(['06081a','242738','949aba','e8e5f6']):
        p.line([(x,y-j*.8) for x,y in shaft],c,[9,7,4,1.5][j])
    for x in (13,31,128):
        p.cut(x,7,9,19,'101126',1)
        p.cut(x+1,8,7,12,'5e6277',1)
        p.cut(x+2,9,4,5,'a6aac4',1)
    p.cut(135,7,29,24,'080b1c',4)
    p.cut(135,6,27,21,'726f9c',4)
    p.cut(136,7,25,18,'272840',3)
    p.cut(153,8,10,18,MINT,2)
    p.line([(144,8),(148,1),(158,1)],'cac4df',2)
    p.pin(143,16)
    g.sprite('ARM',p.finish(),fmt='rgba8')
    p = Plate(72,44)
    for j,c in enumerate(['08081c','36344c','82839e','17182c','9295b2','373b5b','1b1f37','52516a']):
        p.oval(36,25-j,34-j*2.3,17-j*1.15,c)
    for i in range(22):
        a = pi*i/21
        p.line([(36+29*cos(a),22+14*sin(a)),(36+29*cos(a),25+14*sin(a))],'070815',.9)
    p.oval(36,16,12,6,'13152a')
    p.oval(36,15,10,5,'9fa1b0')
    p.line([(31,14),(41,16)],'252842',1.7)
    g.sprite('PIVOT',p.finish(),fmt='rgba8')
    p = Plate(18,18)
    for i,c in enumerate(['04091b','494863','eefaff','555674','cecce1']):
        p.oval(9,13-i*2,5-i*.44,2.6,c)
    g.sprite('PIN',p.finish(),fmt='rgba8')
    p = Plate(370,142)
    p.oval(185,71,183,70,'121321')
    for i in range(9):
        p.oval(185,71,178-i*13,68-i*5,'393c52',1.7)
    for i in range(24):
        a = i*pi/12
        p.line([(185+r*cos(a),71+.38*r*sin(a)) for r in (60,180)],'25263a',3)
    g.sprite('MAT',p.finish(2),fmt='etc1a4')
    p = Plate(134,134)
    groove(p,67,67,66,1)
    g.sprite('RECORD',p.finish(),fmt='etc1a4')


if __name__ == '__main__':
    draw()
