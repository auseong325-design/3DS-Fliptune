# SPDX-License-Identifier: MIT
"""The kiosk looks east along the shore. All distances in LCD points."""
import math
from paint import Art, screw, sparkle, chrome, ink, white, rand, rng


def sea(a):
    a.box(0,0,416,91,['236797','287fbc','60b9dd','96dded','e1f8ed'])
    for x,y,w,h in [(193,71,42,11),(395,65,80,27),(330,76,49,6),(96,66,77,29)]:
        for j,c in enumerate(['82c8ec','d1effb','fffef0']):
            for i in range(25):
                k=rand(-1,1)
                r=h*(1-abs(k))**.72
                a.oval(x+w*k,y-r*(.22+j*.14),rand(5,19),r*rand(.3,.93)+1,c)
        for i in range(14):
            a.oval(x+rand(-w,w),y+rand(-3,3),rand(3,18),rand(.3,1.5),'e1f6fe')
    a.poly('4191b4',0,92,0,76,76,66,143,74,154,78,169,79,178,84,189,82,221,90,230,91)
    a.poly('216d96',0,91,0,78,160,83,177,87,193,86,210,91)
    a.box(0,90,416,97,['155579','147fa0','23a6ad','6ad7c2','c6f1d9'])
    a.box(0,89,416,.75,white)
    for i in range(530):
        y=rand(91,160)
        a.oval(rand(0,416),y,rand(.4,6.2),rand(.1,.46),rng.choice(['9af9eb','d7fffb','0e9fc1','1794b9']))
    for j in (108,125,147):
        for x in range(0,416,2):
            y=j+2.5*math.sin(x*.051+j)+math.sin(x*.2+j)
            a.oval(x,y+1.5,2.3,1,'2ca7b0')
            a.oval(x,y,rand(1,5),rand(.3,1.6),'e5fff7')
    a.box(0,162,416,78,['fff1c9','f4d593','ffe6b2','e8b67a'])
    for _ in range(1550):
        a.oval(rand(0,416),rand(162,240),rand(.25,1.15),rand(.12,.55),rng.choice(['e9a25f','fffbe2','de945f','ffdd8d']))


def wall():
    a=Art(416,240)
    sea(a)
    # The left edge of the shop casts a cool shadow across the sand.
    a.poly('74a4b4',0,173,123,164,285,191,103,207,0,201)
    for x in range(-9,160,24):
        a.box(x,0,24,174,'184567')
        a.box(x+.5,0,22,172,['19608a','398eb3','64bbcd','53b6bb','098990'])
        a.box(x+1,0,1.25,172,'a1dfe2')
        for _ in range(36):
            u=x+rand(1,22)
            y=rand(15,167)
            a.line(rng.choice(['459fb8','3f8dab','5abec9']),.4,u,y,u+rand(-.85,.85),y+rand(2,13))
    a.box(155,0,8,175,'096681')
    a.box(155,0,3,174,'ffedbb')
    a.box(0,165,164,12,['ffffd7','ebb467','ad5830'])
    a.box(0,176,163,2,'613836')
    for x in range(-12,185,21):
        color=['fff9bd','d6d5bf','d3a579'] if x%2 else ['ffb952','f9682e','b33b25']
        a.box(x+1,0,21,41,'144967',8)
        a.box(x,-8,21,44,color,7)
        a.line('fffbc8',.7,x+1,0,x+1,25)
    # Ribbed handle, with two posts behind the top edge of the set.
    a.line('003d50',5,223,142,180,44)
    a.line('96bbcc',3.5,222,142,179,44)
    a.line('fffff9',1,221,142,178,44)
    a.line('004560',2.5,204,101,177,40)
    a.line('ffffe3',1,203,101,176,40)
    a.oval(177,39,3.4,4,'17364a')
    a.oval(176.5,38.5,2,2.6,'fbfbdb')
    a.box(246,113,125,36,ink,8)
    a.box(249,116,119,32,'75ced3',6)
    a.box(252,119,113,30,'25959e',4)
    a.box(255,122,107,31,'58d6cd',3)
    a.line('fff9cf',1,251,115,364,115)
    for x in range(266,353,4):
        a.line('167687',1,x,117,x,120)
    radio(a)
    bottle(a)
    return a.done(2.4).convert('RGB')


