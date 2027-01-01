"""Original desktop illustrations and controls for the two 2007 skins.

Paint in logical pixels. Backgrounds use a normalized field of light, sampled
at the output resolution. No fonts, OS bitmaps or external resources required.
"""
from functools import lru_cache
from math import sin, cos, pi
from random import Random

import numpy as np
from PIL import Image, ImageDraw

from .paint import Sheet, alpha, blend, rgb

NAMES = ("aero", "leopard")


def _stops(t, stops):
    p, c = zip(*stops)
    return np.stack([np.interp(t, p, channel) for channel in zip(*map(rgb, c))], axis=2).astype('f')


@lru_cache(maxsize=18)
def _sky(w, h, mac):
    # Work in strips on high-resolution desktops. The star map is a second,
    # deterministic layer so every resolution shows the same constellation.
    out = np.empty((h, w, 3), dtype=np.uint8)
    x = np.arange(w, dtype='f')[None, :] / w
    for start in range(0, h, 128):
        y = np.arange(start, min(h, start + 128), dtype='f')[:, None] / h
        def tint(k, color):
            pic[:] += k[:, :, None] * np.array(color, dtype='f')
        def wash(xx, yy, rx, ry, color, intensity=1.0):
            tint(intensity * np.exp(-((x-xx)/rx)**2 - ((y-yy)/ry)**2), color)
        if mac:
            # Pink nebula and a broken fan of light behind diagonal curtains.
            pic = _stops(.35*x + .65*y, [(0,"180a26"),(.36,"160d30"),
                         (.62,"240e39"),(.85,"170f35"),(1,"0f071b")])
            wash(.17,.21,.32,.24,(62,3,45))
            wash(.38,.52,.18,.31,(120,26,85))
            wash(.64,.61,.36,.27,(66,22,75))
            wash(.45,.70,.32,.16,(144,79,115))
            wash(.82,.45,.2,.22,(10,10,39))
            wash(.52,.86,.59,.23,(13,21,74))
            a = (x-.425)/np.maximum(1.025-y, .03)
            for p, width, strength in [(-1.6,.25,20),(-.85,.11,37),(-.42,.34,45),
                    (-.19,.045,32),(-.04,.06,19),(.12,.21,53),(.38,.11,60),
                    (.62,.024,22),(.86,.27,22),(1.65,.26,31),(2.02,.1,42)]:
                g = np.exp(-((a-p)/width)**2) * np.minimum(1, y+.19)
                tint(g, (strength*.71,strength*.54,strength))
            # Inky occlusions, lilac crests and a dark foreground.
            for i,(center,slope,arc,col) in enumerate([
                    (.34,-.49,.39,(77,12,70)),(.56,-.28,.25,(23,2,54)),
                    (.83,-.37,-.41,(21,21,58)),(.89,-.19,.11,(15,11,48)),
                    (1.02,-.23,-.61,(10,6,27))]):
                d = y - (center+slope*(x-.5)+arc*(x-.5)**2)
                k = np.clip((d+.003)*165.,0,1)*np.exp(-np.maximum(d,0)*[13,7,5.2,5.5,2][i])
                v = [.24,.46,.74,.71,.88][i]*k
                pic *= (1-v)[:,:,None]
                tint(v,col)
                tint(np.exp(-np.abs(d)*112.),(7,4,15))
            wash(.46,.99,.36,.33,(-22,-13,-39))
            q = 1-.58*((x-.49)**2+(y-.55)**2)
            pic *= q[:,:,None]
        else:
            # Distant turquoise haze and blue glass. Soft layers and fine
            # specular paths are independent rather than a repeated sine wave.
            pic = _stops(.62*x+.63*y, [(0,"04143b"),(.19,"073b77"),(.40,"0484a5"),
                        (.67,"20a984"),(.83,"2b916c"),(.96,"035069"),(1.3,"04122e")])
            wash(.04,.90,.33,.36,(-3,34,104))
            wash(.39,.15,.22,.36,(-25,-40,27))
            wash(.91,.06,.46,.42,(28,61,-15))
            wash(.72,.31,.22,.32,(75,54,-44))
            wash(.54,.97,.36,.27,(-35,-133,-15))
            wash(.96,.79,.24,.34,(-15,-98,7))
            wash(.75,.42,.26,.31,(0,15,-28))
            for p,r,z in [(.54,.055,.22),(.38,.13,.26),(.23,.015,.15),(.62,.16,.23),(.9,.12,.29)]:
                tint(np.exp(-((x+.21*y-p)/r)**2)*(1-y)*z,(62,118,142))
            for k in range(5):
                path = [.18+.59*x+.12*np.sin(x*4.7), .12+.50*x+.20*np.sin(4.7*x-1.1),
                        .97-.93*x+.11*np.sin(x*5.7), .82-.72*x+.12*np.sin(x*6.5+.32),
                        .94-1.07*x+.11*np.sin(x*4.25+.62)][k]
                d = y-path
                side = d if k in (0,2,4) else -d
                glow = np.exp(-np.abs(d)*[8,15,10,9,12][k])
                hue = [(33,79,115),(-7,48,66),(86,101,50),(18,53,72),(65,87,26)][k]
                tint(glow*.61,hue)
                tint(np.exp(-np.maximum(0,side)*12)*np.clip(side*380,0,1),
                     [(-22,-59,-71),(13,-32,-61),(0,-45,-52),(-10,-62,-73),(-48,-64,-13)][k])
                for i in range(6):
                    dist = d + (i/5)**2 * (.072+.05*np.sin(x*5+k))
                    line = np.exp(-np.abs(dist)*(244+i*34))
                    tint(line*(.47 if i==0 else .18),(119,110,78) if k in (2,4) else (111,118,134))
            wash(.54,.53,.24,.18,(14,16,2))
            wash(.07,.76,.34,.46,(-17,-43,18))
            wash(.90,.83,.39,.24,(-25,-38,-8))
        out[start:start+len(y)] = np.clip(pic+.5,0,255).astype(np.uint8)
    im = Image.fromarray(out).convert('RGBA')
    if mac:
        rng = Random(10507)
        im = im.convert("RGB")
        stars = ImageDraw.Draw(im, "RGBA")
        for i in range(1170):
            x0, y0 = rng.random()*w, rng.random()*h
            # Stars cluster in the upper half. Retain small cool white points
            # even in the 96-pixel sleeve on 15-bit displays.
            if y0>h*.66 and i%4: continue
            r = (.78 if i<32 else .34 if i<240 else .157)*min(w,h)/151
            if i<32:
                for j in (4,2):
                    z=r*j
                    stars.ellipse((x0-z,y0-z,x0+z,y0+z),alpha("b0bfff",10 if j==4 else 25))
                if i%4==0:
                    stars.line((x0-3*r,y0,x0+3*r,y0),alpha("ffe6ff",135))
                    stars.line((x0,y0-3*r,x0,y0+3*r),alpha("ffe6ff",135))
            z=max(.36,r)
            stars.ellipse((x0-z,y0-z,x0+z,y0+z),alpha("fff9ff",rng.randrange(51,219)))
    return im.convert("RGBA")


