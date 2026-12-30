# SPDX-License-Identifier: MIT
"""Tiny vistas for both edges of the playback screen. Drawn in a shared coordinate system."""
from press import *
from postcards import city, fish


def skyline(p,y,back,front):
    city(p,y-19,back,0xD59395,[0xD68C97,0xEDBF8D],True)
    for x in (-4,18,49,69,318,347,368,390):
        w=p.r.randrange(11,21)
        h=p.r.randrange(25,48)
        ink=p.r.choice(front)
        p.rect(x,y-h,w,h+3,ink)
        if x%3:
            p.rect(x+3,y-h-4,5,4,ink)
            p.line([(x+5,y-h),(x+5,y-h-9)],ink,.8)
        for row in range(y-h+4,y,4):
            if p.r.random()>.54:
                p.rect(x+2,row,w-4,1,(235,159,169,59))
            for col in range(x+2,x+w-2,4):
                if p.r.random()<.46:
                    p.rect(col,row,2,1.4,p.r.choice([0xFFC173,0xAF93C5,0xFFE8A3,0xF49162]))
        p.rect(x,y-h,.7,h,(252,166,173,107))
    city(p,y+4,front,0xC77D6A,[0xFFE8A3,0xEDB474,0xEE8562,0xACA4CF])


def viaduct(p,y,stone,bright,night):
    for x in range(-31,432,49):
        for i in range(6):
            u,v=x+8*i,22-abs(2.5-i)*5.8
            p.line([(u,y),(u+7,y+v),(u+15,y)],stone,1.3)
        p.rect(x,y,5,33,night)
        p.rect(x,y,.8,32,bright)
        p.rect(x-2,y+22,9,13,stone,1)
    p.rail(y-4,[bright,stone,night],6)
    p.rail(y+10,[stone,bright,stone,night],5)


def train(p,x,y,width,coach,light,stripe,window):
    p.rect(x+1,y+13,width-2,4,0x111426,1)
    for j in (x+4,x+width-9):
        p.rect(j,y+15,7,4,0x0A0C1C,2)
    p.rect(x,y+1,width,14,coach,1.8)
    p.rect(x,y+1,width,1.6,light,1.1)
    p.rect(x+3,y-1,width*.36,2,0x65576D)
    p.rect(x,y+10,width,2,stripe)
    p.rect(x,y+14,width,1,0x423441)
    for j in range(4,width-6,7):
        p.rect(x+j-1,y+4,6,5,0x312838,.7)
        p.rect(x+j,y+4.3,4.8,3.8,window,.5)
        p.rect(x+j+.5,y+4.6,2.3,1.5,light)
        if j%3:p.rect(x+j+3.3,y+6,1.5,2,0xAC6853)
    for u in (x+2,x+width-6):
        p.rect(u,y+3.7,4.5,10,0x2A2432,.7)
        p.rect(u+.65,y+4.3,3.2,9,coach)
        p.rect(u+1,y+5,2.5,3.5,window)
    p.light(x+width*.53,y+5,width*.65,0xFF8C3B,55,9)


def mast(p,x,y,h):
    ink,light=0x331F38,0xFFC085
    p.poly([(x-12,y),(x-4,y-.32*h),(x,y-.8*h),(x+4,y-.32*h),(x+12,y),
            (x+7,y),(x+2,y-.22*h),(x-2,y-.22*h),(x-7,y)],ink)
    p.line([(x-11,y),(x-3,y-.37*h),(x,y-h),(x+3,y-.37*h),(x+11,y)],0xF48555,1.5)
    for i in range(7):
        v=y-4-h*i*.096
        w=9.4/(1+i*.75)
        p.line([(x-w,v),(x+w,v-6),(x-w,v-6),(x+w,v)],0xEA8159,.75)
    for d,w in ((.37,17),(.63,11)):
        p.rect(x-w/2,y-d*h,w,4,ink)
        p.rect(x-w/2,y-d*h,w,1,light)
        p.rect(x-w/2+2,y-d*h+2,w-4,1,0xF0613B)
    p.dot(x,y-h,1.55,0xFFE0A7)
    p.light(x,y-h,8,0xFF3C2D,173)


def metro(p):
    p.fill(0x0C0C21,0x1D1B42,0x894965,0xF19762,0x25132B)
    p.stars(103,25,111,0xF7DBC2,[(360,63,21),(35,63,7)])
    for x,y,w in [(7,49,21),(41,56,29),(311,87,44),(380,54,21),(354,92,42)]:
        p.line([(x,y),(x+w,y-.4)],(239,170,171,76),.8)
    p.light(360,63,45,0xFFAB54,164)
    p.dot(360,63,16,0xFFE3A0)
    for x,y in ((27,33),(375,96),(42,74)):p.star(x,y,2.6,0xFFDAAD)
    p.light(41,134,76,0xFD7849,86,19)
    mast(p,36,136,83)
    skyline(p,150,[0x694762,0x523B56,0x4C3854],[0x31243C,0x1C1B38,0x22182E])
    p.grad(-8,153,416,87,[0x31233B,0x201E36,0x0B101F])
    for i in range(208):
        y=p.r.uniform(176,222)
        x=p.r.choice([0,320])+p.r.uniform(-2,80)
        p.rect(x,y,p.r.uniform(2,14),.65,p.r.choice([0x514057,0x47324D,0x6A4757,0x3F354F]))
    for i in range(42):
        y=p.r.uniform(180,221)
        p.rect(356+p.r.uniform(-9,9),y,p.r.uniform(1.2,9),.8,p.r.choice([0xA66455,0xFFE091,0xDF9867]))
    viaduct(p,175,0x2C2030,0x926158,0x0B0E22)
    for x in (-14,34,302,350):
        train(p,x,154,47,0xB43C24,0xFFF4CF,0xFCA45E,0xFFBC69)
    for x in [11,388]:
        p.line([(x,175),(x,136),(x+9,136)],0x0C0C21,1.9)
        p.rect(x+5,137,5,2,0xFFEC91)
        p.light(x+7,139,12,0xFF9A37,183)
    p.rail(218,[0x99756A,0x191218,0x302235,0x151326],22)
    for a,b in ((5,76),(324,395)):
        p.rule(a,225,b-a,24,0xC6815A,4)
        p.rect(a,233,b-a,1,0x844335)
        p.rect(a+47.5,223,2,12,0xFFA143)
        p.light(a+48,231,7,0xE07428,90)
    return 1.15,0,.0


