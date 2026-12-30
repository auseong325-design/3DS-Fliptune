# SPDX-License-Identifier: MIT
"""Pack Soda Beach. Fixed fourfold sampling, independent of the clay ray count."""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
import panel
from parts import crate_mesh
from paint import Art, chrome, ink, white, rand, rng, sparkle, screw, image
from shore import sea, wall, ice, radio, bottle


def sleeve():
    a=Art(112,112)
    a.box(0,0,112,112,['00609d','36bfea','8fdaf9','ffffff'])
    a.oval(80,26,18,18,'ffb018')
    for x,y in [(92,32),(19,35),(39,37)]:
        for i in range(6):
            a.oval(x+rand(-12,12),y+rand(-3,3),rand(4,11),rand(3,7),white)
    a.box(0,50,112,62,['007fae','50dfde','fffcd5','ffd36b'])
    a.line(white,1,0,50,112,50)
    # A postcard from the other side of the beach. The awning hides the first few rows.
    a.poly('347987',0,50,0,43,13,45,21,49,47,51,0,52)
    for j in range(4):
        for x in range(0,112,3):
            y=56+5*j+1.25*np.sin(.12*x+j)
            a.oval(x,y,2,.55,'e2f3d9' if j%2 else '38a2bb')
    a.poly('f9d89c',0,73,38,79,88,81,112,78,112,112,0,112)
    a.oval(56,96,38,4,'ca894f')
    # Wood slats, fringe, and the seams between the cloth gores.
    a.line('854a31',2.8,35,44,46,95)
    a.line('fff7db',1,34,44,45,95)
    for i,c in enumerate(['c84825','fff6d8','eb673b','fff7da','c94521']):
        a.poly(c,34,37,3+i*15,66-i*3,19+i*15,63-i*3)
        a.oval(11+i*15,65-i*3,7.6,3,c)
    a.oval(34,37,1.7,1.7,'df512d')
    a.poly('09607c',57,82,77,78,91,90,69,94)
    for i in range(3):
        a.line('fff9d8',2,60+i*6,82-i,71+i*6,93-i)
    a.oval(90,80,8,8,'fdf5d9')
    a.poly('e76c32',82,80,87,73,91,72,93,78,86,84)
    a.oval(91,79,2,2,'f5be36')
    a.box(0,104,112,3,'fffadc')
    a.box(0,107,112,5,'268495')
    return a.done(2).convert('RGB')


