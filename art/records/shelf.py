# SPDX-License-Identifier: MIT
"""A separate record-shop set for each player. The original playback art is never sampled here."""
from postcards import *

def library(p,y,h,palette,ink,hi,fat=False):
    x=-15
    while x<411:
        w=p.r.randint(13,22) if fat else p.r.randint(3,8)
        top=y+round(p.r.uniform(-1.5,1.9))
        c=p.r.choice(palette)
        p.rect(x,top,w-1,h,c,1.25)
        p.rect(x+.45,top+.4,.6,h-1,(*rgb(hi),118))
        p.rect(x+w-1.8,top+.7,.7,h-1,(*rgb(ink),100))
        if fat:
            p.rect(x+1,top+2,w-3,4,hi,.8)
            p.rect(x+3,top+3,w-7,1,ink)
            p.rect(x+2,top+8,w-5,2,ink)
            p.rect(x+4,top+11,w-9,h-14,(*rgb(hi),112),1)
            p.line([(x+5,top+12),(x+w-5,top+h-4)],(*rgb(ink),90),.65)
        else:
            p.rect(x+.5,top+3,w-1.7,p.r.uniform(1,3),p.r.choice([ink,hi]))
            if w>=5:
                for j in range(2):p.rect(x+1.3+1.2*j,top+7,.57,p.r.uniform(5,h*.55),(*rgb(ink),147))
        x+=w
    p.grad(-8,y+h-2,416,5,[ink,tint(ink,hi,.43),hi,tint(hi,ink,.24),ink])

def shop(p):
    p.fill(0x684023,0xB87341,0x6B4124)
    p.rect(-8,22,416,55,0x4A281B)
    library(p,28,37,[0xBA6139,0xC6A87C,0x689084,0xCEAC6A,0x803430,0x415659,0xAD6939],0x461D14,0xEFCF9D)
    for x,c in [(74,0xAC4D35),(185,0xD69A40),(299,0x568776)]:
        p.rect(x-26,25,48,38,0x462615)
        p.dot(x+3,44,16.8,0x1C1715)
        for r in (9,11.5,13,15.5):p.arc(x+3,44,r,r,215,314,0x614B3B,.6)
        p.dot(x+3,44,5.2,c)
        p.dot(x+3,44,1.2,0xF3D896)
        p.poly([(x-25,27),(x-6,27),(x-5,61),(x-25,61)],c)
        p.rect(x-24,28,16,7,0xFCE3AD)
        p.rect(x-23,30,9,1,0x764327)
        p.rect(x-23,32,13,1,0x764327)
    for x in [32,128,258,359]:
        p.grad(x,21,6,51,[0x402415,0xD09A66,0xA9633D,0x693716],True)
    p.rail(19,[0x442617,0xD7925A,0xA46D40,0x552E1A],9)
    p.rail(63,[0xEAB777,0xAA693B,0x794525],12)
    for x in [85,302]:
        p.light(x,25,79,0xFFDC8A,160,58)
    p.plank(88,0xBD814C,0x7C492D,0x66331B,0xE9B67C)
    p.seam(219,0x4C2619,0xDA9863)

def book(p):
    p.fill(0xBAD4C4,0xEBDEBC)
    for x in range(-8,410,8):p.rect(x,0,.6,185,(72,120,106,52))
    for y in range(0,171,8):p.rect(-8,y,416,.6,(72,120,106,52))
    p.line([(x,34-7*cos(x*pi/70)) for x in range(-8,410,2)],0x715442,.85)
    for j,x in enumerate(range(0,410,16)):
        y=34-7*cos(x*pi/70)
        c=[0xC65B4A,0xDD8D4B,0xE2C56E,0x587F89,0x719C7D][j%5]
        for dx,dy,cc in [(1.6,2,(51,42,35,85)),(0,0,c)]:
            p.poly([(x-6+dx,y-1+dy),(x+6+dx,y+1+dy),(x-1+dx,y+12+dy)],cc)
        p.dot(x,y+4,1.5,0xFFF1CE)
    for x,h,c in [(5,20,0xB56751),(30,13,0x718E83),(110,14,0xDBA457),(275,21,0xCC773C),(296,17,0x669A92),(381,14,0xD65F38)]:
        p.rect(x,75-h,18,h,c)
        p.poly([(x-2,75-h),(x+8,67-h),(x+20,75-h)],0x735348)
        for u in (3,10):p.rect(x+u,78-h,4,4,0xFAE5AC)
    p.plank(80,0x63877A,0x2B594D,0x3E564A,0xB3B889)
    for k in range(0,410,14):
        p.rect(k,96,.65,144,(236,220,186,107))
    p.thread(-5,220,414,0xEFE7C7)
    p.thread(-5,236,414,0xEFE7C7)