def car(p,x,y,c):
    ink=0x181934
    p.line([(x-7,y-13),(x+1,y-3),(x,y+2)],ink,2.4)
    p.rect(x-12,y-14,13,3,ink,1)
    p.rect(x-6,y-2,12,3,ink,1)
    p.rect(x-18,y,36,22,ink,6)
    p.rect(x-16.5,y+1.6,33,18.5,c,5)
    p.line([(x-14,y+5),(x-11,y+3),(x+11,y+3)],tint(c,0xffffff,.72),1)
    for j in range(3):
        a=x-13+9.2*j
        p.rect(a,y+5,8.1,9.4,0x2E243E,1.3)
        p.rect(a+.7,y+5.7,6.7,7.25,0xFFCD86,1)
        p.rect(a+1,y+6,6,3.6,0xFFF3BC,.85)
    p.rect(x-13,y+16,26,1.2,tint(ink,c,.5))
    p.rect(x-9,y+21,18,1.7,ink,1)
    p.light(x,y+8,26,0xFFE196,42,9)


def folder(p):
    p.fill(0x181635,0x423570,0x98679A,0xFFAE94,0x331D47)
    p.stars(132,33,144,0xFBF5EE,[(349,59,17),(39,100,22),(363,124,25)])
    p.light(349,59,28,0xFFF0A6,82)
    p.crescent(349,59,13,0xFFF6CC,-.57,.64)
    p.star(373,49,4.2,0xFFF5B6)
    p.star(48,58,3.6,0xFFF5B6)
    for x,y in [(13,72),(361,83)]:
        p.line([(x,y),(x+21,y)],(239,209,227,117),1.3)
        p.line([(x+10,y-3),(x+26,y-3)],(239,209,227,75),.7)
    skyline(p,187,[0x805379,0x6C537C,0x573B66],[0x272447,0x45305C,0x423157])
    city(p,208,[0x141632,0x1D2041,0x28254D],0x6762A9,[0xEAC589,0xE0CED5,0x8A85AC])
    def wire(x):return 81+27*sin(x/289)+.01*x
    for k in (0,-4):
        p.line([(x,wire(x)+k) for x in range(-8,412,3)],0x101632,1.3)
    for x,col in [(41,0xD76D80),(359,0x5E9BBF)]:
        car(p,x,wire(x-6)+13,col)
    for x in (17,385):
        p.rect(x,153,3,64,0x101329)
        p.rect(x-5,157,13,2,0x101329)
        p.line([(x-23,154),(x-11,158),(x,159),(x+27,165)],0x171634,1.4)
    silver=[0x3E3C64,0x9187B4,0xFCF6FF,0xD1CDE6,0x9189AE,0x544977,0x191834]
    for x in (0,392):p.grad(x,22,8,198,silver,True)
    p.rail(210,[0x171228,0x6B6091,0xD3CCF2,0xF8F2FF,0x7D749E,0x392D61],17)
    p.rail(226,silver,14)
    for x in (45,354):
        p.slot(x-20,215,40,7,0x514269,0x322749,0xF8F2FF,3)
        p.rect(x-16,216,29,1.4,0x8C7BA4)
    return 1.4,.38


def boat(p,x,y,w,light,shade,hull):
    p.rect(x-.75,y-w*1.12,1.4,w*1.1,hull)
    p.poly([(x-2,y-w),(x-2,y-2),(x-w*.54,y-2)],light)
    p.poly([(x+1.2,y-w*.8),(x+1.2,y-2),(x+w*.46,y-2)],shade)
    p.poly([(x-2,y-w),(x-w*.26,y-2),(x-w*.54,y-2)],tint(light,shade,.23))
    p.poly([(x-w*.55,y),(x+w*.55,y),(x+w*.34,y+w*.18),(x-w*.33,y+w*.18)],hull)
    p.line([(x-w*.53,y+.1),(x+w*.53,y+.1)],light,1.1)
    p.line([(x+1,y-w*1.11),(x+w*.22,y-w*1.04),(x+1,y-w*.98)],shade,1.3)


