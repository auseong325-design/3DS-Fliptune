# SPDX-License-Identifier: MIT
"""The well, transport and insert. Coordinates in the plane of the faceplate."""
from math import cos, pi, sin
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

K = 4
INK, DEEP, BLACK = '#203841', '#152930', '#0f181c'
RIM, MILK, LIGHT = '#bcab89', '#f6ebcd', '#fffceb'
STRIPES = ('#c74b24', '#dfa141', '#346165')


class Part:
    def __init__(self, w, h, x=0, y=0):
        self.im = Image.new('RGBA', (K*w, K*h))
        self.xy = lambda u, v: (round((u-x)*K), round((v-y)*K))
        self.d = ImageDraw.Draw(self.im)

    def box(self, x, y, w, h, c, r=0):
        u, v = self.xy(x+w, y+h)
        self.d.rounded_rectangle([self.xy(x, y), (u-1, v-1)], round(r*K), fill=c)

    def disc(self, x, y, r, c):
        u, v = self.xy(x+r, y+r)
        self.d.ellipse([self.xy(x-r, y-r), (u-1, v-1)], fill=c)

    def line(self, points, c, w=1):
        self.d.line([self.xy(*p) for p in points], c, round(w*K), joint='curve')

    def shape(self, points, c):
        self.d.polygon([self.xy(*p) for p in points], c)

    def cast(self, dx=2, dy=3, blur=2, alpha=.65):
        a = self.im.getchannel('A').filter(ImageFilter.GaussianBlur(K*blur))
        b = Image.new('RGBA', a.size, '#1f120a')
        b.putalpha(a.point(lambda x: x*alpha))
        out = Image.new('RGBA', a.size)
        out.paste(b, (round(K*dx), round(K*dy)))
        self.im = Image.alpha_composite(out, self.im)
        self.d = ImageDraw.Draw(self.im)

    def grain(self, n=3):
        h, w = self.im.height//K, self.im.width//K
        a = np.asarray(self.im.resize((w, h), Image.Resampling.LANCZOS)).astype(float)
        a[:, :, :3] += np.random.default_rng(751).normal(0, n, (h, w, 1))
        return a.clip(0, 255)/255

    def slot(self, x, y, w, h, r=2):
        self.box(x, y+1, w, h, LIGHT, r)
        self.box(x, y-.5, w, h, '#968571', r)
        self.box(x+.5, y+.5, w-1, h-1, BLACK, r)
        self.box(x+1, y+2, w-2, h-3, INK, r)

    def steel(self, x, y, r):
        # Turned steel, convex face. The bevel catches a narrower light.
        self.disc(x, y, r, '#403f3a')
        self.disc(x-.25, y-.32, .91*r, '#fffce1')
        self.disc(x, y, r*.8, '#78786b')
        for j in range(7):
            u = j / 7
            c = int(152+96*u)
            self.disc(x-r*(.06+.26*u), y-r*(.08+.28*u), r*(.65-.56*u), (c,c,min(255,c+3)))

    def screw(self, x, y, r, a=.31):
        self.disc(x, y+.95, r+1, '#f5e5c2')
        self.disc(x, y, r+1, '#8f7c61')
        self.disc(x, y, r+.45, BLACK)
        self.steel(x,y,r)
        for t in (a, a+pi/2):
            self.line([(x+i*r*cos(t), y+i*r*sin(t)) for i in (-.56, .56)], '#352f27', 1.1)

    def polished(self, x, y, w, h):
        # Light reflected in a rolled edge.
        self.box(x,y,w,h,'#626762',1.5)
        for u,v,c in [(0.04,.22,'#99a69f'),(.09,.07,LIGHT),(.23,.43,'#dbdaca'),(.38,.1,LIGHT),
                      (.48,.08,'#acae9e'),(.67,.27,'#394348'),(.81,.04,'#ced4c1')]:
            self.box(x+w*u,y+.5,w*v,h-1,c)
        self.box(x+1,y,w-2,1,LIGHT)
        self.box(x+1,y+h-2,w-2,.75,'#b7beb1')

    def stripes(self, x, y, w, h):
        for j, c in enumerate(STRIPES):
            self.box(x, y+j*h, w, h-.5, c)


