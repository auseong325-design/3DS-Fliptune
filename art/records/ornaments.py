# SPDX-License-Identifier: MIT
from press import *
OBJECTS = {}

from hardware import CENTRES, BRASS, STEEL, lead, bezier, ray
from panorama import bubble

def orbit(p):
    p.fill(0x1F0F1E,0x431624,0x2A101F,0x130E19)
    p.stars(210,28,230,0xFDE5C8,[(39,100,22),(361,146,20),(350,71,14),(54,176,12),(27,52,9),(380,103,8)])
    for j,x in enumerate(CENTRES):
        p.light(x,123,74,0x8F0423,81,116)
        # Very long arcs pass through the hidden centre, under both planets.
        for i,color in enumerate([0x9F3446,0xCA8463,0x701F32]):
            pts=[]
            for u in range(-9,85):
                y=143+(u-36)*(1.3-j*2.34)+i*6-.006*(u-40)**2
                pts.append((x-39+u,y))
            p.line(pts,color,.76 if i else 1.42)
        p.rect(x-39,224,78,1,0xA65647)
        p.rule(x-36,228,72,24,0xC78B69,3)
    p.light(39,100,36,0xFF1935,94)
    p.ringed(39,100,17,0xF13B38,0x731331,0xFFDF86)
    p.ringed(361,146,15,0xFFA874,0xB92836,0xFFF3BE)
    for x,y,r,c in [(350,71,10,0xE33E43),(54,176,8,0xFE9354),(380,103,4,0xEC7360),(27,52,3.8,0xB45966)]:
        p.light(x,y,2*r,c,74)
        p.globe(x,y,r,c,tint(c,0x480D29,.7))
        p.arc(x,y,r,r,193,305,0xFFDB9C,1.1)
        p.dot(x-r*.32,y-r*.56,r*.15,0xFFF7DE)
    for x,y in [(15,133),(45,202),(342,180),(379,61)]:
        p.star(x,y,4.5,0xFFEFBE)
        p.light(x,y,7,0xFFB85A,70)
    return 1.26,0,0


def gem(p,x,y,r,colour):
    p.dot(x+.5,y+1,r+.82,(91,14,38,131))
    p.dot(x,y,r,tint(0x561431,colour,.48))
    p.dot(x,y-r*.1,r*.88,colour)
    p.light(x+.14*r,y+.52*r,r*.48,0xFFBA6B,185)
    p.arc(x,y,r*.9,r*.9,175,317,tint(colour,0xFFFFFF,.71),.84)
    p.dot(x-.23*r,y-.39*r,r*.31,0xFFF9F5,r*.19)
    p.dot(x+.31*r,y+.42*r,.1*r,0xFFF3E2)

def berry(p):
    p.fill(0xFFF3EC,0xFFCFD9,0xFFDEDC)
    for x in range(-64,424,24):
        p.line([(x,0),(x+43,240)],(203,21,84,54),11)
    for y in range(-54,264,24):
        p.line([(-7,y),(406,y+73)],(203,21,84,42),11)
    for y in (42,188):
        p.rect(-8,y,416,20,0x8C1240)
        p.rect(-8,y+.7,416,17.7,0xCD174E)
        for v in (y+4,y+15):p.thread(-3,v,412,0xF6B186)
        for x in range(-3,410,9):
            v=y+20 if y<80 else y
            p.dot(x,v,4.69,0xFBA5B9)
            p.dot(x,v,4.28,0xFFF9ED)
            p.dot(x,v,1.22,0xE77691)
    for j,x in enumerate(CENTRES):
        for y in range(70,118 if j else 103,6):
            p.arc(x,y,2.5,4.1,0,360,0xA05726,1.6)
            p.arc(x,y,2,3.6,112,296,0xFFDB83,.95)
        for i in range(8):
            gem(p,x-28+i*8,197+4*sin(i*pi/7),3.7,0xFFF2DE if i%2 else 0xF38AA6)
        for d in (-1,1):
            p.poly([(x,59),(x+9*d,63),(x+21*d,85),(x+11*d,82),(x+7*d,88)],0xC00C4D)
            pts=[(x,58),(x+18*d,45),(x+27*d,46),(x+27*d,68),(x+18*d,70),(x,61)]
            p.poly(pts,0xA81546)
            p.line(pts,0xFFD66A,1.4)
            p.poly([(x+6*d,58),(x+22*d,49),(x+24*d,64)],0xF13B67)
            p.line([(x+9*d,60),(x+22*d,62)],0xAE1747,1.3)
        gem(p,x,59,7.45,0xFFAF49)
    # Enamel cherries suspended from a stem, with two leaves.
    p.line([(26,134),(41,101),(53,125)],0x812C1E,3)
    p.line([(25,134),(40,101),(52,125)],0xE6A62F,1.53)
    p.poly([(42,102),(50,93),(62,91),(57,101),(50,104)],0x237767)
    p.line([(42,103),(55,97)],0x91DE94,1.25)
    gem(p,27,143,14,0xE11342)
    gem(p,53,135,13,0xF12451)
    # A gold outline around a cast heart, with a single off-centre highlight.
    for size,color in [(1,0xAC542A),(.94,0xFFE082),(.84,0xB40744),(.78,0xF51263)]:
        p.poly([(361+size*25*sin(t)**3,130-size*(20*cos(t)-7.7*cos(2*t)-3*cos(3*t)-1.5*cos(4*t))) for t in np.linspace(0,2*pi,120)],color)
    p.dot(350,119,5,0xFFF1EE,2.65)
    p.star(367,134,5,0xFFF29A)
    p.star(373,125,3,0xFFEED8)
    for x,y,r in [(14,111,4),(56,155,3.6),(338,146,4),(383,103,5),(346,101,2)]:
        p.star(x,y,r,0xFFFEE8)
    p.rail(228,[0xB83456,0xFB99A4,0xA81946],12)
    return .8,0,0,.56