def dawn(p):
    sea=0x17485B
    p.grad(-8,0,416,154,[0x134859,0x468292,0xECB47D,0xFF9552])
    for x,y,w in [(17,91,13),(46,83,28),(350,67,61),(320,79,28)]:
        p.line([(x,y),(x+w*.36,y-1),(x+w,y)],(255,235,198,178),1)
    p.light(41,109,49,0xFFDD85,167)
    p.dot(41,109,20,0xFFF4B8)
    for x,y in [(31,64),(49,54),(55,70),(340,58),(349,52)]:
        p.line([(x-3.6,y-1.8),(x,y+.4),(x+3.2,y-1.45)],sea,1.1)
    p.hills(106,[(-8,89),(21,108),(47,114),(68,106),(130,96),(302,103),(350,119),(391,100),(409,103)],0xB36150)
    p.hills(110,[(-8,106),(28,115),(59,113),(83,108),(326,116),(371,118),(409,105)],0x6A505B)
    p.grad(-8,118,416,122,[0xFFB464,0x639A91,0x206977,0x18495A])
    for j in range(106):
        x=p.r.choice([0,320])+p.r.randrange(-12,80)
        p.rect(x,p.r.randrange(120,222),p.r.uniform(2,16),.8,(244,246,187,p.r.randint(26,126)))
    for j in range(40):
        y=p.r.uniform(120,177)
        p.rect(37+p.r.uniform(-12,8),y,p.r.uniform(2,13),.8,0xFFE699)
    boat(p,42,166,23,0xFFF1BC,0xE36B3D,0x1F4150)
    p.poly([(313,140),(342,129),(349,121),(374,117),(401,101),(407,145),(332,148)],0x123746)
    p.poly([(311,138),(341,128),(373,138),(409,111),(409,143),(325,149)],0x376258)
    for u in [374,387,382,390]:p.pine(u,120,p.r.randint(14,34),sea)
    x=358
    p.poly([(x-5,82),(x+5,82),(x+8,123),(x-9,123)],0xFCEBBF)
    p.poly([(x+2,82),(x+5,82),(x+8,123),(x+1,123)],0xD9A680)
    for y,w in ((90,5.5),(107,7)):
        p.poly([(x-w,y),(x+w,y),(x+w+.7,y+7),(x-w-.7,y+7)],0xBC422E)
    p.rect(x-7,72,14,12,sea)
    p.rect(x-4.6,74,9,7,0xFFEA89)
    p.rect(x-10,82,20,3,0x142F42)
    p.poly([(x-9,72),(x,65),(x+9,72)],0xBB482C)
    p.rect(x-1,61,1,5,sea)
    p.poly([(x,60),(x+8,62),(x,64)],0xDD3D32)
    p.light(x,77,15,0xFFAF43,171)
    p.rect(x-2,116,4,7,sea,1)
    p.hills(193,[(0,169),(37,190),(93,173),(301,165),(365,182),(406,151)],0x143D40)
    for side in (0,320):
        for i in range(8):
            x=side+p.r.uniform(4,76)
            p.pine(x,200,p.r.randint(6,29),0x183442)
    p.rect(-8,191,416,49,0xF7EFCF)
    p.seam(198,0x668784,0xFFFCDE)
    for x in range(-6,412,7):p.dot(x,191,2.4,0x163736)
    for x in range(-8,406,16):
        p.poly([(x,231),(x+7,231),(x,240),(x-7,240)],0xB33723 if x%32==8 else 0x1B4A65)
    # Cancellation mark and waves crossing the bottom of the stamp.
    for y in (209,214,219):
        p.line([(x,y+2*sin(x/10)) for x in range(-7,410,2)],(44,83,78,149),.7)
    for r in (13,10):p.arc(365,210,r,r,0,360,0x4F6960,.85)
    p.star(365,210,6,0x435D57)
    return 1.6,0,0,1.1