def wheel(p,dark):
    ink,mid,hi,bg=(0x05070D,0x2A3640,0x9EA8B2,0x112334) if dark else (0x4E6176,0xB8C4D0,0xFAFCFF,0xCED9E3)
    p.fill(mid,bg,ink,mid)
    p.grad(-8,21,416,49,[mid,hi,mid,bg])
    for i in range(-1,13):
        x=i*36+2
        c=0x182635 if dark else 0xE9EFF4
        p.rect(x-1,36,32,48,(*rgb(ink),120),2)
        p.rect(x,35,30,46,c,1.8)
        # Small die-cut windows on archival dividers.
        p.rect(x+10,37,10,2,ink,1)
        p.rect(x+2,43,26,27,[0x61899B,0xCC9351,0xD0CED7,0x6C7681,0xB9533B][i%5])
        p.dot(x+16,53,6,(*rgb(hi),182))
        p.poly([(x+2,54),(x+12,47),(x+28,57),(x+28,70),(x+2,70)],(*rgb(ink),165))
    p.seam(29,ink,hi)
    p.rail(68,[ink,mid,hi,mid,ink],10)
    p.plank(89,mid,bg,ink,hi)
    p.rail(202,[bg,mid,ink,bg],38)
    for x in [33,366]:
        p.line([(x-11,229),(x+11,229)],hi,.75)
        for i in [-5,-2,1,4]:
            p.rect(x+i,224,1,4,hi)
    if dark:p.poly([(-8,18),(69,18),(3,81),(-8,81)],(221,235,246,26))