def well():
    p = Part(416, 240, -8)
    p.box(-8, 0, 416, 240, '#e9debf')
    p.box(-8, 21, 416, 1, '#ad9976')
    p.box(-8, 22, 416, 1, LIGHT)
    for i in range(13):
        p.slot(280+i*10, 29, 5, 49, 2)
    p.stripes(247, 91, 161, 9)
    p.slot(6, 27, 265, 175, 8)
    p.box(10, 30, 256, 166, BLACK, 6)
    p.box(13, 35, 250, 159, '#485451', 5)
    for x in (88, 192):
        p.disc(x, 122, 46, DEEP)
        p.disc(x, 122, 44, '#616865')
        p.disc(x, 122, 42, '#374341')
        for a in range(6):
            p.disc(x+34*cos(a*pi/3), 122+34*sin(a*pi/3), 6, DEEP)
        for r, c in [(26, BLACK), (23, INK), (17, BLACK), (12, RIM), (9, INK), (5, BLACK), (3, '#969a84')]:
            p.disc(x, 122, r, c)
        p.box(x-26, 30, 52, 10, BLACK, 2)
        for i in range(10):
            p.box(x-24+5*i, 33, 3, 6, '#797d68')
    for x in (20, 251):
        p.box(x, 45, 7, 135, BLACK, 2)
        for y in (51, 169):
            p.screw(x+3.5, y, 3)
    p.box(42, 46, 196, 29, DEEP, 2)
    for j in range(14):
        p.slot(282, 129+5*j, 98, 4, 1)
    p.screw(390,100,3.5,-.6)
    p.screw(390,186,3.5,.14)
    for x in (28, 220):
        p.box(x, 191, 29, 8, BLACK, 2)
        p.box(x+1, 192, 27, 5, '#978e75', 1)
        p.box(x+1, 193, 27, 1, MILK)
    lamps(p)
    for x in (8, 393):
        p.screw(x, 221, 3.5)
    return p.grain()[..., :3]


def lamps(p):
    p.slot(267,209,118,24)
    for j in range(2):
        for i in range(15):
            p.box(274+i*7,214+j*8,5,6,'#534d3c',1)


def apron():
    p=Part(248,32,14,205)
    p.box(14,205,248,32,'#e9debf')
    p.slot(18,209,56,24)
    p.slot(91,209,108,24)
    for i in range(3):
        x = 21+17*i
        p.box(x,211,16,20,'#090e12',1)
        p.box(x,215,16,12,'#1b2525',1)
        p.box(x,219,16,5,'#2c3635')
        p.box(x,214,16,1,'#414440')
    p.disc(81,221,5,'#95876c')
    p.steel(81,220,4.4)
    return p.grain(2)[...,:3]


