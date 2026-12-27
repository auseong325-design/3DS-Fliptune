# SPDX-License-Identifier: MIT
"""Prism Air. Cut at four times actual size, light from upper left."""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot, even
from signs import Big, starter, tint

K = 4
RIM = (3, 3, 4, 5)
rng = np.random.default_rng(314)
WHITE, INK, VIOLET = 'ffffff', '31245c', '563fc4'


class Cut:
    def __init__(self, w, h, base=None):
        self.im = Image.new('RGBA', (w*K, h*K), '#' + base if base else None)
        self.size = (w, h)

    def mark(self, pts, c, a, width=0, blur=0, oval=False):
        points = [(round(x*K), round(y*K)) for x, y in pts]
        surface = self.im if a == 255 and not blur else Image.new('RGBA', self.im.size)
        d = ImageDraw.Draw(surface)
        color = '#' + c + '%02x' % a
        if oval:
            d.ellipse(points, color)
        elif width:
            d.line(points, fill=color, width=max(1, round(width*K)), joint='curve')
        else:
            d.polygon(points, color)
        if surface is not self.im:
            self.im.alpha_composite(surface.filter(ImageFilter.GaussianBlur(blur*K)) if blur else surface)

    def poly(self, c, pts, a=255, blur=0):
        self.mark(pts, c, a, blur=blur)

    def line(self, c, pts, width=1, a=255):
        self.mark(pts, c, a, width)

    def dot(self, x, y, r, c, a=255, blur=0):
        self.mark([(x-r, y-r), (x+r, y+r)], c, a, blur=blur, oval=True)

    def rect(self, x, y, w, h, c, a=255):
        self.poly(c, [(x,y), (x+w,y), (x+w,y+h), (x,y+h)], a)

    def layer(self, c, pts, a=255, height=1):
        self.poly('252054', [(x+height*.7, y+height*1.4) for x,y in pts], 80, .85*height)
        self.poly(c, pts, a)
        self.line(WHITE, pts+[pts[0]], .55, 170)

    def finish(self, grain=0):
        out = np.array(self.im.resize(self.size, Image.Resampling.LANCZOS), dtype=float)/255
        if grain:
            out[:, :, :3] += rng.normal(0, grain/255, (*out.shape[:2], 1))
        return np.clip(out, 0, 1)


def facets(p, x, y, scale, pieces):
    for c, pts in pieces:
        p.poly(c, [(x+i*scale, y+j*scale) for i,j in pts])


def pin(p, x, y):
    p.dot(x+1, y+1.7, 3, INK, 115, 1)
    for dx, dy, r, c in [(0,0,3,'784126'),(0,-.6,2.8,'ed9044'),(-.5,-1,2,'ffd578'),(-1,-1.6,.9,WHITE)]:
        p.dot(x+dx,y+dy,r,c)


def films(p, wide=1.0):
    # Transparent gels on top of one another. Every join belongs to a real edge.
    for c, pts, a in [
        ('ffb831',[(-30,28),(174,-35),(-10,207)],151),
        ('ff557d',[(-40,12),(268,68),(35,271)],160),
        ('4054e6',[(-30,183),(233,17),(348,261),(0,250)],146),
        ('00e2db',[(90,257),(340,16),(345,285)],165),
        ('72e0ff',[(254,282),(119,8),(341,92),(349,270)],120),
        ('feffff',[(-8,202),(186,54),(70,243)],79),
        ('ffffff',[(0,86),(320,191),(320,242),(0,220)],55)]:
        pts = [(x*wide, y) for x, y in pts]
        p.poly(c, pts, a)
        p.line(WHITE, pts+[pts[0]], .8, 159)


def ground(g):
    for name in ['G_PLAY','G_LIST','G_KEYS']:
        p = Cut(320,240,'fffcf5')
        films(p)
        if name == 'G_PLAY':
            p.layer('fffefe',[(8,32),(305,32),(312,39),(312,74),(15,74),(8,67)],234,2)
            # Cut marks and a scored fold along the edge of the table.
            for x in range(0,320,5):
                h = 6 if x % 50 == 0 else 4 if x % 10 == 0 else 2
                p.line('37316b',[(x,240),(x,240-h)], .8, 164)
            for x,y in [(11,84),(307,184)]:
                pin(p,x,y)
            for x,y in [(83,169),(102,94),(237,97),(220,181),(287,89),(29,179)]:
                p.dot(x,y,5+(x%11),WHITE,56)
        elif name == 'G_LIST':
            p.layer('fffefb',[(6,27),(305,27),(314,36),(314,201),(7,201)],233,2)
            p.poly('51deee',[(6,28),(76,28),(6,39)],116)
            p.poly('ff7991',[(313,188),(313,201),(257,201)],132)
        p.rect(0,0,320,27,'444091',103)
        g.sprite(name,p.finish(2.2),fmt='etc1')


