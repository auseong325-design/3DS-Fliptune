# SPDX-License-Identifier: MIT
from press import *
MACHINES = {}

CENTRES=(39,361)
STEEL=[0x415565,0xB8C4C9,0xF9FFFD,0x9FAAB0,0x4A5761,0x35404B,0xC9D3DC]
BRASS=[0x60321C,0xEFBA67,0xFFF7BF,0xBC6D2E,0x85532D,0x3E2313]

def ray(p,x,y,angle,lo,hi,c,w=1):
    p.line([(x+r*cos(angle),y+r*sin(angle)) for r in (lo,hi)],c,w)

def record(p,x,y,r,tag,mark,base=0x18141C):
    # Two opposing diffuse reflections in the grooves, with runout and spindle at centre.
    p.dot(x,y+2,r+1,(22,7,4,120))
    p.dot(x,y,r+1,0x1D151A)
    p.dot(x,y,r,base)
    for side in [0,180]:
        for i in range(-24,25):
            a=side+120+1.6*i
            c=tint(base,mark,.19*(1-abs(i)/25))
            p.arc(x,y,r,r,a-1,a+1.1,c,r*.63)
    for j,u in enumerate(range(0,int(r*.56),2)):
        q=r-u
        p.arc(x,y,q,q,0,360,(5,1,9,145) if j%3==0 else (117,103,99,93),.73)
    p.arc(x,y,r,r,189,305,tint(base,mark,.58),.83)
    p.dot(x,y,r*.36,tag)
    p.arc(x,y,r*.32,r*.32,198,332,mark,1)
    p.rect(x-r*.19,y+r*.13,r*.38,.75,mark)
    p.dot(x,y,r*.073,0x21181B)
    p.dot(x,y,r*.031,mark)

def jackets(p,x,y,width):
    inks=[0x7DA9A6,0xA33F36,0xE8BF78,0x332D3A,0x963823,0xFFF0C6,0x344F5B,0xDD7944]
    p.rect(x,y-37,width,37,0x351A14)
    i=0
    while i<width-1:
        h=p.r.randint(23,33)
        w=min(p.r.randint(2,6),width-i)
        col=p.r.choice(inks)
        p.rect(x+i,y-h,w-.65,h,col)
        p.rect(x+i,y-h,.63,h,(255,242,169,98))
        p.rect(x+i,y-h+3,w-.7,p.r.uniform(1,2.3),(255,239,198,167))
        p.rect(x+i,y-p.r.randint(5,9),w-.6,1,(42,11,12,118))
        if w>3:p.rect(x+i+1.25,y-h+7,1,p.r.randint(5,13),(49,23,21,152))
        i+=w

def shop(p):
    ink,body,high,back=0x472112,0x955432,0xF0B065,0x351712
    p.fill(ink,body)
    for y,h in [(29,47),(89,74),(176,43)]:
        for x in CENTRES:
            p.grad(x-31,y,62,h,[back,ink,body])
            if y!=89:jackets(p,x-30,y+h,60)
            p.rect(x-31,y,2,h,(50,21,7,133))
            p.rect(x+29,y,2,h,(50,21,7,148))
            p.light(x,y,42,0xFFCD7F,128,23)
    for j,x in enumerate(CENTRES):
        record(p,x,128,27,0xD74C33 if not j else 0x2C7277,0xFFEEBA)
        p.dot(x,94,2.5,0x381B10)
        p.dot(x,94,1.85,0xEAB477)
        for u in (x-38,x+31):
            p.grad(u,24,7,216,[ink,high,body,body,ink],True)
        p.grad(x-18,85,36,3,BRASS,True)
        p.dot(x,89,14,0xFFE8A3,1.5)
        p.light(x,95,37,0xFFCF82,116,31)
        p.rect(x-18,157,36,6,0x41231A)
        p.rect(x-17,157,34,2,0xD79550)
        p.dot(x,161,2,0xFFCD73,1)
    for y in (76,163,219):
        p.rail(y,[high,0xD58E59,body,0xB06E41,ink,back],11)
        for x in CENTRES:
            p.dot(x-23,y+5,1.5,ink)
            p.dot(x+23,y+5,1.5,ink)
    return 1.75,0,2.2