def shell():
    # Left, top = 14, 29. The bottom edge is cut away to show the head and pinch roller.
    p = Part(252, 166, 14, 29)
    p.box(18, 36, 244, 152, BLACK, 7)
    for i,c in enumerate(['#766348','#9b8767','#c4b38b','#dbcaa5']):
        p.box(18,36-i,244,150,c,7)
    p.box(18,33,243,148,LIGHT,7)
    p.box(19,34,241,146,'#d3c39f',6)
    p.box(20,35,239,144,MILK,5)
    p.box(30,39,220,120,'#b9a585',4)
    p.box(31,40,218,118,'#fff7df',4)
    p.line([(36,40),(190,40)],LIGHT)
    p.stripes(31, 75, 218, 4)
    p.box(36, 45, 21, 24, INK, 2)
    p.shape([(39,65),(44,49),(49,49),(54,65),(50,65),(49,62),(44,62),(43,65)], MILK)
    p.shape([(45,59),(46.5,53),(48,59)], INK)
    # A ruled card, with a corner to lift the label. Keep the title area clear.
    p.line([(62,73),(242,73)], '#dcc9a5', .75)
    p.shape([(239,40),(248,40),(248,49)], '#e7d6b6')
    p.line([(239,40),(248,49)], '#c6b38d', .75)
    for x in (25, 254):
        for y in (41, 174):
            p.screw(x, y, 3, x*.71+y)
        for y in range(61, 148, 3):
            p.box(x-2, y, 4, 1, '#b9a57f')
            p.box(x-2, y+1, 4, .75, LIGHT)
    # Clear moulding. Both cut edges of the lip are visible over the gasket.
    p.box(37,86.5,206,73,'#ae936e',11)
    p.box(38,87,204,71,'#f3f6dd',11)
    p.box(39,87.5,202,70,'#3f686e',10)
    p.box(39.5,88,201,68,'#c0d9d4',10)
    p.box(40,89,200,67,'#68888b',9)
    p.box(41,89.5,198,65,BLACK,8)
    p.box(43,91,194,63,(28,56,65,24),7)
    p.box(44,92,192,61,(21,43,52,12),6)
    # Shadow cast by the lip of the viewing slit.
    for j in range(5):
        p.line([(46-j/2,91+j),(234+j/2,91+j)], (11,26,31,100-18*j),1)
    p.line([(40,119),(40,97),(43,92),(48,89),(115,89)],'#f6ffff',1)
    p.line([(40,139),(40,106)],'#a5cac8',1)
    p.line([(154,156),(231,156),(236,154),(239,150)],'#dfeadf',1)
    for x in range(125, 156, 5):
        p.box(x, 91, 1, 6 if x == 140 else 3, '#dddebe')
    for i in range(-3,4):
        p.box(139.5+i*5, 147 if i==0 else 149, 1, 6 if i==0 else 4, '#b5c1aa')
    p.shape([(35,181), (48,158), (232,158), (245,181)], '#ad9266')
    p.shape([(36,181), (49,159), (231,159), (244,181)], MILK)
    p.box(46, 162, 188, 20, '#595850', 3)
    p.box(47, 163, 186, 17, (50, 45, 37, 34), 3)
    p.box(53, 178, 174, 11, (0,0,0,0))
    for x in (37, 243):
        p.disc(x, 168, 4, RIM)
        p.disc(x, 167, 3, INK)
    p.line([(50,154),(79,154),(88,153.5)],'#9d9e8b',.75)
    p.line([(198,154),(229,154),(233,152)],'#aaa994',.75)
    p.screw(140, 155, 3.2)
    # The same strip of daylight crosses two different fields under the lid.
    p.shape([(60,91),(81,91),(46,152),(43,149),(43,122)],(233,249,255,37))
    p.shape([(86,91),(90,91),(54,154),(50,154)],(225,248,255,37))
    p.shape([(187,91),(208,91),(172,154),(151,154)],(223,245,253,23))
    p.shape([(215,91),(217,91),(181,154),(179,154)],(226,250,255,30))
    p.line([(63,89),(84,89)],LIGHT,1.75)
    p.line([(143,155),(178,155)],'#fffde6',1)
    for x in [31, 229]:
        p.line([(x,161),(x+5,161),(x+6,164)],'#fffcef')
    p.line([(20,178),(46,178)],'#9d8763')
    p.line([(233,178),(258,178)],'#9d8763')
    p.cast(1,2,1.4,.70)
    return p.grain(2.5)