def wallpaper(c, mac, x=0, y=0, w=None, h=None):
    w,h = w or c.w, h or c.h
    c.im.alpha_composite(_sky(*c.point(w,h),mac),c.point(x,y))


def orb(c,x,y,r,body="146acb",glow="60dfff",edge="082142",down=False):
    """The top half reflects a broad light. The lower crescent transmits it."""
    off = r*.046 if down else 0
    c.circle(x,y+r*.046,r,alpha("021021",115))
    c.circle(x,y,r,edge)
    c.circle(x,y,r*.945,["f0ffff","608fcc","b0d6ec"])
    c.circle(x,y,r*.88,[blend(body,"ffffff",.20),blend(body,"020630",.58),body,glow])
    c.oval(x,y-r*.349+off,r*.755,r*.476,
           [blend(body,"ffffff",.94),blend(body,"ffffff",.38 if not down else .2),blend(body,edge,.12)])
    c.arc(x,y,r*.8,r*.80,38,145,alpha(glow,222),r*.064)
    c.oval(x-r*.22,y-r*.61,r*.25,r*.071,alpha("ffffff",169))
    if down: c.circle(x,y,r*.862,alpha("061330",57))


def pane_mark(c,x,y,w):
    """Four coloured panes, a slanted centre and a bright wave in the rails."""
    for i,col in enumerate(("ff591e","89d72b","19b6ff","ffcd04")):
        q=i%2; j=i//2
        def at(a,b):
            u,v=q*.529+a*.467-.5,j*.527+b*.466-.5
            return x+w*(u-.184*v),y+w*(v+.112*sin(6.20*u+.15))
        points=[at(k/10,0) for k in range(11)]+[at(k/10,1) for k in range(10,-1,-1)]
        c.poly(points,col)
        c.line(points[:11],blend(col,"ffffff",.55),w*.048)
        c.line(points[11:],alpha("222333",65),w*.034)


def title_pearls(c,x,y,r):
    for i,(a,b,d) in enumerate([("ffa6a0","e73023","800800"),("ffeb9f","ffb321","9f5207"),
                               ("dbfa9b","75c634","295b09")]):
        u=x+3.42*r*i
        c.circle(u,y+.16*r,r*1.045,"e5e5e5")
        c.circle(u,y,r,d)
        c.circle(u,y,r*.83,[b,b,a])
        c.oval(u,y-r*.36,r*.6,r*.32,["ffffff",a,b])
        c.arc(u,y,r*.70,r*.68,50,130,alpha("ffffff",167),max(.3,.11*r))