def vu(p,x,y,theta):
    p.edge(x-28,y,56,42,0x100F12,0xA88B6B,0x41281B,4)
    p.rect(x-25,y+3,50,34,0xC88C53,2.5)
    p.light(x,y+20,34,0xFFE295,255,30)
    p.light(x,y+17,24,0xFFF2AF,145,20)
    ink,hot=0x40201A,0xC2330B
    for i in range(24):
        a=pi*(221+i*4.25)/180
        ray(p,x,y+35,a,25,30 if i%4==0 else 27,ink if i<17 else hot,.85)
    p.arc(x,y+35,24,24,217,291,ink,.85)
    p.arc(x,y+35,24,24,291,320,hot,2)
    p.line([(x-6,y+18),(x-4,y+23),(x-2,y+18)],ink,1)
    p.line([(x+1,y+18),(x+1,y+22),(x+3,y+23),(x+5,y+22),(x+5,y+18)],ink,1)
    ray(p,x+.8,y+36,theta,0,30,(98,40,15,104),1.35)
    ray(p,x,y+35,theta,0,30,ink,.95)
    p.dot(x,y+36,9,0x34251D,6)
    p.screw(x,y+34,1.8,ink,0xF9DF9C)
    p.poly([(x-24,y+4),(x-11,y+4),(x-20,y+36),(x-24,y+36)],(255,255,233,40))


def speaker(p,x,y,r):
    p.dot(x,y+1,r+1,0x946C36)
    for s,c in [(1,0x151316),(.93,0xC18C45),(.89,0x36261C),(.85,0x92612F),(.74,0xD79744),(.6,0xAB7938),(.48,0x946336),(.39,0x241A12)]:
        p.dot(x,y,s*r,c)
    p.light(x-r*.12,y-r*.17,r*.27,0xEFC883,77)
    for i in range(-int(.9*r),int(.9*r)+1,2):
        h=sqrt((r*.94)**2-i*i)
        p.line([(x+i,y-h),(x+i,y+h)],(13,8,6,139),.72)
        p.line([(x-h,y+i),(x+h,y+i)],(13,8,6,139),.72)
    p.arc(x,y,r*.95,r*.95,208,326,0xFFC580,.8)


def studio(p):
    p.fill(0x93592C,0x663E25,0x744326)
    for i,x in enumerate(CENTRES):
        p.grad(x-32,26,64,211,[0x3B3026,0x201D1A,0x2C251C])
        for u in (x-33,x+33):
            p.rect(u,27,.8,210,0xC79E57)
            for y in (33,232):p.screw(u,y,2.27,0x392716,0xFFD997)
        vu(p,x,47,4.26 if not i else 4.92)
        p.seam(97,0x090908,0x665041,1,x-32,x+32)
        speaker(p,x,124,16)
        speaker(p,x,179,30)
        p.vent(x-22,220,12,4,7,0x09080A,0x84693F)
        for u in (x-23,x+23):
            for y in (154,204):p.screw(u,y,1.76,0x231909,0xE8C176)
    p.rail(236,BRASS,4)
    return 1.2,.6,.55

MACHINES.update(shop=shop,studio=studio)


def lead(p,points,width,ink,body,light):
    # A soft, two-tone cable with its shadow on the cabinet.
    for dx,dy,w,c in [(1.7,2,width+1,(0,0,0,38)),(0,0,width+.9,ink),(0,0,width,body),(-.62,-.7,width*.32,light)]:
        p.line([(x+dx,y+dy) for x,y in points],c,w)

def bezier(*points):
    assert len(points)%3==1
    line=[]
    for i in range(0,len(points)-1,3):
        for j in range(24):
            t=j/24
            c=[(1-t)**3,3*t*(1-t)**2,3*t**2*(1-t),t**3]
            line.append(tuple(sum(points[i+k][d]*c[k] for k in range(4)) for d in range(2)))
    return line+[points[-1]]

