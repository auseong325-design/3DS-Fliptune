# SPDX-License-Identifier: GPL-3.0-only
"""The pink enamel cabinet, fabric side curtains and the arcade operator's replacement button."""
from math import sin, cos, pi
from pathlib import Path
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'tools'))
import pack

S=4
g=pack.Group('booth')
rng=np.random.default_rng(526)
def pts(*p):
    return tuple(round(x*S) for x in p)
def start(w,h):
    global im,d
    im=Image.new('RGBA',pts(w,h))
    d=ImageDraw.Draw(im)
def bar(x,y,r,b,c,a=0):
    d.rounded_rectangle(pts(x,y,r,b),int(a*S),c)
def oval(x,y,r,u,c):
    d.ellipse(pts(x-r,y-u,x+r,y+u),c)
def line(p,c,w=1):
    d.line(pts(*p),c,width=round(w*S))
def poly(p,c):
    d.polygon(pts(*p),c)
def star(x,y,r,c):
    v=[]
    for i in range(10):
        a=i*pi/5-1.9
        l=r if not i%2 else r*.49
        v.extend([x+l*cos(a),y+l*sin(a)])
    poly(v,c)
def heart(x,y,s,c):
    oval(x-s*.41,y-s*.24,s*.56,s*.55,c)
    oval(x+s*.41,y-s*.24,s*.56,s*.55,c)
    poly((x-s*.95,y-s*.15,x,y+s,x+s*.95,y-s*.15),c)
