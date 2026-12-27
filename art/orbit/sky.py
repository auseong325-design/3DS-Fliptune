# SPDX-License-Identifier: MIT
"""A tabletop orrery. The equator has a front and a back so arms can pass behind the record."""
from math import pi, cos, sin
import numpy as np
from PIL import Image, ImageFilter
from glass import Plate, N, RED, coords, film, screw, chrome


def orbit(a, k=1):
    return k*(112*cos(a)+12*sin(a)), k*(35*sin(a)-36*cos(a))


def arc(d, x, y, front, k, c, width, dy=0):
    pts = [orbit((i/140+int(not front))*pi, k) for i in range(141)]
    d.line([(x+u, y+v+dy) for u, v in pts], c, width)


def ring(d, x, y, front):
    for k, col, w, dy in [(1, '#110609', 6, 1.3), (1, '#8b071c', 4, 1),
                          (1, '#ee1c3e', 3, 0), (1, '#ffac87', .9, -1), (.94, '#b76a57', .9, 0),
                          (1.055, '#9c3548', .8, 0)]:
        arc(d, x, y, front, k, col, w, dy)
    for i in range(60):
        a = (i/60+int(not front))*pi
        d.line([(x+u, y+v) for u,v in [orbit(a, 1.035), orbit(a, 1.075 if i%5 else 1.11)]],
               '#edb898' if i%5 == 0 else '#aa4855', .75)


def vinyl():
    x, y = coords(128, 128)
    x, y = x-64, y-64
    r, a = np.hypot(x,y), np.arctan2(y,x)
    light = np.abs(np.cos(a+2.22))
    fine = np.sin(r*4.2) + np.cos(r*2.4)
    f = 8 + light**12*36 + light**100*34 + 6*light + fine*6
    f = np.where(np.mod(r-23, 10) < 1, f*.46, f)
    rgb = f[..., None]*[1.04, .91, 1.04]
    shine = chrome(a)
    lit = np.clip((-y-.16*x)/60, 0, 1)
    rgb += lit[..., None]**2*[147, 6, 29]
    for high, low, tone, mix in [(63, 61, [90,0,10], [.8,.27,.18]), (61,59, [12,5,9], [.4,.26,.24]),
                                 (59,57,[110,1,15],[.7,.2,.17]), (56,55,[10,5,10],[.5,.25,.28]),
                                 (24,23,[85,12,23],[.46,.23,.21])]:
        mask = (r<=high)&(r>low)
        rgb[mask] = (shine[...,None]*mix+tone)[mask]
    return film(rgb, r<=63)


def label():
    d = Plate(46, 46)
    for r,c in [(22,'#740a21'), (21,'#fc2346'), (18,'#bf0825'), (17,'#eb1733'), (10,'#640d20')]:
        d.oval(23,23,r,r,c)
    for i in range(9):
        a = i*.13-2
        d.line([(23+cos(a)*k, 23+sin(a)*k) for k in [12,16]], '#ffc899', 1.1)
    d.oval(15,34,2,2,'#2c0b13')
    return d.finish()


def sphere(r, ruby):
    c = r+2
    x, y = coords(c*2, c*2)
    u, v = (x-c)/r, (y-c)/r
    rho = np.hypot(u,v)
    z = np.sqrt(np.clip(1-rho**2,0,1))
    light = np.maximum(0, -.48*u-.57*v+.64*z)
    rgb = np.array([78,0,13] if ruby else [71,37,21]) + light[...,None]*(
        [194,36,47] if ruby else [190,167,130])
    rgb += np.maximum(0,(rho-.81)*4)[...,None]*[150,83,76]
    rgb += np.exp(-((u+.31)**2+(v+.45)**2)*24)[...,None]*[176,228,203]
    return film(rgb, rho<1).resize((c*2,c*2),Image.Resampling.LANCZOS)