def wheel(p,black):
    # A single pair of earbuds with an uninterrupted cord. Set one slightly lower like a real pair.
    if black:
        base,high,shade,line,glint=0x14181D,0x343B42,0x03080A,0x455563,0x899AA6
    else:
        base,high,shade,line,glint=0xDBDFE2,0xFFFFFF,0xA6B2BC,0x7B8790,0xFFFFFE
    p.fill(base,high,base,shade)
    for j,x in enumerate(CENTRES):
        p.grad(x-37,25,74,215,[shade,base,high,base],True)
        p.poly([(x-37,25),(x+37,25),(x+37,46),(x-37,161)],(255,255,255,15 if black else 67))
        p.poly([(x+37,63),(x+37,74),(x-37,189),(x-37,178)],(255,255,255,11 if black else 54))
        for u in (x-38,x+35):
            p.grad(u,25,3,215,[line,glint,line,shade],True)
        s=1 if j==0 else -1
        y=90+j*19
        cord=bezier((x-9*s,y+54),(x-9*s,y+84),(x+21*s,184+j*12),(x+19*s,207+j*6),
                    (x+18*s,225+j*6),(x-6*s,222),(x-4*s,245))
        lead(p,cord,3,0x8394A1,0xD6E0E6,0xFFFFFF)
        # Soft white stems, strain relief and lengthwise seam.
        u=x-9*s
        p.dot(u+2,y+29,6,(0,0,0,42),34)
        p.rect(u-3.3,y+38,6.6,19,0xA3B2BE,2)
        p.grad(u-2.6,y+44,5.2,11,[0xD1DBE4,0xFAFCFF,0xB8C6D4],True)
        p.rect(u-5.25,y+8,10.5,38,0x7F8F9B,2)
        p.grad(u-4.55,y+8,9.1,37,[0xA3B5C2,0xFFFFFF,0xEEF3F7,0x91A5B3],True)
        p.rect(u-4.5,y+41,9,1,0xBCCCD3)
        if j:p.line([(u-1.7,y+33),(u-1.7,y+27),(u+1.4,y+27),(u+1.4,y+30),(u-1,y+30),(u+1.7,y+33)],0x738496,.86)
        else:p.line([(u-1,y+27),(u-1,y+33),(u+1.6,y+33)],0x738496,.86)
        # Domed shell and off-centre acoustic grille.
        p.dot(x+2.5,y+3,21.5,(0,0,0,53),23)
        for r,c in [(22,0x758793),(21,0xB1C0CA),(19.5,0xD7E1E6)]:
            p.dot(x,y,r,c,r+1.5)
        p.dot(x-.8,y-3,20,0xF9FEFF,19.7)
        p.dot(x-.6,y-2,18.7,0xE9EFF4,19)
        p.arc(x,y,21,22.6,187,311,0xFFFFFF,2)
        u=x+6*s
        for d,c in [(1,0xA9BAC7),(.925,0xFFFFFF),(.85,0x596B7C),(.76,0x222F3D)]:
            p.dot(u,y-1,13*d,c,17.6*d)
        for m in range(-4,5):
            for n in range(-6,7):
                if (m/4.2)**2+(n/5.64)**2<1:
                    p.dot(u+2.24*m,y-1+2.25*n+(m%2)*.86,.64,0x758692)
        p.arc(u,y-1,10.6,14.5,205,289,0xA7BAC5,.85)
        for k in (-1,0,1):p.dot(x-13*s,y+k*2.9,.82,0x526272)
    return .58,.5,0

def disc(p,x,y,r,toned=False):
    p.dot(x,y+2,r+1,0x13222C)
    # A restrained diffraction pattern generated around the spindle.
    cols=[0x62849E,0xA0BFD1,0xD6F4F9,0x9DCBC3,0xF9DDB0,0xF1ACC7,0xA5BBE1,0x7786A9,0x455E88]
    for i in range(180):
        a=i/180*len(cols)
        c=tint(cols[int(a)],cols[(int(a)+1)%len(cols)],a%1)
        if toned:c=tint(c,0x21ADA4,.47)
        for rot in (0,180):
            p.arc(x,y,r,r,i+rot,i+rot+1.4,c,r*.77)
    p.arc(x,y,r,r,0,360,0xE2FEFB,1.15)
    p.arc(x,y,r*.9,r*.9,0,360,(38,65,86,132),.75)
    for q,c in [(.39,0x658196),(.33,0xDEEEEE),(.3,0x718F9E),(.26,0xB4C8D1),(.18,0x253949),(.14,0x121D27)]:
        p.dot(x,y,r*q,c)

def silver(p):
    p.fill(0xADC0D4,0xFAFDFB,0xDFE6EA,0xBAC4CC)
    for i,x in enumerate(CENTRES):
        p.vent(x-25,38,11,5,10,0x243849,0xFFFDFB)
        p.vent(x-25,208,11,5,10,0x243849,0xFFFFFF)
        for u in (x-31,x+31):
            for y in (31,229):p.screw(u,y,2.16)
        p.grad(x-33,162,66,6,STEEL,False)
        p.rect(x-30,168,60,2,0x2F495D)
        p.rect(x-29,170,58,1,0xFEFFFF)
        p.dot(x,153,25,(46,70,98,68),3)
        p.rect(x-22,187,44,1,0xA2B2BF)
        p.rect(x-22,188,44,1,0xFFFDF8)
        p.dot(x,187,3,0x536577)
        p.dot(x,187,2,0xF3F9FF)
    disc(p,361,121,30)
    for dx,dy,color in [(2,2,0x8296A5),(0,0,0x10355A)]:
        p.poly([(24+dx,99+dy),(57+dx,90+dy),(57+dx,106+dy),(24+dx,115+dy)],color)
        for x,y in [(28,141),(54,132)]:
            p.rect(x-4+dx,y-34+dy,7,35,color)
            p.dot(x-7+dx,y+dy,10,color,7)
    p.poly([(26,100),(55,92),(55,104),(26,112)],0x167EE7)
    p.line([(27,101),(54,93)],0x7CEAFA,1.8)
    for x,y in [(28,141),(54,132)]:
        p.grad(x-3,y-33,5,34,[0x9CEEFF,0x38B8FC,0x0865C4],True)
        p.dot(x-7,y,8.5,0x0579D1,5.6)
        p.dot(x-9,y-1.8,5.4,0x2EB3F4,3)
        p.arc(x-8,y-.55,6,4,195,297,0xC5FFFF,1.4)
    p.star(382,93,5,0xFFFFFF)
    return 1.3,1.88,0