def finish(noise=2,shadow=False):
    a=np.array(im.resize((im.width//S,im.height//S),Image.Resampling.LANCZOS))
    a[:,:,:3]=np.clip(a[:,:,:3]+rng.normal(0,noise,(*a.shape[:2],1)),0,255)
    pic=Image.fromarray(a)
    if shadow:
        back=Image.new('RGBA',pic.size,(36,17,40,0))
        back.putalpha(pic.getchannel('A').filter(ImageFilter.GaussianBlur(2)).point(lambda a:a*.58))
        base=Image.new('RGBA',pic.size)
        base.paste(back,(2,4))
        pic=Image.alpha_composite(base,pic)
    return pic

# Two halves of the same mould. Raised lip and sealing strip round the frosted acrylic.
for n,cols in [('CASE',['#702c50','#b33564','#e24972','#982951','#ee6084','#ffecda','#ff91ac','#fa7695','#f95385']),
               ('BEZEL',['#452039','#90355b','#b94564','#772347','#f45379','#ffddc4','#fb95ab','#bb3d60','#672944'])]:
    start(78,80)
    for (a,b,c,e,r),col in zip([(5,7,70,71,11),(5,6,70,69,11),(5,6,70,66,11),(5,5,70,65,10),
                                (4,3,70,63,10),(5,3,69,60,10),(6,5,68,61,9),(9,8,66,59,7),(10,9,65,58,7)],cols):
        bar(a,b,c,e,col,r)
    bar(12,11,64,57,'#ffd4b4' if n=='CASE' else '#381c34',6)
    bar(13,12,63,56,'#fff0cf' if n=='CASE' else '#2d1c30',5)
    g.nine(n,finish(1.4,True),(23,22,25,32),repeat=True)

# Pleats turn toward a knotted cord, then flare out with free hems.
for right in [False,True]:
    start(55,225)
    for i in range(6):
        edge=[0,10,19,28,37,45,54][i]
        width=[10,9,9,9,8,9][i]
        def path(off):
            points=[]
            for j in range(45):
                y=4+j*4.8+sin(i*5)*2*(j/44)**6
                k=1-.49*(y/148)**2 if y<148 else .51+.36*((y-148)/70)**.7
                x=(edge+off*width)*k+1+sin(y*.049+i)*.9
                points.extend([54-x if right else x,y])
            return points
        for a,b,c in [(0,1.12,'#5c1d42'),(.08,1,'#912353'),(.22,.95,'#b93568'),(.36,.8,'#d14373'),(.42,.58,'#df5881')]:
            p=path(a)
            q=path(b)
            poly(p+sum([q[j:j+2] for j in range(len(q)-2,-1,-2)],[]),c)
        line(path(.27),'#f28b96',.55)
        for j in range(14+i%2*10,210,32):
            p=path(.56); k=round((j-4)/4.8)
            star(p[2*k],j,1.9,'#f8a99b')
        for j in (-2,-4):
            p=path(.1);q=path(.96)
            line((p[j-2],p[j-1],q[j-2],q[j-1]),'#ffb09c',1)
    for j,c in enumerate(['#713532','#f8a642','#fff2a2','#b85f28']):
        line(((54 if right else 0),147+j*1.8,(25 if right else 29),140+j*1.8),c,2)
    x=29 if right else 25
    for r,c in [(5,'#8d3e26'),(4,'#ffba55'),(2,'#ffe894')]:oval(x,145,r,r,c)
    poly((x,148,x-4,163,x+4,163),'#feb647')
    line((x,149,x-2,162),'#fff0ae')
    g.sprite('RIGHT' if right else 'LEFT',finish(3))
start(42,27)
for y,col in [(0,'#6a2449'),(-2,'#ffa64c'),(-4,'#913053'),(-6,'#cc3b70')]:
    oval(21,y-2,30,27,col)
for x in range(2,42,6):
    oval(x,20-((x-21)/9)**2,.9,.9,'#ffda92')
heart(21,8,4,'#ffaeaa')
g.sprite('VALANCE',finish(2))

# The shutter has a threaded steel collar and a translucent cap.
start(102,102)
for x,y,r,c in [(50,49,47,'#864c50'),(50,48,46,'#473143'),(50,46,45,'#9c9184'),(49,45,44,'#fff8de'),
                 (50,46,42,'#c8b8a8'),(50,47,41,'#786977'),(50,47,39,'#492d40'),(50,47,36,'#2c142b')]:
    oval(x,y,r,r*.94,c)
for i in range(32):
    a=i*pi/16
    line((50+43*cos(a),46+40*sin(a),50+44*cos(a),46+41*sin(a)),'#776a60',.6)
g.sprite('COLLAR',finish(1.5,True))
start(80,80)
for x,y,r,c in [(40,43,36,'#9d1e3d'),(40,41,36,'#cb2736'),(40,39,36,'#ec4440'),(40,37,36,'#ff8a6c'),
                 (40,37,35,'#ffefe1'),(40,38,34,'#fc594b'),(40,38,32,'#f82c3c'),(40,38,29,'#e42139')]:
    oval(x,y,r,r*.94,c)
d.arc(pts(10,11,70,66),199,277,'#ffcec0',3*S)
d.arc(pts(13,12,68,64),18,80,'#ff6e60',S)
oval(17,22,3,2,'#fffaf0')
g.sprite('CAP',finish(1.6))
for on in [False,True]:
    start(39,39)
    for x,y,r,c in [(20,21,17,'#73344a'),(19,19,17,'#fff5cd'),(19,19,16,'#d78352'),(19,19,15,'#683438'),
                     (19,19,13,'#fff2a9' if on else '#d37c65'),(19,18,12,'#ffe554' if on else '#9a3447'),
                     (19,17,10,'#fff8aa' if on else '#be4a4c')]:oval(x,y,r,r,c)
    oval(13,11,3,1.7,'#fff7d7')
    g.sprite('LIT' if on else 'DARK',finish(1))
start(115,45)
for a,c in [(0,'#a94458'),(1,'#ffdcc3'),(2,'#ec7391'),(3,'#9d354a'),(5,'#57273d')]:
    bar(a,a,114-a,44-a,c,15-a)
for i in range(6):
    for x in [8,100]:
        line((x,10+i*5,x+5,10+i*5),'#cf7b74')
g.sprite('RACK',finish())
start(46,33)
for i,c in enumerate(['#9b4c4d','#fff7db','#d97261','#712a47','#311f31']):
    bar(i,i,45-i,32-i,c,6-i)
g.sprite('METER',finish())
start(27,31)
for r,c in [(12,'#922443'),(11,'#fffbe9'),(9,'#ff5a71'),(6,'#ffbbad')]:heart(13,15,r,c)
oval(6,11,2,1.5,'#ffe4cd')
g.sprite('HEART',finish())
start(64,25)
for x,y,s in [(12,10,11),(33,15,7),(52,11,9)]:
    star(x,y+1,s,'#d53050')
    star(x,y,s,'#fffdec')
    star(x,y,s-2,'#ffb626')
g.sprite('STARS',finish())
start(18,18)
for x,y,r,c in [(9,10,6,'#fef3d6'),(9,9,5.4,'#844539'),(9,9,4.6,'#c49d78'),(8,8,3.5,'#f0d6ac')]:oval(x,y,r,r,c)
line((6,11,12,7),'#70404a',1.5)
g.sprite('SCREW',finish())

# The curtain that hangs across the glass until the camera sees: straight pleats that go on in the next width.
start(44,212)
for x in range(44*S):
    u=x/S%44
    k=.5+.5*cos(2*pi*(u*5/44)+.7*sin(2*pi*u/44))
    c=np.array([112,28,68])*(1-k)+np.array([196,58,104])*k
    d.line((x,0,x,212*S),tuple(int(v) for v in c)+(255,))
for i in range(5):
    for j in range(12+i%2*13,196,26):
        star(4.4+i*8.8,j,1.7,'#e58f95')
for y,c,w in [(203,'#ffb09c',1.2),(206,'#ffb09c',1.2),(211,'#4c1838',3)]:
    line((0,y,44,y),c,w)
g.sprite('CLOTH',finish(2.5))

# Where the prints come out: a chrome mouth with a felt lip, and the scissors that belong to the machine.
start(56,32)
for a,c,r in [(0,'#7e4256',6),(1,'#fffaf0',5),(2,'#b9aeb4',4),(3,'#e8e2e4',4),(6,'#8a7c88',3),(7,'#3b2b3a',3),(9,'#171019',2)]:
    bar(a,a,55-a,31-a,c,r)
line((9,22,47,22),'#6c2340',2.4)
line((9,20.4,47,20.4),'#a63a5e',.8)
for x in (4.6,50.4):
    oval(x,15.5,1.7,1.7,'#6d5f6a')
    line((x-1,14.6,x+1,16.4),'#e8e2e4',.6)
g.nine('SLOT',finish(1.2),(12,14,12,14),repeat=True)
start(54,96)
def blade(s,c,e):
    poly((27+s*3,60,27-s*4,57,27-s*9,14,27-s*8,3,27-s*5.4,6,27+s*2,44),c)
    line((27-s*8,4,27-s*4.6,12,27+s*1.6,44),e,1)
blade(-1,'#8e97a4','#dfe6ea')
blade(1,'#c9d1d6','#fbffff')
for s in (-1,1):
    x=27+s*12
    line((27-s*2,54,27+s*5,64),'#17629a',9)
    for r,q,c in [(12.5,15,'#10507f'),(11.6,14.2,'#2f9ed8'),(10.6,13.2,'#58c0ee')]:
        oval(x,77,r,q,c)
    line((27-s*2,54,27+s*5,64),'#45b1e6',6.4)
    d.ellipse(pts(x-6.6,68.4,x+6.6,86.4),fill=(0,0,0,0))
    d.arc(pts(x-7.2,67.6,x+7.2,87.2),0,360,'#1c74ad',round(1.1*S))
    d.arc(pts(x-10.4,64,x+10.4,90.4),190,265,'#c2ecff',round(1.4*S))
for r,c in [(3.6,'#59606b'),(3,'#e7ecee'),(2,'#a9b2b9')]:oval(27,51,r,r,c)
line((25.6,52,28.4,50),'#4c535d',.8)
g.sprite('SCISSORS',finish(1))
g.save()
