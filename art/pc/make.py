# SPDX-License-Identifier: GPL-3.0-only
"""The first netbook, the small router with its card tag, and the six consoles (pocket.py), a file for each."""
from pathlib import Path
import sys
from math import sin, cos
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
sys.path[:0] = [str(Path(__file__).resolve().parents[2]/d) for d in ('tools','tools/art')]
from brush import noise
import measure
import pack
import pocket

g = pack.Group('pc')
K = 4
rng = np.random.default_rng(580)
def start(w,h):
    global im, d
    im = Image.new('RGBA',(w*K,h*K))
    d = ImageDraw.Draw(im)
def box(x,y,w,h,c,r=0):
    d.rounded_rectangle([round(K*x),round(K*y),round(K*(x+w))-1,round(K*(y+h))-1],round(r*K),'#'+c)
def poly(p,c):
    d.polygon([(round(x*K),round(y*K)) for x,y in p],'#'+c)
def dot(x,y,r,c):
    d.ellipse([(x-r)*K,(y-r)*K,(x+r)*K,(y+r)*K],'#'+c)
def line(p,c,w=1):
    d.line([(round(x*K),round(y*K)) for x,y in p],'#'+c,round(w*K),joint='curve')
def screw(x,y,r):
    dot(x,y,r+0.4,'25232a')
    dot(x-.15,y-.3,r,'aca99d')
    line([(x-r*.6,y+.25),(x+r*.6,y-.65)],'424348',.65)