def music(c,x,y,r,col):
    c.line([(x-r*.24,y+r*.25),(x-r*.24,y-r*.39),(x+r*.38,y-r*.57),
            (x+r*.38,y+r*.09)],col,.13*r)
    c.line([(x-r*.24,y-r*.23),(x+r*.35,y-r*.41)],col,.13*r)
    for i in (0,1):
        c.oval(x+(-.405+.62*i)*r,y+(.29-.165*i)*r,.235*r,.172*r,col)


def folder(c,x,y,w,mac):
    a,b,d=("baedff","519fda","224773") if mac else ("ffefac","f7b735","855018")
    c.box(x-w*.49,y-.372*w,w*.92,w*.72,d,.055*w)
    c.box(x-w*.46,y-.34*w,w*.86,w*.62,b,.04*w)
    c.box(x-w*.445,y-.39*w,w*.39,w*.145,a,.04*w)
    c.box(x-w*.39,y-.286*w,w*.76,w*.42,["eeeae6","ffffff"])
    c.poly([(x+u*w,y+v*w) for u,v in [(-.5,-.2),(.51,-.2),(.433,.4),(-.432,.4)]],d)
    c.poly([(x+u*w,y+v*w) for u,v in [(-.47,-.176),(.473,-.176),(.41,.37),(-.409,.37)]],b)
    c.box(x-.454*w,y-.185*w,.9*w,.20*w,[a,blend(a,b,.78)])
    c.box(x-.454*w,y-.18*w,.9*w,.031*w,"ffffff")
    music(c,x,y+.11*w,w*.32,blend(b,d,.61))


def icon(c,i,x,y,r):
    """Tiny enamel objects. All have a silhouette at 12 pixels."""
    if i==0:  # Two-tone smiling file browser.
        c.box(x-r*.94,y-r*.95,r*1.88,r*1.85,["93e7ff","2874d0"],r*.2)
        c.poly([(x+r*a,y+r*b) for a,b in [(0,-.95),(.89,-.94),(.89,.89),(-.03,.89),
                (-.10,.13),(-.32,.13)]],"ccf3ff")
        for a in (-.5,.43): c.box(x+a*r,y-r*.54,r*.12,r*.38,"062051")
        c.line([(x,y-r*.91),(x-.25*r,y+.11*r),(x+.08*r,y+.11*r),(x+.06*r,y+.89*r)],"235c8b",r*.08)
        c.arc(x,y-r*.08,.83*r,.62*r,33,147,"0d3156",r*.117)
    elif i==1:
        folder(c,x,y,r*2,True)
    elif i==2:
        c.box(x-.94*r,y-.87*r,1.88*r,1.74*r,["9aadc0","fffcf8","b3d1e8"],.12*r)
        c.box(x-.78*r,y-.69*r,1.56*r,1.36*r,["4796ed","effaff","33a4cc"])
        c.poly([(x-.77*r,y+.44*r),(x-r*.27,y-r*.18),(x+r*.25,y+.44*r)],"266194")
        c.circle(x+.33*r,y-.22*r,.20*r,"fff3bc")
        c.oval(x+.65*r,y+.34*r,.34*r,.48*r,"4180d9")
        c.line([(x+.38*r,y+.77*r),(x+1.03*r,y+.99*r)],"174279",.16*r)
    elif i==3:  # Compass and opposing needles.
        c.circle(x,y,r,["ffffff","53677b","f1e3d9"])
        c.circle(x,y,.81*r,["0b509f","5ac6ed"])
        c.dial(x,y,.73*r,16,.19*r,"f5fcff",width=r*.055)
        for d,col in [(-1,"f0f6f8"),(1,"ec372a")]:
            c.poly([(x+.62*r*d,y-.81*r*d),(x+.17*r,y+.115*r),(x-.17*r,y-.115*r)],col)
    elif i==4:
        c.circle(x,y,r,["9091af","edfcff","c4b2da","f3ffef"])
        for a,b,col in [(205,239,"56e9ff"),(246,259,"fef0a9"),(22,47,"afecfd"),(48,56,"ec9caa")]:
            c.arc(x,y,r*.69,r*.69,a,b,col,.48*r)
        c.circle(x,y,.27*r,"8194b1")
        c.circle(x,y,.14*r,"334967")
        music(c,x+.04*r,y+.09*r,r*1.54,"053478")
        music(c,x,y,r*1.54,"2088eb")
    elif i==5:
        c.box(x-.86*r,y-.86*r,r*1.72,r*1.72,["f8ffff","ffffff","c3c4c9"],r*.18)
        c.box(x-.86*r,y-.88*r,r*1.72,r*.55,["ff8b78","cc1207"],r*.13)
        for u in (-.43,.43):
            c.box(x+(u-.055)*r,y-r,.11*r,r*.33,"ffffff")
        for a in [[(-.61,-.11),(-.48,-.2),(-.19,-.2),(-.08,-.04),(-.11,.14),(-.58,.59),(-.04,.59)],
                  [(.07,-.17),(.68,-.17),(.32,.66)]]:
            c.line([(x+u*r,y+v*r) for u,v in a],"2e262e",.146*r)
    elif i==6:
        c.box(x-.88*r,y-.85*r,1.76*r,1.72*r,["efefef","989a9f"],r*.12)
        for u,v,s in [(-.21,-.23,.48),(.3,.32,.37),(-.45,.46,.19)]:
            xx,yy=x+u*r,y+v*r
            c.circle(xx,yy,r*s,"404750")
            c.dial(xx,yy,r*s*1.12,9,r*s*.25,"404750",width=r*s*.33)
            c.circle(xx,yy,r*s*.55,"aab6c0")
            c.circle(xx,yy,r*s*.26,"252932")
    elif i==7:
        c.oval(x,y,.95*r,.91*r,["efb491","af6429","572907"])
        for k,col in enumerate(("fb6659","fcc72d","a1e63e","54cb8a","2fa7e1","6a63ed","af55db","ed3895")):
            a=k*.785398
            c.circle(x+.55*r*cos(a),y+.55*r*sin(a),r*.32,col)
        c.circle(x,y,r*.36,"fffaed")
    else:
        c.oval(x,y+.78*r,r*.62,r*.19,"939da5")
        c.poly([(x-.81*r,y-.67*r),(x+.81*r,y-.67*r),(x+.58*r,y+.82*r),(x-.58*r,y+.82*r)],"d9e4eb")
        for k in range(6): c.line([(x+(-.7+k*.28)*r,y-.51*r),(x+(-.49+k*.2)*r,y+.72*r)],"8996a1",.078*r)
        c.oval(x,y-.64*r,.84*r,.32*r,"fcfcfe")
        c.oval(x,y-.62*r,.69*r,.22*r,"6e797e")
        c.poly([(x-.53*r,y-.42*r),(x-.54*r,y-r),(x+.21*r,y-.67*r),(x+.48*r,y-.27*r)],"fafbff")