def head():
    p = Part(202, 40, 39, 156)
    for x in (55,225):
        p.disc(x,171,9,'#703d26')
        p.disc(x,171,8.1,'#c8793c')
        p.disc(x,171,7.2,'#e6c892')
        p.disc(x,171,5.8,LIGHT)
        p.disc(x,171,4.2,INK)
        p.steel(x,171,3.2)
    p.disc(85,171,6.3,BLACK)
    p.disc(85,171,5.1,'#7f674e')
    p.steel(85,171,4.4)
    p.disc(194,171,6.8,BLACK)
    p.steel(194,171,6.)
    p.box(104,166,71,12,'#2a2923',2)
    p.box(125,170,30,9,'#9f7655',2)
    p.box(128,173,24,5,'#d9ba93',1)
    p.box(119,179,42,15,BLACK,3)
    p.polished(120,179,40,13)
    p.box(126,181,28,9,'#414948',1)
    p.polished(128,181,24,8)
    p.box(138,179,4,11,'#753a24')
    p.box(139,179,2,10,'#e2a061')
    p.polished(192,183,33,9)
    p.screw(218,187,3.5)
    p.disc(194,186,9,BLACK)
    p.disc(194,185.5,8,'#414744')
    p.disc(194,186.5,7.7,'#202425')
    p.disc(194,186,5,'#746549')
    p.steel(194,186,4)
    p.disc(194,186,1.65,BLACK)
    p.box(68,179,23,13,BLACK,2)
    p.polished(69,179,21,10)
    p.box(73,183,12,3,DEEP)
    p.cast(1.25,1.25,1,.55)
    return p.grain()


def reel():
    p = Part(40, 40)
    for r,c in [(19,BLACK),(18,'#a79c7c'),(17,LIGHT),(16,'#e9d8ae'),(12,'#9e9075'),(11,BLACK),(8,INK),(4,'#948c73'),(3,DEEP)]:
        p.disc(20,20,r,c)
    for i in range(6):
        a = pi*i/3
        def at(u,v):
            return (20+cos(a)*u-sin(a)*v,20+sin(a)*u+cos(a)*v)
        p.shape([at(12,-2),at(8,-1.5),at(8,1.5),at(12,2)],MILK)
        if i % 2 == 0:
            p.shape([at(2,-1.5),at(8,-2),at(8,2),at(2,1.5)], '#767569')
            p.line([at(3,-1),at(8,-1)], '#c9c3a8', .75)
            p.disc(*at(12,7),1.6,'#6f6651')
    p.disc(20,20,2,LIGHT)
    # One pick-up mark, the other pockets are punched through the flange.
    for k in (0,1,2,4,5):
        x,y=20+14*cos(pi*k/3),20+14*sin(pi*k/3)
        p.disc(x,y,1.7,'#a79a7b')
        p.disc(x,y,1.15,INK)
    p.disc(6,20,2.8,'#90311d')
    p.disc(6,20,2.1,'#ff5b20')
    p.disc(5.5,19.5,.9,'#ffb34b')
    return p.grain(1)