MACHINES.update(wheel=lambda p:wheel(p,False),wheelblack=lambda p:wheel(p,True),silver=silver)


def jukebox(p):
    # Arch lights seen from between the two chrome end caps. A diamond grille behind the glass.
    p.fill(0x842536,0xE13A32,0xAB1B2D)
    for i,x in enumerate(CENTRES):
        p.rect(x-31,30,62,187,0x54121D,12)
        p.rect(x-29,32,58,182,0xEB8565,11)
        p.rect(x-28,33,56,182,0x143734,10)
        p.grad(x-18,48,36,147,[0x215150,0x112622,0x23645A],True)
        for j in range(38,180,12):
            for d in (-1,1):
                p.line([(x-17*d,j+3),(x+17*d,j+26)],0x060F14,2)
                p.line([(x-17*d,j+2),(x+17*d,j+25)],0xB58543,1.2)
                p.line([(x-17*d,j+1.5),(x+17*d,j+24.5)],0xFFDC83,.51)
            p.dot(x,j+13.5,1.8,0x675436)
            p.dot(x-.3,j+13,1,0xFDDD78)
        for u in (x-23,x+23):
            p.grad(u-7.5,44,15,157,STEEL,True)
            p.grad(u-5,44,10,157,[0x7A2922,0xFE9424,0xFFDF5E,0xFFFFB9,0xFFCF50,0x94351C],True)
            for j in range(62,192,23):
                p.dot(u,j,3.4,0xF08016)
                p.dot(u,j-.8,3,0xFFFFC9)
                p.dot(u-1,j-1.5,1.2,0xFFFFFF)
                p.light(u,j,9,0xFFFAAA,126)
        for y in (41,192):
            p.grad(x-31,y,62,10,STEEL)
            p.rect(x-31,y+6,62,1,0x152020)
            p.rect(x-25,y+7,50,1,0xFFCB63)
            for k in (-1,1):p.screw(x+k*24,y+4.5,2.26)
        for r,c in [(17,0x16222B),(16,0xEDE1BF),(15,0x555457),(13.8,0xD0DADE),(12,0x5A2023),(10.9,0xAD2231)]:
            p.dot(x,121,r,c)
        p.arc(x,121,10,10,190,311,0xF26C58,1)
        p.star(x,121,9,0xF5B33E)
        p.star(x-.45,120,6.8,0xFFFFB7)
        p.dot(x,121,1.8,0xFFFEEA)
        p.light(x,121,17,0xFCA340,60)
        p.studs(x-21,208,8,6,0xFFCB61,0x571926,1.75)
    p.rail(216,STEEL,7)
    for i in range(2):
        for j in range(50):
            p.rect(j*8,224+8*i,8,8,0x281C29 if (i+j)%2==0 else 0xFFF4D2)
    return .9,.6,0