def dock(c,x,y,w,h,active=4,count=9):
    # A trapezoid of smoked glass with true vertical reflections. The
    # foreground edge is a bevel, with the blue running lights above it.
    left=x+w*.042
    base=y+h*.69
    c.poly([(x, y+h*.9), (left,y+.46*h), (x+w* .958, y+.46*h),
            (x+w,y+h*.9)],alpha("d4d7e6",142))
    c.box(left,y+h*.46,w*.916,h*.027,"dbe5ff")
    c.box(x,y+h*.9,w,h*.095,["fcfdff","a5a4ad","565768"])
    step=w*.905/count
    radius=min(step*.434,h*.322)
    icons=Sheet(w,h)
    for i in range(count):
        u=w*.049+step*(i+.5)
        if i==count-1:
            icons.line([(u-step*.54,h*.4),(u-step*.46,h*.87)],"657284",max(.45,w*.004))
        j=[0,3,4,5,8][i] if count==5 else i
        icons.oval(u,h*.68,radius*1.04,radius*.22,alpha("0f0c27",142))
        icon(icons,j,u,h*.68-radius,radius)
    y0=round(h*.68*icons.s)
    strip=icons.im.crop((0,int(y0-h*.38*icons.s),icons.im.width,y0))
    flip=strip.transpose(Image.Transpose.FLIP_TOP_BOTTOM).resize((strip.width,round(h*.222*c.s)),Image.Resampling.LANCZOS)
    fade=np.linspace(.49,.07,flip.height)[:,None]
    flip.putalpha(Image.fromarray((np.array(flip.getchannel('A'))*fade).astype('uint8')))
    c.im.alpha_composite(flip,c.point(x,base))
    c.im.alpha_composite(icons.im,c.point(x,y))
    for i in (0,active):
        u=left+step*(i+.5)
        c.oval(u,y+h*.814,step*.24,h*.062,alpha("1572ff",173))
        c.oval(u,y+h*.814,step*.127,h*.042,"85eeff")
        c.oval(u,y+h*.807,step*.083,h*.023,"ffffff")