def disk(r, down, main):
    p = Cut(2*r+16,2*r+16)
    x = r+8
    y = x+int(down)
    p.dot(x+1,y+(1 if down else 4),r,INK,115,1 if down else 2.1)
    p.dot(x,y+2,r+1,'39338c',180)
    p.dot(x,y+1,r+1,'bcd7ff',218)
    p.dot(x,y,r+1,WHITE,238)
    p.dot(x,y,r,'5746b1' if down else 'a3b2df',224)
    p.dot(x,y,r-1,WHITE)
    # Thin tissue laminations are visible through the polished edge.
    mask = Cut(*p.size)
    mask.dot(x,y,r-3 if main else r-2,'533abc' if main else 'edf5ff')
    top = Cut(*p.size)
    top.poly('9c87ff' if main else 'ffffff',[(0,0),(2*x,0),(2*x,x*.6),(0,x*1.42)],147)
    top.poly('ff5a92' if main else 'ffb4d7',[(0,0),(1.66*x,0),(0,x*1.5)],94)
    top.poly('218ceb' if main else '74ddfa',[(2*x,x*.4),(.55*x,2*x),(2*x,2*x)],116)
    top.poly('eafaff',[(0,x*.85),(2*x,1.4*x),(0,1.3*x)],26)
    alpha = mask.im.getchannel('A')
    mask.im.alpha_composite(top.im)
    mask.im.putalpha(alpha)
    p.im.alpha_composite(mask.im)
    if down:
        p.dot(x,y,r+1,'372879',92)
        p.line('41338d',[(x+(r-1)*math.cos(i/40), y+(r-1)*math.sin(i/40)) for i in range(124,211)],1.9)
        p.line('ffffff',[(x+r*math.cos(i/40), y+r*math.sin(i/40)) for i in range(16,83)],1.5,219)
    else:
        p.im.putalpha(p.im.getchannel('A').point(lambda t: int(t*.95)))
        p.line(WHITE,[(x+(r-.7)*math.cos(i/40), y+(r-.7)*math.sin(i/40)) for i in range(127,185)],1.3)
    return p.finish(1.3)


def fold(name):
    p = Cut(43,34)
    c = dict(DARK='533db6',KEY='fafcff',KEY_DOWN='b9bef7',SLOT='d2d9ec',PLATE='fffefb',
             LEAF='fffefa',TURN='c6f2ff',FLAG='f4faff',MARK='ece5ff')[name]
    x,y,w,h = 3,3,36,26
    pressed = name in ('KEY_DOWN','SLOT')
    y += int(pressed)
    cut = 4 if name in ('KEY','KEY_DOWN','DARK') else 1
    pts = [(x,y),(x+w-cut,y),(x+w,y+cut),(x+w,y+h),(x+cut,y+h),(x,y+h-cut)]
    p.poly('24224f',[(i+1,j+2) for i,j in pts],96 if not pressed else 54,1)
    p.poly('847db7',[(i,j+1) for i,j in pts])
    p.poly(c,pts)
    p.line('a9b5dd' if pressed else WHITE,pts[:3],.9)
    if name in ('LEAF','TURN','MARK','FLAG'):
        p.poly('c2cce6',[(4,y+h-3),(38,y+h-3),(38,y+h),(4,y+h)],113)
        if name == 'TURN':
            p.poly('5e48bf',[(3,y),(11,y),(3,y+7)])
            p.poly('ff7190',[(4,y),(11,y+1),(5,y+6)])
            p.poly('ef546e',[(39,y+h-12),(39,y+h),(25,y+h)])
            p.poly('fff5f7',[(26,y+h),(39,y+h-12),(28,y+h-10)])
        if name in ('FLAG','MARK'):
            p.poly('ff857f' if name=='MARK' else '54d2db',[(39,y),(39,y+9),(30,y)])
            p.poly('7366ca',[(39,y+h),(39,y+h-9),(30,y+h)])
    elif name == 'PLATE':
        p.poly('60e2ec',[(3,3),(10,3),(3,10)])
        p.poly('ff8194',[(39,29),(32,29),(39,22)])
    elif name != 'SLOT':
        p.poly('9775e9',[(x,y+h-6),(x+6,y+h),(x,y+h)],165)
        p.line('8c88c2',[(x+w-cut,y),(x+w,y+cut),(x+w,y+h)],.8)
    return even(p.finish(),RIM,12 if name in ('TURN','MARK','FLAG') else 8)