def amp(p):
    ink=0x101322
    p.fill(0x393E56,0x20233C,0x45485C)
    p.rail(25,[0x111326,0x625F78,0xFAAB41,0xFFD782,0x281D28],6)
    for j,x in enumerate(CENTRES):
        p.slot(x-32,42,64,167,0x292C43,0x10101B,0x767E93,2)
        u=x-15 if not j else x+15
        p.slot(u-10,52,20,143,0x0F131B,0x040711,0x52586B,1)
        p.rect(u-5,57,1,132,0x26323A)
        p.rect(u+4,57,1,132,0x26323A)
        for m in range(31):
            k=30-m
            dark=0x143139 if m<23 else 0x463527 if m<28 else 0x3E1E22
            on=0x92FB1B if m<17 else 0xF6F524 if m<23 else 0xFFAB22 if m<28 else 0xFD4C23
            lit=m<22-j*5 or m==26-j*4
            p.rect(u-6,182-m*4,12,2.5,on if lit else dark)
        p.dot(u,59,2,0xCEFF68)
        u=2*x-u
        p.slot(u-3,52,6,143,0x141728,0x0A0C16,0x646B83,2)
        for m in range(29):
            for d in (-1,1):
                y=54+m*5
                w=7 if not m%4 else 3.5
                p.rect(u+(6 if d==1 else -6-w),y,w,.8,0xC6C0A4 if m%4==0 else 0x868B95)
        y=92 if not j else 113
        p.rect(u-12,y-8,24,21,ink,2)
        p.grad(u-11,y-7,22,17,[0xF0EEF0,0x9B9FB4,0x6D7088,0x3B4359,0x6E7592])
        p.rect(u-10,y,20,3,0x21191C)
        p.rect(u-9,y+.4,18,1.3,0xFFB239)
        for t in (x-33,x+33):
            for v in (35,227):p.screw(t,v,2.25,0x090916,0xB5BAD9)
        p.vent(x-22,218,12,4,9,0x0A0914,0x737789)
    p.rail(234,[0x4F5062,0x1F2138,0x151425],6)
    return .92,.34,0

def spool(p,x,y,r,n):
    p.dot(x,y+1,r+1,0x0F1C23)
    p.dot(x,y,r,0x512C20)
    for i in range(15,int(r)):
        p.arc(x,y,i,i,n*63+i%3*12,240+i%3*32,0x744333,.24)
        p.arc(x,y,i,i,261+i%3*8,352,0x281F20,.27)
    for radius,c in [(15.5,0x252229),(14.8,0xF1E4C1),(13.6,0xC7AD84),(10.8,0x172631)]:
        p.dot(x,y,radius,c)
    for i in range(6):
        a=(i+(.2 if n else 0))*pi/3
        ray(p,x,y,a,7.7,12,0xF2DDB1,3.8)
        ray(p,x,y,a,8.4,12.3,0xFEF7D6,1.35)
        p.dot(x+12.4*cos(a+.52),y+12.4*sin(a+.52),1.4,0xB84019 if i==0 else 0x625244)

def tape(p):
    dark,steel,cream=0x1D3036,0x4F5C59,0xFDECC8
    p.fill(0xEAD8B3,0xFFE8BC,0xD8C096)
    for j,x in enumerate(CENTRES):
        p.slot(x-35,31,70,178,0x1E2D32,0x070D15,0xFFF7D7,7)
        p.edge(x-32,34,64,153,cream,0xCE945B,0x0C2028,6)
        for u in (x-25,x+25):
            for y in (41,179):p.screw(u,y,2.2)
        for i,c in enumerate([0xD94413,0xF4930A,0xF7C92D,0x3B726E]):
            p.rect(x-31,64+3*i,62,3,c)
        p.rect(x-10,41,20,19,dark,2)
        if j==0:
            p.line([(x-5,56),(x-1,45),(x+1,45),(x+5,56)],cream,2.25)
            p.rect(x-3,51,6,1.8,cream)
        else:
            p.rect(x-4,44,2.5,13,cream)
            for y in (47.4,53.5):
                p.arc(x-.6,y,5,3.5,269,450,cream,2.14)
                p.rect(x-3,y-3.5,3,2,cream)
                p.rect(x-3,y+1.5,3,2,cream)
        p.slot(x-30,79,60,82,dark,0x9F7449,0xFFFEDE,5)
        p.grad(x-28,84,56,73,[0x364A4E,0x12272C,0x31413F],True)
        radius=26 if not j else 20
        sign=-1 if not j else 1
        p.line([(x+sign*radius,111),(x+21*sign,153),(x-15*sign,154)],0x261D1A,1.7)
        spool(p,x,111,radius,j)
        for u in (x-19,x+19):
            p.dot(u,151,4,0x0C141B)
            p.dot(u,151,2.7,0x9DACA9)
            p.dot(u,151,1.3,0xEAE2C2)
        p.poly([(x+8,81),(x+18,81),(x-15,158),(x-25,158)],(255,255,246,23))
        p.rule(x-17,170,34,10,0x73513A,3)
        p.grad(x-25,190,50,14,STEEL)
        for u in (x-17,x+17):p.dot(u,197,5,0x27303B)
        p.rect(x-8,194,16,8,dark,1)
        p.rect(x-5,195,10,6,0xD99137)
        p.vent(x-24,218,13,4,10,0x1C2E32,0xFFF8D1)
    p.rail(234,[0x876139,cream,0x9E8862,0x755636],6)
    return 1.56,.34,0

