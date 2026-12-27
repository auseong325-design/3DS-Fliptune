# SPDX-License-Identifier: GPL-3.0-only
"""A tape printer, lightly grained case, slotted cover and serrated paper."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'tools'))
import pack
S=4
rng=np.random.default_rng(1881)
def box(rect):
    return tuple(round(x*S) for x in rect)
def slab(rect,r,fill):
    d.rounded_rectangle(box(rect),int(r*S),fill)
def line(rect,fill,width=1):
    d.line(box(rect),fill,width=round(width*S))
def dot(x,y,r,fill):
    d.ellipse(box((x-r,y-r,x+r,y+r)),fill)
def grain(im,strength):
    a=np.array(im.resize((im.width//S,im.height//S),Image.Resampling.LANCZOS))
    a[:,:,:3]=np.clip(a[:,:,:3]+rng.normal(0,strength,(*a.shape[:2],1)),0,255)
    return Image.fromarray(a)
def shadow(im):
    back=Image.new('RGBA',im.size,(39,27,16,0))
    back.putalpha(im.getchannel('A').filter(ImageFilter.GaussianBlur(3*S)).point(lambda a:a*.55))
    out=Image.new('RGBA',im.size)
    out.paste(back,(3*S,5*S))
    return Image.alpha_composite(out,im)
im=Image.new('RGBA',box((248,194)))
d=ImageDraw.Draw(im)
# Shell, seam, inset lid. The lower right side falls away from the lamp.
for edge,r,c in [((8,6,237,182),16,'#34434a'),((8,5,237,180),16,'#596069'),((8,4,237,177),16,'#25313d'),
                 ((7,3,237,175),16,'#888c86'),((7,3,236,172),16,'#bdbdb2'),((7,3,235,169),16,'#fff9e7'),
                 ((9,5,234,169),15,'#e3e0cf'),((12,7,232,168),14,'#d8d6c6')]:
    slab(edge,r,c)
for rect,r,c in [((14,9,230,88),12,'#fffbe8'),((14,8,230,86),12,'#847f78'),((15,9,229,86),11,'#535452'),
                 ((16,10,228,85),10,'#c1ccd2'),((17,11,228,84),10,'#425971'),((18,11,227,82),10,'#506b89'),
                 ((19,12,225,81),9,'#526e8c')]:
    slab(rect,r,c)
# Roller, brass guides, paper edge, cutting teeth.
slab((26,13,218,24),4,'#7690a6')
slab((26,12,218,22),4,'#222a36')
slab((32,14,212,18),2,'#151a20')
for x in (33,207):
    slab((x,14,x+4,21),1,'#aa8854')
    line((x,15,x+4,15),'#e9c678')
slab((42,5,202,20),0,'#fff9e7')
for x in range(43,202,5):
    line((x,17,x+2,20,x+4,17),'#b4b1a5',.7)
line((37,21,207,21),'#88847b')
for i in range(6):
    for x in (23,210):
        slab((x,34+6*i,x+11,36+6*i),1,'#708ca4')
        slab((x,33+6*i,x+11,35+6*i),1,'#283746')
for rect,r,c in [((39,27,205,75),5,'#8199ac'),((39,26,205,74),5,'#2f3c49'),((42,29,202,71),3,'#17232c'),
                 ((45,32,199,68),1,'#7f917c'),((46,34,199,68),1,'#b5c3a3')]:
    slab(rect,r,c)
for y in np.arange(36,68,2):
    line((47,y,198,y),'#aabb9a',.25)
for x in (23,221):
    dot(x,94,3.7,'#fdf8e6')
    dot(x,93.5,3.4,'#898980')
    dot(x-.3,93,2.7,'#bbbbad')
    line((x-1.8,94.5,x+1.4,91.5),'#666861',.8)
for i,c in enumerate(('#bc5540','#e7b35d','#728c83')):
    slab((163+i*14,92,176+i*14,95),0,c)
slab((25,100,219,165),7,'#f2edde')
slab((25,99,219,164),7,'#aba99e')
slab((26,100,218,164),6,'#cac8bc')
body=grain(shadow(im),2.1)
im=Image.new('RGBA',box((248,232)))
d=ImageDraw.Draw(im)
slab((6,4,238,222),0,'#fffaea')
for y in (4,222):
    for x in range(6,238,4):
        d.polygon([box((x,y)),box((x+2,y+(2 if y==4 else -2))),box((x+4,y))],(0,0,0,0))
for y in (40,184):
    for x in range(17,225,6):
        line((x,y,x+3,y),'#998f80',.75)
for x in range(20,90):
    if rng.random()>.52: line((x,199,x,211),'#55514d',1)
line((227,9,227,214),'#e4b49d',.6)
paper=grain(shadow(im),1.65)
g=pack.Group('qr')
g.sprite('TILL',body)
g.sprite('HEAD',paper.crop((0,0,248,10)))
g.sprite('EDGE',paper.crop((0,108,248,112)))
g.sprite('FOOT',paper.crop((0,196,248,232)))
g.save()
# In the drawer the lid is closed with a strip of printed paper still in it.
pic=body.copy()
d=ImageDraw.Draw(pic)
d.rectangle((43,33,201,68),fill='#bac9af')
# Draw Q and R with square-ended strokes, like a label printer.
for j,row in enumerate(('01110011110','10001010001','10001010001','10001011110','10101010100','10010010010','01101010001')):
    for i,b in enumerate(row):
        if b=='1': d.rectangle((90+6*i,34+5*j,95+6*i,38+5*j),fill='#243331')
for x in (32,126):
    for y in (105,136):
        d.rounded_rectangle((x+2,y+2,x+86,y+27),4,'#77756b')
        d.rounded_rectangle((x,y,x+84,y+25),4,'#fdf5dd')
small=pic.resize((48,39),Image.Resampling.LANCZOS).rotate(-5,Image.Resampling.BICUBIC,expand=True)
small.save(ROOT/'art/things/pic/qr.png')