def gear(p,x,y,r,n,brass):
    for j in range(n):
        a=j*2*pi/n
        ray(p,x,y,a,r*.8,r,0x452414,r*pi/n+1.8)
        ray(p,x-.3,y-.5,a,r*.8,r,brass,r*pi/n)
    for j in range(6):
        a=j*pi/3+.17
        ray(p,x,y,a,r*.16,r*.83,0x653813,r*.16)
        ray(p,x-.6,y-.56,a,r*.17,r*.83,brass,r*.12)
    for a,ink,width in [(.9,0x643716,.18),(.87,brass,.12),(.85,0xFFF6C6,.032)]:
        p.arc(x,y,r*a,r*a,0,360,ink,r*width)
    p.dot(x,y,r*.31,0x71451C)
    p.dot(x,y,r*.28,0xFDE098)
    p.screw(x,y,r*.185,0x414251,0xEDF6FA)

def crystal(p):
    p.fill(0x061D4E,0x095FA2,0x0F366D,0x051936)
    for x in CENTRES:
        p.light(x,76,61,0x6BE5FF,100,133)
        for j in range(3):
            u=x-20+j*21
            p.poly([(u,23),(u+16,23),(u-34,148),(u-41,149)],(164,244,255,29))
        p.line([(x,24),(x,58)],0xDCE9EE,.87)
        for y in (37,48,58):
            p.dot(x,y,2.25,0xF7C576)
            p.dot(x-.64,y-.6,1,0xFFFFE2)
        # Each drop is cut to nine different planes.
        a,b,c,d,e,f,g,h=(x,61),(x-19,94),(x-15,108),(x,123),(x+16,108),(x+20,94),(x-5,96),(x+8,102)
        for pts,col in [([a,b,g],0xBFFFFB),([b,c,g],0x60C4F7),([c,d,g],0x1781CD),([d,g,h],0x4ECFFB),([d,h,e],0xF6FFFF),
                        ([e,f,h],0x3B7FC3),([f,a,h],0x6ADEF2),([a,g,h],0xFFFEFD)]:
            p.poly(pts,col)
            p.line(pts,(238,255,255,185),.7)
        p.line([a,b,c,d,e,f,a],0xC6FFFF,1.1)
        for u,v,r in [(x-21,77,4),(x+22,54,4),(x+18,115,3.5),(x-13,95,7)]:
            p.star(u,v,r,0xFFFFF7)
            p.light(u,v,11,0xCDFFFF,87)
        p.grad(x-35,134,70,84,[0x223856,0x3F5672,0x172F4E])
        p.rect(x-35,134,70,1,0x9ED5FA)
        p.rect(x-35,217,70,1,0x9ED5FA)
    gear(p,31,166,23,22,0xF0B454)
    gear(p,57,192,15,15,0xE8AF62)
    p.grad(329,147,62,40,BRASS)
    for i in range(9):
        u=333+i*6.55
        p.rect(u,147,.63,39,(108,45,15,141))
        pin=155+p.r.randrange(14)
        p.dot(u+2,pin,1.87,0x824722)
        p.dot(u+1.6,pin-1,.9,0xFFFCF3)
        v=179+(i%3)*3
        p.grad(u,v,5,208-v,STEEL,True)
    p.grad(330,206,60,6,BRASS)
    for x in (335,385):p.screw(x,208,2.5)
    p.rail(224,[0xABEBFF,0x0F5F92,0x07275C],16)
    p.rail(234,[0x73D4EF,0x00245B,0x056498],5)
    return 1,.48,0