def draw():
    g=pack.Group('soda')
    panel.draw(g)
    g.sprite('WALL',wall(),fmt='etc1')
    a=Art(416,240)
    radio(a)
    bottle(a)
    g.sprite('NEAR',a.done().crop((8,88,168,157)),fmt='rgba4')
    a=Art(416,240)
    sea(a)
    for x in (4,378):
        ice(a,x,204,2.8)
        ice(a,x+24,210,1.7)
    g.sprite('ROOM',a.done(2).convert('RGB'),fmt='etc1')
    g.sprite('SLEEVE',sleeve(),fmt='rgb565')
    def part(name,a):
        g.sprite(name,a.done(),fmt='rgba4')
    a=Art(134,124)
    a.poly('07264380',4,6,127,0,133,119,7,124)
    a.poly('fff5d2',1,4,125,1,128,117,4,120)
    a.poly('e6b882',4,120,5,110,15,119)
    a.box(7,6,116,110,'f9edd2')
    part('PAPER',a)
    a=Art(134,124)
    for x,y in [(2,9),(105,6),(107,116)]:
        a.poly('e7cc91b0',x,y-2,x+24,y-6,x+25,y+2,x+1,y+6)
    a.line('fcfff999',1,4,116,123,115)
    a.poly('fff4c835',6,8,46,6,78,114,56,115)
    for _ in range(80):
        a.oval(rand(7,123),rand(6,113),rand(.2,1.4),rand(.2,.65),'fff9d44f')
    part('TAPE',a)
    a=Art(172,20)
    for x in range(-12,185,21):
        a.box(x,0,21,18,'143a5788',7)
        a.box(x,-9,21,22,['ffe0af','fff4bc','cfb58f'] if x%2 else ['ffb952','fa743b','b33b25'],7)
        a.line('ffe9b9',.65,x+1,0,x+1,8)
    part('AWNING',a)
    a=Art(70,70)
    a.oval(35,35,34.8,34.8,'124556')
    for i in range(32):
        r=33-i
        a.oval(35,35,r,r,('075269','0c3445','063449','172636','223447','2a5063','234456','112c39')[i//4])
    for r,c in [(28,'47898d'),(25,'1d424f'),(22,'122e41'),(13,'081a2b'),(11,'82e6ce'),(9,'21788b')]:
        a.oval(35,35,r,r,c)
    a.oval(32,32,4.5,2.7,'74bbbc')
    part('CONE',a)
    a=Art(74,74)
    a.oval(37,37,36,36,'3e9fa4')
    for j in range(-8,9):
        for i in range(-8,9):
            x,y=i*4+2*(j%2),j*4
            if x*x+y*y<33**2:
                a.oval(37+x,37.55+y,1.62,1.71,'86eee0')
                a.oval(37+x,37+y,1.58,1.55,'00374700')
    part('GRILLE',a)
    a=Art(74,74)
    for x in range(36,0,-1):
        a.oval(37,37,x,x,'ffffc4'+format(max(0,17*(23-x)) if x>=9 else 255,'02x'))
    a.oval(37,37,14,14,'fffed4')
    part('SUN',a)
    a=Art(80,39)
    a.line(ink,1,42,1,42,32)
    a.poly('d95115',42,2,39,27,21,28)
    a.poly('fff8dc',43,4,45,27,63,29)
    a.poly('ffbf20',43,4,55,18,45,17)
    a.poly('fffbd5',24,24,40,19,40,23)
    a.poly('014870',16,30,68,30,61,34,25,34)
    a.line(white,1.5,15,30,68,30)
    a.line('f9ffec',1,2,36,29,34,63,35,78,34)
    part('SAIL',a)
    g.sprite('BACK_SAIL',np.asarray(a.done())[:,::-1],fmt='rgba4')
    a=Art(156,14)
    for k in range(13):
        x=12*k
        a.line('158da1',1.3,x,6,x+2,8,x+6,9,x+10,8,x+12,6)
        a.line('51caba',1,x,9,x+2,11,x+6,12,x+10,11,x+12,9)
    part('TRIM',a)
    a=Art(154,12)
    for _ in range(98):
        x=rand(1,152)
        a.oval(x,5+2*np.sin(x*.06)+rand(-1.4,1.4),rand(.4,5),rand(.2,1),rng.choice(['c7fffd','ffffff','7decd7']))
    part('FOAM',a)
    a=Art(8,8)
    a.oval(4,4,3.3,3.3,'f1ffff')
    a.oval(4,4,2.6,2.7,'45cfda60')
    a.oval(3,2,1,1,white)
    part('FIZZ',a)
    a=Art(134,72)
    a.oval(67,61,53,4,'34878271')
    a.line('904b31',2,53,6,62,62)
    for i,c in enumerate(['ff751a','fff8bb','f56021','ffedbf','fc7415']):
        a.poly(c,53,4,7+i*19,34,27+i*19,34)
        a.oval(17+i*19,34,9.6,4,c)
    for x in [79,96]:
        ice(a,x,54,1)
    part('EMPTY',a)
    a=Art(256,128,'037781')
    a.box(0,0,256,64,['faf6d4','fffefa','479899','069caa','33d9cc','037186','dffff6'])
    for x in (8,28,215,235):
        a.box(x,13,12,37,['00839d','97f4dc','067489'],3)
    a.box(55,2,145,16,'0d6573',4)
    a.box(61,4,134,10,chrome,3)
    for x in (63,184):
        a.box(x,3,9,21,'f8962e',2)
    a.box(0,53,256,10,['ffffea','a9eee7','fffbd2'])
    a.box(0,64,256,64,['fafffb','84d3db','6caabd'])
    # Side liner on the left of the atlas, crushed ice on the right.
    for x in range(7,121,14):
        a.box(x,73,6,48,['75b4c7','eafff9','53a9b9'],2)
    a.box(0,65,126,6,['ffffff','89cbbc','d3fffb'])
    for i in range(40):
        ice(a,rand(143,247),rand(76,123),rand(.8,1.5))
    g.texture('BOX_SIDE',a.done(1).convert('RGB'),fmt='etc1',mips=True)
    v,tri=crate_mesh(gloss=.16)
    inside=v[:,7]>.5
    base=inside & (v[:,4]>.9)
    v[inside,8:11]=.88
    v[base,8:11]=.96
    v[inside,6]*=.46
    v[base,6]+=.53
    g.mesh('BOX',v,tri)
    g.save()


if __name__=='__main__':
    draw()