def winter(p):
    p.fill(0x111329,0x252A57,0x774562,0xFDA76D)
    p.stars(122,27,143,0xC1DEFF,[(36,70,20),(361,76,17)])
    p.light(36,70,36,0xFFF7BB,87)
    p.crescent(36,70,15.5,0xFFF1C8,-.55,.73)
    for x,y in [(57,55),(17,94),(332,85),(381,53)]:p.star(x,y,3.2,0xFFEDAD)
    p.hills(111,[(-8,123),(21,98),(60,115),(80,105),(312,104),(347,117),(384,91),(412,120)],0x61759B)
    p.hills(128,[(-8,101),(47,128),(78,120),(310,114),(368,135),(389,113),(410,121)],0x364C75)
    for j in range(-5,406,8):p.pine(j,153,p.r.randint(16,43),0x132750,0xB9D6E4)
    for x,h in ((16,14),(36,21),(58,13),(336,15),(382,13)):
        y=153-h
        p.rect(x-10,y,20,h+1,p.r.choice([0x8E403D,0x64445E,0x874F41]))
        p.poly([(x-13,y),(x,y-11),(x+13,y)],0x182947)
        p.line([(x-12,y),(x,y-11),(x+12,y)],0xFFFCED,3)
        for v in (-6,0,5):p.rect(x+v-1,y+4,3,6,0xFFE696)
        p.light(x,y+5,14,0xFF9D41,83,6)
    x=360
    p.rect(x-9,102,18,52,0xA24635)
    p.rect(x+3,102,6,52,0x723038)
    p.rect(x-6,124,12,31,0x472447)
    p.rect(x-4,129,8,13,0xFFBD69,4)
    p.rect(x-.6,129,1.2,13,0x5D2A2F)
    p.poly([(x-12,106),(x,75),(x+12,106)],0x0C1832)
    p.poly([(x-12,106),(x,75),(x-5,106)],0xA6C9E4)
    p.rect(x-12,104,24,3,0xFFE8D0)
    p.dot(x,114,6,0x2D1A2B)
    p.dot(x,114,5,0xFFE2A5)
    p.line([(x,111),(x,114),(x+3,115)],0x331F28,1.3)
    p.star(x,75,5,0xFFE48A)
    p.grad(-8,153,416,87,[0xF5F4FF,0x88A6D5,0x213462])
    for x in range(-18,426,36):
        p.rect(x,178,37,56,0x2A3557)
        p.arc(x+18,211,16,24,180,360,0xBBBDC8,2.1)
        p.dot(x+18,214,13,0x142448,24)
        for j in range(1,10):
            u=pi*j/10
            p.line([(x+18+14*cos(u),211-23*sin(u)),(x+18+17*cos(u),211-25*sin(u))],0x8385A1,.8)
    p.rail(175,[0xFDF0DD,0x9FB6D7,0x21365A,0x1A2241],8)
    for l in (-12,34,301,347):
        train(p,l,156,45,0x9F1E25,0xFFEAB5,0xEC9E49,0xFFD076)
    for x,h in [(10,45),(26,23),(385,51),(370,25),(329,27),(73,30)]:
        p.pine(x,235,h,0x12254A,0xD6EEFF)
    for i in range(84):
        x=p.r.choice([0,320])+p.r.randrange(80)
        y=p.r.randint(87,224)
        if abs(x-360)>10 or y>148:p.dot(x,y,p.r.uniform(.33,.88),0xE6F8FF)
    p.rail(222,[0x182443,0xEBBC66,0xB47544,0x3B2332,0x17213A],17)
    return 1.3,0,0

SCENES={'metro':metro,'folder':folder,'year2027':dawn,'year2027n':winter}


def bubble(p,x,y,r,c,halo=0xBEFEFF):
    p.dot(x,y,r,(*rgb(halo),25))
    p.arc(x,y,r,r,0,360,(*rgb(c),171),.75)
    p.arc(x,y,r*.88,r*.88,192,283,c,max(.75,.14*r))
    p.arc(x,y,r*.89,r*.89,38,99,halo,max(.5,.08*r))
    if r>=4:p.dot(x-.32*r,y-.48*r,.17*r,c)

def lagoon(p):
    # The bright dancing surface is seen obliquely. The rays lose their definition at depth.
    p.fill(0xD5FFF9,0x13BEE5,0x168DC1,0x076799,0x094472,0x0C3862)
    for x in (-23,304):
        for j in range(11):
            u=x+p.r.randrange(0,162)
            p.poly([(u,15),(u+p.r.uniform(5,20),15),(u-37,p.r.uniform(154,209))],(204,255,254,24))
        for j in range(38):
            u,v=x+p.r.randrange(145),p.r.uniform(19,58)
            w=p.r.uniform(7,19)
            p.arc(u,v,w,w*.37,p.r.choice([9,133,206,259]),355,(210,255,255,max(14,int(185-3*v))),p.r.uniform(.5,1.5))
        for j in range(53):
            p.dot(x+p.r.random()*115,p.r.uniform(57,235),p.r.uniform(.22,.76),(203,251,254,104))
    for j,(x,y,r) in enumerate([(14,73,4),(41,60,6.5),(66,93,2.5),(26,153,8),(44,182,3.4),
                                 (351,84,3.6),(375,73,10),(339,119,6),(375,142,2.5),(359,186,4.6)]):
        bubble(p,x,y,r,0xEDFFFF)
    for u,v,r in [(11,102,3),(20,96,2),(40,128,2.7),(62,131,2),(362,105,3),(384,110,2),(389,98,2.6)]:
        fish(p,u,v,r,0x86DACF)
    for x,y,r in [(30,115,9),(51,106,6.1),(367,158,11.6),(342,171,6.5)]:
        fish(p,x,y,r,0xFFC359)
        p.arc(x,y+.5,r*.46,r*.64,104,256,0xFFF8CC,r*.28)
        p.arc(x+r*.7,y+.5,r*.54,r*.64,108,252,0xF1743B,r*.24)
        p.dot(x-.55*r,y-.08*r,r*.11,0x1F3446)
    for x in (0,320):
        for i in range(11):
            u=x+p.r.randrange(90)
            p.dot(u,232+p.r.randrange(10),p.r.randrange(10,26),p.r.choice([0x1C6A7B,0x18526A,0x226383]))
        for i in range(18):
            u=x+p.r.choice([0,63])+p.r.uniform(-4,17)
            h=p.r.uniform(20,58)
            a=p.r.uniform(0,6)
            p.line([(u+3.4*sin(a+j*.34),243-j*h/20) for j in range(21)],p.r.choice([0x055165,0x047980,0x159D96,0x073E54]),p.r.uniform(1.4,3.2))
        for i in range(16):
            u=x+p.r.randrange(90)
            p.dot(u,244,p.r.randrange(7,19),p.r.choice([0x063357,0x0A2A46,0x133D5A]))
    return .9,0,0