def keys(g):
    for n in ('KEY','KEY_DOWN','PLATE','DARK','SLOT','LEAF','TURN','FLAG','MARK'):
        g.nine(n,*fold(n),fmt='rgba8',page='paper')
    for n,r in [('BIG',45),('SIDE',32),('ROUND',11)]:
        for down in (False,True):
            g.sprite(n+('_DOWN' if down else ''),disk(r,down,n=='BIG'),fmt='rgba4')
    for n,c,y in [('TAB','edf1ff',4),('TAB_DOWN','b8b1ef',5),('TAB_ON',VIOLET,1)]:
        p = Cut(64,28)
        p.layer(c,[(1,y+5),(6,y),(63,y),(63,26),(1,26)],245)
        if n=='TAB_ON':
            p.poly('ec668b',[(1,26),(10,26),(1,17)])
            p.poly('7ee9ff',[(63,y),(53,y),(63,y+10)])
        g.sprite(n,p.finish(),fmt='rgba8',page='paper')
    g.sprite('BLANK',np.ones((4,4,4)),fmt='rgba8',page='paper')
    p=Cut(18,18)
    p.dot(9,10,7,INK,120,1)
    p.dot(9,9,6.6,VIOLET)
    p.dot(9,9,4.9,WHITE)
    g.sprite('KNOB',p.finish(),fmt='rgba8',page='paper')
    p=Cut(26,18)
    p.layer(VIOLET,[(2,8),(8,2),(24,2),(24,9),(17,15),(2,15)])
    p.poly('aa92ff',[(3,8),(8,2),(23,2)])
    p.line(WHITE,[(4,8),(22,8)],1.3)
    g.sprite('FADER',p.finish(),fmt='rgba8',page='paper')
    tip=Cut(10,9)
    tip.poly('a3accf',[(1,8),(9,2),(9,8)])
    tip.poly('ffffff',[(1,7),(8,1),(7,6)])
    g.sprite('HEM',tip.finish(),fmt='rgba8',page='paper')
    icons=starter()
    icons['S_PLAY']=Big(34,38).poly([(4,2),(32,19),(4,36)]).poly([(4,2),(32,19),(4,14)],193).done()
    icons['S_PAUSE']=Big(34,38).poly([(5,7),(8,4),(14,4),(14,32),(5,32)]).poly([(20,4),(29,4),(29,29),(26,32),(20,32)]).done()
    on=Big(36,28).poly([(2,2),(16,14),(2,26)]).poly([(15,2),(29,14),(15,26)]).box(29,2,33,26).done()
    icons.update(S_NEXT=on,S_PREV=on[:,::-1])
    icons['PLAYS']=Big(16,14).poly([(1,3),(15,7),(6,8),(3,10)]).poly([(5,9),(15,7),(9,13)]).done()
    icons['LEFT']=Big(12,12).box(2,1,4,11).box(4,9,10,11).done()
    icons['RIGHT']=Big(12,12).box(2,1,4,11).box(3,1,9,3).box(3,5,9,7).box(8,2,10,6).poly([(5,6),(7,6),(11,11),(8,11)]).done()
    icons['DOT']=Big(10,12).oval(0,6,6,11).box(4,1,6,9).poly([(5,1),(10,0),(10,3),(5,4)]).done()
    for name,mask in icons.items():
        # The two 36x28 arrows share a small page. Keep the solid texel,
        # queue folds, grip and play mark together even after adding the hem.
        page='arrows' if name in ('S_NEXT','S_PREV') else 'paper'
        g.sprite(name,tint(mask,(255,255,255)),fmt='rgba8',page=page)