def diner(p):
    c=0x9C152B
    p.fill(0x5F1324,0xAC3431,0x6B1424)
    p.grad(-8,23,416,55,[0x5C0B22,0xBC283D,0x94152E])
    for x in range(-80,460,30):
        for a in [-1,1]:
            p.line([(x,22),(x+a*56,78)],0x801329,1.6)
            p.line([(x-1,22),(x-1+a*56,78)],0xE25B58,.72)
        p.dot(x,52,1.8,0xF9BD6E)
    # Curved diner canopy, with a darkened recess for the pilot bulbs.
    chrome=[0x3F222A,0xF6E4B0,0xB7C4BE,0x354755,0xCDAD7D,0xFFE7A7,0x5C3836]
    p.rail(23,chrome,8)
    for x in [10,390]:
        p.grad(x-6,24,12,91,chrome,True)
        p.rect(x-1.5,26,3,51,0xFFB525)
        p.light(x,40,10,0xFFE959,138,30)
    p.slot(88,29,224,26,0x0A4643,0x472232,0xE99F51,12)
    p.slot(91,32,218,20,0x225B52,0xE7AD5C,0xF3B26B,9)
    for x in [102,116,131,269,284,298]:
        p.led(x,42,0xFFF092,0x8F562E,2.1)
    for x in range(146,258,12):
        p.poly([(x-5,42),(x,35),(x+5,42),(x,49)],0xF9EBB0)
        p.poly([(x-3,42),(x,37),(x+3,42),(x,47)],c if (x//12)%2 else 0xEA962D)
    p.rail(56,chrome,8)
    for x in range(-8,410,9):
        p.rect(x,64,9,8,0xFFF7CA if ((x+8)//9)%2 else 0x272431)
    p.plank(80,0x254E46,0x122925,0x143531,0x659886)
    p.rail(213,chrome,14)
    p.rail(228,[0x822232,c,0xF14543,0x711527],12)

def silver(p):
    p.fill(0x324151,0xA6B1B8,0x404652)
    p.rail(23,[0x323A44,0xF7F7EE,0xBBC4C8,0xD6DCDE,0x9EA9AF,0x50595E],46)
    for x in (13,282):
        p.slot(x,35,104,19,0x68727C,0x454B56,0xEFF6FB,3)
        p.vent(x+4,38,20,4.9,12,0x1D2328,0xB7C0C1)
    p.slot(134,31,132,27,0x1B2731,0x2C353C,0xF6F7F2,4)
    for j in range(9):
        x=139+14*j
        p.rect(x,35,11,19,0x8797A7 if j==4 else 0x454C54,2)
        p.dot(x+5.55,42,4.5,0xC4CDD4)
        p.dot(x+5.55,42,2.0,0x384455)
        p.rect(x+2,50,7,1.5,0x58B5E0 if j==4 else 0xB1BEC6)
    p.plank(86,0x6A7883,0x17222B,0x142533,0xDDE5E8)
    p.rail(211,[0x72787D,0xE2E3DF,0xA1A7AB,0xB5BABC,0x545A5F],26)

def amp(p,pulse):
    a,b,h=(0x15172C,0x4B4575,0x6AE7DA) if pulse else (0x121321,0x414164,0xFCAD3B)
    p.fill(a,b,a)
    p.rail(23,[0x101326,b,0x1A1830,a],53)
    for x in [8,392]:
        p.screw(x,39,3,0x070909,0xAEA5BA)
    if pulse:
        p.slot(18,27,364,38,0x0F0F1E,0x030718,0x8E84B2,4)
        for n in range(10):
            x=38+36*n
            p.dot(x,49,16,0x090913)
            for i in (15.75,13,11):p.arc(x,49,i,i,162,362,0x4B4265,.66)
            p.dot(x,49,5.75,[h,0xA37CD4,0xCA577C,0xA2528E][n%4])
            p.dot(x,49,1.45,0x12121D)
        p.rail(59,[0x090D18,h,b,a],7)
    else:
        for x in (20,270):p.vent(x,31,18,6,22,0x090B14,0x777795)
        p.slot(137,30,126,28,0x08121B,0x0F1121,0x9591A8)
        for x in range(145,257,5):
            p.rect(x,38,2.5,12,0x284740)
            p.rect(x,40,2.5,8,0x74B58C)
        p.rule(145,49,110,20,0x52BE9A,1.5)
        p.rect(198,35,2,18,h)
        p.rail(59,[0x090D18,0x46405F,0x090B16],9)
        p.rect(88,62,224,2,h)
    p.plank(81,b,a,a,b)
    p.rail(213,[0x11101D,b,0x28263F,0x0D1023],27)
    for x in (35,361):
        for i in range(3):p.line([(x+i*6,232),(x+4+i*6,224)],h,1.4)

def analogue(p,md):
    if md:
        rim=[0x0B3F42,0x69B7A2,0x197A6A,0x125951,0x082E2F]
        col=[0xD85F33,0x388E7D,0xE3B857,0x80AC98,0x5F98A7]
        p.fill(0xBA8448,0x683A27,0xA5613A)
        p.slot(19,28,362,42,0x0B2D2B,0x0B2C28,0x9FDDC4,5)
        for j in range(17):
            x=23+j*21
            p.rect(x,32,19,29,col[j%5],2)
            p.rect(x+1,34,17,15,0xD2E8CF,1)
            p.rect(x+2,35,15,3,0x2C4847)
            p.rect(x+4,40,10,1,0x405C5C)
            p.rect(x+4,43,8,1,0x405C5C)
            p.rect(x+5,51,9,7,0xCAD7C9,1)
            p.rect(x+10,52,3,5,0x244843)
        p.rail(56,rim,15)
        for x in [10,390]:p.screw(x,41)
        p.plank(85,0xA57142,0x5D3826,0x422A20,0xD9B36C)
        p.rail(218,rim,12)
    else:
        rim=[0x573C29,0xF3DFB8,0xC69B64,0x573F2F]
        p.fill(0xFFF0C9,0xDDB56D)
        p.rail(25,rim,6)
        p.rect(-8,31,416,33,0x422E25)
        for j in range(-1,8):
            x=j*56+7
            p.rect(x,33,54,29,0x202E2F,2)
            p.rect(x+2,34.5,50,24,0xF1E6BE,1.8)
            p.rect(x+4,36,46,1.5,0x244245)
            p.rect(x+3,39,48,5,[0xD8752C,0xAB4734,0x437B78,0xE8B442][j%4])
            p.rect(x+10,42,34,11,0x302C28,5)
            p.rect(x+21,46,12,3,0x8F7261,1.5)
            for u in [16,38]:
                p.dot(x+u,47.5,3.3,0xE9CFA1)
                p.dot(x+u,47.5,1.75,0x382C23)
            p.rect(x+7,55,40,1.5,0xDD9C58)
        p.rail(59,rim,8)
        p.plank(86,0x815438,0xB48251,0x4A301F,0xF4DDAB)
        p.rail(218,[0xFDECC4,0xC89861,0xE5D2A9],22)
        for i,c in enumerate([0xC5522E,0xEE9831,0x336E65]):p.rect(-8,225+i*3,416,3,c)

def studio(p):
    p.fill(0x382117,0x91603D,0x351D14)
    p.rect(-8,25,416,52,0x291C16)
    library(p,29,36,[0xB68A53,0x794932,0x354034,0x525340,0x79503C,0xDCBB8F],0x22160D,0xE4BD75)
    for x in (50,350):
        p.grad(x-28,20,56,54,[0x351E11,0xC69251,0x664228,0x53311D,0xC18255,0x30211D],True)
        p.slot(x-24,25,48,45,0x352315,0x27170D,0xF1B364)
        p.dot(x,47,19,0x1E1513)
        p.arc(x,47,19,19,207,345,0x926740,1.4)
        p.dot(x,47,13,0x683F20)
        p.dot(x,47,7,0x291B11)
        for j in range(11):p.rect(x-20,29+j*3.4,40,.85,0xB98E54)
    p.rail(21,[0xD8A664,0x6A462B,0x3C2016],8)
    p.rail(61,[0xE9C080,0x894829,0xBA8242,0x321E14],11)
    for x in (125,275):
        p.dot(x,29,16,0xEBAE50,2.8)
        p.light(x,36,48,0xFFB04B,215,36)
        p.dot(x,29,10,0xFFFFD7,1.6)
    p.plank(86,0x9E5C33,0x41231B,0x291714,0xDB9F60)
    p.rail(220,[0x3D281C,0xCA874D,0xEECE81,0x4C2E1E],10)

def arcade(p):
    p.fill(0x081655,0x0062AC,0x283AA1)
    p.rect(-8,25,416,63,0x197CE9)
    p.rect(-8,25,416,16,0x2169E3)
    for x,y in [(4,39),(75,46),(208,36),(353,49)]:
        for dx,dy,w,h in [(0,0,41,7),(5,-4,31,7),(13,-9,13,9)]:
            p.rect(x+dx,y+dy,w,h,0xF9FDE8)
        p.rect(x+4,y+4,33,3,0x94D5FF)
    for x in range(-6,403,24):
        h=p.r.randrange(3,9)*4
        p.rect(x,83-h,20,h,0x1950BA)
        for y in range(86-h,83,5):
            for u in range(3): p.rect(x+3+u*5,y,3,3,0x74C7FF)
    for x in (60,130,290,332):
        y=40
        p.rect(x-5,y,10,14,0x612443,2)
        p.rect(x-4,y+1,8,11,0xEC7622,3)
        p.rect(x-3,y+1,5,10,0xFFDE36,2)
        p.rect(x-2,y+2,2,5,0xFFFFC9)
    p.rect(-8,70,416,2,0xFFEE9C)
    p.rect(-8,72,416,2,0xF7A93A)
    for x in range(-8,410,14):
        p.rect(x,74,12,8,0x152458)
        p.rect(x+2,75,9,2,0x45ABDC)
    p.plank(82,0x256DD6,0x172667,0x142563,0x4BBEDF)
    for x in range(0,410,10):
        p.rect(x,223,7,8,0x0C153B)
        p.rect(x,224,7,4,0x2F91CF)

def cosmos(p,ion):
    p.fill(0x081624 if ion else 0x1E0B1B,0x164053 if ion else 0x50203A,0x0B1521)
    if ion:
        for x in range(0,405,10):
            p.rect(x,23,.75,54,0x225260)
        for y in range(23,78,10):
            p.rect(-8,y,416,.75,0x225260)
        for x in [41,355]:
            p.dot(x,40,14,0x142734)
            p.dot(x,40,13,0x08111C)
            p.dot(x,40,11,0x486074)
            p.dot(x,40,9.6,0x182633)
            for i in range(18):
                angle=i*2*pi/18
                p.dot(x+12*cos(angle),40+12*sin(angle),.6,0x75BECE)
            p.line([(x,40),(x+5,34)],0xFFD57A,1.45)
        p.rule(85,27,230,46,0x6BB2BC)
        p.line([(x,45+sin(x*.101)*5+sin(x*.248)*3) for x in range(78,322)],0x337786,3.5)
        p.line([(x,45+sin(x*.101)*5+sin(x*.248)*3) for x in range(78,322)],0x8DF0E6,1.3)
        p.rail(63,[0x132C35,0x75909D,0x384857,0x051522],13)
        p.plank(94,0x455464,0x192434,0x1B252E,0x758D9C)
    else:
        p.stars(76,26,81,0xFFDFBE,[(277,40,17),(72,41,9),(103,49,7),(184,38,6),(353,43,8)])
        p.light(277,40,71,0xE04428,114,30)
        for y,rx in [(75,105),(75,150),(82,205)]:
            p.arc(167,y,rx,31,164,355,0xB87260,.7)
        p.ringed(277,40,10,0xF2934A,0x803540,0xFFD185)
        for x,y,r in [(72,41,5),(103,49,3),(184,38,2.7),(353,43,3.5)]:
            p.globe(x,y,r,0xFAB665,0xAB2B2E)
        p.plank(89,0x391925,0x110D18,0x110F15,0x904339)
        p.rail(216,[0x471422,0xAE3230,0xD9684E,0x2D1527],11)

def sweets(p,pop):
    if pop:
        p.fill(0x6BBAAA,0xBFEFDC,0x53C0AC)
        for y in range(15,225,19):
            for x in range(0,415,19):
                p.dot(x,y+1,3.7,0xDDF8EA)
                p.dot(x,y,3.6,0x4B9E89)
                p.dot(x,y+.9,3.2,0x86D8C6)
        colors=[0xF63B5D,0x168F8B,0xFFC24B,0x143F58]
        for x,y,r,c in [(43,33,5,0),(123,51,5,2),(204,31,5,1),(269,33,4,0),(352,30,5,2)]:
            p.line([(x,y),(x,45+sin(.033*x)*4.5)],0x234456,1.3)
            p.dot(x+2,y+3,r+1,(32,84,73,112))
            p.dot(x,y,r+1,0x17534F)
            p.dot(x,y,r,colors[c])
            p.dot(x-1.8,y-2,r*.34,0xFFF4C6)
        p.line([(x,45+sin(.033*x)*4.5) for x in range(-8,414,2)],0x1C4051,2.5)
        for i in range(-12,417,16):
            y=45+sin(.033*i)*4.5
            p.dot(i,y,3.6,0x173341)
            p.dot(i,y-.5,3,colors[i//16%4])
            p.dot(i-.5,y-1.5,.9,0xFFFEC5)
        p.rail(215,[0x094D4C,0xB1ECDE,0x397870],14)
    else:
        p.fill(0xF6C0C1,0xFFDCCF,0xC96071)
        for x in range(-10,410,20):p.rect(x,0,9,240,(186,58,72,59))
        for y in range(4,240,20):p.rect(-8,y,416,9,(170,41,65,55))
        p.rect(-8,24,416,9,0xA4113E)
        p.thread(-6,27,420,0xFFDBB8)
        for x in range(-8,415,8):
            p.dot(x,33,4.3,0xFFF5DC)
            p.dot(x,34,1.3,0xDA8794)
        for i in range(-3,412,5):
            y=35-8*cos(i*.032)
            p.dot(i,y+1,2.7,0x9A5029)
            p.dot(i,y,2.3,0xFFE9A3)
            p.dot(i-.6,y-.6,.8,0xFFFFEB)
        for x in (99,296):
            p.dot(x,44,2.4,0xE2AD40)
            p.dot(x,48,5.3,0x962347)
            p.dot(x,48,4.3,0xF45169)
            p.dot(x-1.3,46.8,1.7,0xFFB095)
        p.rail(219,[0xFFFACD,0xD19759,0xEA7D88],15)

def crystal(p):
    p.fill(0x0D2B54,0x226BA6,0x95E1F9,0x1A5891)
    for x in range(-29,430,31):
        p.poly([(x,15),(x+16,15),(x-6,93),(x-27,93)],(193,239,255,38))
    for n in range(31):
        x=n*14-10
        y=32+4*cos(n*1.33)+n%3*1.7
        p.line([(x,22),(x,y)],0xDEF7FF,.59)
        p.poly([(x,y-4),(x+4,y+2),(x+2,y+9),(x,y+14),(x-4,y+3)],0x7DCEE9)
        p.poly([(x,y-4),(x+2,y+5),(x-3,y+4)],0xF4FBFF)
        p.poly([(x-3,y+4),(x,y+14),(x+1,y+3)],0xC7EBF6)
        p.line([(x,y-3),(x,y+12)],0xFDFEFF,.7)
        if n%4==1:
            p.light(x,y+2,14,0xC8FFFF,166)
            p.star(x,y,6,0xFFFFFF)
    p.rail(57,[0x7E4F2D,0xFED078,0xFFF8D8,0xD18A3F,0x7D4B26],5)
    p.plank(86,0x317AB1,0x0E4167,0x175481,0x97DBF3)
    p.rail(218,[0x143A6B,0x88DAF7,0xB6DAF1,0x438CCB,0xF6FBFF],15)

def valves(p):
    p.fill(0x101F21,0x082728,0x09151B)
    p.rail(23,[0x283939,0x577577,0x131B22,0x080F11],9)
    for x in range(20,407,60):
        p.slot(x-21,31,42,40,0x111B1D,0x060B0B,0x263A3B,9)
        for a in [-6,6]:
            p.rect(x+a-5,34,10,26,0x295753,5)
            p.rect(x+a-3.5,36,7,24,0x112522,3)
            p.rect(x+a-1.6,39,3,14,0x68EAB2)
            p.line([(x+a-3,45),(x+a+3,45)],0xD9F7BF,.7)
            p.rect(x+a-3.5,38,1,8,0xCAF5DA)
            p.rect(x+a-2,50,4,3,0xF8BB4F)
            p.light(x+a,50,7,0xFF702A,117)
        p.rect(x-13,56,26,6,0x7E896F,1)
        p.rect(x-15,61,30,4,0x080F0D)
        p.light(x,42,18,0x2CFBBD,66)
    p.rail(65,[0x44615B,0x181F1C,0x071012],16)
    p.plank(86,0x173A35,0x091112,0x05080A,0x3A705B)
    p.vent(-4,217,102,4,15,0x091414,0x4B594C)

def matte(p):
    p.fill(0x252526,0x141515,0x080A0D)
    p.rail(23,[0x484949,0x212222,0x1B1C1D],6)
    p.slot(25,33,350,25,0x111112,0x050709,0x585556,3)
    p.rule(40,46,320,80,0x797470,2.5)
    p.rect(38,40,324,2,0x3D3833)
    for x in range(40,363,20):p.rect(x,36.5,1,6,0xC2BBAB)
    p.rect(199,34,2,22,0xFF7F29)
    p.light(200,44,12,0xFD5821,53,22)
    p.plank(90,0x202225,0x0D0D0D,0x050506,0x4B4C4D)
    p.rect(-8,226,416,1.3,0xC56621)

def rail(p):
    p.fill(0x112F39,0x0D4850,0x184B4D)
    p.rect(-8,22,416,46,0xF8E5BA)
    for x in range(-18,431,40):
        p.poly([(x,26),(x+24,26),(x+8,52),(x-16,52)],0xD4C8A4)
        p.line([(x,26),(x+20,51),(x+40,26)],0x1A3841,2.5)
        p.rect(x+18,50,5,24,0x204242)
    p.rail(22,[0x18232A,0xBDD3B5,0x142936],6)
    p.rail(51,[0x192931,0x698169,0x1B3F43],5)
    for x in [36,348]:
        p.dot(x,42,14,0x192833)
        p.dot(x,42,11.5,0xFFEDC1)
        for i in range(12):
            p.dot(x+9*sin(i*pi/6),42+9*cos(i*pi/6),.95,0x152933)
        p.line([(x+2,37),(x,42),(x-7,44)],0x142832,1.5)
        p.dot(x,42,1.8,0xD05A28)
    p.rect(112,31,170,21,0x192E34,2)
    for i in range(7):
        x=117+i*23
        p.rect(x,34,19,15,0x0B2026,1.5)
        p.rect(x+2,37,13,3,[0xFFF2BC,0xF7A43F,0xE9542C][i%3])
        p.rect(x+1,42,15,1,0xA3AB91)
        p.rect(x+1,45,9,1,0x7DAB99)
    p.plank(90,0x214D4D,0x5F7763,0x1B3F44,0xA7B596)
    p.rail(214,[0x163B3C,0xFEE4AE,0xCF5A2C,0xFBEDD4,0x204A42],18)

def prism(p):
    p.fill(0x87CBE1,0xFCE9D7,0xA6CBE1)
    col=[0xEC767A,0xF19847,0xF5D26B,0x48BBAB,0x638BD7,0x9B79C3]
    for x in range(-37,450,57):
        c=col[(x+37)//57%6]
        p.poly([(x,12),(x+65,20),(x+13,160)],(*rgb(c),135))
    p.line([(x,32+sin(x/35)*1.3) for x in range(-8,410,3)],0xA7816E,1.1)
    for i,x in enumerate((14,61,108,154,200,246,292,338,384)):
        y=32+sin(x/35)*1.3
        c=col[i%6]
        if i%2:
            p.poly([(x-22,y+1),(x+10,y+7),(x,y+21)],c)
            p.poly([(x-22,y+1),(x+32,y+7),(x,y+13)],tint(c,0xffffff,.48))
            p.poly([(x-22,y+1),(x+4,y+14),(x-1,y+21)],tint(c,0x30284D,.3))
        else:
            p.poly([(x,y-6),(x-13,y+4),(x,y+18),(x+13,y+3)],c)
            p.poly([(x,y-6),(x-13,y+4),(x,y+18)],tint(c,0xffffff,.46))
            p.line([(x-13,y+4),(x+13,y+4)],0xFFF6EB,.8)
            p.line([(x,y-6),(x,y+18)],0xFFFCF6,.8)
    p.plank(88,0xF6E3BE,0x908EBF,0x996999,0xFFFFFF)

def pcb(p):
    p.fill(0x164C45,0x236657,0x154339)
    for mirror in (False,True):
        for i in range(9):
            x=24+i*12
            pts=[(x,18),(x,32+i%4*5),(x+18,50+i%4*5),(x+53,50+i%4*5)]
            if mirror:pts=[(400-u,v+3) for u,v in pts]
            p.line(pts,0xABC087,1.2)
            for a,b in [pts[-1],pts[1]]:
                p.dot(a,b,2,0xE4D6A2)
                p.dot(a,b,.9,0x133C2C)
    for x in [20,380]: p.screw(x,40,5,0x10372D,0xE7E8C9)
    for x in [78,223,307]:
        for i in range(6):p.rect(x-10+4*i,32,2.3,22,0xD2CAA1)
        p.rect(x-13,36,26,14,0x152D2D,2)
        p.dot(x-9,40,1.55,0x7B9390)
        p.line([(x-4,42),(x+7,42)],0x6E8E85,1)
    for i in range(19):p.rect(147+i*5,22,3,14,0xE1B962)
    p.plank(82,0x407E70,0x164237,0x102C2B,0xACE2BF)
    p.poly([(39,12),(102,12),(15,176),(-8,176),(-8,114)],(215,253,242,37))
    p.line([(106,14),(5,214)],(235,253,253,80),2)
    p.rail(216,[0x9FD4CD,0x245950,0x91C8BE,0x143931],19)

SETS={'shop':shop,'book':book,'lagoon':lambda p:sea(p,False),'wheel':lambda p:wheel(p,False),'wheelblack':lambda p:wheel(p,True),
      'jukebox':diner,'silver':silver,'amp':lambda p:amp(p,False),'pulse':lambda p:amp(p,True),'tape':lambda p:analogue(p,False),
      'matrix':lambda p:analogue(p,True),'metro':metro,'studio':studio,'luna':lambda p:sky(p,False),'arcade':arcade,'folder':cable,
      'orbit':lambda p:cosmos(p,False),'berry':lambda p:sweets(p,False),'soda':lambda p:sky(p,True),'crystal':crystal,
      'matte':matte,'stride':rail,'ion':lambda p:cosmos(p,True),'pop':lambda p:sweets(p,True),'prism':prism,'tube':valves,
      'clear':pcb,'year2027':dawn,'year2027n':winter}
def shopfront(kind):
    p=Print(2740+sum(ord(x)*(i+1) for i,x in enumerate(kind)))
    SETS[kind](p)
    if kind in ('shop','studio','matrix'):return p.grain(2.5,1.2,3.6)
    if kind in ('wheel','wheelblack','amp','silver','matte','ion'):return p.grain(1.6,1.85)
    return p.grain(1.9 if kind!='arcade' else 0, fibres=1 if kind in ('book','prism','year2027') else 0)