def paper_house(p,x,y,w):
    p.rect(x-w*.5,y-w*.74,w,w*.74,0xFFE4AF)
    p.rect(x+w*.25,y-w*.74,w*.25,w*.74,0xDCA981)
    p.poly([(x-w*.62,y-w*.67),(x-w*.14,y-w*1.16),(x+w*.65,y-w*.67)],0xA83C32)
    p.rect(x-w*.27,y-w*.38,w*.17,w*.38,0x754C51)
    p.rect(x+.02*w,y-w*.44,w*.16,w*.2,0x6EAAB7)

def paper_bus(p,x,y):
    p.dot(x,y+1,25,(83,49,49,134),2.7)
    p.rect(x-22,y-22,44,19,0x8F443B,4)
    p.rect(x-22,y-23,44,18,0xDA513B,4)
    p.rect(x-9,y-25,14,2,0xDFA683,1)
    for j in range(4):
        u=x-19+10*j
        p.rect(u,y-20,8,8,0xFBE7B9,1.4)
        p.rect(u+.8,y-19,6.5,6.3,0x80C5C7,1)
        p.poly([(u+1,y-19),(u+5,y-19),(u+1,y-13)],(247,255,247,138))
    p.rect(x-22,y-10,44,2,0xFBE7B9)
    for u in (x-13,x+13):
        p.dot(u,y-4,4.8,0x493942)
        p.dot(u,y-4,2.05,0xFFF6D7)
    p.dot(x+20,y-6,1.5,0xFFEC9F)

def book(p):
    p.fill(0x5594A6,0x88BFC2,0xFCE4BC,0xE4A479)
    p.dot(354,81,16,0xFFE28D)
    p.arc(354,81,14,14,0,360,0xFFEFAB,.8)
    for x in (0,320):
        pts=[(x+i,29+18*sin(pi*i/81)) for i in range(-3,85,3)]
        p.line(pts,0x784938,.85)
        for i in range(5):
            u=x+8+16*i
            y=29+18*sin(pi*(u-x)/81)
            slope=.68*cos(pi*(u-x)/81)
            p.poly([(u-6,y-slope*6),(u+2,y+14),(u+6,y+slope*6)],(98,57,45,70))
            p.poly([(u-6,y-slope*6),(u,y+12),(u+6,y+slope*6)],[0xBB4435,0xFFCF5A,0xFFF6D9,0x167270,0xEC7650][i])
    for x,y,r in [(27,88,14),(63,105,8),(381,105,11)]:
        p.cloud(x,y+2,r,(74,59,53,54))
        p.cloud(x,y,r,0xFFFCDE)
    for j,ink in enumerate([0xA98484,0x80728A,0x486873,0x205459]):
        pts=[(i,125+19*j+10*sin(i/24+2*j)+7*cos(i/15-j)) for i in range(-9,418,5)]
        p.poly(pts+[(416,220),(-9,220)],ink)
        p.line(pts,tint(ink,0xffe7bd,.64),1.2)
    for x,y,h in [(6,169,33),(14,173,21),(58,159,23),(64,160,30),(332,153,23),(393,164,32),(365,162,19)]:
        p.pine(x,y,h,0x24474A)
    paper_house(p,343,158,18)
    paper_house(p,357,160,11)
    p.rail(188,[0xF2BD79,0xA27D6C,0x705C63,0x372E49],23)
    for i in range(-6,408,18):p.rect(i,202,10,1.3,0xF9DCAA)
    paper_bus(p,39,194)
    p.rect(371,135,3,59,0xEEDAB9)
    p.dot(372,132,10,0xF7E5B0)
    p.dot(372,132,8,0x0F7482)
    p.rect(367,129,10,5,0xFFF9DF,1.4)
    for u in (369,373):
        p.rect(u,130,2.4,1.8,0x236770)
        p.dot(u+.6,134,1,0xFFF9DF)
    p.rect(363,148,18,13,0xF6E4C2)
    for i in range(3):p.rect(365,151+i*3,14-i*2,.75,0x966247)
    p.grad(-8,211,416,29,[0xF7DAA8,0xFFF3D5])
    p.thread(1,218,398,0x994635)
    for i in range(1,400,12):p.poly([(i,239),(i+5,231),(i+10,239)],0xC0674B if i%24==1 else 0x34898C)
    return 1.7,0,0,1.45
SCENES.update(lagoon=lagoon,book=book)