def winding():
    p = Part(84,84)
    p.disc(42,42,41,'#8c4e30')
    p.disc(42,42,40.2,'#221512')
    for i in range(39, 0, -1):
        p.disc(42,42,i,['#35211c','#4a3024','#39231e','#442a20','#4b2e22','#34211c','#492d24'][(i*i+3*i+1)%7])
    # Short, unevenly spaced bands where the pack was wound again.
    for a, start, stop in [(0.,24,39),(.24,20,33),(2.5,28,39),(4.8,20,37)]:
        for r in range(start,stop,2):
            p.d.arc([p.xy(42-r,42-r),p.xy(42+r,42+r)],a*180/pi,a*180/pi+19,'#71503a',K//2)
    return p.grain(1.3)


def jacket():
    # A clear case standing on its spine, in front of the grille.
    p = Part(152,184,255,24)
    p.shape([(263,46),(387,36),(401,194),(390,200),(276,205)], '#7e7564')
    p.shape([(263,45),(389,35),(401,194),(275,203)], '#e9e5cf')
    p.shape([(266,47),(386,38),(397,191),(278,199)], '#776855')
    p.shape([(268,48),(385,39),(395,190),(280,198)], '#fff5d9')
    p.line([(264,46),(387,36),(389,36)], LIGHT, 1.5)
    p.line([(266,49),(277,200)], '#b4bab1', 1.5)
    p.line([(268,50),(279,201)], LIGHT)
    for i,c in enumerate(STRIPES):
        p.line([(280,155+2*i),(392,147+2*i)],c,2)
    p.line([(278,200),(398,191)],'#768783',2)
    p.line([(277,201.5),(398,192.5)],'#d6e6d9',1.5)
    p.line([(282,199),(329,195)],'#fffff4',1.2)
    p.line([(370,193),(396,191)],LIGHT,1.2)
    p.line([(393,114),(398,183)], LIGHT,2)
    for x,y in ((271,69),(279,174),(391,64),(399,167)):
        p.box(x-3,y-5,4,11,'#999b89',1)
        p.box(x-3,y-4,3,8,LIGHT,1)
    p.cast(3,4,2)
    return p.grain(2)


def insert():
    p = Part(106,106)
    # A screen-printed J-card. Four inks reversed out of warm uncoated stock.
    stock, clay, gold, pine, night = '#f8e8c6','#bf522f','#e3a33f','#35706b','#21383e'
    p.box(0,0,106,106,stock)
    p.box(5,6,96,84,gold,1)
    p.disc(65,41,24,clay)
    for j in (30,35,39,42,44):
        p.line([(6,j),(100,j)],stock,1)
    p.shape([(5,26),(17,34),(29,47),(40,52),(56,44),(68,48),(88,31),(101,38),(101,90),(5,90)],pine)
    p.shape([(5,42),(13,45),(30,58),(61,58),(76,53),(93,50),(101,46),(101,90),(5,90)],night)
    # Ribbon of light on the water, shaped like a loose length of tape.
    p.shape([(32,58),(86,58),(65,60),(46,61),(43,63),(74,67),(88,72),(86,76),
             (70,81),(61,84),(60,90),(13,90),(20,84),(46,79),(69,75),(75,72),
             (69,69),(35,64),(33,62),(42,60)],stock)
    for x,y,w in ((17,67,9),(23,70,21),(53,65,7),(76,62,12),(82,82,15)):
        p.box(x,y,w,1,gold)
    for x,h in ((10,15),(15,11),(89,14),(95,19)):
        for dy in (0,3,6):
            p.shape([(x,55-h+dy),(x-h/5,65-h+dy),(x+h/5,65-h+dy)],night)
    p.box(5,94,56,4,clay)
    p.box(63,94,19,4,gold)
    p.box(84,94,17,4,pine)
    return p.im.resize((100,100),Image.Resampling.LANCZOS)


def parts(g):
    g.sprite('WALL', well(), fmt='etc1')
    g.sprite('APRON', apron(), fmt='etc1')
    g.sprite('SHELL', shell(), fmt='rgba4')
    g.sprite('HEAD', head(), fmt='rgba4')
    g.sprite('HUB', reel(), fmt='rgba8')
    g.sprite('WIND', winding(), fmt='etc1a4')
    g.sprite('CASE', jacket(), fmt='etc1a4')
    g.sprite('SLEEVE', insert(), fmt='etc1a4')
    # One extra zero for the carry through nine.
    drum = Part(14, 198)
    outlines = [
        '327292A4AC9E7F3F1D141332', '15626F2F9F', '143282A4A6881D1FAF',
        '1382A459899A9D7F3F1D', '8F82721AAB', 'A223171788A9AC8F3F1D',
        '93724124171C3F8FAEAA883824', '12A2A45F', '3889A6A482321416381B1D3F8FADAB89',
        '2E5F9DA5A482321416183989AA', '327292A4AC9E7F3F1D141332']
    for j, path in enumerate(outlines):
        points = [(int(path[i],16)+1.5, int(path[i+1],16)+18*j+.5) for i in range(0,len(path),2)]
        drum.line(points, LIGHT, 2)
    g.sprite('DRUM', drum.grain(0)[...,3], fmt='a4')


def folded():
    p = Part(142,78)
    p.shape([(7,15),(41,5),(61,13),(124,9),(135,60),(68,65),(47,59),(15,68)], '#938575')
    p.shape([(7,14),(41,4),(47,57),(15,67)], '#e7d9b8')
    p.shape([(41,4),(61,12),(68,64),(47,57)], '#ccbe9b')
    p.shape([(61,12),(124,8),(135,59),(68,64)], '#fffbe4')
    for i,c in enumerate(STRIPES):
        p.line([(10,22+3*i),(42,12+3*i),(62,20+3*i),(125,16+3*i)],c,3)
    for y in range(32,59,6):
        p.line([(68+(y-32)*.2,y),(124+(y-32)*.2,y-3)],'#b4aa92',.8)
    p.line([(61,12),(68,64)],LIGHT)
    p.cast()
    return p.im.resize((124,68),Image.Resampling.LANCZOS)


def instrument():
    p = Part(416,240,-8)
    p.box(-8,0,416,240,'#eadfc1')
    p.box(-8,21,416,1,'#ad9976')
    p.box(-8,22,416,1,LIGHT)
    p.stripes(-8,89,416,7)
    # The two level ladders sit below their own signal windows.
    for x in (12,204):
        p.slot(x,30,184,80,6)
        p.box(x+3,33,178,73,'#182b2d',4)
        p.box(x+7,36,170,34,BLACK,3)
        p.box(x+10,52,164,1,'#334949')
        for i in range(9):
            p.box(x+11+20*i,50,1,5,'#4a665d')
        p.box(x+6,73,172,1,'#486360')
        for i in range(15):
            u=x+23+10*i
            p.box(u-1,79,10,17,BLACK)
            p.box(u,80,8,15,'#3d534b' if i<9 else '#664b2c' if i<12 else '#502d20',1)
            p.box(u,81,8,1,'#7b7362')
            p.box(u+3,98,1,5 if i%3==0 else 2,'#bbbaa6')
        p.line([(x+6,32),(x+92,32)],'#ccdac7',1)
        p.line([(x+95,32),(x+116,32)],'#899e8d',1)
    # The band lights are short vertical versions of the same lamp.
    p.slot(12,124,376,102,5)
    p.box(15,128,370,94,'#101d21',3)
    for i in range(24):
        x=34+14*i
        p.box(x-1,130,12,89,'#0a1417',2)
        for j in range(11):
            p.box(x,211-8*j,10,6,'#2c413d' if j<7 else '#443830' if j<9 else '#462820',1)
        p.box(x+4,116,2,5 if i%3==0 else 3,'#624831')
    for x in (22,372):
        for j in range(11):
            p.box(x,214-8*j,7 if j%2==0 else 4,1,'#b3b2a2')
    for x in (17,383):
        p.screw(x,117,3.2,x*.28)
    return p.grain(1.8)[...,:3]


def index():
    # The open case. The cover slides into the left half over the two retainers.
    p = Part(416,240,-8)
    p.box(-8,0,416,240,'#e9ddbe')
    p.box(-8,21,416,1,'#ad9976')
    p.box(-8,22,416,1,LIGHT)
    p.stripes(-8,100,416,9)
    for x,w in ((9,170),(178,212)):
        p.box(x+3,31,w+2,180,'#c8b38f',5)
        p.box(x+2,29,w+1,180,'#89765e',5)
        p.box(x,27,w,180,DEEP,5)
        p.box(x+1,28,w-2,177,'#e4f0df',4)
        p.box(x+3,30,w-6,173,'#79968e',3)
        p.box(x+4,31,w-8,170,'#bed2c6',2)
        p.box(x+6,33,w-12,166,'#78978f',2)
        p.box(x+7,34,w-14,164,'#e3dec6',2)
        p.line([(x+3,29),(x+91,29)],LIGHT,1.5)
        p.line([(x+4,35),(x+4,132)],LIGHT,1)
        p.line([(x+66,203),(x+w-6,203)],LIGHT,1)
    p.box(16,34,156,164,'#b8c5b6',3)
    p.stripes(16,101,156,8)
    p.box(17,99,154,2,'#e7eee3')
    p.box(17,125,154,2,'#e7eee3')
    for x in (56,132):
        p.disc(x+2,117,22,'#71887f')
        for r,c in [(22,INK),(21,'#eff7e8'),(19,'#859a90'),(17,'#bdd2c4'),(14,'#97afa6'),(13,'#496b6a'),(10,LIGHT),(9,'#8aaba1')]:
            p.disc(x,114,r,c)
        for i in range(3):
            a = i*2*pi/3
            u,v=x+cos(a)*10,114+sin(a)*10
            p.disc(u+1,v+1,3,'#3c615e')
            p.disc(u,v,2,LIGHT)
    p.shape([(30,35),(56,35),(16,109),(16,62)],'#d5e3d8')
    p.shape([(158,35),(164,35),(78,197),(72,197)],'#cfded3')
    for y in (51,153):
        p.polished(173,y,11,30)
        p.box(174,y+4,9,2,INK)
        p.box(174,y+24,9,2,INK)
    p.box(186,35,196,137,'#8e8874',2)
    p.box(186,34,195,136,'#fff6de',2)
    p.stripes(186,35,195,3.5)
    p.line([(188,167),(380,167)],'#aa9372')
    # A shortened pencil in the moulded channel.
    p.slot(189,174,190,22,5)
    p.shape([(197,185),(221,179),(369,179),(369,192),(220,192)],BLACK)
    p.shape([(195,184),(219,178),(222,191)],'#e8be8a')
    p.shape([(195,184),(202,182),(203,186)],'#888480')
    p.box(219,178,127,13,'#953915')
    p.box(219,179,127,4,'#ffb435')
    p.box(219,183,127,5,'#e76b20')
    p.box(227,180,63,1,'#ffdd85')
    p.box(352,178,15,13,'#a14e3b',2)
    p.box(353,179,13,4,'#ea9579',1)
    p.polished(342,177.5,14,14)
    return p.grain(2.5)[...,:3]


def slip():
    p = Part(44,26)
    p.box(1,1,40,22,'#ae8e63',1)
    p.box(1,1,40,21,'#fff9e4',1)
    p.box(2,1,38,1,LIGHT)
    p.box(7,2,1,19,'#d7bf9d')
    p.box(8,2,1,19,LIGHT)
    p.shape([(34,22),(41,15),(41,22)],'#b59769')
    p.shape([(34,21),(40,15),(34,15)],'#ffdb93')
    p.cast(1,1,.8,.55)
    art = p.grain(0)
    art[:,11:32]=art[:,17:18]
    art[5:15]=art[8:9]
    return art


def rack(g, side, room):
    for i,c in enumerate([(214,68,29),(232,158,42),(35,92,87)]):
        side[9+5*i:13+5*i] = np.array(c)/255
        room[36+7*i:42+7*i] = np.array(c)/255
    side[32:52,65:192] *= .85
    side[32:33,65:192] *= .5
    side[52:53,65:192] *= 1.25
    for x in range(8,256,8):
        side[32:52,x:x+2] *= .78
    g.texture('BOX_SIDE', side.clip(0,1), fmt='etc1', mips=True)
    g.sprite('ROOM', room, fmt='etc1')
    g.sprite('EMPTY', folded(), fmt='etc1a4')
    # Folded tabs lock the card in the fluted front of the rack.
    trim = Part(32,24)
    trim.box(4,4,25,17,'#907852',1)
    trim.box(3,3,25,17,'#fff9e6',1)
    for x in (2,26):
        trim.box(x,5,3,14,'#82694c',1)
        trim.box(x,5,2,12,'#d4b988',1)
        trim.box(x,5,1,11,LIGHT)
    trim.cast(1,1.5,1,.55)
    holder=trim.grain(0)
    holder[:,7:25]=holder[:,15:16]
    holder[7:17]=holder[12:13]
    g.nine('HOLDER',holder,(7,7,7,7),fmt='rgba8')
    g.sprite('METERS', instrument(), fmt='etc1')
    for name,w,h in [('LEVEL',8,15),('BAND',10,6)]:
        lamp=Part(w,h)
        lamp.box(0,0,w,h,'#839095',1)
        lamp.box(.5,.5,w-1,h-2,'#f0f6fb',1)
        lamp.box(1,1,w-2,1,'white')
        g.sprite(name,lamp.grain(1),fmt='rgba4')
    g.sprite('INDEX', index(), fmt='etc1')
    g.nine('SLIP', slip(), (11,5,12,11), fmt='rgba8')