MACHINES.update(jukebox=jukebox,amp=amp,tape=tape)


def matrix(p):
    # A transparent minidisc caddy on one side, its LCD remote on the other.
    ink,case,lamp,orange=0x10282D,0x13514C,0xC5E3A2,0xEF5526
    p.fill(0xA9B6BD,0xF8F9F8,0xBAC5CA,0xF2F4F3)
    for x in CENTRES:
        p.vent(x-22,33,12,4,7,0x243231,0xFFFFFF)
        for u in (x-31,x+31):
            for y in (33,228):p.screw(u,y,2.25)
        p.seam(207,0x657680,0xFFFFFF,1,x-39,x+39)
        p.studs(x-20,218,11,4,0x1B3635,0xFFFFFF)
        p.studs(x-20,222,11,4,0x1B3635,0xFFFFFF)
    x=39
    p.rect(5,75,69,70,0x4A595B,5)
    p.rect(5,73,68,70,ink,5)
    p.rect(6,74,66,68,0x56B7AA,4)
    p.rect(8,76,62,64,case,3)
    for a in (11,67):
        for y in (79,137):p.dot(a,y,1.5,0x8CCEC7)
    disc(p,x,108,29,True)
    p.rect(24,74,30,35,ink,1.5)
    p.grad(25,74,28,34,[0xCADBDD,0xECFAF9,0x7C9A9F,0xCDE4E9],True)
    p.rect(33,80,12,21,case,1.75)
    p.rect(35,80,8,21,0x488486)
    p.dot(x,108,5.4,ink)
    p.dot(x,108,3.6,orange)
    p.dot(x,108,1.9,0xFAE8BD)
    p.poly([(10,93),(23,93),(55,137),(41,137)],(215,254,249,46))
    p.poly([(9,101),(15,101),(40,137),(35,137)],(215,254,249,29))
    p.rect(14,127,50,12,0xFEF4D0)
    p.rect(14,127,50,1.3,orange)
    p.rect(17,131,12,5,case)
    p.rect(32,132,29,.9,0x946E48)
    p.rect(32,135,20,.9,0x946E48)
    p.slot(15,164,47,17,ink,ink,0xFEFFEE,4)
    p.rect(25,167,26,11,orange,2.6)
    p.dot(38,172,3.25,0xFFF3D2)
    lead(p,bezier((361,56),(362,37),(396,53),(406,39)),3,0x122129,0x212E3C,0x657177)
    lead(p,bezier((361,181),(360,210),(324,179),(314,202)),3,0x122129,0x212E3C,0x657177)
    x=361
    p.grad(x-7,52,14,134,STEEL,True)
    p.rect(x-20,59,41,122,(30,30,40,77),11)
    p.edge(x-21,56,42,122,ink,0xCCDCE1,0x2F4950,11)
    p.slot(x-15,64,30,52,lamp,0xAABFA9,ink,4)
    for i,n in enumerate([3,5,8,6,5,3]):
        for j in range(9):
            p.rect(x-11+i*4,97-j*3.3,2.8,2.4,0x325234 if j<n else 0xA5C489)
    p.poly([(356,103),(356,111),(359,111),(366,107),(359,103)],0x294C2E)
    for y in (126,142):
        p.rect(351,y-6,20,13,0xD6E0E1,3)
        p.rect(356,y,10,1.75,ink)
    p.rect(360,122,2,9,ink)
    p.dot(361,161,8.5,0xFEE7A7)
    p.dot(361,161,7,orange)
    p.poly([(359,157),(365,161),(359,165)],0xFFF4DF)
    return 1.1,1.4,0


def matte(p):
    p.fill(0x232223,0x343233,0x29292A,0x19191B)
    for x in CENTRES:
        p.seam(35,0x171618,0x484345,1,x-38,x+38)
        p.seam(222,0x121112,0x413F3E,1,x-38,x+38)
        for j in range(29):
            for i in range(8):
                u=x-22+i*6+j%2*3
                y=48+j*5
                p.dot(u,y+.66,1.59,0x545253)
                p.dot(u,y,1.69,0x141313)
                p.dot(u,y-.34,1.3,0x0A0909)
        p.rect(x-17,205,34,5,0x100E10,2)
        p.grad(x-16,206,32,3,[0x78321D,0xF88239,0xFFB563,0xF88239,0x78321D],True)
        p.light(x,207,24,0xFF7327,61,7)
        for u in (x-33,x+33):
            p.rect(u,36,1,186,0x171618)
            p.rect(u+1,36,.7,186,0x494749)
    return 1.12,.42,0