def radio(a):
    a.oval(242,226,160,10,'ba8051')
    a.oval(244,225,150,8,'7d503e')
    for x,w in [(205,30),(354,21),(379,11)]:
        a.box(x,125,w,12,chrome,3)
        for i in range(x+2,x+w-1,2):
            a.line('183e55',.65,i,126,i,130)
    # Squared ends of a pocket receiver in an orange rubber jacket.
    a.box(90,131,313,99,'754028',17)
    a.box(88,128,314,100,['ffe985','ffaf27','ff9313','ff8913','de420b'],16)
    a.box(89,129,312,96,['fffad8','ffce4c','ffa11c','ff6f10','c34213'],16)
    a.box(91,131,308,92,['f8b73d','fcc755','faa032','f38226','d85c21'],15)
    a.line('fffdd8',1,102,131,385,131)
    for x in (100,390):
        for y in (141,216):
            screw(a,x,y,2.35)
    # The speaker sits behind a separate punched plate.
    a.oval(141,177,41,41,'ffde71')
    a.oval(141,176,40,40,'963b15')
    a.oval(141,176,38.5,38.5,'015069')
    a.oval(141,176,37,37,'96e3d2')
    a.oval(141,176,36,36,'052d3d')
    a.box(183,137,202,82,'ffde64',9)
    a.box(183,136,202,81,'9c3e0f',9)
    a.box(185,138,198,78,chrome,8)
    a.box(187,140,194,74,'00394a',6)
    a.box(189,142,190,70,['6bc4c2','dffff1','f3fff6','cff9e9','93e1d5'],4)
    a.box(191,197,186,13,'074d61',2)
    for x in range(195,376,4):
        a.box(x,199,.85,7 if (x-195)%20==0 else 3,'f8ffe9')
    # Rubber corner guard and grip slots on the tuning side.
    a.line('b75620',1.5,397,149,397,207)
    for j in range(8):
        y=156+6*j
        a.box(388,y,7,1,'be591e')
        a.box(388,y+1,7,1,'ffca69')
    a.line('fffad6',.7,193,145,368,145)
    # A narrow bank of wet sand buries the lower edge.
    bank=[]
    for x in range(73,420,2):
        y=229+1.3*math.sin(.065*x)+rand(-1.2,.7)
        bank.extend([x,y])
    a.poly('ffdb92',*bank,420,239,73,239)
    for i in range(550):
        x=rand(87,417)
        y=231+1.5*math.sin(.065*x)+rand(-3,8)
        a.oval(x,y,rand(.2,1.4),rand(.14,.61),rng.choice(['ffdf89','ffeab0','d79054','dd9e54']))
    sparkle(a,114,131,4)


def ice(a,x,y,k):
    def points(*p):
        return tuple((x if i%2==0 else y)+k*v for i,v in enumerate(p))
    a.oval(x+3,y+9,11*k,3*k,'907d62')
    a.poly('328ca3',*points(-10,-4,1,-9,10,-4,8,7,-1,10,-9,6))
    a.poly('91e8e4',*points(-10,-4,-2,0,-1,10,-9,6))
    a.poly('4ab2c7',*points(-2,0,10,-4,8,7,-1,10))
    a.poly('effff4',*points(-10,-4,1,-9,10,-4,-2,0))
    a.poly('b3eff3',*points(-6,-4,1,-7,7,-4,0,-2))
    a.line('ffffff',1,*points(-9,-3,-8,5,-2,8,-2,1,8,-3,7,4))
    a.line('a6e8e3',.75,*points(0,5,4,1,6,3))
    a.oval(x+2*k,y+6*k,1.05*k,.55*k,'e5fef4')


def bottle(a):
    a.oval(68,226,58,7,'bb8046')
    a.oval(49,223,34,6,'573c36')
    # Glass lip, pinched neck, shoulders and thick base. Each cross-section
    # catches the same vertical reflection of the bright open side of the hut.
    x=36
    for j in range(4*132):
        y=94+j*.25
        r=10+min(max(0,(y-108)*.1),2)+11*min(1,max(0,(y-126)/20))**1.5
        r-=max(0,y-222)**1.5
        if y<101:r=12
        for f,c in [(1,'004359'),(.94,'e1ffff'),(.87,'099eae'),(.78,'06688a'),(.60,'0a9fc0'),(.49,'10cdd1')]:
            a.line(c,.25,x-r*f,y,x+r*f,y)
        if y<116:
            a.line('51b8ba',.25,x-r*.7,y,x+r*.65,y)
        a.line('8ffbde',.25,x-r*.62,y,x-r*.41,y)
        a.line('ffffff',.25,x-r*.76,y,x-r*.64,y)
        a.line('4bd9d9',.25,x+r*.63,y,x+r*.72,y)
    for y,r,c in [(94,12,white),(94,9,'00677a'),(99,12,'abfcf2'),(100,11,'014761'),(103,11,'66cccc'),(116,10,'d3fff7')]:
        a.oval(x,y,r,1.8,c)
    a.box(16,213,40,10,['0a5f76','029fad','70f8e1','055a65'],4)
    a.box(14,158,44,31,['ffdb43','ff8a16','f76012','ffa416'],3)
    a.poly(white,14,178,28,175,48,164,58,161,58,168,46,172,30,182,14,186)
    a.oval(36,174,11,11,'fffdda')
    a.oval(36,174,9.5,9.5,'ffab05')
    for i in range(8):
        u=math.pi*i/4
        a.line(white,1,36,174,36+9*math.cos(u),174+9*math.sin(u))
    for i in range(28):
        u,y=rand(18,53),rand(144,214)
        r=rand(.4,1.3)
        a.oval(u,y,r,r*1.16,'007589' if not 158<y<189 else 'b2430e')
        a.oval(u-.2,y-.4,r*.75,r*.72,'a4ffff' if not 158<y<189 else 'ffcf63')
        a.oval(u-.39,y-.8,.44,.46,white)
    a.line('ffffff',1,19,158,19,183)
    a.line('f9c576',1,57,161,57,184)
    a.oval(x,174,1.5,1.5,'fffbe2')
    sparkle(a,27,97,4)
    sparkle(a,21,147,4.3)
    ice(a,64,212,1.14)
    ice(a,79,223,.97)
    ice(a,53,227,.71)
    # A weathered pull tab catches the sun.
    a.oval(108,232,15,4,'aa6037')
    a.line('354454',9,98,232,114,228)
    a.line('fffbed',7.5,98,231,114,227)
    a.oval(100,230.7,4.6,2.5,'815339')
    a.oval(100.5,231.35,3.9,1.6,'f5b968')
    a.oval(113,227,2.9,1.8,'704630')
    a.line('88b6c9',.9,106,227,107,232)