def finish(name,s=2,pic=None):
    # The tilted consoles already have their final size and single-pixel speaker holes.
    if pic is None:
        pic=im.resize((im.width//K,im.height//K),Image.Resampling.LANCZOS)
    w,h=pic.size
    a=np.array(pic)
    a[:,:,:3]=np.clip(a[:,:,:3]+noise(h,w,1.2,w)[:,:,None]*6+noise(h,w,10,h)[:,:,None]*3,0,255)
    out=Image.new('RGBA',pic.size,(12,25,24,0))
    if s:
        sh=pic.getchannel('A').filter(ImageFilter.GaussianBlur(s))
        out.paste((10,21,17,162),(2,3,w+2,h+3),sh)
    out.alpha_composite(Image.fromarray(a))
    g.sprite(name,out,fmt='rgba4')

start(280,236)
for y,c in [(7,'151923'),(5,'606475'),(3,'1a202a'),(2,'bec4c5'),(0,'353a46')]:
    box(15,6+y,246,155,c,8)
box(17,7,241,151,'414859',7)
line([(18,151),(18,12),(21,8),(250,8)],'9ea5ab',.9)
box(20,10,236,146,'232634',5)
box(24,16,228,133,'14151c',3)
box(25,17,226,131,'579cc7')
# A coastal afternoon, seen to either side of the old copy window.
for x in (44,168,207):
    for dx,dy,r in [(0,2,7),(8,0,9),(16,3,5)]:
        dot(x+dx,38+dy,r,'c2e3e0')
poly([(25,111),(83,76),(185,116),(251,73),(251,145),(25,145)],'649070')
poly([(25,118),(65,108),(128,130),(191,96),(251,99),(251,145),(25,145)],'9abd65')
box(25,139,226,9,'204575')
box(25,139,36,9,'4f8a4d')
for x in range(32,54,4):box(x,142,2,3,'dbead0')
for x in range(225,247,5):box(x,142,3,3,'92bfd5')
box(34,24,210,109,'284877',2)
box(35,25,208,107,'f4efda')
box(35,25,208,21,'2c5393')
line([(36,26),(241,26)],'6089ba')
for x in (222,231):
    box(x,30,8,8,'dae3e8' if x==222 else 'd16f4c',1)
    line([(x+2,35),(x+5,35 if x==222 else 32)],'3b537a' if x==222 else 'fff5e1')
line([(233,32),(236,35)],'fff5e1')
for x in (28,248):screw(x,12,1.1)
for x in (47,215):box(x,10,14,2,'11141c',1)
for r,c in [(3.1,'151621'),(2,'687d88'),(1,'122134')]:dot(138,12,r,c)
for x in (30,208):box(x,156,38,9,'181823',3);box(x,157,38,4,'767c80',2)
for dy,c in [(5,'171923'),(3,'545662'),(1,'b6bcb8'),(0,'747d87')]:
    poly([(16,163+dy),(260,163+dy),(270,216+dy),(267,221+dy),(9,221+dy),(6,216+dy)],c)
poly([(19,164),(257,164),(266,217),(10,217)],'c4c6c3')
for i in range(4):
    y=166+i*8.1
    x=(276-15*(15+i*.18))/2
    for j in range(15):
        w=15+(i*.18)
        box(x,y,w-.5,8,'292c32',1.3)
        box(x+.4,y,w-1.3,6.2,'52535a',1.3)
        box(x+1,y+.25,w-2,.7,'8c9197')
        if i==3 and j in range(4,10):
            box(x-2,y+1,w+1,5,'52535a')
        else:
            box(x+3,y+2,rng.integers(2,6),1,'dad8cc')
            if j%3==1:box(x+3,y+3.7,1,1,'dad8cc')
            if i:
                line([(x+3,y+4.5),(x+4+j%3,y+2),(x+5+(j+i)%2,y+4.5)],'d8d2bc',.65)
        x+=w
box(103,200,70,16,'77797d',3)
box(104,201,68,15,'acaeaf',2)
line([(104,212),(172,212)],'68686d')
line([(138,212),(138,216)],'68686d')
for j in range(13):
    line([(20+3*j,202),(19+3*j,212)],'898e8e',.6)
for i,c in enumerate(['4e807a','bc7342','486796']):box(218+i*12,203,10,10,c,1)
for i in range(3):
    x=219+i*12
    box(x,204,8,1,'d3d1af')
    box(x,210,5,1,'ceccb0')
    if i!=1:box(x+1,206,3,3,'a7ccd1')
    else:line([(x+1,208),(x+5,206)],'e5d3be',1)
for i in range(3):dot(176+i*5,220,1,'9fdfc8')
finish('LAPTOP',3)

start(28,32)
poly([(4,3),(17,3),(24,11),(24,27),(4,27)],'76695a')
poly([(4,2),(17,2),(23,10),(23,26),(4,26)],'fff7dc')
poly([(16,2),(16,11),(24,11)],'c7b9a0')
for y in (13,16,19,22):box(7,y,8 if y==22 else 12,.9,'7d959b')
finish('LEAF',1)


def router(k, x0, y0):
    """The small box between the two, `k` points for one of its own: 78 wide, seen from a little above, its lamps to the front"""
    p = lambda *q: [(x0+x*k, y0+y*k) for x,y in q]
    b = lambda x,y,w,h,c,r=0: box(x0+x*k,y0+y*k,w*k,h*k,c,r*k)
    for x,way in ((9,-1),(69,1)):
        top=x+way*4.5
        for grow,c in ((1,'15181f'),(0,'4d535e')):
            poly(p((x-2-grow,31),(top-1.5-grow,2-grow),(top+1.5+grow,2-grow),(x+2+grow,31)),c)
        poly(p((x-1.4,30),(top-1,2.6),(top-.1,2.6),(x-.2,30)),'8b93a0')
        b(x-3.6,25,7.2,6.6,'15181f',1.6);b(x-2.8,25.6,5.6,5,'363c47',1.2)
    b(0,40.5,78,13.5,'1b2126',4)
    for grow,c in ((1,'23292e'),(0,'d9d4c4')):
        poly(p((7-grow,29-grow),(71+grow,29-grow),(78+grow,43),(77+grow,52+grow),(1-grow,52+grow),(-grow,43)),c)
    poly(p((7.4,29.4),(70.6,29.4),(76.8,42.6),(1.2,42.6)),'f0ebdc')
    line(p((8,29.8),(70,29.8)),'fffdf2',.8*k)
    for i in range(5):
        y=32+i*1.7
        line(p((27-i*.5,y),(51+i*.5,y)),'b3ad9c',.7*k)
    line(p((1,43.2),(77,43.2)),'fffdf2',.7*k)
    b(.6,44,76.8,8.4,'ccc6b5',2.4)
    b(14,45.2,50,5.4,'2a313b',1.6)
    line(p((1.4,51.2),(76.6,51.2)),'8f8a7c',.8*k)
    for i in range(3):dot(x0+(27+i*12)*k,y0+47.9*k,1.15*k,'46606a')
    for x in (8,64):b(x,53,6,1.8,'15181f',.6)

def lamps(name, k, x0, y0, size):
    """One lamp that is lit; the others stand 12 of the same points further right"""
    start(*size)
    for r,c in ((2.3,'3e7d6c'),(1.5,'8fe8c6'),(.8,'effff5')):dot(x0+27*k,y0+47.9*k,r*k,c)
    g.layer(name,im.resize(size,Image.Resampling.LANCZOS),fmt='rgba4')

SMALL,LARGE=(88,64),(116,134)
start(*SMALL)
router(1,4,3)
finish('ROUTER')
lamps('LAMP',1,4,3,SMALL)

# the one that lies in the drawer: the tag hangs from its right aerial
start(*LARGE)
router(1.35,5,3)
for a,c in [(4,'725132'),(2,'ae723b'),(0,'f6cf78')]:
    poly([(13,89+a),(65,81+a),(82,94+a),(84,108+a),(71,122+a),(18,129+a)],c)
dot(71,101,6,'915f38');dot(71,101,4,'ffdf98');dot(71,101,3,'55402c')
for c,w in (('885639',2),('fff1c5',1)):
    line([(72,101),(88,93),(103,72),(104,46),(99,39),(94,45),(96,68),(84,90),(71,100)],c,w)
line([(22,122),(66,115)],'c2723a',1)
finish('PARCEL')
lamps('LAMP_LARGE',1.35,5,3,LARGE)
g.save()

for (c,small),name in zip(pocket.all_six(),measure.MODELS):
    g=pack.Group('pocket_'+name)
    finish('POCKET',pic=small)
    g.save()