def luna(p):
    p.fill(0x1264CB,0x489DF2,0xB6EDFF,0xFDFADB)
    for x,y,w in [(51,71,17),(9,113,26),(56,127,11),(330,68,12),(394,106,21),(348,139,16)]:
        p.cloud(x,y+1,w,0xACD0F0)
        p.cloud(x-2,y-2,w*.97,0xE2F5FC)
        p.cloud(x-3,y-3,w*.88,0xFFFFFE)
        p.light(x-2,y-4,w*1.5,0xffffff,58,w*.69)
    for x in (0,320):
        for k in range(12):
            p.rect(x+p.r.random()*65,88+p.r.random()*65,8+p.r.random()*43,.5,(255,255,250,78))
    # A little two-piece diamond kite, high above the hill.
    pts=[(359+6*sin(k/4.5)-.51*k,101+k) for k in range(50)]
    p.line(pts,0x6C6052,.95)
    for j in (10,22,34):
        x,y=pts[j]
        p.poly([(x-4,y-3),(x+4,y),(x+3,y+3),(x-5,y+1)],0xF24F1B if j%3 else 0xFFD541)
    a,b,c,d,e=(345,79),(365,64),(377,81),(359,103),(362,82)
    p.line([d,a,b,c,d],0x903D17,1.4)
    for poly,col in [((a,b,e),0xFFDE54),((b,c,e),0xFF5C19),((a,d,e),0xD7320A),((d,c,e),0xFF9119)]:p.poly(poly,col)
    p.line([b,d],0xFFEEA4,.84)
    p.line([a,c],0xFFED9C,1.1)
    for j,col in enumerate([0x478CAB,0x7ABD47,0x69A20E,0x387B13]):
        pts=[(i,153+19*j+9*sin(i/33+j*2.7)+5*cos(i/73-j)) for i in range(-9,419,4)]
        p.poly(pts+[(415,244),(-9,244)],col)
        p.line(pts,tint(col,0xFCFF9E,.44),1.3)
    for y in range(165,239):
        p.rect(-8,y,416,1,(178,204,28,int(58*(1+cos(y*.12)))))
    for x in (0,320):
        for j in range(420):
            u,y=x+p.r.randrange(83),p.r.uniform(182,246)
            h=(y-176)*p.r.uniform(.02,.155)
            p.line([(u,y),(u+h*.41,y-h)],p.r.choice([(39,84,21,117),(254,255,143,99),(117,156,3,180)]),p.r.uniform(.36,1.1))
    for x,y,r in [(45,198,2.9),(19,212,2.2),(55,223,4.2),(32,218,1.4),(341,216,3.2),(365,204,2),(380,227,3.8),(390,209,1.5),(353,193,1.1)]:
        p.line([(x,y),(x-3,y+3*r)],0x244D1B,1)
        for j in range(6):
            p.dot(x+.69*r*cos(j*pi/3),y+.49*r*sin(j*pi/3),r*.54,0xFEFFEF,r*.43)
        p.dot(x,y,r*.56,0xD86809,r*.4)
        p.dot(x-.4,y-.25,.34*r,0xFFCC2A,.24*r)
    return .84,0,0


def lemonade(p,x,y):
    # Transparent soda bottle on the right. Highlights at the shoulders and on the crown.
    def glass(w,q,d):
        p.poly([(x+a*w,y+v) for a,v in [(-1,-1),(-1,-43),(-.51,-56),(-.48,-76),(.48,-76),(.51,-56),(1,-43),(1,-1)]],d)
        p.dot(x,y-1,w,d,q)
    p.dot(x+9,y+2,27,(105,53,29,82),4)
    glass(14,3,0x045064)
    glass(12.8,2,0xDCFFFF)
    glass(11.8,1,0x00BCCA)
    p.dot(x,y-42,11.3,0x80FFFF,2.6)
    p.grad(x-11.8,y-42,23.6,41,[0x0498B9,0x14E6E7,0x0EB8CC,0x0AE8ED,0x005E8B],True)
    p.line([(x-4,y-63),(x-4,y-55),(x-9,y-42),(x-9,y-4)],0xffffff,1.25)
    p.line([(x+8,y-41),(x+8,y-10)],0x1B7C91,1.5)
    for i in range(23):
        p.dot(x+p.r.uniform(-8,8),y-p.r.uniform(3,43),p.r.uniform(.4,.94),(255,255,255,181))
    p.dot(x,y-75,8,0x0E565F,2.25)
    p.grad(x-8,y-76,16,5,[0x075C66,0xFBFFFD,0x3BBBBC,0x10696F,0x043E56],True)
    p.rect(x-8,y-72,16,1,0xEAFFFE)
    p.rect(x-14,y-34,28,22,0xFFF3B4)
    p.grad(x-14,y-32,28,18,[0xDD5000,0xFFA006,0xFFBE20,0xDF5100],True)
    p.dot(x,y-23,9,0xFFFEDE)
    p.dot(x,y-23,7.4,0xFF8B07)
    for i in range(8):
        a=i*pi/4
        p.line([(x,y-23),(x+8*cos(a),y-23+8*sin(a))],0xFFF4BE,.9)
    p.dot(x,y-23,1.5,0xFFFFED)
    p.rect(x-13,y-7,26,1,(219,255,255,189))