def draw():
    g=pack.Group('prism')
    ground(g)
    keys(g)
    window(g)
    g.save()


def dart(p, x, y, k):
    # A folded glider seen from one side, tail folded down.
    facets(p,x,y,k,[
        ('6a6ac6',[(0,13),(47,9),(9,23)]),
        ('b3c9ff',[(9,23),(13,13),(47,9)]),
        ('5457b3',[(11,15),(17,20),(47,9)]),
        ('faffff',[(1,4),(47,9),(13,14)]),
        ('e2f5ff',[(1,4),(47,9),(5,8)]),
        ('ffffff',[(11,15),(47,9),(19,27)]),
        ('badfed',[(19,27),(19,24),(47,9)]),
        ('ff6076',[(4,5),(6,5),(11,12),(9,11)]),
        ('f56888',[(15,15),(18,14),(23,24),(21,26)])])


def sky(p):
    p.rect(0,0,416,240,'9de8fc')
    p.poly('69b9ff',[(0,0),(416,0),(416,50),(0,148)],120)
    p.poly('ffe3ae',[(0,0),(285,0),(0,259)],173)
    for x,y,k in [(303,80,1.1),(145,114,.8),(-32,63,.8),(369,42,.53),(238,146,.7)]:
        for dx,r in [(0,14),(16,22),(44,34),(75,19),(100,9)]:
            p.dot(x+dx*k,y-r*.37*k,r*k,WHITE,202)
        p.rect(x-8*k,y,118*k,15*k,WHITE,214)
    p.poly('fffbf1',[(0,135),(416,82),(416,240),(0,240)],145)
    for x in [0,180,403]:
        for dx,w,c in [(0,16,'8cb6d5'),(1,14,'fffdf1'),(4,10,'ddedf3'),(6,4,WHITE),(12,2,'acbed4')]:
            p.rect(x+dx,0,w,200,c)
    # Offcuts taped inside the window.
    for c,pts,a in [('ff7999',[(-5,2),(152,0),(-5,225)],148),('ffb552',[(0,78),(175,180),(0,216)],142),
                    ('836edc',[(0,163),(139,107),(295,222),(0,250)],143),
                    ('3ce6cf',[(255,197),(416,13),(416,211)],100),
                    ('ff88bd',[(368,0),(416,103),(416,0)],112)]:
        p.poly(c,pts,a)
        p.line(WHITE,pts+[pts[0]],.8,197)
    for y,h,c in [(185,6,'a8b6d3'),(186,4,'fafffe'),(190,6,'b7c4da'),(196,44,'fff6e1'),(233,2,WHITE),(235,5,'d8c3ae')]:
        p.rect(0,y,416,h,c)
    for i,c in enumerate(['ff5870','ffa13d','ffe953','60ecaa','44c8ef','735ae7']):
        p.poly(c,[(86,211+i*1.3),(314,163+i*14),(314,177+i*14),(86,212.4+i*1.3)],160)
    p.poly(WHITE,[(0,181),(90,210),(90,219),(0,197)],245)
    # The little triangular glass block has a silver bevel on all three faces.
    p=Cut(154,240)
    p.poly('665b8d',[(37,225),(97,203),(142,214),(90,231)],106,3)
    for c,pts,a in [('74accf',[(38,226),(65,178),(95,226)],140),
                    ('517fc9',[(65,178),(99,166),(127,213),(95,226)],107),
                    ('cdf6ff',[(38,226),(71,214),(127,213),(95,226)],210),
                    ('ffffff',[(59,193),(65,178),(99,166),(95,174)],157),
                    ('6a73be',[(43,224),(63,191),(52,223)],103),
                    ('fffefe',[(68,181),(76,191),(115,196),(119,201)],105)]:
        p.poly(c,pts,a)
        p.line(WHITE,pts+[pts[0]],.9,238)
    p.line('89a6c7',[(38,226),(95,226),(127,213)],1.2)
    p.line('83a3c8',[(65,178),(99,166),(127,213)],.9)
    return p.finish(1.4)[158:,:]