OBJECTS.update(orbit=orbit,berry=berry,crystal=crystal)


def pop(p):
    p.fill(0xA3EBDC,0xC9FFDE,0x81CBB7)
    dark,foam,ruby,cord=0x19314E,0xF3FCE4,0xEF2057,0x162C49
    for x in CENTRES:
        for i in range(5):
            for j in range(13):
                u,v=x-28+i*14,35+j*16
                p.dot(u,v+.8,3.35,0xEDFFF2)
                p.dot(u,v,3.35,0x7EBCAF)
                p.dot(u,v+1,2.37,0x9ED6BC)
    for j,x in enumerate(CENTRES):
        sign=-1 if j else 1
        cord_pts=bezier((x-8*sign,154),(x-23*sign,195),(x+37*sign,172),(x+39*sign,205))
        lead(p,cord_pts,3.1,dark,0x2C3851,0x686C88)
        for width,col in [(16,dark),(13,ruby),(7,0xAE123D)]:
            path=bezier((x,92),(x-8*sign,57),(x+9*sign,54),(x+48*sign,54))
            p.line(path,col,width)
        for k in range(4,len(path),4):p.dot(*path[k],1,0xFFCBC4)
        p.grad(x-8,76,16,29,[dark,0x8C99B0,0xA5BCD3,dark],True)
        for y in (81,85,89):p.rect(x-6,y,12,2,dark)
        p.rect(x-25,95,50,66,(22,57,57,80),17)
        p.rect(x-27,93,54,65,dark,17)
        p.rect(x-26,94,52,62,0xB90B39,16)
        p.rect(x-25,95,50,58,ruby,16)
        p.arc(x-5,113,19,16,180,304,0xFF96A4,1.7)
        u=x+sign*12
        for d,w,h,c in [(-3,32,65,foam),(0,30,69,dark),(3,25,66,0x455369),(4,21,64,0x273750),(7,15,55,0x0C1931)]:
            p.rect(u+sign*d-w*.5,124-h*.5,w,h,c,w*.49)
        for m in range(10):
            for i in (-1,0,1):
                p.dot(u+sign*7+3*i,106+m*4,.86,0x42536A)
        for m in range(4):p.rect(x-12*sign-3.5,116+m*4,7,1.7,0xA80733,1)
        gem(p,x+sign*5,110,4.3,0x04BCAA if j else 0xF81D60)
    lead(p,bezier((30,211),(27,200),(9,196),(-5,206)),3.2,dark,0x343550,0x757794)
    p.rect(29,206,23,12,dark,3)
    p.rect(30,206,21,10,ruby,3)
    p.rect(51,209,19,5,0x6A4726)
    p.rect(52,209,17,3.5,0xFFD781)
    for x in (56,63):p.rect(x,209,1.5,5,dark)
    for x,y,r,c in [(349,206,5,ruby),(373,217,6,0xFFAE21),(336,224,3.9,0x21B2A5),(23,54,4,0xFFAC20),(379,65,5,0x12BEB4)]:
        gem(p,x,y,r,c)
    return .88,0,0