def sky(d, w, h, seed=17):
    x, y = coords(w,h)
    rng = np.random.default_rng(seed)
    light = np.exp(-((x-w*.2)**2 + (y-h*.28)**2)/(w*h*.20))
    d.paste(film([11,7,16]+light[...,None]*[51,25,27]+rng.normal(0,2,x.shape)[...,None]),0,0)
    for _ in range(w*h//420):
        px, py = rng.uniform(0,w), rng.uniform(0,h)
        r = rng.uniform(.26,.9)
        d.oval(px, py, r, r, '#c69d92' if r>.78 else '#845762')


def star(d, x, y, r):
    d.poly([(x-r*.65,y), (x-r*.13,y-r*.18), (x,y-r), (x+r*.13,y-r*.18),
            (x+r*.65,y), (x+r*.13,y+r*.18), (x,y+r), (x-r*.13,y+r*.18)], '#ffdeb5')


def sleeve():
    d = Plate(128,128)
    sky(d,128,128)
    p = Plate(260,158)
    ring(p,130,79,False)
    p.paste(vinyl(),66,15)
    p.paste(label().resize((46*N,46*N)),107,56)
    p.oval(130,79,6,6,'#160916')
    ring(p,130,79,True)
    d.paste(p.im.resize((124*N,76*N),Image.Resampling.LANCZOS),2,26)
    star(d,26,24,8)
    star(d,99,102,4)
    d.oval(113,31,4,4,RED)
    return d.finish().convert('RGB')


def easel(d,x,y,w):
    d.shade((x+3,y+5,x+w+4,y+w+6),4)
    for j,c in enumerate(['#050308','#9a8983','#45343c','#161219','#221f28',
                          '#090509','#b06e5f','#ffcb96','#25181e','#0d0a10']):
        d.box(x+j,y+j,w-2*j,w-2*j,c,max(0,4-j))
    for xx in (x+5,x+w-5):
        for yy in (y+5,y+w-5):
            screw(d,xx,yy)
        d.box(xx-2,y+w*.34,4,w*.26,'#09070a')
        d.box(xx-1,y+w*.34,2,w*.26,'#aa263e')
        d.box(xx-1,y+w*.34,1,w*.12,'#ff997a')
    # Bent leaf springs inside the gate, hidden behind an inserted transparency.
    for sign in (-1,1):
        u = x+w/2 + sign*(w/2-15)
        path = [(u,y+w*.29), (u-sign*5,y+w*.4), (u-sign*5,y+w*.6), (u,y+w*.71)]
        d.line(path,'#4d4043',4)
        d.line(path,'#bd9583',1)
        screw(d,u,y+w*.29)
        screw(d,u,y+w*.71,2.24)
    d.box(x+w*.34,y+w-21,w*.32,6,'#4f1823',1)
    d.box(x+w*.34,y+w-21,w*.32,1,'#f75555')
    # folded guides visible when the slide has been taken out
    for k in [0,1]:
        d.box(x+12,y+12+(w-27)*k,w-24,3,'#372a35')
        d.box(x+12,y+12+(w-27)*k,w-24,1,'#71606a')


def room():
    d = Plate(416,240)
    sky(d,416,240)
    for a in range(-2,6):
        d.line([(0,102+a*18),(416,0+a*18)],'#41232d',.4)
    for r in range(95,360,38):
        d.line([(132+r*cos(a*.01),98+r*sin(a*.01)) for a in range(-190,330)],'#50313c',.5)
    for x,y,r in [(40,47,5),(218,86,3),(69,61,2),(385,62,5),(243,37,2),(24,91,2.5)]:
        star(d,x,y,r)
    d.box(0,0,416,24,'#160e18')
    d.box(0,23,416,.75,'#7f474d')
    d.box(0,25,416,1,'#130911')
    d.box(0,128,416,112,'#151018')
    for y,col in enumerate(['#64434a','#25131c','#060409','#3e2d33','#1d1019','#7a1d30','#1a151c']):
        d.box(0,126+y,416,1,col)
    d.poly([(0,134),(217,134),(32,240),(0,240)],'#241d25')
    d.poly([(234,134),(250,134),(68,240),(52,240)],'#251b23')
    return d


def wall():
    d = room()
    # A broken reflection of the lower loop beyond the base.
    for a in np.arange(.23,3.13,.012):
        u,v=orbit(a)
        if v>1:
            d.oval(134+u,175-v*.42,1.4,.9,'#642038')
            d.oval(134+u,177-v*.42,1.4,.4,'#451827')
    # A shallow polished plinth with a reflected lip and cast feet.
    d.shade((30,157,244,174),6)
    for y,rx,ry,c in [(167,94,11,'#090609'), (166,92,10,'#833040'), (165,93,10,'#e05554'),
                      (164,94,10,'#09060c'),(161,93,11,'#1b131c'),(158,92,10,'#a06f62'),
                      (157,92,10,'#120d13'),(157,85,8,'#49323a'),(157,84,7,'#25141c')]:
        d.oval(134,y,rx,ry,c)
    for x in (100,158):
        d.box(x,89,11,71,'#140b0d',1)
        d.box(x+1,90,6,69,'#7d1e2a')
        d.box(x+2,90,2,69,'#d18e79')
    for i in range(120):
        a = pi*i/60
        u,v = cos(a),sin(a)
        d.line([(134+u*80,101+v*63),(134+u*(84 if i%5 else 87),101+v*(65 if i%5 else 67))],
               '#d39781' if i%5==0 else '#87535b',.85)
    ring(d,134,98,False)
    for x in [281,378]:
        d.box(x,109,15,62,'#060508',2)
        d.box(x+1,155,2,14,'#8a4e42')
    easel(d,259,30,148)
    # The front edge and the undercut of the engraved fascia.
    for y,c in enumerate(['#0b0709','#c49d8e','#5f3033','#d3243f','#70091a','#280a14','#060409']):
        d.box(0,178+y,416,1,c)
    d.box(0,185,416,55,'#22191f')
    d.poly([(0,185),(209,185),(138,240),(0,240)],'#2e222b')
    for x in [15,401]:
        for y in [193,232]:
            screw(d,x,y,x*.03+y)
    d.box(0,238,416,2,'#050407')
    for x in [30,34,42,61,69,72,81]:
        d.line([(x,179),(x+2,179)],'#ffeac0',.7)
    return d.finish()


def case():
    d = Plate(256,128,'#19151d')
    d.poly([(0,0),(149,0),(75,64),(0,64)],'#383039')
    d.poly([(157,0),(168,0),(94,64),(83,64)],'#4b3e45')
    for x in (50,188):
        d.box(x,3,18,49,'#050507')
        d.box(x+1,4,16,47,'#907268')
        d.box(x+3,4,12,47,'#45343a')
        d.box(x-2,16,22,22,'#170e13',2)
        d.box(x,17,18,17,'#ab7965',2)
        d.box(x+3,20,12,9,'#31151b')
        d.box(x+2,27,14,4,'#dfb197')
        for y in (9,46):
            screw(d,x+8,y)
    for y,c,h in [(1,'#b28f83',2),(5,'#9c152c',3),(51,'#e3615c',2),(54,'#130910',8),(56,'#844e48',2)]:
        d.box(0,y,256,h,c)
    d.box(0,64,256,64,'#ed2541')
    for x in range(0,256,8):
        d.line([(x,66),(x+2,122)],'#7e0c22',1)
    d.box(0,66,256,2,'#fe686f')
    return d.finish()


def meter():
    d = room()
    d.shade((23,50,404,221), 8)
    d.box(19,34,382,192,'#0a070c',9)
    d.box(20,35,380,188,'#69555d',8)
    d.box(21,36,378,186,'#211720',8)
    d.box(23,38,374,182,'#0e0a10',7)
    for x in [28,390]:
        for y in [42,215]:
            screw(d,x,y,x*.2)
    for r,c in [(92,'#886a64'),(91,'#170c12'),(89,'#bb2539'),(87,'#100b0f'),
                (84,'#38202b'),(82,'#190f16'),(71,'#2b1822'),(70,'#170f18'),
                (55,'#341b27'),(54,'#170e18')]:
        d.oval(116,129,r,r,c)
    for i in range(96):
        a = i*pi/48
        d.line([(116+cos(a)*k,129+sin(a)*k) for k in (85,80 if i%4 else 76)],
               '#dec4a0' if not i%4 else '#8b5558', .8)
    d.paste(vinyl().resize((74*N,74*N),Image.Resampling.LANCZOS),79,92)
    d.paste(label().resize((28*N,28*N),Image.Resampling.LANCZOS),102,115)
    d.oval(116,129,4,4,'#efbe96')
    for y in (87,171):
        d.box(218,y-36,163,72,'#4e3742',3)
        d.box(219,y-35,161,70,'#180e17',2)
        for x in range(228,378,12):
            d.line([(x,y-27),(x,y+23)],'#45202c',.6)
        for k in range(-2,3):
            d.box(224,y+k*10,150,.5,'#743a4c' if not k else '#45202a')
        d.box(239,y+25,133,3,'#060406')
        # The two channels use complementary earpieces.
        d.line([(222,y-18),(222,y-25),(226,y-29),(231,y-29),(235,y-25),(235,y-18)],'#be9e99',1)
        d.box(221 if y==87 else 232,y-24,4,7,RED)
    return d.finish()


def add(g):
    g.sprite('METER',meter(),fmt='etc1')
    g.sprite('ROOM',room().finish(),fmt='etc1')
    g.sprite('WALL',wall(),fmt='etc1')
    g.sprite('DISC',vinyl().resize((128,128), Image.Resampling.LANCZOS),fmt='rgba8')
    g.sprite('LABEL',label(),fmt='rgba8')
    p = Plate(248,104)
    ring(p,124,42,True)
    g.sprite('RING',p.finish(),fmt='rgba8')
    g.sprite('MOON_RED',sphere(9,True),fmt='rgba8')
    bead = Plate(10,10)
    bead.oval(5,5,4.6,4.6,'#ffefd1')
    g.sprite('BULB',bead.finish(),fmt='rgba8')
    g.sprite('LAMP',sphere(5,False),fmt='rgba8')
    g.sprite('SLEEVE',sleeve(),fmt='rgb565')
    p = Plate(112,84)
    easel(p,17,3,77)
    g.sprite('EMPTY',p.finish(),fmt='etc1a4')
    g.texture('BOX_SIDE',case(),fmt='etc1',mips=True)