def boat(p, x, y, k):
    facets(p, x, y, k, [
        ('416aca',[(1,17),(43,12),(85,17),(42,34)]),
        ('ffffc1',[(16,24),(42,1),(70,25)]),
        ('ffb544',[(42,1),(70,25),(41,30)]),
        ('24b5d4',[(1,17),(42,30),(85,17),(67,46),(20,46)]),
        ('1488c1',[(1,17),(42,30),(20,46)]),
        ('4463bf',[(42,30),(85,17),(67,46)]),
        ('75f2e8',[(20,46),(42,30),(66,46)])])
    p.line(WHITE,[(x+k*i,y+k*j) for i,j in [(1,17),(42,30),(85,17)]],1)


def mobile(g):
    p=Cut(132,64)
    facets(p,0,0,1,[
        ('eb4163',[(3,16),(20,5),(50,45),(41,48),(19,14)]),
        ('b63564',[(3,16),(20,5),(19,14)]),
        ('ff9867',[(20,5),(20,13),(47,46)]),
        ('bd2861',[(41,48),(66,24),(82,44),(67,59)]),
        ('f95363',[(67,59),(78,37),(129,6)]),
        ('ff9b6b',[(78,37),(129,6),(67,50)]),
        ('ff8b58',[(41,48),(66,24),(59,52)]),
        ('ffcf77',[(66,24),(59,52),(77,39)])])
    p.line('fffcc9',[(19,6),(41,47),(66,24),(78,38),(128,7)],.8,190)
    g.sprite('CRANE',p.finish(3))
    p=Cut(78,66)
    facets(p,0,0,1,[
        ('e13160',[(3,63),(26,31),(75,2),(31,61)]),
        ('ff3b8e',[(3,63),(75,2),(26,31)]),
        ('ffb079',[(3,63),(75,2),(20,55)]),
        ('ff4860',[(20,55),(75,2),(31,61)]),
        ('c23163',[(27,51),(75,2),(31,61)])])
    p.line('fffbb5',[(3,63),(75,2)],.8,218)
    g.sprite('WING',p.finish(3))
    p=Cut(86,50)
    boat(p,0,0,1)
    g.sprite('BOAT',p.finish(2))
    p=Cut(50,50)
    pts=[(25+r*math.cos(i*math.pi/5-1.4),25+r*math.sin(i*math.pi/5-1.4)) for i,r in enumerate([23,11]*5)]
    for i,v in enumerate(pts):
        p.poly(['ffaf28','ffef73','f99131','ffdb4e'][i%4],[v,pts[i-1],(25,25)])
    p.line(WHITE,pts+[pts[0]],.6,203)
    g.sprite('SUN',p.finish(3))
    p=Cut(54,34)
    p.poly('4a439e',[(2,5),(53,11),(22,32),(9,24)],215,1.1)
    dart(p,3,2,1)
    g.sprite('GLIDER',p.finish(1))
    p=Cut(10,12)
    pin(p,5,5)
    g.sprite('BEAD',p.finish())