def pulse(p):
    # Matching decks share the same platter height. Indigo / ultraviolet and seafoam cue marks.
    p.fill(0x090C2B,0x3F4163,0x0D1426,0x262643)
    for j,x in enumerate(CENTRES):
        hi=0xC099FF if not j else 0x6CFFE9
        for u in (x-29,x+29):
            for y in (33,229):p.screw(u,y,1.9,0x070B21,0xBCBADA)
        for i,c in enumerate([0x151733,0x030919,0x71769C,0x211E43]):
            p.dot(x,121,36-i,c)
        for i in range(60):
            t=i*pi/30
            p.dot(x+33*cos(t),121+33*sin(t),.85,0xC1C4D3 if i%4 else hi)
        record(p,x,121,31,0x645894 if j else 0x544669,hi,0x121126)
        for r,phase in [(28,0),(15,1)]:
            p.line([(x+cos(t)*(r+.7*sin(7*t+phase)),121+sin(t)*(r+.7*sin(7*t+phase))) for t in np.linspace(0,2*pi,150)],(*rgb(hi),200),.79)
        p.dot(x,121,3.6,0x0B1426)
        p.dot(x,121,1.9,0xE7DFED)
        sign=-1 if not j else 1
        u=x+sign*19
        for r,c in [(12,0x0E0E29),(10,0x777692),(9,0x313150),(6,0xB5BCD2),(4,0x353352)]:p.dot(u,62,r,c)
        wire=[(u,64),(x+sign*27,87),(x+sign*16,109)]
        for dy,w,col in [(2,5,0x0D0D20),(0,3.9,0x4F5174),(-.65,1.55,0xEFE6ED)]:
            p.line([(i,k+dy) for i,k in wire],col,w)
        end=x+sign*16
        p.line([(end+sign*3,103),(end-sign*3,115)],0x060B20,7)
        p.line([(end+sign*3,102),(end-sign*3,114)],0x444262,6)
        p.line([(end-sign*2,112),(end-sign*3,114)],hi,6)
        for t in range(6):
            p.rect(x-24+t*9,173,5,3,hi if t%3==0 else 0x746AA4)
        p.slot(x-28,196,56,6,0x060C25,0x0A112B,0xA3A1B6,2)
        for i in range(13):
            p.rect(x-24+i*4,185 if i%3==0 else 188,.86,7 if i%3==0 else 4,0xBABAC7)
        u=x+12*sign
        p.rect(u-6,192,12,16,0x020519,2)
        p.grad(u-5,192,10,14,[0x727BA4,0x44426F,0x2C2F51])
        p.rect(u-.9,193,1.8,12,hi)
    p.rail(235,[0x0A0B20,0x959DC0,0x080A20],5)
    return 1,.56,0

MACHINES.update(matrix=matrix,matte=matte,pulse=pulse)


def scope(p,x,y,phase):
    for r,col in [(34,0x090D13),(32,0x537080),(31,0x2B3A47),(29,0x08131A),(26,0x0B2A35)]:
        p.dot(x,y,r,col)
    p.arc(x,y,33,33,189,316,0x9EA8A4,1.3)
    for i in range(-4,5):
        d=5*i
        h=sqrt(25**2-d*d)
        for dx,dy in [(1,0),(0,1)]:
            p.line([(x+m*h*dx+d*dy,y+m*h*dy+d*dx) for m in (-1,1)],0x28808D if i==0 else 0x1B4E5C,.69)
    pts=[(x+i/4,y-(7+3.5*cos(i*.073))*sin(i*.11+phase)) for i in range(-89,90)]
    p.line(pts,(42,231,251,64),4)
    p.line(pts,0x5BE4F1,1.5)
    p.line(pts,0xE2FAFF,.62)
    p.arc(x-1,y-2,21,21,202,277,0x2C8290,1.8)
    p.arc(x,y-1,21,21,220,249,0x6AAFB3,.87)

def knob(p,x,y,r,t):
    for i in range(31):
        a=(126+i*9.6)*pi/180
        ray(p,x,y,a,r+2,r+(7 if not i%5 else 4),0xDAE9D7,1 if not i%5 else .68)
    p.dot(x+.75,y+2,r+1.6,0x071322)
    p.dot(x,y,r,0x5C7480)
    p.dot(x,y+.7,r-1,0x0C1621)
    for i in range(29):
        ray(p,x,y,i*pi*2/29,r-3,r-.7,0x293C49,.87)
    p.dot(x,y-1,r-3,0x1A293A)
    p.arc(x,y-1,r-3,r-3,195,306,0x62808B,1)
    ray(p,x,y-1,t,2,r-1,0xFFE7AC,1.8)