def taskbar(c,x,y,w,h,*,start=None,placeholder=True):
    c.box(x,y+h*.16,w,h*.84,["859dab","354d61","1a3042","061522","020f1b","0c2a3e"])
    c.box(x,y+h*.16,w,h*.035,"d7eef9")
    c.box(x,y+h*.54,w,h*.034,alpha("00040c",152))
    r=h*.50
    if start is None:
        orb(c,x+r*1.22,y+r,r,"1469a3","6eedff","011632")
        pane_mark(c,x+r*1.22,y+r,r*.96)
    else:
        cx,cy,radius=start
        orb(c,cx,cy,radius,"156eab","80eaff","0a1a21")
        pane_mark(c,cx,cy,radius*1.04)
    for i in range(2):
        icon(c,2+i,x+h*(1.67+i*.68),y+.586*h,r*.504)
    u=x+3.02*h
    c.box(u,y+h*.26,w*.36,h*.64,["374959","374651","1b313f","1b4e69"],h*.075)
    c.box(u+.5,y+h*.27,w*.36-1,h*.028,"a9bec7")
    orb(c,u+.42*h,y+.58*h,.26*h,"f97514","ffd255")
    c.poly([(u+h*.37,y+.45*h),(u+.37*h,y+.69*h),(u+.55*h,y+.57*h)],"fff7ea")
    if placeholder:
        for i in range(5):
            c.box(u+(.87+.25*i)*h,y+(.47+.04*(i%2))*h,.156*h,h*.19,"e2eef5")
    c.box(x+w-h*2.52,y+h*.23,1,h*.71,alpha("ffffff",140))
    for k,col in enumerate(["e5f3ff","a4ee3c","a7eeff"]):
        c.circle(x+w-(2.2-.42*k)*h,y+.59*h,h*.118,col)
    for k in range(4):
        c.box(x+w-(1-.19*k)*h,y+.51*h,h*.118,h*.19,"edffff")


def titlebar(c,x,y,w,h,mac,lights=True):
    if mac:
        c.box(x,y,w,h,["fbfbfb","d6d6d6","bcbcbc","a0a0a0"],min(5,h*.25))
        c.box(x,y+h*.62,w,h*.37,["c6c6c6","aaaaaa"])
        if lights: title_pearls(c,x+h*.62,y+h*.50,h*.257)
        c.box(x+w-h*1.44,y+.32*h,h*1.08,h*.36,"787878",h*.19)
        c.box(x+w-h*1.39,y+.33*h,h*.98,h*.258,["ffffff","c5c5c5"],h*.14)
    else:
        c.box(x,y,w,h,["efffff","8fcedf","b7e0eb"],min(4,h*.24))
        c.box(x,y+h*.55,w,h*.45,["a0d3e5","c0dee7"])
        c.poly([(x+w*.17,y),(x+w*.42,y),(x+w*.38,y+h),(x+w*.13,y+h)],alpha("ffffff",71))
        if lights:
            for i in range(3):
                u=x+w-h*(4.36-i*1.08)
                wid=(1.85 if i==2 else 1.06)*h
                c.box(u,y,wid,h*.81,"515864",.14*h)
                c.box(u+.05*h,y+.025*h,wid-.1*h,.72*h,
                      ["ffc5b1","da6755","aa2b13","f58b53"] if i==2 else
                      ["f6ffff","afccdf","6289a8","9bbacf"],h*.118)
                if i==2:
                    for d in (-1,1):
                        c.line([(u+.69*h,y+(.395+d*.18)*h),(u+1.15*h,y+(.395-d*.18)*h)],"ffffff",h*.103)
                elif i==1:
                    c.box(u+.32*h,y+.20*h,h*.45,h*.35,"ffffff")
                    c.box(u+.38*h,y+.31*h,h*.33,h*.18,"638aa5")
                else: c.box(u+.33*h,y+.51*h,h*.41,h*.08,"ffffff")
    c.box(x,y+h-.5,w,.5,"626b73")


def clock(c,x,y,r):
    c.circle(x,y+1,r,alpha("001424",124))
    c.circle(x,y,r,["f8ffff","527085","d0dfdd"])
    c.circle(x,y,.89*r,"1d3746")
    c.circle(x,y,.83*r,["bdc9d3","ffffff","e3edf1"])
    c.dial(x,y,r*.75,12,r*.12,"2b3540",width=r*.065)
    for a,l,w,col in [(-2.65,.46,.112,"172839"),(-.52,.62,.073,"142433"),(1.83,.73,.049,"d64015")]:
        c.line([(x-.1*r*cos(a),y-.1*r*sin(a)),(x+l*r*cos(a),y+l*r*sin(a))],col,r*w)
    c.circle(x,y,r*.09,"38454f")