def prism(p):
    p.fill(0x6FACFE,0xC1EAFD,0xF5D6F3)
    for x in (-12,308):
        for i in range(10):
            u=x+p.r.uniform(0,96)
            y=p.r.uniform(21,230)
            p.poly([(u,y),(u+58,y-29),(u-19,y+50)],p.r.choice([(255,206,212,86),(255,255,226,85),(109,224,219,84)]))
    for x,y,w in [(18,75,13),(68,103,10),(334,91,11),(396,77,15)]:
        p.cloud(x,y+2,w,0xCCE1F8)
        p.cloud(x,y,w,0xFFFEFF)
    path=bezier((82,183),(-17,213),(10,118),(31,159),(39,181),(4,162),(30,127))
    for i in range(0,len(path)-1,3):
        p.line(path[i:i+2],0x495BAD,1.17)
    # Glider folded around a pronounced ridge.
    nose=(68,83)
    for pts,c in [([(8,95),nose,(27,110)],0xFFFCF3),([(27,110),nose,(31,130)],0xFF506E),
                  ([(31,130),(37,114),nose],0xB22254),([(27,110),nose,(53,127)],0xFC7451),
                  ([(27,110),nose,(51,121)],0xFFE6AB)]:
        p.poly(pts,c)
    p.line([(10,95),nose,(53,127)],0xFFFCF2,1.24)
    p.line([(27,110),nose],0xFFFFFF,1.2)
    # Folded star dangling from the top of the right page.
    p.line([(360,24),(360,63)],0xAF643B,1)
    for k in range(10):
        a,b=(k-2.5)*pi/5,(k-1.5)*pi/5
        r,s=(16,7.7) if k%2==0 else (7.7,16)
        p.poly([(360,70),(360+r*cos(a),70+r*sin(a)),(360+s*cos(b),70+s*sin(b))],[0xFF8822,0xFFE373,0xFFC032,0xFFFAAD,0xCF5A24][k%5])
    for j,c in enumerate([0x7B9BEA,0x61DEF7,0x228ECC,0x504399]):
        v=169+j*13
        p.poly([(i,v+(-1 if i%40 else 1)*5) for i in range(-20,441,20)]+[(419,241),(-12,241)],c)
    for pts,c in [([(334,160),(361,129),(386,160)],0xFFE9AC),([(361,129),(361,162),(386,160)],0xFFAD2E),
                  ([(329,150),(348,174),(381,173)],0x096AA4),([(392,148),(381,173),(348,174)],0x0A55BC),
                  ([(347,174),(359,161),(381,173)],0x62CBE2)]:
        p.poly(pts,c)
    p.line([(329,150),(359,161),(392,148)],0xEEF7FF,1)
    for j,col in enumerate([0xEF6B82,0xFFBB67,0xFFF2A4,0x4FDCCA,0x518FDE]):
        p.line([(-8,227+j*3.5),(404,214+j*3.5)],col,3.9)
    return .95,0,0,.56


def neon_fish(p,x,y,r,c,s):
    def pt(a,b):return x+a*s*r,y+b*r
    p.light(x,y,2*r,c,60)
    p.poly([pt(-1,0),pt(-.2,-.53),pt(.46,-.36),pt(1,0),pt(.5,.32),pt(-.12,.52)],c)
    p.poly([pt(.74,0),pt(1.6,-.61),pt(1.46,0),pt(1.6,.55)],c)
    p.poly([pt(-.2,-.46),pt(.3,-.97),pt(.42,-.26)],tint(c,0x032F39,.37))
    p.line([pt(-.05,-.51),pt(-.33,.02),pt(-.04,.47)],0x123C3A,r*.14)
    p.line([pt(.4,-.39),pt(.18,.03),pt(.36,.31)],0x0F5550,r*.1)
    p.dot(*pt(-.59,-.06),r*.108,0x001A1F)


def tube(p):
    p.fill(0x0D101C,0x111E24,0x141525)
    for j,x in enumerate(CENTRES):
        p.slot(x-34,30,68,192,0x061D22,0x050409,0x3F6468,8)
        p.light(x,110,34,0x168875,143,104)
        p.light(x,120,29,0x51F6B4,52,96)
        for k in range(6):
            u=x+p.r.choice([-24,-18,18,24])+p.r.uniform(-4,4)
            v=p.r.uniform(16,49)
            pts=[(u+2*sin(t*.6),199-t*v/24) for t in range(25)]
            p.line(pts,0x37DB9E,.85)
            for idx in range(2,24,4):
                a,b=pts[idx]
                d=1 if idx%8==2 else -1
                p.line([(a,b),(a+3*d,b-5)],0x348574,1)
        for k in range(15):
            u=x+p.r.uniform(-27,27)
            p.dot(u,196+p.r.random()*4,3.5,0x167264,1.25)
        for m in range(6):p.rect(x-21+m*8,207,4,2,0xFFE28C if m<3 else 0x175F54)
    for u,v,r in [(54,67,4),(63,55,2),(21,139,2.6),(36,172,3.7),(345,67,2.1),(369,105,3.3),(337,154,2),(379,114,1.8)]:
        bubble(p,u,v,r,0x63ECDF,0x2AD5C6)
    for x,y,r,s,c in [(42,97,15,-1,0xFFDF83),(53,145,9,1,0x54F8DC),(348,84,10,-1,0x56FFF3),(356,135,14,1,0x51FFD1),(378,59,6,1,0xFFDA6F)]:
        neon_fish(p,x,y,r,c,s)
    for x in CENTRES:
        for v in range(33,220,2):
            p.rect(x-31,v,62,.71,(3,18,28,92))
        for u in (x-29,x+29):
            for v in (36,216):p.screw(u,v,1.57,0x080B10,0x9CA6A1)
        p.arc(x-16,57,13,22,190,274,(183,255,234,106),1.45)
        p.vent(x-24,229,13,4,8,0x01050C,0x765C48)
    return .85,0,0

OBJECTS.update(pop=pop,prism=prism,tube=tube)