def soda(p):
    p.fill(0x037AA8,0x5EE0FF,0xFFD9AE)
    p.dot(36,73,13,0xFFFCC0)
    p.light(36,73,36,0xFFE7A2,155)
    for x,y,w in [(7,91,13),(64,107,18),(336,75,13),(398,97,22)]:
        p.cloud(x,y+2,w,0x93DAEF)
        p.cloud(x,y,w,0xFFFBDB)
    for i,x in enumerate(range(-10,422,15)):
        light,shade=(0xFF6D23,0xAF3119) if i%2 else (0xFFF5CB,0xCEB997)
        p.dot(x+7.5,35,7.5,0x17485B,7.6)
        p.dot(x+7.5,34,7.3,shade,6.6)
        p.dot(x+7.5,33,7.25,light,6)
        p.grad(x,23,15,10,[tint(light,0xFFFFD5,.46),light])
    p.grad(-8,113,416,72,[0x13415A,0x005176,0x0D94A0,0x23CEC4,0xDDFFE6])
    p.rect(-8,113,416,.75,0xFFFFEE)
    for x in (0,320):
        for i in range(90):
            u,y=x+p.r.uniform(-5,78),p.r.randrange(114,178)
            p.rect(u,y,p.r.uniform(2,14),p.r.uniform(.4,1.3),p.r.choice([(246,255,235,189),(36,109,148,157),(134,248,239,142)]))
        for i in range(3):
            p.line([(x+j,158+i*10+2.2*sin(j*.08+i*1.2)) for j in range(-10,102,2)],0xEDFFFB,1.3)
    boat(p,42,136,32,0xFFFADD,0xFF5D26,0x182E3B)
    boat(p,343,120,13,0xFFFADD,0xF9942C,0x182E3B)
    p.grad(-8,184,416,58,[0xE29963,0xFFE5AB,0xEFBE80])
    for x in (0,320):
        for i in range(140):
            p.dot(x+p.r.random()*80,p.r.uniform(184,241),p.r.uniform(.3,1.05),p.r.choice([0xDFA16A,0xFFF1BA,0xE8B473]),.49)
        for i in range(22):
            u=x+i*4
            p.dot(u,181+1.9*sin(.1*u),p.r.uniform(3,7),0xF3FFEA,p.r.uniform(3,6))
    lemonade(p,369,218)
    for x,y,r in [(22,211,6),(344,222,7),(353,215,5)]:
        p.dot(x+3,y+r,1.4*r,(44,55,71,99),2)
        p.poly([(x,y-r),(x+r,y-r*.35),(x+r,y+r*.61),(x,y+r),(x-r,y+r*.61),(x-r,y-r*.35)],0xFFFFF0)
        p.poly([(x,y+.06*r),(x+r-1,y-.23*r),(x+r-1,y+.5*r),(x,y+.87*r)],0x279FBC)
        p.poly([(x-1,y+.06*r),(x-r+1,y-.23*r),(x-r+1,y+.5*r),(x-1,y+.87*r)],0x8BDCE2)
    for x,y in [(9,141),(63,161),(342,148),(389,112)]:p.star(x,y,4,0xFFFFE8)
    return 1.38,0,0

SCENES.update(luna=luna,soda=soda)


def sprite(p,x,y,rows,col):
    for j,row in enumerate(rows):
        for i,name in enumerate(row):
            if name!='.':p.rect(x+2*i,y+2*j,1.85,1.85,col[name])

def arcade(p):
    # A two-LCD-pixels-per-dot arcade stage with a little lighthouse at the finish.
    navy,sky,sea,ice,white,blue,scarlet,gold=0x071E5F,0x50A5EE,0x126CE5,0x75EBFF,0xFFFEF4,0x053CAB,0xFF3F17,0xFFBF14
    colors=dict(K=navy,D=blue,B=sea,C=ice,W=white,R=scarlet,Y=gold,O=0xF3720E,T=0x18C6FF)
    p.fill(0x179BFD,sky,0xB6EDFF,0xFFEC88)
    for y,light in [(78,sky),(104,0x68CAFF),(134,0x8ADAFE),(160,0xFFDF7F)]:
        p.rect(-8,y,416,36,light)
    clouds=['....WWW.......','...WWWWW.WW...','.WWWWWWWWWWW..','WWWWWWWWWWWWWW','..CCCCCCCCCC..']
    for x,y in [(12,56),(52,84),(314,74),(378,60),(336,94)]:sprite(p,x,y,clouds,colors)
    for x in (0,320):
        for i in range(9):
            h=p.r.randrange(1,6)*4
            p.rect(x+i*10,162-h,12,h,sky)
    for y,d in [(162,sea),(170,sky),(180,blue),(188,navy)]:p.rect(-8,y,416,16,d)
    for x in (0,320):
        for i in range(33):
            p.rect(x+p.r.randrange(42)*2,p.r.randint(82,96)*2,p.r.choice([4,8,10]),1.8,p.r.choice([ice,sky,white]))
    sprite(p,22,132,[
        '......KKKKKK......','....KKWWWWWWKK....','...KWCCCCCCCCBK...','..KWTTTTTTTTTTBK..',
        '.KWBBBKKKKKKBBBBK.','.KBBBKKKKKKKKBBBK.','KYBKDKKKKKKKKDKBYK','KYBKKKCCKKCCKKKBYK',
        'KOBKKKCCKKCCKKKBOK','.KBDKKCCKKCCKKDBK.','.KBBDKKKKKKKKDBBK.','..KDDBBBBBBBBDDK..',
        '.KYKKWWWWWWWWKKYK.','KWWYKBCCTTTTBKYWWK','KYYKKBCDTTTTBKKYYK','.KK.KDDDBBBBDK.KK.',
        '...KKKKKKKKKKKK...','..KRRRRKKKKRRRRK..','.KOYYYYK..KYYYYOK.','.KKKKKKK..KKKKKKK.'],colors)
    for x,y in [(30,92),(338,124),(350,112)]:
        sprite(p,x,y,['..KKKK..','.KWWYYK.','KWYYYYOK','KWYYOYOK','KWYYOYOK','KYYYYYOK','.KOOOOK.','..KKKK..'],colors)
    for x,y in [(27,91),(50,106),(342,111)]:
        sprite(p,x,y,['.W.','WWW','.W.'],colors)
    p.rect(370,95,12,66,navy)
    for i in range(5):p.rect(372,100+12*i,8,12,scarlet if i%2==0 else white)
    p.rect(368,92,16,6,navy)
    p.rect(372,86,8,8,gold)
    p.rect(370,86,2,8,navy)
    p.rect(380,86,2,8,navy)
    p.rect(368,84,16,2,navy)
    p.rect(372,80,8,4,scarlet)
    p.rect(374,76,4,4,navy)
    for x,h in [(356,8),(362,12),(368,6),(376,10),(386,6)]:
        p.rect(x,164-h,10,h,blue)
        p.rect(x,164-h,10,2,ice)
    for x in (0,320):
        p.rect(x,24,80,18,navy)
        p.rect(x,172,80,68,navy)
        for i in range(4):
            u=x+20*i
            p.rect(u,174,18,4,sea)
            p.rect(u,174,18,2,ice)
            p.rect(u,182,18,2,blue)
            p.rect(u,184,2,14,sky)
            for j in range(4):
                for d in [-1,1]:p.rect(u+10+2*d*j,192-2*j,2,2,sea)
            p.rect(u,198,18,2,sea)
        for i in range(7):
            u=x+i*12
            p.rect(u,27,10,6,scarlet)
            p.rect(u+2,27,6,2,gold)
            p.rect(u,36,10,2,sea)
            p.rect(u,214,10,4,blue)
            p.rect(u,220,10,2,sky)
        for j in range(4):
            p.rect(x+2+j*4,204,60 if j<2 else 40,2,[blue,sea,white,sky][j])
        for q,h in [(x,4),(x+76,4)]:
            p.rect(q,25,h,216,blue)
            p.rect(q+2,38,1.75,171,ice)
        p.rect(x,230,80,2,sea)
    return 0,0,0


