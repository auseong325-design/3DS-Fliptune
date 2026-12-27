# SPDX-License-Identifier: MIT
"""Clear Case. Print the board, populate it, then cast the ribs and button wells.
The layers are drawn analytically at four samples per axis. No ray pass.
"""
import sys
from pathlib import Path
import math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, tint, star

S = 4
WHITE, BLACK, GOLD = '#ebfff5', '#102f32', '#fbd483'
STEEL = ['#526063', '#fffff6', '#a6c0b9', '#637678', '#dce6cf']
MILK = ['#f9ffff', '#e1fff5', '#b4ece0', '#74c9be']


class Print:
    def __init__(self, w, h, colour=None):
        self.im = Image.new('RGBA', (w*S, h*S), colour)
        self.d = ImageDraw.Draw(self.im, 'RGBA')

    def done(self):
        return self.im.resize(tuple(a//S for a in self.im.size), Image.Resampling.LANCZOS)

    def place(self, other, x, y, drop=0):
        here = (round(x*S), round(y*S))
        if drop:
            blurred = Image.new('RGBA', (other.im.width+S*16, other.im.height+S*16))
            blurred.paste('#062329c0', (S*8, S*8, S*8+other.im.width, S*8+other.im.height), other.im.getchannel('A'))
            self.im.alpha_composite(blurred.filter(ImageFilter.GaussianBlur(S*drop*.55)),
                                    (here[0]+round((drop*.65-8)*S), here[1]+round((drop-8)*S)))
        self.im.alpha_composite(other.im, here)

    def line(self, pts, c, w=1):
        self.d.line([(round(x*S), round(y*S)) for x,y in pts], c, max(1, round(w*S)), joint='curve')

    def poly(self, pts, c):
        self.d.polygon([(round(x*S), round(y*S)) for x,y in pts], c)

    def box(self, x, y, w, h, c, r=0, vertical=True):
        if isinstance(c, list):
            a, b = round(w*S), round(h*S)
            strip = Image.new('RGB', (1, len(c)))
            for i, col in enumerate(c):
                strip.paste(col, (0, i, 1, i+1))
            if not vertical:
                strip = strip.transpose(Image.Transpose.TRANSPOSE)
            face = strip.resize((a,b), Image.Resampling.BICUBIC)
            mask = Image.new('L', (a,b))
            ImageDraw.Draw(mask).rounded_rectangle((0,0,a-1,b-1), round(r*S), fill=255)
            self.im.paste(face, (round(x*S),round(y*S)), mask)
        else:
            self.d.rounded_rectangle((round(x*S),round(y*S),round((x+w)*S)-1,round((y+h)*S)-1), r*S, c)

    def disk(self, x, y, r, c):
        self.box(x-r,y-r,2*r,2*r,c,r)

    def frame(self, x, y, w, h, r=5):
        for i,c in enumerate(('#226961','#b7f9ec','#f0fff8','#50b8aa','#347f7d','#87dcd0')):
            self.d.rounded_rectangle(tuple(round(k*S) for k in (x+i,y+i,x+w-i,y+h-i)),
                                     max(0,r-i)*S, outline=c, width=S)

    def via(self,x,y,r=2):
        self.disk(x,y,r+.5,'#164a40')
        self.disk(x,y,r,GOLD)
        self.disk(x,y,r*.49,BLACK)

    def screw(self,x,y,angle=.3):
        for r,c in [(9,'#236a65'),(8.3,MILK),(7.4,'#3a928a'),(6.2,'#8fe0ca'),(5.3,BLACK),(4.6,STEEL)]:
            self.disk(x,y,r,c)
        for a in (angle,angle+math.pi/2):
            dx,dy = 2.7*math.cos(a),2.7*math.sin(a)
            self.line([(x-dx,y-dy+.6),(x+dx,y+dy+.6)],WHITE,1.4)
            self.line([(x-dx,y-dy),(x+dx,y+dy)],'#22393b',1.6)

    def silk(self,x,y,t):
        alphabet = {'R':'75655','7':'71122','C':'74447','1':'26227','2':'71747','3':'71717',
                    'I':'72227','4':'55711','8':'75757','5':'74717','0':'75557','6':'74757'}
        for i,c in enumerate(t):
            for j,row in enumerate(alphabet[c]):
                for k in range(3):
                    if int(row)&(4>>k):
                        self.box(x+4*i+k,y+j,1,1,'#c0e5c2')

    def chip(self,x,y,n=6,h=15):
        w = 4*n+2
        self.box(x+1,y+2,w+2,h+2,'#103832',2)
        for i in range(n):
            self.box(x+2+i*4,y-3,2.3,h+6,STEEL,.5)
        self.box(x,y,w,h,'#11232a',1)
        self.box(x+.6,y+.4,w-1.2,h-2,['#526465','#27363d','#26323a'],1)
        self.disk(x+3.5,y+3.5,1.4,'#18252b')

    def smd(self,x,y):
        self.box(x,y+1,10,4,BLACK,.7)
        self.box(x,y,10,4,STEEL,.7)
        self.box(x+2.2,y-.2,5.6,4.3,['#617174','#282a30'],.5)

    def trace(self,pts,w=1.6):
        self.line(pts,'#123f38',w+1)
        self.line(pts,'#53a47a',w)
        for x,y in [pts[0],pts[-1]]:
            self.via(x,y,1.6)

    def rib(self,x,y,w,h):
        self.box(x+1,y+1,w,h,'#286a63',1.5)
        self.box(x,y,w,h,['#397b78','#baf9e7','#559e98','#8be5cf'],1.5,h<w)


def key(w,h,down=False,live=False,r=6):
    # Dark lip, silicone skirt, curved face and a mould line just below the top.
    k = Print(w+8,h+8)
    x,y = 4,4
    k.box(1,1,w+6,h+7,'#245b56',r+3)
    k.box(2,2,w+4,h+5,['#488e89','#b4fdeb','#eafff6'],r+2)
    k.box(3,3,w+2,h+3,'#133c3c',r+1)
    k.box(x,y+1,w,h+1,'#6d341a' if live else '#53817a',r)
    deep = 2 if h>36 else 1
    y += deep if down else -deep
    k.box(x,y,w,h+1,['#ffe0a4','#db5b1b','#a43d14'] if live else ['#fcfff3','#b4cec2','#799c95'],r)
    k.box(x+.7,y+.5,w-1.4,h-1.4,['#ffca79','#ff9c41','#f87f2d','#e76320'] if live
          else ['#fffff6','#f7f9e9','#e7eee0','#d1e2d6'],r-.5)
    k.box(x+r,y+1.1,w-2*r,.8,'#ffe3a4' if live else '#ffffff',.4)
    if h>36:
        # The moulded dome compresses at the shoulder under a thumb.
        shade=Print(w+8,h+8)
        for j in range(8):
            c='#82442312' if live else '#104f4d12'
            a=j*.48
            shade.d.rounded_rectangle(tuple(round(v*S) for v in (x+a,y+a,x+w-a,y+h-a)),
                                      radius=round((r-a)*S),outline=c,width=3)
        if down:
            shade.box(x,y,w,h,'#15283136',r)
        else:
            shade.poly([(x+6,y+9),(x+11,y+5),(x+w-9,y+5),(x+w-4,y+8),
                        (x+w-24,y+h*.26),(x+18,y+h*.4),(x+6,y+h*.38)],'#fffce626')
        k.place(shade,0,0)
        for j in (-1,0,1):
            k.box(x+w/2+j*4-1,y+h-7,2,1.6,'#d76524' if live else '#a4bdb3',.8)
            k.box(x+w/2+j*4-1,y+h-6,2,.7,'#ffb050' if live else '#f7fff1',.35)
    return k


def lcd(p,x,y,w,h):
    p.box(x-2,y-1,w+4,h+4,'#93e0ce',5)
    p.box(x-1,y-2,w+3,h+4,'#357672',5)
    p.box(x,y,w,h,['#0d272c','#264441','#406660'],4)
    p.box(x+2,y+2,w-4,h-4,['#a2bdb3','#d2e8db','#beded0'],2)


def board(w,h):
    return Print(w,h,'#164e3e')


def lower(g):
    p = Print(320,240)
    p.box(0,0,320,240,['#266158','#449a88','#2f7d71','#276c60'])
    p.frame(-3,18,325,224,13)
    for x in (13,307):
        p.rib(x-2,78,4,125)
        for y in (91,190):
            p.screw(x,y,(x+y)*.05)
    for x in (31,235):
        for i in range(3):
            p.trace([(x+4*i,71),(x+4*i,87),(x+10+4*i,93),(x+10+4*i,132)])
        p.chip(x-6 if x==31 else x+39,82,5,11)
        p.silk(x+38 if x==31 else x+1,84,'IC3' if x==31 else 'IC4')
        p.smd(x+38 if x==31 else x+1,92)
        for i in range(3):
            p.trace([(x+4*i,150),(x+4*i,167),(x+14+4*i,177),(x+42+4*i,177)])
        p.smd(x+46,167)
        p.smd(x+46,174)
    for x in (46,122,198,274):
        p.trace([(x-9,211),(x-9,186),(x+6,171)])
    for x in (100,220):
        p.rib(x-2,72,4,110)
        p.via(x,89,3)
        p.via(x,174,3)
    # Twin gates from the controls to the LCD connector.
    for x in (56,160,264):
        p.line([(x,123),(x,70)],'#185049',5)
        p.line([(x,123),(x,70)],'#f0b266',3)
    for x in (46,122,198,274):
        p.line([(x,211),(x,190),(160,190),(160,164)],'#194440',5)
        p.line([(x,211),(x,190),(160,190),(160,164)],'#e8ac63',3)
    for x in (46,122,160,198,274):
        p.via(x,190,3)
    # The clear front is thicker at the gates and around openings.
    veil = Print(320,240,'#94ffdf42')
    veil.poly([(62,26),(105,26),(52,237),(9,237)],'#e7fff632')
    veil.poly([(110,26),(115,26),(62,237),(57,237)],'#e7fff637')
    p.place(veil,0,0)
    lcd(p,9,33,302,45)
    for x,w,h in [(56,68,52),(160,90,76),(264,68,52)]:
        p.frame(x-w/2-7,134-h/2-7,w+14,h+15,15)
    g.sprite('G_PLAY',p.done(),fmt='etc1')
    for name in ['G_LIST','G_KEYS','G_SEARCH']:
        p = board(320,240)
        p.frame(-1,19,321,223,11)
        if name=='G_LIST':
            lcd(p,8,30,304,23)
            lcd(p,7,203,306,33)
            for x,d in [(11,1),(309,-1)]:
                for j in range(4):
                    sx=x+d*j*4
                    p.trace([(sx,53),(sx,95+j*18),(sx+d*14,109+j*18),(sx+d*14,203)])
                    p.box(sx+d*14-1,194,2,8,GOLD)
                p.smd(x+7*d,77)
                p.smd(x+7*d,84)
            p.chip(28,176,4,11)
        elif name=='G_SEARCH':
            # Contacts and return traces under the translucent keypad.
            for i in range(10):
                x=20+i*31
                p.trace([(x-4,40),(x-4,173),(x+2,179),(x+2,207)])
                for y in (74,108,142,176):
                    p.via(x,y,4)
            for x in (16,303):
                p.rib(x-4,58,8,137)
                p.screw(x,107)
            lcd(p,7,30,306,26)
            lcd(p,7,203,306,33)
        else:
            lcd(p,6,29,308,207)
            for i in range(2):
                p.rib(2+i*312,34,4,197)
        g.sprite(name,p.done(),fmt='etc1')

    def nine(n,p,k=9):
        g.nine(n,p.done(),(k,)*4,page='ui',fmt='rgba8')

    for n,down in [('KEY',False),('KEY_DOWN',True),('GOLD',False)]:
        nine(n,key(24,20,down,n=='GOLD',4))
    for n,col in [('PLATE',MILK),('DARK',['#124d42','#143c3b']),('SLOT',['#799d91','#cce2d5'])]:
        p=Print(36,32)
        p.box(2,2,33,30,'#153e3d',5)
        p.box(3,3,30,26,col,4)
        if n!='SLOT':
            p.frame(1,1,33,29,6)
        nine(n,p,7)
    for n,col in [('PAD',['#ffe2a2','#e7b85d','#d89946']),('SILK',['#195844','#134738']),('PIN',['#266955','#175341'])]:
        p=Print(36,20)
        p.box(0,0,36,20, '#f8dfa1' if n=='PAD' else '#85b99b',3)
        p.box(1,1,34,18,col,2)
        for x in (0,34):
            p.box(x,7,2,6,BLACK)
        nine(n,p,5)
    for n,w,h,r in [('BIG',90,76,12),('SIDE',68,52,10),('ROUND',22,21,6)]:
        for down in (False,True):
            g.sprite(n+('_DOWN' if down else ''),key(w,h,down,n!='SIDE',r).done(),page='ui',fmt='rgba8')
    for i,n in enumerate(('TAB','TAB_ON','TAB_DOWN')):
        p=Print(64,28,BLACK)
        p.box(1,3-i%2,62,28,MILK if i==1 else ['#44877a','#21564e','#133e3c'],5)
        p.box(6,4,52,1,WHITE if i==1 else '#70ac9d')
        if i==1:
            p.box(9,25,46,3,'#ff973f')
        g.sprite(n,p.done(),page='ui',fmt='rgba8')
    p=Print(16,16)
    p.disk(8,8,7.5,BLACK)
    p.disk(8,7.5,6.5,STEEL)
    p.disk(8,7.5,5,'#fbfff2')
    p.disk(8,7.5,2.5,'#ed7428')
    g.sprite('KNOB',p.done(),page='ui',fmt='rgba8')
    p=key(17,9,False,True,3)
    p.box(5,7,15,2,'#723812')
    g.sprite('FADER',p.done(),page='ui',fmt='rgba8')
    for n in ('LAMP','POST','JUMP'):
        p=Print(14,16)
        p.box(1,3,12,11,BLACK,1)
        p.box(2,3,10,9,STEEL,1)
        if n=='JUMP':
            p.box(1,1,12,12,['#ffcf75','#ff7a28','#ce481f'],2)
            p.box(4,4,6,4,'#91391e',1)
        else:
            p.disk(7,7,5,'#254036')
            p.disk(7,7,4,['#ffffbe','#9fff46','#16d957'] if n=='LAMP' else ['#d6ac54','#f3d897','#a26a2e'])
            p.disk(7,7,1.8,'#fffed0' if n=='LAMP' else '#433427')
        g.sprite(n,p.done(),page='ui',fmt='rgba8')
    g.sprite('BLANK',np.ones((4,4,4)),page='ui',fmt='rgba8')
    g.sprite('SPOT', tint(spot(),(4,34,34)),page='ui',fmt='rgba8')
    signs=starter()
    arrow=Big(32,26).poly([(2,4),(14,13),(2,22)]).poly([(14,4),(26,13),(14,22)]).round(26,4,30,22,1).done()
    signs.update(S_PLAY=Big(34,38).poly([(4,3),(30,19),(4,35)]).done(),
                 S_PAUSE=Big(34,38).round(6,5,14,33,1.6).round(20,5,28,33,1.6).done(),
                 S_NEXT=arrow,S_PREV=arrow[:,::-1],STAR=star(7.6,3.8,17),
                 TEST=Big(6,6).oval(0.5,0.5,5.5,5.5).oval(2,2,4,4,0).done(),
                 DOT=Big(10,10).oval(1,1,9,9).oval(3,3,7,7,0).done())
    for n,a in signs.items():
        g.sprite(n,tint(a,(255,255,255)),page='ui',fmt='rgba8')


def circuitry():
    p=board(416,240)
    # Ground plane, bus from the flex connector, contacts to the cell and the driver ICs.
    for k in range(6):
        d=k*4
        p.trace([(264+d,99),(264+d,47+d),(288+d,23+d),(325+d,23+d)])
        p.trace([(180-d,168),(225-d,168),(241-d,152),(241-d,122)])
        p.trace([(301-d,212),(286-d,227),(147-d,227)])
        p.trace([(368-d,167),(390-d,145),(390-d,79),(375-d,64)])
        p.trace([(41+d,115),(41+d,65),(81+d,25),(125+d,25)])
    for x,y in [(88,159),(35,54),(142,37),(383,48),(254,143),(365,96),(215,186)]:
        p.chip(x,y)
    for x,y in [(255,174),(264,22),(370,29),(376,67),(177,162),(26,162),(66,215),(80,215),
                (263,147),(263,155),(226,216),(237,216),(255,204),(363,128),(362,140),(363,151)]:
        p.smd(x,y)
    for x,y,t in [(223,205,'IC3'),(265,166,'R7'),(361,20,'R4'),(215,171,'C12')]:
        p.silk(x,y,t)
    for i in range(11):
        p.box(109+4*i,16,2,17,GOLD,1)
    p.screw(340,84)
    p.screw(285,92)
    return p


def capacitor(p,x,y,r):
    c=Print(24,28)
    c.disk(12,15,r+1,BLACK)
    c.box(12-r,10,2*r,8,['#16395b','#308291','#174865','#072c55'],1,False)
    c.disk(12,11,r,'#0f3946')
    c.disk(12,10,r,['#337694','#0f3648'])
    c.disk(12,10,r-1.6,STEEL)
    for d in (-1,1):
        c.line([(9,10+3*d),(15,10-3*d)],'#4f676a',.8)
    p.place(c,x-12,y-10,4)


def cell():
    p=Print(166,52)
    p.box(0,0,166,52,'#194c46',6)
    p.box(2,2,162,48,'#112a2b',6)
    p.box(5,7,5,38,STEEL,1,False)
    for i in range(5):
        x=9+i*3
        p.line([(x,13),(x+5,39)],'#709998',2.3)
        p.line([(x,13),(x+5,39)],'#eef9e7',1.)
    p.box(151,8,6,36,STEEL,2,False)
    p.box(146,19,7,14,STEEL,1)
    p.box(25,5,123,42,STEEL,3)
    p.box(27,5,91,42,['#172d3c','#487a84','#80bdbe','#326272','#214455','#0d202c','#426d74'],2)
    p.box(111,5,34,42,['#b96721','#ffbe61','#ffdc94','#ef8c34','#9c4217','#512d21','#a65a21'],1)
    p.box(114,5,2,42,STEEL)
    p.box(34,23,12,3,WHITE)
    p.box(124,23,13,3,'#693812')
    p.box(129,18,3,13,'#693812')
    for i in range(3):
        x=56+i*10
        p.poly([(x,34),(x+9,15),(x+16,15),(x+7,34)],'#bbe4d4')
    # Short scrape through the cell wrapper where the retaining spring skidded.
    p.line([(33,37),(41,35),(51,31),(55,30)],'#234857',1.7)
    p.line([(33,36),(41,34),(53,30)],'#abd2c8',.75)
    p.box(57,17,30,1,'#dbf2d7')
    p.box(62,30,16,1,'#68a8aa')
    return p


def drive():
    p=Print(416,240)
    p.place(cell(),21,171,4)
    # Clock crystal in an oval can.
    p.box(107,162,48,10,BLACK,5)
    p.box(108,161,46,10,STEEL,5)
    p.box(111,162,39,7,['#f2f3df','#8da3a4','#adbfb9'],3)
    for i in range(2):
        p.box(184,176+i*6,10,3,STEEL)
        pts=[(187,178+6*i),(197,178+6*i),(212+5*i,163+6*i),(212+5*i,153)]
        p.line(pts,BLACK,5)
        p.line(pts,['#e65832','#436064'][i],3.2)
    # Translucent amber tape holds the repaired lead against the board.
    tape=Print(20,19)
    tape.poly([(2,1),(16,7),(15,9),(18,11),(14,18),(1,11)],'#ffb540c0')
    tape.line([(3,2),(14,7),(13,8),(16,11)],'#ffedac',1)
    tape.line([(4,8),(11,10),(13,13)],'#c2711f',.8)
    p.place(tape,192,165,1.5)
    for x,y,r in [(201,196,9),(204,215,8),(233,42,7),(368,43,9),(249,212,7),(270,193,9)]:
        capacitor(p,x,y,r)
    # Twin rails and the threaded drive, seen through the disc.
    p.box(299,112,47,116,'#0d3033',7)
    p.box(301,114,43,111,['#4c7075','#2a4c50'],6)
    p.box(312,126,21,91,'#16353b',4)
    for x in (303,336):
        p.box(x,124,6,94,STEEL,2,False)
    for i in range(24):
        p.line([(336,134+i*3),(342,131+i*3)],'#456167',1.2)
    p.box(300,215,45,9,STEEL,3)
    p.box(308,215,29,9,'#345055',2)
    for x in (305,340):
        p.via(x,219)
    p.disk(322,116,30,BLACK)
    p.disk(322,114,28,STEEL)
    p.disk(322,114,23,'#244949')
    for x in [360,366]:
        p.line([(350,206),(x,206),(x,183),(380,169)],'#de7937' if x==360 else BLACK,3)
    return p


def disc():
    # Shallow diffraction bands on silver. The outer and inner moulding rings stay clear.
    y,x=(np.mgrid[:190*S,:190*S]+.5)/S-95
    r=np.hypot(x,y)
    a=np.arctan2(y,x)
    base=1+.12*np.sin(3*a)+.035*np.sin(r*3.8)+.03*np.sin(r*1.4)
    rgb=base[:,:,None]*np.array([170,209,207])
    for angle in (-1.18,1.94,-.2,2.94):
        offset=np.angle(np.exp(1j*(a-angle)))
        for j in range(3):
            rgb[:,:,j]+=85*np.exp(-((offset-.14*(1-j))/.14)**2)-51*np.exp(-((offset+.15*(1-j))/.17)**2)
    rgb+=np.maximum(0,np.sin(2*a+.2))[:,:,None]**10*44
    p=Print(190,190)
    alpha=np.where((r<93)&(r>24),np.where(r<91,139,233),0)
    p.im=Image.fromarray(np.uint8(np.clip(np.dstack((rgb,alpha)),0,255)))
    p.d=ImageDraw.Draw(p.im)
    for radius,col,thickness in [(93,'#dcfcf6',1),(91,'#629c9ba0',1),(86,'#d7efef90',.5),
                                  (28,'#556d80b0',1),(24,'#c3ebe5',1.5),(20,'#ace3d7b0',2)]:
        p.d.ellipse(tuple((95+d*radius)*S for d in (-1,-1,1,1)),outline=col,width=round(thickness*S))
    for i in range(32):
        a=.067*i
        p.line([(95+r*math.cos(a),95+r*math.sin(a)) for r in (29,32)],'#34566799',.7)
    return p

def optics(g):
    p=Print(52,30)
    p.box(1,3,50,26,BLACK,4)
    p.box(2,2,48,24,STEEL,3)
    p.box(6,4,40,19,'#19333b',2)
    for x in (4,39):
        p.box(x,7,9,14,['#c35a24','#ffd991','#db7424','#8e301d'],1)
        p.box(x,10,9,1,GOLD)
    p.disk(26,13,11,'#0f242b')
    p.disk(26,13,9,STEEL)
    p.disk(26,13,8,['#070c30','#4215eb','#1198ff','#c1ffff'])
    p.disk(24,10,2.5,'#e0ffff')
    g.sprite('PICKUP',p.done())
    p=Print(42,42)
    for r,c in [(20,BLACK),(18,STEEL),(16,'#394950'),(14,'#132533'),(11,STEEL),(7,'#224448'),(5,STEEL)]:
        p.disk(21,21,r,c)
    for i in range(3):
        a=i*math.tau/3
        p.disk(21+14*math.cos(a),21+14*math.sin(a),2,'#8fb5a7')
    g.sprite('CLAMP',p.done())
    p=Print(42,42)
    for r,c in [(20,'#172a2d'),(19,['#6c8383','#2d4348','#1f3439','#789293']),
                (17,'#233237'),(15,['#162629','#445c62','#7e9290']),(9,BLACK),(8,STEEL)]:
        p.disk(21,21,r,c)
    g.sprite('CONE',p.done())
    p=Print(60,60)
    for r,c in [(29,BLACK),(27,STEEL),(23,'#163034')]:
        p.disk(30,30,r,c)
    for a in (.78,2.35,3.92,5.49):
        p.via(30+25*math.cos(a),30+25*math.sin(a),2)
    g.sprite('SPEAKER',p.done())
    g.sprite('DISC',disc().done(),fmt='etc1a4')
    p=Print(18,18)
    p.disk(9,9,9,BLACK)
    p.disk(9,9,8,STEEL)
    p.disk(9,9,7,BLACK)
    p.disk(9,9,6.2,['#d9ffae','#baff40','#57ff2c','#46b038'])
    p.disk(6,6,1.5,WHITE)
    g.sprite('LED',p.done())
    # A thick glancing edge and two broad reflections, separate from the board.
    p=Print(26,240)
    p.rib(7,0,10,240)
    for j,y in enumerate((49,193)):
        p.rib(12,y-2,14,5)
        p.screw(15,y,.4+j)
    for x,y in [(10,65),(9,71),(11,74)]:
        p.line([(x,y),(x+.75,y+13)],'#397b76',.7)
        p.line([(x+1,y),(x+1.8,y+12)],'#caffea',.7)
    g.sprite('EDGE',p.done())
    p=Print(416,10)
    p.rib(1,1,414,8)
    g.sprite('SEAM',p.done(),fmt='etc1a4')


def screen():
    p=Print(266,143)
    # LCD bonded to flex; parallel conductors bend back into a locking connector.
    p.box(232,55,30,44,'#17363a',2)
    p.box(234,58,26,38,STEEL,1,False)
    p.box(209,62,46,30,['#8d461f','#db702a','#ffd572','#c46123','#7b361a'],1,False)
    for j in range(9):
        p.line([(216,65+j*3),(254,65+j*3)],'#ffd978',.8)
    p.box(251,58,6,38,['#fff7cd','#b7bda7','#647877'],1,False)
    p.box(4,7,227,132,BLACK,7)
    p.box(1,1,228,134,['#678980','#18383c','#163334','#2d5b58'],7)
    p.box(3,2,224,130,'#13282c',6)
    p.box(6,5,218,124,['#a5bbac','#ddf1dc','#c3dfcf','#b3cec1'],3)
    for x in (8,217):
        p.box(x,133,6,2,STEEL)
    return p


def assemble(g):
    g.sprite('WALL',circuitry().done(),fmt='etc1')
    d=drive().done()
    for name,box in [('POWER',(10,150,287,240)),('GEAR',(289,79,385,231)),
                     ('BANK',(222,30,246,61)),('FILTER',(355,28,385,64))]:
        g.sprite(name,d.crop(box),fmt='etc1a4')
    g.sprite('LCD',screen().done(),fmt='etc1a4')
    optics(g)



def accessories(g):
    p=Print(22,18)
    p.chip(2,4,4,10)
    g.sprite('IC',p.done(),page='ui',fmt='rgba8')
    p=Print(28,114)
    p.box(0,0,28,114,'#18533e',2)
    p.box(4,1,20,112,['#7c9990','#b4ccbe','#809a97'],2,False)
    for y in range(9,106,12):
        w=24 if y==57 else 16
        p.box(14-w/2,y,w,1,BLACK)
    p.box(10,6,8,102,BLACK,2)
    p.box(12,8,1,98,'#966a44')
    for y in [4,110]:
        for x in [7,21]:
            p.disk(x,y,1.7,STEEL)
    g.sprite('RAIL',p.done())
    p=Print(12,6)
    p.box(0,1,12,4,STEEL,1)
    p.box(1,0,10,6,'#202628',1)
    p.box(2,0,8,5,['#adadad','#ffffff','#ffffff','#bcbcbc'],1)
    g.sprite('DIODE',p.done(),page='ui',fmt='rgba8')


    # Eight exposed pads where the package is missing.
    p=Print(124,72)
    p.box(0,0,124,72,'#164e3e')
    for side in (-1,1):
        for j in range(4):
            y=17+13*j
            x=62+side*33
            p.trace([(x,y),(x+side*10,y),(x+side*18,y+(-6 if j<2 else 6)),(x+side*24,y+(-6 if j<2 else 6))])
            p.box(x-7,y-4,14,8,'#122f33',2)
            p.box(x-6,y-3,12,6,STEEL,1.8)
            p.disk(x,y,3,STEEL)
    p.line([(57,9),(40,9),(40,63),(84,63),(84,9),(67,9)],'#daefcc',1.4)
    p.line([(57,9),(57,12),(60,15),(64,15),(67,12),(67,9)],'#daefcc',1.4)
    p.disk(46,16,2,WHITE)
    p.silk(56,34,'IC3')
    g.sprite('EMPTY',p.done(),fmt='etc1')
    p=board(64,64)
    for i in range(5):
        x=17+i*7
        p.trace([(x,18),(x,11),(x+6,5)])
        p.trace([(x,44),(x,52),(x-6,58)])
    p.chip(13,17,9,29)
    p.line([(20,32),(24,32),(28,26),(32,38),(36,24),(40,33),(45,33)],GOLD,2)
    g.sprite('SLEEVE',p.done(),fmt='rgb565')
    # A parts bin in ribbed, translucent green plastic, gold contacts through the wall.
    p=Print(256,128)
    for y in [0,64]:
        p.box(0,y,256,64,['#aff7e8','#338c7c','#5cbe9e','#14574e'])
        for x in range(5,255,11):
            p.rib(x,y+4,6,56)
        for x in range(25,241,22):
            p.box(x,y+18,9,34,['#23665b','#dfca86','#92763c'],1)
        for k in [0,52]:
            p.rib(0,y+k,256,9)
        for x in (60,195):
            p.screw(x,y+21)
    g.texture('BOX_SIDE',p.done(),fmt='etc1',mips=True)
    g.mesh('BOX',*crate_mesh(gloss=.23))
    # The cartridge box rides on two slotted supports in the board.
    p=circuitry()
    for x in (52,329):
        p.box(x,24,35,189,'#0d3534',7)
        p.rib(x+2,23,31,185)
        p.box(x+8,43,18,142,'#133933',3)
        for y in range(48,184,9):
            p.box(x+9,y,16,5,GOLD,1)
        for y in (34,197):
            p.screw(x+17,y,.05*y)
    p.rib(0,118,416,8)
    for x,y in [(25,86),(25,108),(381,178),(374,198)]:
        capacitor(p,x,y,9)
    for x in (101,272):
        p.box(x,116,42,19,BLACK,4)
        p.box(x+1,114,40,17,STEEL,4)
        p.box(x+5,116,32,10,'#487571',3)
    for x in (7,398):
        p.rib(x,0,11,240)
    g.sprite('ROOM',p.done(),fmt='etc1')



def draw():
    g=pack.Group('clear')
    lower(g)
    assemble(g)
    accessories(g)
    g.save()


if __name__=='__main__':
    draw()