def menu(c,x,y,w,h):
    c.box(x,y,w,h,["f6f4ff","dad5df","c3becc"])
    c.box(x,y+h-.5,w,.5,"615566")
    music(c,x+h*.94,y+h*.55,h*.64,"272637")
    for k,size in enumerate((1.8,1.26,1.56,1.94,1.3)):
        u=x+(2.22+2.2*k)*h
        for j in range(round(size*4)):
            c.box(u+j*h*.226,y+(.35+(j%2)*.058)*h,h*.143,h*(.28+.09*(j%3==0)),"43414b")
    c.arc(x+w-h*1.1,y+h*.44,h*.235,h*.235,0,360,"262637",h*.113)
    c.line([(x+w-.92*h,y+.6*h),(x+w-.705*h,y+.8*h)],"262637",h*.109)
    for i in range(3):
        c.arc(x+w-h*2.43,y+.78*h,(.17+.17*i)*h,(.17+.17*i)*h,228,312,"333344",.10*h)
    for i in range(5):
        c.box(x+w-(4.75-.251*i)*h,y+h*.34,.156*h,h*.39,"42434f")


def sleeve(mac, side, directory=False):
    # Draw at a common design size for the DS, and natively for large covers.
    c=Sheet(192,192)
    wallpaper(c,mac)
    if mac:
        menu(c,0,0,192,11)
        dock(c,4,161,184,30)
        for i in range(2):
            folder(c,174,29+i*24,16,True)
            c.box(164,38+i*24,20,1.4,"ddd6e9")
        if directory:
            folder(c,94,92,90,True)
        else:
            # A compact desktop player with a standard brushed title strip.
            c.box(12,105,141,52,alpha("100929",90),7)
            c.box(13,102,139,51,"2b2340",5)
            c.box(14,103,137,49,["f3f3f3","c4c4c4","b2b2b2"],4)
            titlebar(c,14,103,137,12,True)
            music(c,84,109,7,"4a4b50")
            c.box(70,120,75,24,"676963",3)
            c.box(71,121,73,22,["b8c09f","e6eccf","d9e1be"],2)
            for i in range(25):
                h=3+abs(sin(i*.52)*10)*abs(cos(.17*i))
                c.box(75+2.7*i,138-h,1.8,h,"637764")
            for i in range(3):
                transport(c,True,27+16*i,133,9 if i==1 else 6.9,False,i-1,True)
            c.box(72,146,69,1,"787878")
            c.box(73,146,26,1,"2571be")
    else:
        taskbar(c,0,172,192,20)
        c.box(149,0,43,175,alpha("001632",68))
        clock(c,170,25,19)
        c.box(152,51,36,31,"fffef0",2)
        c.box(152,51,36,7,["fcac4c","ed691e"],1)
        for i in range(7):
            for j in range(4):
                c.box(154+i*4.5,61+j*5,2.3,2.5,"ec6b13" if (j==2 and i==4) else "8a8c88")
        c.box(151,91,38,31,"172c39",1)
        c.box(153,93,34,27,["436eaf","d7f7ff","9cb650","0d7537"])
        c.circle(163,100,4,"ffedb7")
        for i in range(2):
            if i: folder(c,13,40,15,False)
            else: icon(c,8,13,13,8)
            c.box(6,23+27*i,15,1.3,"f2ffff")
        if directory:
            folder(c,78,82,83,False)
        else:
            c.box(8,105,132,56,alpha("031d2b",94),7)
            c.box(8,101,132,56,alpha("dbfaff",182),5)
            titlebar(c,9,102,130,12,False)
            c.box(13,114,122,39,["143957","070e1d","1b4e6b"],1)
            for i in range(22):
                h=5+sin(i*.4)**2*15
                c.box(18+2.55*i,140-h,1.8,h,["a3fc5d","028cc5"])
                c.box(18+2.55*i,141,1.8,h*.36,["07688d","102840"])
            orb(c,105,133,16)
            tri(c,106,133,7,1,"ffffff")
    return c.finish((side,side))


def tri(c,x,y,r,d,color):
    c.poly([(x-r*.64*d,y-r),(x+r*d,y),(x-r*.64*d,y+r)],color)


def transport(c,mac,x,y,r,down,direction=0,draw_play=False):
    if mac:
        # Recessed polished aluminium key, dark icon with a lower white edge.
        c.circle(x,y+.049*r,r,"f5f5f5")
        c.circle(x,y,r,["4c4c51","86878b","696c70"])
        c.circle(x,y,r*.934,["918f91","cacacf","e0e1e2"] if down else ["ffffff","e7e7e7","cccccc","b7b7b7"])
        c.arc(x,y,r*.865,r*.865,194,344,"f9f9f9",r*.035)
        c.arc(x,y,r*.893,r*.893,27,155,"a2a3a5",r*.031)
    elif direction:
        # Dark, wing shaped glass buttons flank the blue lens.
        w=r*2.56; h=r*1.55
        c.box(x-w/2,y-h/2,w,h,"09192d",h*.44)
        c.box(x-w/2+1,y-h/2+1,w-2,h-2,["f5ffff","7997b8","509ad3"],h*.43)
        c.box(x-w/2+1.7,y-h/2+1.7,w-3.4,h-3.4,
              ["609fc5","176698","074b84","1186ba"] if down else ["62809e","33445d","142236","020b15","15334c"],h*.42)
        c.box(x-w*.429,y-h*.44,w*.858,h*.392,["abc2d6","405975"],h*.20)
        c.oval(x,y+h*.385,w*.269,h*.027,"58b2ea" if down else "517598")
    else: orb(c,x,y,r,"1274cf","59f4ff","0a172f",down)
    if direction or draw_play:
        for offset,col in ((r*.052,"ffffff" if mac else "04172d"),(0,"25262a" if mac else "ffffff")):
            cy=y+offset+(.05*r if down else 0)
            if direction:
                for a in (-.282,.148):
                    tri(c,x+a*r*direction,cy,r*.317,direction,col)
                c.box(x+(.472 if direction>0 else -.558)*r,cy-.32*r,.095*r,r*.64,col)
            else:
                tri(c,x+r*.045,cy,r*.46,1,col)