def window(g):
    p=Cut(416,240)
    g.sprite('GLASS',sky(p))
    g.sprite('WALL',p.finish(2.6),fmt='etc1')
    p=Cut(416,240,'fffefa')
    films(p, 1.25)
    p.rect(0,119,416,121,'fff8e8',210)
    p.rect(0,115,416,4,'fffdef')
    p.rect(0,119,416,2,'929dcc')
    g.sprite('ROOM',p.finish(2.6),fmt='etc1')
    p=Cut(256,128,'fffdf7')
    for x,y,w,h,c in [(0,0,256,5,'c1dce7'),(0,4,256,1,'8679ba'),(0,53,256,10,'ffedef'),(0,56,256,3,WHITE),
                     (0,64,256,64,'8dcfe1')]:
        p.rect(x,y,w,h,c)
    for x in range(-60,256,61):
        p.poly('ff8b88',[(x,64),(x+48,64),(x+19,112)],199)
        p.poly('9d7ded',[(x+20,64),(x+61,64),(x+60,124)],181)
    for side in (0,256):
        d=1 if side==0 else -1
        p.poly('7ad4ec',[(side,0),(side+66*d,0),(side,53)])
        p.poly('7664cb',[(side+18*d,0),(side+64*d,0),(side+27*d,35)],175)
        p.line(WHITE,[(side,52),(side+66*d,0)],2)
    for i,c in enumerate(['ff5974','ffab42','31d4cd','716ad5']):
        x=56+32*i
        p.poly(c,[(x,0),(x+32,0),(x+45,23),(x+16,46)])
        p.poly(WHITE,[(x,0),(x+32,0),(x+16,46)],121)
    p.line('bbbedf',[(0,49),(256,49)],2)
    g.texture('BOX_SIDE',p.finish(4),fmt='etc1',mips=True)
    v,tri=crate_mesh(gloss=.016)
    # Light bounces back from the white card lining.
    v[:,8:11]=.5+.5*v[:,8:11]
    g.mesh('BOX',v,tri)
    g.sprite('SPOT',tint(spot(),(48,34,95)))
    mobile(g)
    p=Cut(128,128,'ffc2cf')
    p.dot(33,28,15,'fff3b0')
    p.poly('65ecf5',[(0,112),(128,41),(128,128),(0,128)])
    p.poly('685ede',[(0,0),(78,103),(128,0),(0,128)],142)
    p.poly('4363bd',[(9,76),(112,17),(75,110),(44,90)],161,2)
    # The printed cover carries the paper boat of the mobile, on two folds of water.
    boat(p,15,34,1.15)
    p.poly('2f9fd0',[(0,92),(34,84),(70,92),(104,84),(128,90),(128,128),(0,128)],215)
    p.line(WHITE,[(0,92),(34,84),(70,92),(104,84),(128,90)],1.2,220)
    p.poly('5a50c4',[(0,110),(28,103),(62,111),(96,103),(128,110),(128,128),(0,128)],190)
    p.line(WHITE,[(0,110),(28,103),(62,111),(96,103),(128,110)],1,170)
    g.sprite('SLEEVE',p.finish(2.1),fmt='rgb565')
    p=Cut(150,86)
    p.layer('c1edfa',[(3,39),(90,3),(146,45),(59,79)],230,2)
    p.layer('fffef6',[(11,30),(88,10),(138,57),(51,73)],242,2)
    for a,b in [((11,30),(138,57)),((88,10),(51,73)),((44,21),(72,44)),((100,19),(72,44))]:
        p.line('8480ab',[a,b],1,147)
    p.poly('f8ca7c',[(11,30),(51,73),(72,44)])
    pin(p,109,43)
    g.sprite('EMPTY',p.finish(2.7))
    paper(g)


def paper(g):
    p=Cut(176,172)
    p.layer('61cdda',[(8,16),(137,2),(166,133),(23,164)],207,4)
    p.layer('fffdf6',[(12,9),(82,11),(156,9),(157,81),(155,154),(85,156),(10,155)],255,3)
    p.line('bcb4aa',[(82,11),(85,156)],1,130)
    p.poly('fca4a0',[(12,9),(23,10),(12,22)])
    p.poly('e4dbcb',[(155,154),(139,154),(155,138)])
    g.sprite('PRINT',p.finish(3),fmt='etc1a4')
    p=Cut(18,30)
    p.layer('a25946',[(3,2),(12,2),(14,24),(5,24)],255,1.3)
    p.poly('ffca85',[(3,2),(10,2),(12,23),(5,23)])
    p.line('ffe791',[(4,2),(6,22)],1)
    p.line('815448',[(5,19),(11,19)],1)
    for y in [10,12,14]:
        p.line('674356',[(3,y),(13,y-1)],1.6)
        p.line('d9dfdf',[(3,y-.6),(13,y-1.6)],.8)
    g.sprite('PEG',p.finish(3))
    p=Cut(242,104)
    p.layer('afa1d0',[(3,91),(16,5),(233,7),(229,93)],255,2)
    p.layer('fffdf6',[(16,5),(229,5),(236,96),(11,96)],255,2)
    p.poly('9bddee',[(16,5),(83,5),(16,12)])
    p.poly('ff8088',[(236,96),(205,96),(235,79)])
    p.poly('8155bf',[(236,96),(215,96),(234,89)],166)
    p.line('a39ab5',[(16,6),(11,95),(236,95)],.9,160)
    g.sprite('TENT',p.finish(2.4),fmt='etc1a4')
    p=Cut(416,24,'46368c')
    for x,c in [(42,'6853bc'),(245,'8276ee'),(128,'72e9f1'),(89,'fa7ba5')]:
        p.poly(c,[(x-40,24),(x,0),(x+90,0),(x+57,24)],70)
    p.rect(0,22,416,2,'362b67',160)
    g.sprite('LINTEL',p.finish(1.5),fmt='etc1')


if __name__ == '__main__':
    draw()
