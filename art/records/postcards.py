# SPDX-License-Identifier: MIT
"""Scenery behind the dividers. The silhouette belongs in the free strip above the jackets."""
from press import *
NIGHT=0x191733
def city(p,y,ink,warm,lights,far=False):
    x=-16
    while x<410:
        w=p.r.choice([8,10,14,17,22])
        h=p.r.randint(6,18 if far else 26)
        if 180<x<216:h=max(5,h//2)
        c=p.r.choice(ink)
        p.rect(x,y-h,w,h+5,c)
        if p.r.random()>.56:
            p.rect(x+3,y-h-2,w*.4,2.25,c)
            p.line([(x+4,y-h),(x+4,y-h-p.r.randint(4,9))],c,.75)
        for v in range(y-h+3,y-1,4):
            for u in range(x+2,x+w-1,4):
                if p.r.random()<.34:p.rect(u,v,2,1.35,p.r.choice(lights))
        if not far:p.rect(x,y-h,.7,h,(*rgb(warm),75))
        x+=w+p.r.choice([0,1,2])

def tower(p,x,y,h):
    c,d=0x261B37,0xFF8864
    p.poly([(x,y-h),(x+2,y-h*.59),(x+5,y-6),(x+10,y),(x-10,y),(x-5,y-6),(x-2,y-h*.59)],c)
    for z,w in [(.58,10),(.43,6),(.28,10)]:
        p.rect(x-w/2,y-h*z,w,2,c)
        p.rect(x-w/2+1,y-h*z+.15,w-2,.65,d)
    p.line([(x-6,y-2),(x,y-h*.95),(x+6,y-2)],0xD46C65,.8)
    for i in range(3):
        v=y-3-i*4
        p.line([(x-4+i,v),(x+3-i,v-3)],d,.5)
    p.dot(x,y-h,1,0xFF9983)
    p.light(x,y-h,3,0xFF5831,160)

def metro(p):
    p.grad(-8,0,416,82,[0x100F21,0x191735,0x343054,0x875267,0xE09268])
    p.stars(39,24,58,0xF1DABD,[(310,39,14),(106,29,4)])
    p.light(310,39,33,0xFFAB66,126)
    p.dot(310,39,10,0xFFE3A5)
    p.line([(265,46),(283,45),(296,45)],(249,175,152,105),.8)
    p.line([(324,42),(353,43)],(249,175,152,78),.8)
    city(p,65,[0x554267,0x634768,0x47355A],0xEF916F,[0xF89376,0xBD82A7],True)
    tower(p,106,67,38)
    city(p,75,[0x201C38,0x1D1931,0x2B2241,0x352340],0xFF8650,[0xFFA758,0xE0947C,0xFFDB84,0xAFA8C7])
    p.rail(71,[0x221C32,0x70465F,0x312138,0x170F26],38)
    for x in range(4,400,88):
        p.line([(x,87),(x,51),(x+13,51)],0x140E22,1.6)
        p.rect(x+7,52,7,1,0xFFD484)
        p.light(x+11,53,10,0xF49A4B,130)
    p.plank(95,0x362837,0x121321,0x0B0F17,0x885A45)
    p.rail(224,[0x664030,0xD68045,0x512D2D,0x1E1625,0x13101B],10)

def cable(p):
    p.grad(-8,0,416,100,[0x13172D,0x282952,0x574A83,0xA682AE,0xF1ACB1])
    p.stars(72,27,66,0xFFF3CF,[(260,35,11),(32,51,13),(185,45,14),(360,46,13)])
    p.light(260,35,17,0xFFF9CD,52)
    p.crescent(260,35,7.5,0xFFE8AB)
    city(p,82,[0x544975,0x746089,0x665D95],0xBD9BBE,[0xF3C1B1,0xE8BD96],True)
    city(p,90,[0x21233E,0x333261,0x423F73],0xBDA1DC,[0xFFD294,0x86CBE6,0xFFC9A2])
    def wire(x):return 32+3*sin((x+20)/64)+21*2.71828**(-((x-257)/67)**2)
    for delta in (-3.6,0):
        p.line([(x,wire(x)+delta) for x in range(-9,412,3)],0x151630,1)
    for x,c in [(32,0xCD6C7C),(185,0xE8B450),(360,0x75B9C1)]:
        y=wire(x)
        p.line([(x-3,y-4),(x,y+2),(x,y+5)],0x1E2141,1.5)
        p.rect(x-3,y-5,7,2,0x10142B)
        p.rect(x-10,y+4,20,13,0x1B1833,4)
        p.rect(x-9,y+5,18,11,c,3)
        for k in [-7.5,-2,3.5]:
            p.rect(x+k,y+7,4,5,0x303253,1)
            p.rect(x+k,y+7.4,3.7,3.6,0xFFE3AF,1)
        p.rect(x-6,y+14,12,.78,0x725469)
        p.rect(x-4,y+3,8,1,0xFAD1AE)
    # A pearl handset bezel carries the navy status icons even at minimum brightness.
    p.rail(0,[0xD2D0EC,0xF8F8FF,0xDDDFEF,0xC7C6DD,0xF0F1F9],23)
    p.rect(151,5,98,13,0x928DAA,6)
    p.rect(152,6,96,10,0x25243D,5)
    for j in range(27):p.dot(161+j*3,10.6,1.02,0x494764)
    for x in (131,269):p.rect(x-6,8,12,5,0x696582,2)
    p.seam(22,0xFFFFFF,0x51436C)
    p.plank(92,0x7E749C,0x322D54,0x332744,0xDBC0D6)
    p.rail(217,[0x7F7697,0xF7E7FD,0x9686AB,0x696187,0xEEE7FF,0xC2B6E0],15)

def dawn(p):
    p.grad(-8,0,416,74,[0x164550,0x387986,0xFFAA64,0xFFDF92])
    p.light(111,45,35,0xFFF1A5,110)
    p.dot(111,45,14,0xFFF9CE)
    p.hills(47,[(-8,49),(16,42),(54,52),(72,45),(106,52),(132,56),(174,54),(207,47),(234,44),(257,49),(302,42),(321,45),(390,29),(409,30)],0xB37165)
    p.hills(55,[(-8,45),(19,47),(64,57),(90,54),(115,58),(142,61),(216,55),(262,48),(292,54),(321,44),(377,40),(409,35)],0x415866)
    p.grad(-8,58,416,44,[0xFFBC76,0x76A799,0x1F6670,0x134C5A])
    for k in range(43):
        y=p.r.randint(59,77)
        p.rect(106+p.r.uniform(-11,10),y,p.r.uniform(2,16),.7,0xFFF1AF)
    for x,y in [(41,34),(59,40),(49,39),(216,32),(227,29)]:
        p.line([(x-4,y-1),(x,y+1),(x+3,y-1.5)],0x233947,.8)
    p.hills(52,[(235,73),(260,62),(280,59),(309,51),(337,55),(362,47),(391,50),(408,34)],0x153B42)
    for x in [295,329,345,356,371,402]:
        p.pine(x,58-(x-300)*.075,p.r.randint(8,21),0x143B42)
    x=310
    p.poly([(x-3,36),(x+3,36),(x+6,55),(x-6,55)],0xFFFBD7)
    for y,w in [(40,8),(48,10)]:p.rect(x-w/2,y,w,3.2,0xC44027)
    p.rect(x-4,29,8,7,0x143541)
    p.rect(x-2.25,30,4.5,4,0xFFED8C)
    p.rect(x-6,35,12,2,0x142F42)
    p.poly([(x-6,29),(x,25),(x+6,29)],0xAA2D1A)
    p.light(x,32,9,0xFFAB40,130)
    p.plank(94,0x568383,0x184655,0x174856,0xCFEBD9)
    p.rail(217,[0xB68E6C,0xFCF2CF,0xE8DFC2,0xAE9475],19)
    for j in range(-14,410,12):
        p.poly([(j,223),(j+6,223),(j+1,231),(j-5,231)],0xAD362D if (j+14)%24 else 0x235668)

def winter(p):
    p.grad(-8,0,416,106,[0x101429,0x1B2345,0x433961,0x834D67,0xDF9977])
    p.stars(90,27,79,0xD8EDFF,[(110,42,12),(258,27,12)])
    p.light(110,42,24,0xE4DAFF,82)
    p.crescent(110,42,8.8,0xFFECC3)
    p.hills(54,[(-8,54),(23,61),(59,48),(88,57),(122,60),(155,49),(180,56),(210,46),(228,49),(255,58),(310,44),(345,50),(390,39),(409,53)],0x6978A2)
    p.hills(68,[(-8,46),(43,67),(77,55),(95,59),(143,71),(220,55),(264,59),(329,58),(383,51),(409,48)],0x42537D)
    for x in range(-5,410,8):
        p.pine(x,72,p.r.randint(9,27),0x233454,0xC1D6F2)
    for x,h in [(33,14),(58,11),(90,15),(229,14),(258,20),(287,12),(322,10),(365,14)]:
        y=68-h
        c=p.r.choice([0xAC513E,0x752F3C,0x575380,0x615073])
        p.rect(x-8,y,16,h+2,c)
        p.poly([(x-11,y+1),(x,y-10),(x+11,y+1)],0x263047)
        p.line([(x-11,y),(x,y-10),(x+11,y)],0xF2F7FE,3)
        p.rect(x-6,y-6,2.5,5,c)
        for u in [-5,0,4]:
            p.rect(x+u,y+2,2.2,4,0xFFDB88)
        p.light(x,y+4,9,0xFF9156,65)
    x=258
    p.rect(x-5,38,10,16,0x823D35)
    p.poly([(x-7,39),(x,25),(x+7,39)],0x23344E)
    p.poly([(x-7,39),(x,25),(x-4,39)],0xD0E1F6)
    p.dot(x,43,3.35,0xFFE2A5)
    p.line([(x,41),(x,43),(x+1.8,43)],NIGHT,.8)
    p.star(x,26,3.2,0xFFDB89)
    # Give the moon and the clock tower separate gaps, even below the analyser rim.
    for lo,hi,bow in [(-8,86,6),(133,238,6),(276,408,8)]:
        path=[(lo+(hi-lo)*i/40,24+bow*sin(pi*i/40)) for i in range(41)]
        p.line(path,0x0D1B31,.85)
        for j,(u,v) in enumerate(path[2:40:4]):
            p.line([(u,v),(u,v+1.8)],0x0D1B31,.7)
            p.light(u,v+2,5,0xFFAC35,139)
            p.dot(u,v+2,1.25,[0xFFB24E,0xFFD18F,0xFFDF95][j%3])
    p.rail(67,[0xE4E9FF,0xA8BED6,0x59678C,0x444F71],39)
    p.plank(99,0x423047,0x251E37,0x131521,0x7A5849)
    p.rail(215,[0x181525,0x2A264C,0x30223F,0xB1815D,0xFFDB88,0x33273D],17)

def fish(p,x,y,r,c):
    p.dot(x,y,r,c,r*.55)
    p.poly([(x+r*.65,y),(x+r*1.65,y-r*.75),(x+r*1.65,y+r*.75)],c)
    p.dot(x-r*.48,y-r*.07,r*.12,0x193C52)

def sea(p,night):
    if night:
        p.grad(-8,0,416,120,[0x071C28,0x133F47,0x1F6E70,0x154653,0x0F2331])
    else:
        p.grad(-8,0,416,120,[0x06344D,0x147A98,0x56C9DA,0x2B97B2,0x0F6287])
    for j in range(-3,25):
        x=j*20
        p.poly([(x,19),(x+12,19),(x-37,127),(x-105,127)],(164,255,227,p.r.randint(10,38)))
    for k in range(3):
        curve=[(x,26+k*3+sin(x/16+k)*1.5+sin(x/7+k)*1.8) for x in range(-8,415,2)]
        p.line(curve,(202,252,255,55+k*10),1.2)
    for i in range(23):
        x,y=p.r.randint(-4,406),p.r.randint(41,84)
        p.arc(x,y,1.6,1.6,150,380,(210,250,255,150),.64)
    for x,y,s in [(34,53,3),(54,44,4.3),(64,53,3.3),(269,46,2.8),(278,41,2),(292,52,2.3),(370,57,4)]:
        fish(p,x,y,s,0xB9EFCB if night else 0x126384)
    fish(p,118,42,7.6,0xF8C756 if night else 0xF7F0C4)
    p.rect(118,38,2,8,0xFDF4CA if night else 0xEBA345)
    for x in range(-2,410,7):
        h=p.r.randint(11,37)
        p.line([(x+sin(i/3+x)*2,94-i) for i in range(h)],p.r.choice([0x145752,0x103F48] if night else [0x177B87,0x286D84]),2.6)
    if night:
        p.plank(90,0x0E3435,0x081316,0x051013,0x457679)
        for x in range(-8,408,3):p.rect(x,218,1.35,15,0x193D41)
    else:
        p.grad(-8,90,416,150,[0xE6F9F5,0x52BCCE,0x257DA4])
        for j in range(-9,10):
            p.line([(200+j*23,90),(200+j*52,242)],(207,253,245,72),1.3)
        for y in [101,117,139,164,195,231]:p.seam(y,(14,108,138,82),(219,255,255,155))

def sky(p,soda):
    p.grad(-8,0,416,79,[0x18558F,0x4599C5,0x81CDE8,0xFCE7AA] if soda else [0x154193,0x207ADC,0x65B9FB,0xC8E6FE])
    for x,y,r in [(0,49,19),(55,54,9),(186,55,14),(210,57,20),(381,52,25)]:
        p.cloud(x,y,r,0xD7E7ED)
        p.cloud(x+2,y-2.4,r*.95,0xFFFDEA)
    if soda:
        p.light(259,46,21,0xFFEF96,99)
        p.dot(259,46,8,0xFFF3A1)
        p.grad(-8,59,416,50,[0x206E89,0x308394,0x61BCBD,0xD0FEF1,0x66B3C2])
        for i in range(96):
            p.rect(p.r.randint(-7,405),p.r.randrange(60,97),p.r.randint(4,26),.67,(251,255,238,165))
        for x in (82,278):
            p.poly([(x,48),(x,59),(x-6,59)],0xFAF4CD)
            p.poly([(x+1,44),(x+1,59),(x+7,59)],0xE56A39)
            p.poly([(x-9,60),(x+9,60),(x+6,63),(x-6,63)],0x1B465A)
        for i in range(-1,22):
            x=i*20
            c=0xEF8353 if i%2 else 0xFDF1C3
            p.dot(x,28,10,(24,60,90,130),9)
            p.dot(x,27,10,tint(c,0x9F4227,.4),8)
            p.dot(x,26,10,c,7.5)
            p.rect(x-10,14,20,12,c)
        p.plank(96,0xECBC7A,0xAD683D,0x94492A,0xFFEDBA)
    else:
        p.hills(60,[(x,60-7*cos((x+32)*.033)+5*sin(.014*x)) for x in range(-8,413,3)],0x70A444)
        p.hills(65,[(x,69-13*cos((x-25)*.022)) for x in range(-8,413,3)],0xA4CE4F)
        for j in range(160):
            x=p.r.randrange(-8,408)
            p.dot(x,p.r.randint(69,93),p.r.uniform(.4,1.7),p.r.choice([0x548242,0xFFF5CD,0xBFCE39]))
        p.line([(264,43),(258,51),(251,53),(237,51),(230,57),(229,61)],0xFFF2CC,.8)
        p.poly([(253,36),(267,28),(277,39),(263,50)],0xD64719)
        p.poly([(253,36),(267,28),(266,38)],0xFFB92A)
        p.poly([(266,38),(277,39),(263,50)],0xEE7418)
        p.line([(253,36),(277,39)],0xFFEABE,.6)
        p.line([(267,28),(263,50)],0xFFFFD8,.7)
        p.plank(96,0xFAE8B0,0xBA8747,0x926A3B,0xFFEAB6)