def stride(p):
    p.fill(0x22606F,0x5AABBC,0xF9DCAC,0xF8BA68)
    city(p,158,[0x456D77,0x75999C,0x4A727F],0x6E9C9B,[0xFFDE9C,0xFAC97B])
    shade,steel,enamel,cream,light=0x10333B,0x436665,0x247465,0xFFEBBE,0xFFFEDE
    p.rail(24,[steel,cream,light],12)
    for x in range(-20,422,24):
        p.line([(x,36),(x+12,55),(x+24,36)],shade,3)
        p.line([(x-1,36),(x+11,55),(x+23,36)],0x638E86,1)
    p.rail(53,[steel,shade,enamel,shade],7)
    for x in (39,360):
        p.rect(x-2,60,4,21,shade)
        p.rect(x,60,1,19,steel)
        p.rect(x-5,59,10,3,steel)
    x,y=39,100
    for r,c in [(28,shade),(26,0xAD9270),(25,light),(24,steel),(22,cream)]:
        p.dot(x,y,r,c)
    for i in range(60):
        t=i*pi/30
        a=16 if i%5==0 else 19
        p.line([(x+a*sin(t),y-a*cos(t)),(x+21*sin(t),y-21*cos(t))],shade,1.5 if i%5==0 else .56)
    p.line([(30,93),(39,100),(53,91)],0x132E32,2)
    p.line([(41,94),(33,117)],0xD34121,.95)
    p.dot(x,y,2.5,shade)
    p.dot(x,y,1,0xF26727)
    p.slot(346,70,29,64,0x132B2F,shade,0xA8B5A0,10)
    for i,col in enumerate([0x77372E,0x7D5E2A,0x4FF9A6]):
        y=83+19*i
        p.dot(360,y,9,0x041B20)
        p.dot(360,y,7.7,col)
        p.arc(360,y,7,7,185,288,tint(col,light,.51),.95)
        p.arc(360,y+1,9,9,194,346,steel,1.5)
    p.light(360,121,20,0x54FFBF,154)
    p.rail(152,[steel,shade,steel],5)
    p.rail(165,[shade,0xD3D0AB,cream],7)
    p.grad(-8,172,416,50,[light,0xB9BA98])
    p.rect(-8,175,416,20,enamel)
    p.rect(-8,197,416,6,0xE34D21)
    p.rect(-8,204,416,2,enamel)
    for x in (0,320):
        for u in (x-9,x+62):
            p.rect(u,178,25,15,shade,2)
            p.grad(u+2,180,21,11,[0xFFBF79,0xFFE2A5])
            p.rect(u+11,179,1.5,13,steel)
        p.rect(x+20,171,39,50,shade,2)
        for u in (x+21,x+40):
            p.grad(u,173,17,47,[0xCA4220,0xE65022,0xB13214],True)
            p.rect(u+2,177,13,18,shade,2)
            p.rect(u+3.5,179,10,14,0xACE3D9,1)
            p.poly([(u+4,180),(u+13,180),(u+4,190)],0xE6FFF3)
            p.rect(u+1,202,15,1,0xFDA45A)
        for u in (x+6,x+58):p.rect(u,221,16,4,shade,1)
    p.rail(219,[0x86988C,shade,0x04181F],8)
    p.rail(227,[cream,steel,0x263C3B],13)
    for i in range(-9,415,11):p.rect(i,229,7,2,0xFAB235)
    return 1.25,0,0

SCENES.update(arcade=arcade,stride=stride)