def button(c,mac,x,y,w,h,down=False,tab=False):
    if mac:
        r=min(w*.22,h*.44,4.5 if tab else 8)
        c.box(x,y+.66,w,h-.66,"faffff",r)
        c.box(x,y,w,h-.83,"515762" if down else "747575",r)
        c.box(x+.85,y+.78,w-1.7,h-2.25,["092865","1d58a7","247deb","429bfe"] if down else
              ["ffffff","f3f3f3","e3e3e3","d5d5d5"],max(r-.72,0))
        c.box(x+r*.68,y+1.04,w-1.36*r,.72,"80c8ff" if down else "ffffff")
        if tab:
            c.box(x+1.2,y+1.21,w-2.4,h*.38,["5782be","2467b6"] if down else
                  ["ffffff","ececec"],max(r-1.3,0))
    else:
        r=min(3.25,h*.24)
        c.box(x,y,w,h,"102639",r)
        c.box(x+.73,y+.75,w-1.46,h-1.5,
              ["dbffff","46cbff","0079cf","48dfff"] if down else ["aecce1","3e6c8c","709bb9"],r-.62)
        c.box(x+1.35,y+1.36,w-2.7,h-2.7,["12569f","003d79","066bb0"] if down else
              ["395875","132943","061627","103652"],r-.97)
        c.box(x+1.55,y+1.46,w-3.1,h*.39,["4b99d6","105695"] if down else
              ["5e819f","374b66"],r-.98)
        if down: c.box(x+w*.168,y+h-2.23,w*.664,.74,"70f7ff")


def track(c,mac,x,y,w,h,filled=False):
    if mac:
        c.box(x,y,w,h,["77777d","dfe1e7","fcfdff"],h*.45)
        c.box(x+.7,y+.62,w-1.4,h-1.56,
              ["0b348d","3997fb","7ec6ff"] if filled else ["777980","a4a5aa","c0c2c7"],h*.41)
        if filled: c.box(x+h*.35,y+1.2,w-h*.7,1,"b5deff")
    else:
        c.box(x,y,w,h,["213344","162539","68849b"],1.95)
        c.box(x+.69,y+.72,w-1.38,h-1.72,
              ["8df9ff","109bff","0470b3","0eabdc"] if filled else ["030c1c","183a55","365e75"],1.55)


def key(t,w,h,down):
    c=t.sheet(w,h)
    button(c,t.id=="leopard",0,0,w,h,down)
    return c


def tab(c,t,x,down):
    mac=t.id=="leopard"
    c.box(x,0,64,22,["f2f2f2","aeafb0"] if mac else ["354352","031424","477488"])
    button(c,mac,x,0,63.8,22,down,True)


def thumb(c,mac):
    if mac:
        c.poly([(0,1),(13,1),(13,10),(6.5,17),(0,10)],"565965")
        c.poly([(1,2),(12,2),(12,10),(6.5,15.65),(1,10)],"e7e9ef")
        c.box(1,2,11,8,["fcfeff","b9bdc4"])
    else:
        orb(c,6.5,9,6.42,"40b9ea","c5ffff")


def stripe(c,mac,x,y,w,h):
    """A live bit of desktop directly below the metadata, clear of the sleeve."""
    wallpaper(c,mac,x,y,w,h)
    if mac: dock(c,x+7,y+1,w-14,h-1)
    else: taskbar(c,x,y,w,h)


