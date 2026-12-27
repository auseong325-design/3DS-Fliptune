# SPDX-License-Identifier: GPL-3.0-only
"""The recorder, cassette, rule and steel paper clips. Run from the root with python art/voice/make.py."""
from pathlib import Path
import sys
import math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'tools'), str(ROOT/'tools/art')]
import pack
from brush import Canvas

group = pack.Group('voice')
k = 4
rng = np.random.default_rng(9331)


def begin(w, h):
    global im, d
    im = Image.new('RGBA', (w*k, h*k))
    d = ImageDraw.Draw(im)


def box(x, y, w, h, r, col):
    d.rounded_rectangle((round(x*k), round(y*k), round((x+w)*k)-1, round((y+h)*k)-1), round(r*k), '#'+col)


def dot(x, y, r, col):
    d.ellipse(((x-r)*k, (y-r)*k, (x+r)*k, (y+r)*k), '#'+col)


def line(points, col, w=.65):
    d.line([(round(x*k),round(y*k)) for x,y in points], '#'+col, round(w*k), joint='curve')


def save(name, shadow=0, grain=0):
    a = im.resize((im.width//k, im.height//k), Image.Resampling.LANCZOS)
    if grain:
        p = np.array(a)
        p[:,:,:3] = np.clip(p[:,:,:3]+rng.normal(0.,grain,p.shape[:2])[...,None],0,255)
        a = Image.fromarray(p)
    if shadow:
        mask = a.getchannel('A')
        shade = Image.new('RGBA', a.size, (7,17,14,0))
        shade.putalpha(mask.filter(ImageFilter.GaussianBlur(shadow)).point(lambda x:x*.68))
        shade.alpha_composite(a, dest=(0,0))
        a = shade
    group.sprite(name, a, fmt='rgba4')


def screw(x,y,turn):
    dot(x,y+.4,2.9,'71737a')
    dot(x,y,2.8,'101115')
    dot(x,y,2.05,'807f7b')
    dot(x-.32,y-.36,1.72,'dad7ce')
    for a in (turn,turn+math.pi/2):
        line([(x+t*math.cos(a),y+t*math.sin(a)) for t in (-1.5,1.5)],'42424a',.85)


def recess(x,y,w,h,r):
    box(x,y+.7,w,h,r,'75757b')
    box(x,y,w,h,r,'101117')
    box(x+.7,y+.5,w-1.5,h-1.5,r,'16171e')


# Origin of the case is screen point (0,33).
begin(230,176)
box(16,16,204,153,15,'14171b')
box(12,12,206,154,14,'25252d')
box(10,9,209,154,14,'11131a')
box(10,8,208,152,14,'535763')
box(10,6,208,151,13,'14151c')
box(10.5,6,206.5,149,13,'85868b')
box(11.5,7,205,148,12,'555962')
box(13,8.5,202,145,11,'454852')
box(15,10,198,141,10,'353842')
box(16,11,196,139,9,'30333d')
# satin band, stamped slots on either side of the lid
recess(17,14,195,31,6)
box(18,15,192,28,5,'535660')
box(19,16,190,26,4,'3b3f4a')
recess(29,24,80,13,4)
for x in (37,69,101):
    line([(x,18),(x,22)],'dad7c8',1)
line([(33,20),(41,20)],'dad7c8',1)
line([(97,20),(105,20)],'dad7c8',1)
line([(37,17),(37,22)],'3b3f4a',1.5)
line([(33,20),(41,20)],'dad7c8',1)
for x in (115,118,121):
    line([(x,19),(x,38)],'252830',1)
    line([(x+1,19),(x+1,38)],'676970',.6)
recess(128,18,78,22,3)
box(130,20,74,18,2,'a4ab94')
box(131,21,72,16,1,'c3c6ac')
# rounded perforations for the speaker and microphone
for x in (19,180):
    for i in range(11):
        w = 27-abs(5-i)*.85
        a = x+(27-w)*.5
        box(a,53.7+5*i,w,2.7,1.3,'555860')
        box(a,53+5*i,w,2.5,1.2,'14151c')
        box(a+1,53+5*i,w-2,1.25,.5,'090b10')
recess(49,48,128,61,8)
box(50,49,126,58,7,'656672')
box(51,50,124,56,6,'3f424c')
box(53,52,120,52,5,'13141c')
box(54,53,118,50,4,'23232b')
box(59,56,108,43,3,'ebe2c6')
box(59,56,108,3,1,'d75336')
box(59,59,108,2,0,'e9ac39')
box(61,62,104,34,5,'1b171c')
for x in (80,146):
    dot(x,79,16.4,'322526')
    for r,c in [(15,'523d36'),(14,'674b3d'),(13,'47362e'),(11,'776051')]:
        dot(x,79,r,c)
for j in range(7):
    x=98+5*j
    line([(x,65),(x,71 if j==3 else 68)],'dcd2bd')
recess(16,112,197,38,5)
for x in (12,215):
    for y in range(31,130,4):
        line([(x,y),(x,y+2)],'8c8980' if x==12 else '24242c',.7)
line([(19,10),(42,9),(48,9.5)],'b0aca2')
line([(13,124),(13.25,139),(16,145)],'8f8f8b')
line([(197,152),(205,151.5),(208,150)],'777477')
screw(22,19,.2)
screw(207,19,.5)
save('CASE',3.6,2.8)

# Reels, lacquer and ridged thumb switch
begin(24,24)
for r,c in ((11.5,'1e1e25'),(10.8,'eae5d6'),(9.8,'b2aaa3'),(8.5,'f6f0d9'),(6.5,'352f33')):
    dot(12,12,r,c)
for i in range(6):
    a=i*math.pi/3
    line([(12+t*math.cos(a),12+t*math.sin(a)) for t in (4.7,7.6)],'ede8d8',2.4)
dot(12,12,3,'191922')
dot(12,12,1.55,'9d9b96')
dot(11.5,11.5,.8,'eee6cd')
save('HUB')
c=Canvas(118,50)
outline=c.box(0,0,118,50,4)
c.inner(outline,6,.76,0x10101a,1,2)
c.paint(0xc5d8e4,c.cover(outline),.09)
c.paint(0xffffff,c.cover(outline)*np.clip(1-abs(c.x+.65*c.y-59)/12,0,1),.15)
c.rim(outline,.7,.53,0xa4aab8)
group.sprite('GLASS',c.done(),fmt='rgba4')
begin(26,20)
for y,h,col in ((4,15,'0c0d13'),(2,14,'dbdad6'),(3,13,'696b72'),(3,11,'96969b')):
    box(2,y,22,h,2,col)
for x in range(6,22,3):
    line([(x,4),(x,13)],'30313a',1.3)
    line([(x-1,4),(x-1,13)],'e0ded6')
save('SWITCH',1.2,2)

for j,(key,w) in enumerate(zip(('REC','PLAY','STOP','REW','FWD'),(45,44,37,34,34))):
    for down in (False,True):
        begin(w,38)
        y=5 if down else 1
        tone=('ca3c2b','ddd9c9','a4a6aa','787d88','787d88')[j]
        box(.5,3,w-1,34,3,'14141a')
        box(1,y,w-2,35-y,2,'77251f' if not j else '4e4d53')
        box(1,y,w-3,32,2,'f8a48a' if not j else 'e0e0d9')
        box(2,y+1,w-4,31,2,tone)
        for i in (0,1):
            line([(6,y+27+i*2),(w-6,y+27+i*2)],'95261d' if not j else '555660',.65)
        x,y=w/2,y+14
        ink='25252c'
        if j==0:
            dot(x,y+.8,9,'90241d')
            dot(x,y,8.7,'f5ead9')
            dot(x,y,7,'b3221d')
        if j==2:
            box(x-6,y-6,12,12,1,ink)
        if j in (1,3,4):
            for a in ([0] if j==1 else [-4.5,4.5]):
                sign=-1 if j==3 else 1
                scale=1.65 if j==1 else 1
                d.polygon([((x+a+dx*sign*scale)*k,(y+dy*scale)*k) for dx,dy in [(-4,-5.5),(4.5,0),(-4,5.5)]], '#'+ink)
        if down:
            im=Image.alpha_composite(im,Image.new('RGBA',im.size,(0,0,0,0)))
            a=np.array(im)
            a[:,:,:3]=(a[:,:,:3]*.82).astype(np.uint8)
            im=Image.fromarray(a)
        save(key+('_DOWN' if down else ''),0,2.35)

# Microcassettes. The label and the winding pack belong to the same shell.
def cassette(stripe,thin):
    begin(90,62)
    box(6,6,80,52,4,'14161a')
    box(4,4,81,52,3,'1b1b22')
    box(4,3,80,51,3,'8b8c8a')
    box(5,4,79,50,3,'34353b')
    box(7,6,75,39,2,'f2ead6')
    box(7,6,75,3,1,stripe)
    box(7,9,75,1,0,thin)
    box(14,26,61,17,4,'a99c8c')
    box(14,26,60,16,4,'211f23')
    for x in (26,62):
        for r,c in ((8,'49332b'),(7,'614b41'),(5.8,'e4dac3'),(4.2,'eae4d4'),(3.3,'242731')):
            dot(x,34,r,c)
        for i in range(6):
            a=i*math.pi/3
            dot(x+3*math.cos(a),34+3*math.sin(a),.8,'dddacd')
    for a in range(37,54,4):
        line([(a,28),(a,32 if a==45 else 30)],'e4dac9')
    d.polygon([(x*k,y*k) for x,y in [(21,46),(67,46),(70,54),(18,54)]],'#454750')
    for a in (24,35,53,64):
        dot(a,50,1.65,'11151a')
    for a in (10,78):
        screw(a,49,a)
    save('TAPE',2,2.4)


cassette('be4932','efb548')

for j,(base,light) in enumerate([('9e3a2b','ea7560'),('305685','6b8cc3')]):
    begin(26,31)
    for x in (6,19):
        line([(x,19),(x,11),(8 if x==6 else 17,4),(13,3)],'302e2c',2.3)
        line([(x-.35,19),(x-.35,11),(8 if x==6 else 17,3.7),(13,2.6)],'d9dad5',1.2)
    box(3,15,21,13,2,'391f1c')
    box(2,14,21,13,2,light)
    box(2,15,21,11,1,base)
    box(2,16,21,1,0,light)
    box(2,23,21,1,0,'242731')
    line([(3,26),(22,26)],light)
    save(f'CLIP{j}',1.4,2)

# Etched aluminium, enamel and a rubber foot. The cable is behind the stand.
def oval(x,y,w,h,col):
    d.ellipse((x*k,y*k,(x+w)*k,(y+h)*k),'#'+col)


def poly(points,col):
    d.polygon([(x*k,y*k) for x,y in points],'#'+col)


def arc(x,y,w,h,a,b,col,t=1):
    d.arc((x*k,y*k,(x+w)*k,(y+h)*k),a,b,'#'+col,round(t*k))


def wire(path):
    pts=[]
    for i in range(0,len(path)-3,3):
        for t in np.linspace(0,1,41):
            pts.append(tuple(sum(n*w for n,w in zip(axis,[(1-t)**3,3*t*(1-t)**2,3*t*t*(1-t),t**3]))
                             for axis in zip(*path[i:i+4])))
    for dx,dy,width,tone in [(1.5,2,5,'11202177'),(0,0,5,'16171c'),(-.3,-.55,3,'34343c'),(-.8,-1,1,'76737a')]:
        line([(x+dx,y+dy) for x,y in pts],tone,width)


def tube(x,y,w,h):
    for a,b,c in [(0,1,'15151c'),(.07,.83,'898789'),(.16,.42,'e2ded0'),(.21,.18,'fffbe8'),
                  (.56,.27,'75757c'),(.65,.17,'393b46'),(.82,.09,'b1aea7')]:
        box(x+w*a,y,w*b,h,.35,c)


def band(x,y,w,h,col):
    for dy,dw,c in [(1,1,'241f28'),(0,0,col),(-.6,0,'f3eacf')]:
        box(x,y+dy,w+dw,h if dy>=0 else .8,1,c)


begin(130,134)
wire([(77,66),(113,63),(139,97),(99,107),(75,117),(68,84),(97,85),(123,85),(128,112),(115,134)])
for dx,dy,w,h,c in [(28,103,88,30,'06171b48'),(27,102,85,28,'0b1b2175'),
                     (24,100,82,28,'11151d'),(24,98,82,27,'292a30'),(24,96,81,26,'12121a'),
                     (24,94,81,26,'72747d'),(25,94,79,25,'353844'),(28,94,72,23,'494c57'),
                     (44,99,42,16,'2d2f39'),(48,100,34,13,'14161e'),(49,99,32,12,'aaa9a4'),
                     (50,98,30,12,'262734')]:
    oval(dx,dy,w,h,c)
arc(25,94,79,25,122,202,'cbc6b8',.9)
arc(25,94,79,25,32,94,'242432',1.2)
arc(28,98,72,24,50,94,'979393',.65)
tube(57,81,16,24)
for y in (87,90,100,102):
    band(56,y,18,1.75,'70717a')
for x in [37,87]:
    screw(x,105,.42*x)
# arms of the yoke, with a return folded just behind the grille
for dx,dy,w,c in [(1,1,9,'12141b'),(0,0,8,'989899'),(0,0,6,'383945'),(-.6,-1,2,'b3b3ae')]:
    line([(x+dx,y+dy) for x,y in [(27,48),(27,73),(30,81),(39,85),(84,85),(94,81),(98,73),(98,48)]],c,w)
for x in (27,98):
    tube(x-4,49,8,21)
# The upper left is clear of the yoke. Keep this cell below 128 in both axes.
im = im.crop((16*k, 36*k, 130*k, 134*k))
save('STAND',2.2,1.7)

begin(88,86)
# A scalloped grille over woven charcoal cloth. The ribs wrap around the capsule.
for x,y,w,h,r,c in [(10,5,69,76,21,'17161c'),(9,3,68,76,21,'737681'),
                    (9,2,66,76,21,'f5ead1'),(10,3,64,74,20,'a29e94'),
                    (11,4,62,71,19,'515258'),(12,5,59,68,18,'242630')]:
    box(x,y,w,h,r,c)
for i in range(8):
    x=21+i*5.7
    y=4.0+.009*(x-39)**2
    line([(x+1,y+.8),(x-1,y+7)],'17171e',2.9)
    line([(x+2,y+1),(x+.5,y+6)],'eeead6',.65)
for j in range(21):
    y=14+j*2.55
    for i in range(22):
        x=15+i*2.45+(j%2)*1.25
        if ((x-42)/29)**4+((y-40)/29)**4<1:
            dot(x,y,.58,'717176' if x<49 else '53535e')
for i in range(8):
    y=12+i*7.45
    t=max(0,abs(i-3.5)-2)**2
    x=10+t*2.8
    r=75-t*1.6
    for dy,w,c in [(2,4.9,'090d15'),(1,4.3,'52525b'),(0,3.5,'afaea7'),(-1,1,'fffbe6')]:
        line([(x,y+dy+2),(x+5,y+dy),(r-11,y+dy),(r-3,y+dy+2),(r,y+dy+4)],c,w)
    line([(x+6,y),(x+19,y)],'eae5d5',2.25)
    line([(r-11,y+.3),(r-3,y+2)],'787884',2.7)
    line([(r-8,y+.2),(r-5,y+1)],'b2b0ae',.7)
for x,w,c in [(32,14,'191a21'),(32,12,'a9a8a1'),(32,2,'f7f5e5'),(34,9,'702624'),(35,7,'c94b32'),(36,1,'e77856')]:
    box(x,9,w,62,1,c)
for y in (15,18,61,64):
    line([(36,y),(41,y)],'efc479',.7)
for r,c in [(8,'303039'),(7,'e6d6aa'),(5.7,'82291f'),(4.6,'401c21')]:
    dot(38.5,40,r,c)
oval(35.5,37,3,1.6,'e48772')
for x in (6,78):
    box(x-3,39,8,13,2,'24232b')
    box(x-3,39,7,11,2,'afaaa0')
    for y in (41,43,45,47):
        line([(x-2,y),(x+2,y)],'363541',1.2)
    screw(x+1,45,.3*x)
arc(10,4,57,39,177,249,'fffbe6',1)
arc(12,50,59,25,76,148,'d4cfb9',2)
save('MIC',1.8,2.6)
begin(12,12)
dot(6,6,4.7,'b62720')
dot(5.5,5.5,3.8,'ed4726')
dot(5,4.5,2.3,'ff9852')
dot(4.5,4,1.1,'fffbc9')
save('AIR')

# Open, dovetailed box. Cassette edges go into the individual slots.
begin(250,116)
poly([(4,16),(18,4),(239,4),(247,16),(247,91),(237,111),(8,111),(4,98)],'342426')
box(6,12,238,95,5,'744335')
poly([(5,17),(18,5),(238,5),(245,16)],'db9a58')
poly([(234,18),(245,14),(245,89),(233,107)],'824738')
for x in range(236,245,2):
    line([(x,18),(x,78+(245-x)*2)],'945333')
box(10,11,226,85,4,'5e362d')
poly([(11,15),(18,9),(234,9),(241,15)],'462f2f')
box(10,16,224,77,3,'28232a')
for x in range(162,235,12):
    box(x,18,10,69,1,'15161c')
    line([(x+1,83),(x+1,21),(x+5,16)],'111217',1.7)
    line([(x+9,22),(x+9,83)],'554443',.8)
for a in (5,155):
    box(a,17,6,76,1,'653e31')
    box(a,17,4,76,1,'c28a51')
    line([(a,18),(a+5,12)],'efb66a',1.9)
    line([(a,19),(a,83)],'eeb977',.75)
# The front edge is lower than the spines.
box(5,83,230,25,2,'52312a')
box(6,84,228,21,1,'a8663b')
box(6,83,228,4,1,'db9555')
for _ in range(73):
    x=rng.uniform(7,221)
    y=rng.uniform(83,105)
    r=min(x+rng.uniform(4,77),233)
    line([(x,y),(x*.5+r*.5,y+rng.uniform(-.7,.7)),(r,y)],rng.choice(['ecaf6d','935732','a16a41','713e29']),.32)
for y in [89,95,101]:
    for x in (6,227):
        box(x,y,7,3,.25,'73412e')
        line([(x,y+3),(x+6,y+3)],'c08353')
line([(6,84),(233,84),(244,72)],'f6c681')
for x in (17,224):
    screw(x,95,x*.84)
# Tarnished label holder.
for x,y,w,h,c in [(153,87,65,18,'502b25'),(152,86,65,18,'dba450'),(154,87,61,16,'815936'),(155,88,59,14,'f1daad')]:
    box(x,y,w,h,1,c)
for x in (151,217):
    dot(x,95,2.3,'775332')
    dot(x-.5,94.3,1.25,'edc37b')
rack=im.copy()

begin(17,76)
poly([(1,8),(6,2),(16,2),(16,68),(12,75),(1,75)],'111317')
box(2,8,10,66,1,'4b4e58')
poly([(2,8),(6,3),(15,3),(11,8)],'747881')
line([(2,13),(2,8),(6,3),(14,3)],'dad6c5',.8)
box(3,12,8,53,.7,'f8efd5')
box(4,16,6,6,.4,'414149')
for j in (17,18,20):
    line([(5,j),(9,j)],'e5e1cd',.5)
for j in (30,45,60):
    line([(5,j),(9,j)],'b4a995',.4)
for x in (4,6,8,10):
    line([(x,68),(x,72)],'11151b',.75)
save('SPINE',0,2.2)

# A paper insert held between the returns of the frame.
begin(160,96)
for x,y,w,h,c in [(5,5,151,87,'27202b'),(3,4,151,86,'595661'),(4,4,148,85,'d1c7a9'),
                  (5,3,146,84,'fff5de'),(6,4,145,82,'f2e7cd')]:
    box(x,y,w,h,2,c)
for y,h,c in [(4,4,'c14a2c'),(8,2,'efb73f'),(10,1,'ffe29f'),(37,.5,'bba87c'),(57,.6,'b2a386')]:
    box(5,y,146,h,0,c)
line([(9,12),(143,12)],'fff9e4')
for x in (4,149):
    box(x-1,22,5,48,1,'2e2a2c')
    box(x-1,21,4,46,1,'976f41')
    box(x,22,1.3,43,0,'e5bd71')
    for y in (25,62):
        dot(x+1,y,1.1,'543622')
rack.alpha_composite(im.rotate(-2.,Image.Resampling.BICUBIC),(0,0))
im=rack
save('RACK',3.2,2.6)
begin(13,16)
line([(3,12),(3,4),(11,2),(11,11)],'463e37',1.5)
line([(3,6),(11,4)],'463e37',1.8)
for x,y in [(3,12),(10,10)]:
    oval(x-3,y-1,5,3,'463e37')
save('SONG')

# Bed repeats between the end castings. Only the strip moves over it.
begin(20,103)
for y,h,c in [(2,98,'1b1a20'),(2,93,'52535b'),(3,3,'989892'),(6,85,'242530'),
              (10,79,'19181e'),(91,2,'777782'),(93,4,'393b42'),(97,1,'24212b')]:
    box(0,y,20,h,0,c)
for x in range(0,20,5):
    line([(x+2,12),(x+2,86)],'30313a',1)
    line([(x+3,12),(x+3,86)],'111217',1.5)
for y in (16,82):
    for j,c in enumerate(['080b11','545457','bcbcb9','777780','282a32']):
        box(0,y+j,20,1,0,c)
save('BED')

begin(26,108)
box(3,3,21,102,5,'13151b')
box(2,1,21,100,4,'9e9b94')
box(3,2,19,98,4,'42414d')
recess(5,10,15,80,3)
tube(6,12,13,76)
for y in (15,76):
    band(5,y,15,8,'b48d49')
    for j in range(6,20,2):
        line([(j,y+1),(j,y+7)],'5b4837',.9)
for y in (6,95):
    screw(12,y,.6*y)
save('ROLLER',1.4,2)

begin(36,24)
for dy,c in [(2.5,'37272480'),(1,'170f11'),(0,'dfaf65')]:
    poly([(1,12+dy),(18,6+dy),(25,12+dy),(17,17+dy)],c)
line([(1,12),(17,7)],'fff3ca',1.5)
line([(1,12),(10,12)],'965323',1)
dot(2,12,1.7,'223b6f')
box(14,4,20,17,3,'1d1920')
box(14,3,19,16,3,'bab7ac')
box(15,4,18,14,2,'862926')
box(15,4,17,11,2,'d45535')
line([(17,5),(29,5)],'ffb972',1.4)
screw(24,10,.8)
save('PEN',1.4,1.6)

# Zero-adjust screw, unclipped needle and calibration marks of the mechanical meter.
begin(154,78)
for x,y,w,h,r,c in [(2,2,151,74,6,'080b11'),(2,1,149,72,5,'797879'),(3,2,147,70,5,'35343d'),
                    (7,5,139,63,5,'101219'),(8,6,137,60,4,'a4967d'),(9,8,134,58,3,'ebd5a2'),
                    (11,10,131,54,2,'f5e3b6')]:
    box(x,y,w,h,r,c)
arc(24,13,104,104,218,308,'403630',1.3)
arc(25,14,102,102,294,320,'c1422c',3)
for i in range(37):
    angle=math.radians(218+i*2.83333)
    coords=[(76+r*math.cos(angle),65+r*math.sin(angle)) for r in (51,46 if i%4==0 else 48)]
    line(coords,'b6351b' if i>=27 else '433933',1.4 if i%4==0 else .85)
for i,s in enumerate(['20','10','7','5','3','1','0','1','3']):
    a=math.radians(218+12.75*i)
    x=76+41*math.cos(a)
    y=65+41*math.sin(a)
    for j,digit in enumerate(s):
        cx=x+4*(j-(len(s)-1)*.5)
        seg=[(0,0,3,0),(3,0,3,3),(3,3,3,6),(0,6,3,6),(0,3,0,6),(0,0,0,3),(0,3,3,3)]
        for z in ["012345","12","01643","01623","5612","05623","056234","012","0123456","012356"][int(digit)]:
            a,b,u,v=seg[int(z)]
            line([(cx+a-1.5,y+b-3),(cx+u-1.5,y+v-3)],"b63b27" if i>6 else "453932",.85)
line([(65,44),(69,53),(73,44)],'413834',1.7)
line([(77,44),(77,51),(79,53),(83,53),(85,51),(85,44)],'413834',1.7)
for x in (14,133):
    screw(x,60,x)
box(55,60,42,10,4,'282731')
screw(76,65,.2)
save('VU',.9,1.8)
begin(4,94)
poly([(1.5,2),(2.5,2),(3,46),(1,46)],'9b301f')
save('POINTER')

# A latched case for the recordings and a ridged, two-position quality selector.
begin(90,68)
for x,y,w,h,r,c in [(5,7,81,56,6,'131314'),(4,5,81,55,5,'764734'),(4,4,81,54,5,'e2ae6e'),
                    (5,5,79,52,4,'a9663b'),(7,6,75,46,2,'71432b'),(8,7,73,44,2,'bb7a42')]:
    box(x,y,w,h,r,c)
for _ in range(80):
    y=rng.uniform(7,54)
    x=rng.uniform(6,73)
    line([(x,y),(min(x+rng.uniform(5,38),82),y-.6)],rng.choice(['82432d','d79b59','874d36']),.45)
for x in [10,64]:
    box(x,3,14,7,1,'453037')
    box(x,3,14,5,1,'be9356')
    line([(x,5),(x+13,5)],'ead98e')
for x,y,w,h,c in [(11,13,67,33,'6e3b25'),(11,12,67,32,'e3b063'),(13,14,63,28,'80552e'),(14,15,61,26,'f6e9c3')]:
    box(x,y,w,h,1,c)
for x in (8,81):
    dot(x,28,1.75,'56372b')
    dot(x-.25,27.5,1,'e8c17b')
box(34,47,22,13,1,'563122')
box(35,47,20,12,1,'b48e4d')
band(37,49,16,6,'dcb577')
box(41,51,8,2,1,'544332')
save('BOX',2,2.4)

begin(88,53)
for x,y,w,h,c in [(5,5,80,45,'19171e'),(4,3,80,44,'acaba4'),(5,4,78,42,'767982'),(6,5,76,39,'383945')]:
    box(x,y,w,h,4,c)
recess(10,25,68,14,3)
box(14,29,60,6,2,'0c0d14')
for x in (22,66):
    line([(x,21),(x,24)],'f3e5c9',1)
save('SELECTOR',1.7,2.4)
# The flaps of a stitched tape wallet. The spine and the stitches repeat, never stretch.
begin(48,48)
for x,y,w,h,r,c in [(1,2,46,46,7,'181a20'),(1,0,46,46,7,'ab7242'),(2,1,44,44,6,'72452b'),
                    (3,2,42,42,5,'603829'),(6,5,36,36,4,'4f2e25'),(7,6,34,34,3,'392727'),
                    (8,7,32,32,2,'37272a')]:
    box(x,y,w,h,r,c)
for j in range(4):
    for x in range(8,40,8):
        line([(x,4),(x+4,4)],'d9b57c',.8)
    im=im.transpose(Image.Transpose.ROTATE_90)
    d=ImageDraw.Draw(im)
group.nine('WALLET',im.resize((48,48),Image.Resampling.LANCZOS),(12,12,12,12),repeat=True)
begin(18,36)
for y,h,c in [(5,25,'1d171c'),(4,24,'836443'),(6,19,'27222a'),(7,16,'584338')]:
    box(0,y,18,h,2,c)
band(1,11,16,6,'c59a5f')
line([(1,13),(16,13)],'f2cca3',1)
line([(4,13),(13,13)],'916d41',.65)
save('HINGE',.7,1.8)
group.save()