def ion(p):
    p.fill(0x233A4D,0x29475A,0x21354B,0x0E1C2A)
    for j,x in enumerate(CENTRES):
        for u in (x-30,x+30):
            for y in (34,227):p.screw(u,y,2.9,0x0C1B21,0xB3BECA)
        scope(p,x,87,j*pi/2)
        knob(p,x,155,17,4.02 if j==0 else 5.73)
        p.seam(185,0x020F20,0x436071,1,x-33,x+33)
        for u,c in [(x-15,0xDD6343),(x+15,0xFFCE6A)]:
            for r,ink in [(10,0x080F17),(9,0xB5B2AA),(7,c),(5,0x5E4026),(4,0x05090E)]:
                p.dot(u,204,r,ink)
            p.arc(u,204,8,8,200,300,0xFFFDF4,1)
        p.vent(x-16,222,9,4,7,0x06131C,0x617988)
    return 1.35,.56,0


def chip(p,x,y,w,h):
    p.rect(x,y,w,h,0x0A2927,1)
    p.rect(x,y,w,h-2,0x183B3D,1)
    p.rect(x+1,y,w-2,.8,0x66858A)
    for i in range(2,h-1,3):
        for u in (x-4,x+w-1):p.grad(u,y+i,5,1.6,[0xB4AC90,0xF8E5AD,0x627A77],True)
    p.dot(x+3,y+3,1.36,0x0F2427)

def clear(p):
    p.fill(0x064D43,0x247C65,0x1A604E,0x013334)
    for j,x in enumerate(CENTRES):
        for sign in (-1,1):
            for i in range(6):
                u=x+sign*(26-3*i)
                y=61+sign*i*7
                pts=[(u,40),(u,55+i*3),(x+(29-i*3)*sign,58+i*3),(x+(29-i*3)*sign,117+i*6),
                     (x+sign*4,142+i*3),(x+sign*4,184+i*3),(u,206),(u,221)]
                p.line(pts,(146,228,178,144),.86)
                for a,b in (pts[0],pts[3],pts[-1]):
                    p.dot(a,b,1.42,0xE9D489)
                    p.dot(a,b,.75,0x4C6F48)
        chip(p,x-10,52,20,25)
        for d in (-1,1):
            u=x+23*d
            for k in range(3):
                v=84+k*7
                p.rect(u-5,v,10,4,0xCBC5AD)
                p.rect(u-3,v,6,4,0x303A38)
        p.dot(x,91,7.5,0x113825)
        p.led(x,91,0xABEB58,0x103435,5)
        if j==0:
            p.slot(x-17,111,34,101,0x092927,0x08262A,0xBCD6AC,4)
            for i in range(4):
                p.arc(x,204-i*3,10,2,0,360,0xDBEDE9,.95)
            p.grad(x-5,115,10,6,STEEL,True)
            p.grad(x-12,121,24,78,[0x050F13,0x487788,0x0D3346,0x061929],True)
            p.grad(x-12,121,24,23,[0x9B3E0F,0xFFE8A9,0xFF9C35,0x803614],True)
            p.rect(x-5,132,10,2.4,0x673413)
            p.rect(x-1,128,2.4,10,0x673413)
            p.rect(x-12,144,24,2,0xCDE1D2)
            p.rect(x-12,196,24,2,0x819085)
            for y in (159,165,171):
                p.poly([(x-7,y+2),(x-7,y-2),(x+7,y+2),(x+7,y+6)],0x95C8CB)
        else:
            for i in range(2):
                y=131+59*i
                p.dot(x,y,22,0x072525)
                p.dot(x,y,19.5,0xB6CBAD)
                p.dot(x,y,17,0x511F09)
                for k in range(36):ray(p,x,y,2*pi*k/36,9,17,0xF6AB4C,1.82)
                p.arc(x,y,16,16,190,279,0xFCE5A8,1)
                p.screw(x,y,8.5,0x0F3834,0xD5F3E3,i+.45)
        for u in (x-35,x+31):
            p.grad(u,25,4,215,[0x002E33,0xA3E9D5,0x41A592,0x134A42],True)
        for u in (x-30,x+30):
            for y in (35,226):p.screw(u,y,3.4,0x123A34,0xBCFFF8)
        p.poly([(x-31,40),(x-15,27),(x+31,101),(x+31,141)],(214,255,255,32))
        p.poly([(x-31,52),(x-31,61),(x+31,166),(x+31,155)],(214,255,255,27))
    p.rail(235,[0x18362E,0x61C1A2,0xA0FFF7,0x0C3F39],5)
    return .98,.47,0

MACHINES.update(ion=ion,clear=clear)