def chrome(t,part,down,controls):
    mac=t.id=="leopard"
    c=Sheet(256,192,t.bg)
    wallpaper(c,mac)
    if part.startswith("top"):
        c.box(0,0,256,16,["fafafa","c8cad0","b8bac0"] if mac else
              ["567b9a","243f60","051327","162d47"])
        c.box(0,15,256,1,"787b85" if mac else "7bb4e0")
        c.box(222,4,24,9,"33373f" if mac else "f9ffff",1.6)
        c.box(223,5,22,7,t.status,1)
        c.box(246,7,2,3,"43474a" if mac else "f1ffff")
        if mac:
            c.box(3,19,250,105,alpha("000000",100),5)
            c.box(3,18,250,105,"505061",5)
            c.box(4,19,248,103,["fdfdfd","dedede","cecece","bababa"],4)
        else:
            c.box(2,18,252,107,alpha("e9ffff",180),5)
            c.box(3,19,250,105,alpha("002542",168),4)
            c.poly([(14,19),(96,19),(65,124),(4,124),(4,73)],alpha("d9f3ff",110))
        if part=="top_now":
            c.box(6,22,100,100,["74777f","f6ffff"] if mac else ["edffff","236b91"],2.25)
            c.box(7,23,98,98,"1e2630",1.5)
            c.box(110,22,140,99,"686970" if mac else "97ccd7",3)
            c.box(111,23,138,97,["d3d7dd","f8f9fc","ffffff"] if mac else
                  ["27475d","132b40","092336"],2)
            stripe(c,mac,115,98,132,20)
            c.box(3,126,250,64,"656572" if mac else "8dc6da",4)
            c.box(4,127,248,62,["eeeff1","c0c1c4","d3d4d6"] if mac else
                  ["1a394f","051225","102b44"],3)
            track(c,mac,8,128,240,6)
            c.box(6,155,244,33,t.line,2)
            c.box(7,156,242,31,t.panel,1.4)
        else:
            c.box(4,19,248,170,["c7c7c9","e6eaeb"] if mac else ["183857","071e36"],4)
            c.box(6,38,244,149,t.panel,2)
            c.box(8,36,240,1,t.line)
        return c
    for x in range(0,256,64): tab(c,t,x,False)
    if part=="bot_play":
        c.box(0,22,256,53,["e3e3e3","bcbdbf","d4d4d6"] if mac else ["183b57","061729","10324c"])
        c.box(0,22,256,.73,"ffffff" if mac else "6c9cb3")
        track(c,mac,12,44,232,8)
        if mac:
            c.box(10,82,236,49,alpha("000019",130),9)
            c.box(10,80,236,49,"252834",9)
            c.box(11,81,234,47,["f8f9fa","d3d4d7","a7aaad","c5c7c7"],8)
            for u in (80,175):
                c.box(u,89,.78,31,"88888d")
                c.box(u+.8,89,.76,31,"f0f0f0")
            title_pearls(c,83,84.5,2.6)
            c.box(0,136,256,56,["f1f1f3","b4b6b9","e0e0e0","a7a7a7"])
        else:
            c.box(6,83,244,47,alpha("062338",195),21)
            c.box(6,82,244,47,alpha("d2fcff",157),21)
            c.box(7,83,242,45,["639bc5","162b42","021322","123c5b"],21)
            c.box(13,84,230,17,alpha("beebff",57),10)
            for d in (-1,1):
                for i in range(6):
                    c.box(127+d*(34+i*3.2),103-i*.82,1.65,5+i*1.72,"5092b0")
            c.box(0,136,256,56,["214568","061528","122636","07132b"])
            c.box(0,136,256,.9,"abeeff")
        if controls:
            for x,d in ((44,-1),(128,0),(212,1)):
                transport(c,mac,x,106,29.25 if not d else 21.4,down,d)
    elif part in ("bot_list","bot_flow"):
        c.box(0,22,256,18,["fbfcff","c6cbd2"] if mac else ["254567","12253c"])
        c.box(0,39,256,1,t.line)
        if part=="bot_list":
            c.box(0,40,246,152,t.panel)
            if mac:
                for i in range(0,152,28):
                    c.box(0,40+i,246,14,"e9f0f8")
            c.box(246,40,10,152,["d3d3d3","fcfcfc"] if mac else ["112540","061929"])
            c.box(246,40,1,152,t.line)
        else:
            c.box(0,40,256,88,["18181a","020305"] if mac else ["06182a","183d50"])
            c.box(0,113,256,32,["454548","0b0b0d"] if mac else ["1f5264","0e2535"])
            c.box(8,145,240,43,t.panel,4)
    else:
        c.box(2,22,252,169,t.panel,3)
        c.box(3,23,250,22,["fafafa","dadbdc"] if mac else ["244d6a","1d354c"],3)
        if part=="bot_settings":
            for i in range(1,5): c.box(8,48+i*28,240,.88,t.line)
        elif part=="bot_eq":
            for y in (67,74,96,118,140,162): c.box(8,y,240,1,t.edge if y==118 else t.line)
            for x in range(20,240,24):
                c.box(x-3,71,6,94,t.line,2)
                c.box(x-1.8,72,3.6,92,"85898d" if mac else "091a2d",1)
        else: raise ValueError(part)
    return c
