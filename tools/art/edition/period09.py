"""2009 desktops. New illustrations for the smaller machines and the PC.

The luminous ribbons and stars are sampled directly at target resolution.
The 2007 and 2009 sets share a drawing vocabulary for the system icons,
folder, knobs and window lights. No captured desktop pixels are required.
"""
from functools import lru_cache
from math import cos, sin, pi
from random import Random

import numpy as np
from PIL import Image, ImageDraw

from .paint import Sheet, alpha, blend
from . import period07 as old

NAMES = ("seven", "snowleo")


@lru_cache(maxsize=18)
def _sky(w,h,mac):
    out=np.empty((h,w,3),dtype=np.uint8)
    x=(np.arange(w,dtype='f')[None,:]+.5)/w
    for start in range(0,h,128):
        y=(np.arange(start,min(h,start+128),dtype='f')[:,None]+.5)/h
        def add(v,col):
            for q,channel in enumerate(col):
                pic[:,:,q]+=v*channel
        def light(xx,yy,rx,ry,col):
            add(np.exp(-((x-xx)/rx)**2-((y-yy)/ry)**2),col)
        def ridge(d,col,fade,s):
            add(np.exp(-np.abs(d)*fade)*np.clip(d*650*s+.5,0,1),col)
        if mac:
            # Narrow luminous curtains and dusty violet reflection nebula.
            # The diagonal fan radiates through a bank of blue foreground mist.
            pic=old._stops(.45*x+.63*y,[(0,"100e31"),(.22,"271552"),(.42,"6c357f"),
                          (.58,"452c82"),(.83,"232968"),(1.1,"060b24")])
            light(.95,.05,.45,.42,(-44,-31,-83))
            light(.27,.49,.26,.46,(83,-9,16))
            light(.46,.37,.22,.21,(56,2,48))
            light(.69,.52,.17,.38,(-31,4,38))
            light(.32,.97,.71,.28,(-78,-51,-104))
            xx=x-.555; yy=y-.459
            radius=np.sqrt(2.14*xx**2+yy**2)
            theta=np.arctan2(yy,xx*1.45)
            for a,weight,width,tint in [
                    (-2.37,.45,.22,(161,76,119)), (-1.87,.61,.23,(142,60,119)),
                    (-.82,.68,.13,(102,86,143)), (.17,.6,.21,(44,75,165)),
                    (.59,.57,.14,(54,73,132)), (2.62,.68,.27,(178,63,114))]:
                d=theta-a
                add(np.exp(-(d/width)**2-radius*2.85)*weight,tint)
            for j,(height,dy,curve,fc,lightcol) in enumerate([
                    (.38,-.85,.43,(28,14,61),(63,20,65)),
                    (.52,.21,-.55,(-11,-7,-38),(16,18,43)),
                    (.66,-.31,.52,(20,0,60),(63,36,87)),
                    (.77,-.75,-.38,(-60,-18,-109),(50,65,129)),
                    (.82,-.18,-.25,(-58,-38,-73),(22,51,92)),
                    (.98,.19,-1.56,(-41,-18,-77),(23,4,64))]):
                d=y-(height+dy*(x-.48)+curve*(x-.48)**2)
                ridge(d,fc,3.5,1)
                ridge(d,lightcol,12,-1)
                add(np.exp(-np.abs(d)*70),(7,3,9))
            add(np.power(.5+.5*np.cos(8*theta+radius),6)*np.exp(-radius*9),(71,69,118))
            add(np.exp(-radius*7.4),(121,84,101))
            add(np.exp(-radius*25),(99,145,94))
            light(.555,.459,.087,.005,(139,112,157))
            light(.555,.459,.003,.125,(75,82,76))
            light(.37,.91,.48,.18,(-20,-14,-43))
            light(.72,.98,.39,.11,(15,12,52))
            pic*=np.clip(1.05-.81*((x-.49)**2+(y-.49)**2),.56,1.)[:,:,None]
        else:
            # The desktop's colour goes from a high white-blue haze to a
            # saturated cobalt shore. Curves have distinct lit and shadow sides.
            pic=old._stops(.23*x+.89*y,[(0,"279edf"),(.24,"3da7e9"),(.45,"0c86df"),
                        (.61,"0769c1"),(.86,"0347a2"),(1.15,"023473")])
            light(.365,.29,.333,.36,(65,36,3))
            light(.52,.48,.205,.24,(63,69,19))
            light(.49,.496,.119,.19,(82,66,47))
            light(.08,.83,.29,.205,(0,48,39))
            light(.75,.97,.43,.24,(3,-21,-14))
            light(.86,.145,.27,.32,(-47,-32,-3))
            for j,d in enumerate([y-(.93-.27*x-.32*x**2),
                                   y-(.94-.13*x-.50*x**2),
                                   y-(.82-.28*x-.19*np.sin(x*4.-1)),
                                   y-(.72+.16*x+.079*np.sin(5.2*x-.3))]):
                ridge(d,(11,52,34),7.+j,1)
                ridge(d,(-4,-18,-18),17,-1)
                for k in range(4):
                    line=d-k*k*(.0034+.0026*np.sin(x*6.1+j))
                    add(np.exp(-np.abs(line)*[226,740,540,515][k])*(1 if k==0 else .56),
                        (72,80,39) if j==0 else (32,41,43))
            for j in range(4):
                line=y-(.28+.075*j+.32*x+.011*j*np.sin(5*x))
                add(np.exp(-np.abs(line)*(12+5*j))*(x+.08),(13,27,22))
            for j in range(8):
                d=y-(.88-.44*x-.083*np.cos(6*x)+.002*j*j)
                add(np.exp(-np.abs(d)*264)*(1-x)**4,(45,70,49))
            light(.12,.838,.105,.024,(68,57,35))
            light(.10,.848,.018,.099,(8,36,13))
        out[start:start+len(y)]=np.clip(pic+.5,0,255).astype('uint8')
    im=Image.fromarray(out)
    d=ImageDraw.Draw(im,"RGBA")
    rng=Random(200910 if mac else 200907)
    size=min(w,h)
    if mac:
        for i in range(2620):
            x0,y0=rng.random(),rng.random()
            if i>1350:
                y0=rng.gauss(.27+.28*x0,.084)
            if y0>.73 and i%5: continue
            x0*=w; y0*=h
            z=max(.29,size*(.0034 if i<41 else .00147 if i<322 else .00064))
            if i<41:
                for j in (5,3,2):
                    r=z*j
                    d.ellipse((x0-r,y0-r,x0+r,y0+r),alpha("c3bfff",44//j))
                if i%3==0:
                    d.line((x0-z*4,y0,x0+z*4,y0),alpha("a9ddff",127),max(1,round(z*.33)))
                    d.line((x0,y0-z*5,x0,y0+z*5),alpha("fff7ff",152),max(1,round(z*.33)))
            d.ellipse((x0-z,y0-z,x0+z,y0+z),alpha("fcfaff",rng.randrange(44,224)))
    else:
        for i in range(58):
            xx,yy=rng.gauss(.145,.095)*w,rng.gauss(.801,.095)*h
            r=size*rng.uniform(.0011,.009)
            d.ellipse((xx-r,yy-r,xx+r,yy+r),alpha("e7fcff",rng.randrange(42,128)))
    return im.convert("RGBA")


def wallpaper(c,mac,x=0,y=0,w=None,h=None):
    w,h=w or c.w,h or c.h
    c.im.alpha_composite(_sky(*c.point(w,h),mac),c.point(x,y))


def bloom(c,x,y,w):
    # Four individually shaded, billowing panes. Thin white veins fan out
    # from a luminous centre. Each has its own small scene on the glass.
    for i,(top,low) in enumerate([("ff8b16","f43d17"),("bed82d","5db317"),
                                   ("0091e1","073fac"),("ffd716","ff941a")]):
        q=i%2; j=i//2
        def at(a,b):
            u=q*.531+a*.476-.494; v=j*.529+b*.47-.49
            return x+w*(u-.162*v),y+w*(.805*v+.088*sin(6.38*u-.022))
        for k in range(18):
            def row(b):
                return [at(n/17,b/18) for n in range(18)]
            col=blend(top,low,k/18.)
            c.poly(row(k)+row(k+1)[::-1],col)
        for k in range(6):
            u=k/35
            c.line([at(u+(1-u*2)*n/20,u+.04*n/20) for n in range(21)],
                   alpha("fffbe0",171-26*k),w*.010)
        c.line([at(n/20,1.) for n in range(21)],alpha("442512",83),w*.013)
        if i==1:
            c.line([at(.15,.8),at(.32,.67),at(.43,.39),at(.70,.23)],"fffaa6",w*.009)
            for a,b in [(.33,.62),(.45,.4),(.62,.31)]:
                for s in (-1,1):
                    c.poly([at(a,b),at(a+.098*s,b-.046),at(a+.14*s,b-.21),at(a+.01*s,b-.147)],
                           alpha("ffffaf",156))
        elif i==2:
            for k in range(4):
                c.line([at(n/20,.46+.11*k-.29*sin(n/20*2.63+.5*k)) for n in range(21)],
                       alpha("78ebff",143-19*k),.012*w)
        else:
            for k in range(3):
                c.arc(*at(.57,.52),(.071+.019*k)*w,(.123+.02*k)*w,159,330,
                      alpha("ffffda",70),.015*w)
    for i in range(7,0,-1):
        c.circle(x,y,w*.019*i,alpha("fff7d0",23))
    c.sparkle(x,y,.105*w,"fffde4")
    c.sparkle(x+w*.46,y-w*.35,.057*w)
    c.sparkle(x-w*.4,y+w*.31,.048*w)
    # The stalk and small golden butterfly live outside the pane.
    c.line([(x+w*.45,y-w*.37),(x+w*.55,y-w*.52),(x+.73*w,y-.63*w)],"d8f889",.009*w)
    for k in range(4):
        u=x+w*(.51+.054*k); v=y-w*(.46+.048*k)
        s=-1 if k%2 else 1
        c.poly([(u,v),(u+s*w*.052,v-w*.108),(u+s*w*.077,v-w*.05)],"bce196")
    u=x+.76*w; v=y-w*.675
    for s in (-1,1):
        c.poly([(u,v),(u+w*.103*s,v-w*.09),(u+w*.075*s,v-w*.006)],"ffdc5e")
        c.oval(u+w*.038*s,v+w*.016,w*.037,w*.023,"ffb833")
    c.line([(u,v-.03*w),(u,v+.044*w)],"644b24",.011*w)


def start(c,x,y,r):
    old.orb(c,x,y,r,"1a708e","5dd8ed","164267")
    old.pane_mark(c,x,y,r*1.10)
    c.arc(x,y,r*.82,r*.82,212,319,alpha("eeffff",187),.043*r)


def studio(c,x,y,r):
    """Bevelled playback tile, inset circular play button and a warm glow."""
    c.box(x-r,y-r,2*r,2*r,["94dafa","1e4a7d","0b436c"],r*.16)
    c.box(x-.89*r,y-.89*r,1.78*r,1.78*r,["e1f5ff","6299cb","2371bb"],r*.09)
    old.orb(c,x,y,r*.76,"f2831c","ffca46","b35111")
    old.tri(c,x+r*.03,y,r*.37,1,"ffffff")


def quick(c,x,y,r):
    c.circle(x,y,r,"16142b")
    c.circle(x,y,.97*r,["e4f3ff","636375","dddce6","fcfcff"])
    c.circle(x,y,.8*r,"20243a")
    c.circle(x,y,.72*r,["1c0c4b","7332a0","2677c9","42186e"])
    c.oval(x,y-.35*r,.60*r,.24*r,alpha("e7e0fa",92))
    c.sparkle(x+.18*r,y+.12*r,.41*r,"fce7fd")
    c.line([(x+r*.30,y+r*.44),(x+.83*r,y+r*.97)],"242739",.35*r)
    c.line([(x+r*.30,y+r*.44),(x+.83*r,y+r*.97)],"eef2fd",.23*r)


def shelf(c,x,y,w,h):
    # Low, smoky glass. A separator and a tilted stack precede the bin.
    c.poly([(x,y+.91*h),(x+.049*w,y+.49*h),(x+.951*w,y+.49*h),(x+w,y+.91*h)],alpha("858495",213))
    c.box(x+.049*w,y+.49*h,.902*w,.025*h,"f0f2fe")
    c.box(x,y+.90*h,w,.097*h,["ffffff","9596a1","484852"])
    icons=Sheet(w,h)
    step=w*.9/9
    r=min(h*.338,step*.432)
    for i,k in enumerate([0,1,3,4,-1,6,7,-2,8]):
        u=w*.048+step*(i+.5); v=h*.685-r
        icons.oval(u,h*.69,r*.93,r*.19,alpha("151126",171))
        if k==-2:
            icons.line([(u-r*1.31,h*.43),(u-r*1.18,h*.86)],"35303c",max(.37,w*.0031))
            for j,col in enumerate(["ed9e51","fdfeff","4eacf1"]):
                left=u-r*1.05+.13*r*j
                top=v+r*(-.89+.27*j)
                icons.box(left,top,1.4*r,1.14*r,["f3faff",col,"255a9d"],.09*r)
        elif k==-1:
            quick(icons,u,v,r)
        else: old.icon(icons,k,u,v,r)
    base=round(h*.69*c.s)
    strip=icons.im.crop((0,int(.35*h*c.s),icons.im.width,base))
    flip=strip.transpose(Image.Transpose.FLIP_TOP_BOTTOM).resize((strip.width,round(h*.204*c.s)),Image.Resampling.LANCZOS)
    a=np.asarray(flip.getchannel('A'))*np.linspace(.47,.029,flip.height)[:,None]
    flip.putalpha(Image.fromarray(a.astype('uint8')))
    c.im.alpha_composite(flip,c.point(x,y+h*.69))
    c.im.alpha_composite(icons.im,c.point(x,y))
    for i in (0,4):
        u=x+w*.048+step*(i+.5)
        for j,col in [(3,"3166d1"),(2,"58cbff"),(1,"ecfdff")]:
            c.oval(u,y+h*.81,.075*step*j,h*.019*j,col)


def superbar(c,x,y,w,h):
    # All four programs have a full-size icon. Two stacked frames distinguish
    # a running group from a pin. The last narrow tile shows the desktop.
    c.box(x,y,w,h,["86c8ed","6ca2c2","3f81af","185887","2b70a3","457ba8"])
    c.box(x,y,w,h*.04,"e2f9ff")
    c.box(x,y+h*.05,w,h*.39,alpha("e9ffff",35))
    for i in [2.4,2.75,7.28,7.72]:
        z=x+h*i
        if z+h*.55<x+w:
            c.poly([(z,y+h*.05),(z+h*.44,y+h*.05),(z-.2*h,y+h),(z-.61*h,y+h)],alpha("ecfeff",28))
    start(c,x+.67*h,y+.5*h,h*.46)
    for i in range(4):
        u=x+h*(1.84+i*1.125)
        if u+.54*h>x+w-1.92*h:break
        if i in (1,2):
            if i==1:
                for j in [2,1]:
                    c.box(u+(.47+.075*j)*h,y+.05*h,.113*h,.91*h,"173c62",.07*h)
                    c.box(u+(.49+.075*j)*h,y+.095*h,.065*h,.84*h,"b3ccdb",.04*h)
            c.box(u-h*.51,y+.04*h,h*1.02,h*.945,"11416a",.108*h)
            c.box(u-h*.48,y+.075*h,h*.96,h*.867,["effbff","7cb0c8","c2edff"],.079*h)
            c.box(u-h*.445,y+.106*h,h*.89,h*.8,["95c7de","418597","d48b3a"] if i==2 else
                  ["c7ecff","5582ad","68b6d8"],h*.069)
            if i==2:
                c.box(u-.36*h,y+.88*h,.72*h,.058*h,"fff1bc")
        r=h*.335
        if i==0:
            # A blue glass ring with a thin golden orbit.
            c.oval(u,y+h*.542,r,r*.89,["9bfbff","148fed","0a4991"])
            c.oval(u+r*.09,y+h*.522,r*.49,r*.44,"63bee9")
            c.box(u-r*.45,y+h*.48,r*1.37,.34*r,"0579d1")
            c.arc(u,y+.542*h,1.11*r,.62*r,167,358,"fbcc44",r*.18)
        elif i==1:
            old.folder(c,u,y+h*.49,.781*h,False)
            c.box(u-.21*h,y+.58*h,.41*h,.146*h,["d0faff","3d9add"],.022*h)
        elif i==2: studio(c,u,y+h*.515,r)
        else: old.icon(c,2,u,y+h*.52,r)
    u=x+w
    for j in range(4):
        c.box(u-h*(1.89-j*.112),y+h*(.652-.096*j),h*.071,h*(.092+.096*j),"f6feff")
    c.poly([(u-h*1.34,y+h*.52),(u-h*1.09,y+h*.36),(u-h*1.09,y+h*.68)],"ffffff")
    for i in range(2):
        c.arc(u-1.12*h,y+.52*h,(.155+.105*i)*h,(.155+.105*i)*h,316,404,"d6efff",.039*h)
    c.box(u-.37*h,y,.37*h,h,"173955")
    c.box(u-.335*h,y+.04*h,.29*h,.913*h,["e0f5ff","6eb0db","3981b9","94c8ec"])
    c.box(u-.32*h,y+.07*h,.058*h,.85*h,"e7fbff")


def hud(c,x,y,w,h):
    r=.18*h
    c.box(x,y+.053*h,w,h,alpha("050119",132),r)
    c.box(x,y,w,h,alpha("090a0d",247),r)
    c.box(x+1,y+.91,w-2,h-1.82,alpha("c4c5cc",137),r-.9)
    c.box(x+1.5,y+1.6,w-3,h-3.2,alpha("101015",232),max(1,r-1.6))
    c.box(x+1.9,y+1.8,w-3.8,.435*h,alpha("e4e5ec",31),r-1.7)
    c.box(x+r,y+2,w-2*r,.8,alpha("ffffff",89))
    c.box(x+r,y+h-2.25,w-2*r,.74,alpha("adb2c3",78))


def glass(c,x,y,w,h):
    r=min(h*.428,22)
    c.box(x,y+1.8,w,h,alpha("08245b",83),r)
    c.box(x,y,w,h,"4586b3",r)
    c.box(x+.9,y+.83,w-1.8,h-1.66,["ffffff","cfecff","86bbe1","b9e7ff"],r-.8)
    c.box(x+2,y+1.85,w-4,h-3.7,["f8ffff","d2eeff","b2d4ec","ebfcff"],r-1.4)
    c.box(x+5,y+2.5,w-10,h*.354,alpha("ffffff",154),r*.53)


def transport(c,mac,x,y,r,down,direction=0,draw_play=False):
    if mac:
        # The dark overlay has one broad well. White etched symbols float
        # directly over it. A pressed key receives a lens of its own.
        if down:
            c.circle(x,y,r*.86,alpha("06070b",194))
            c.arc(x,y,r*.83,r*.83,13,168,"545866",.047*r)
        if not direction:
            c.arc(x,y,r*.886,r*.886,195,345,alpha("d2d9e4",115),max(.5,.026*r))
            c.arc(x,y,r*.886,r*.886,10,170,alpha("ffffff",38),max(.5,.028*r))
    elif direction:
        w,h=2.37*r,1.63*r
        c.box(x-.5*w,y-.5*h+.96,w,h,"ffffff",.42*h)
        c.box(x-.5*w,y-.5*h,w,h,"4888bd",.42*h)
        c.box(x-.5*w+.86,y-.5*h+.75,w-1.72,h-1.5,["8ac7eb","68abdf","ceeff7"] if down else
              ["f6fbff","d6eeff","a5ccee","e0faff"],.408*h)
        c.box(x-.432*w,y-.415*h,.864*w,h*.33,alpha("ffffff",147),.156*h)
    else:
        c.circle(x,y+1.35,r,"477ca2")
        c.circle(x,y,r,["316db6","f5fcff","6ea8d9"])
        c.circle(x,y,r*.94,["ffffff","8eb0df","e2f6ff"])
        c.circle(x,y,r*.868,"063279")
        c.circle(x,y,r*.83,["1287ee","0058c4","0749b6","0273e6","75e9ff"])
        c.oval(x,y-.372*r,.754*r,.426*r,["ecfeff","65b7fe","2874da"])
        c.arc(x,y,.78*r,.78*r,39,141,"6ad3ff",.052*r)
        if down:c.circle(x,y,.82*r,alpha("002c7b",117))
    if direction or draw_play:
        fg="f8f9ff" if mac or not direction else "185799"
        shadow="03030d" if mac or not direction else "ffffff"
        for off,col in ((r*.061,shadow),(0,fg)):
            yy=y+off+(.055*r if down else 0)
            if direction:
                for a in (-.29,.19):old.tri(c,x+direction*a*r,yy,.358*r,direction,col)
                if not mac:c.box(x+(.541 if direction>0 else -.64)*r,yy-.35*r,.106*r,.7*r,col)
            else:old.tri(c,x+r*.061,yy,r*.48,1,col)


def button(c,mac,x,y,w,h,down=False,tab=False):
    if mac:
        r=min(h*.275,4.5)
        c.box(x,y+.63,w,h-.63,"787881",r)
        c.box(x,y,w,h-.91,"050508",r)
        c.box(x+.82,y+.78,w-1.64,h-2.37,
              ["a7b1c5","687b98","364763","52769e"] if down else
              ["818287","51515a","292930","37373c"],r-.75)
        c.box(x+1.4,y+1.3,w-2.8,h*.355,alpha("c9edff" if down else "eeeffb",51),r-.98)
        if tab and down:
            c.box(x+.19*w,y+h-3.22,.62*w,.83,"bbecff")
    else:
        r=min(h*.22,3.3)
        c.box(x,y,w,h,"286692" if down else "6887a2",r)
        c.box(x+.72,y+.69,w-1.47,h-1.49,["e7ffff","76c6ed","8ee0f9"] if down else
              ["ffffff","f5fbff","d1e5f4"],r-.52)
        c.box(x+1.4,y+1.4,w-2.8,h-2.8,["bce6ff","72bce4","51a6d9","91dffb"] if down else
              ["f8fcff","edf6fc","d6e5f2","cee2f5"],r-.95)
        c.box(x+1.84,y+1.8,w-3.68,h*.33,alpha("ffffff",75 if down else 169),r-1.34)
        if down and tab: c.box(x+3.2,y+h-2.1,w-6.4,.86,"2a8aaa")


def key(t,w,h,down):
    c=t.sheet(w,h)
    button(c,t.id=="snowleo",0,0,w,h,down)
    return c


def tab(c,t,x,down):
    mac=t.id=="snowleo"
    c.box(x,0,64,22,["484750","17181d"] if mac else ["c5e6fe","a2c1db"])
    button(c,mac,x,0,63.93,22,down,True)


def track(c,mac,x,y,w,h,filled=False):
    if mac:
        c.box(x,y,w,h,["040406","17171a","7e7f86"],h*.46)
        c.box(x+.74,y+.64,w-1.48,h-1.62,["7dafe3","3892fb","6aafff"] if filled
              else ["141419","323237"],h*.44)
        if filled: c.box(x+2,y+.92,w-4,.94,"b2ddff")
    else:
        c.box(x,y,w,h,["628db2","b0c0ca","ffffff"],h*.396)
        c.box(x+.78,y+.87,w-1.56,h-1.8,["88d2ff","0276d3","39a8f6"] if filled
              else ["adbdcc","d5e6f3"],h*.32)


def thumb(c,mac):
    if mac:
        c.circle(6.5,9,6.3,"090911")
        c.circle(6.5,9,5.6,["ffffff","d0d3da","9fa2ac"])
        c.oval(6.5,6.77,4.,1.33,"ffffff")
    else:
        c.box(.4,1.,12.2,16,"236caa",3.25)
        c.box(1.2,1.9,10.6,14.2,["f9ffff","91d3ff","3191e1","c1f5ff"],2.6)
        for x in (4.6,6.5,8.4):
            c.box(x,6,.74,6,"24639e")


def stripe(c,mac,x,y,w,h):
    wallpaper(c,mac,x,y,w,h)
    if mac:shelf(c,x+4,y,w-8,h)
    else:superbar(c,x,y,w,h)


def sleeve(mac,side,directory=False):
    c=Sheet(192,192)
    wallpaper(c,mac)
    if mac:
        old.menu(c,0,0,192,11)
        shelf(c,4,158,184,33)
        for i in range(2):
            old.folder(c,174,29+i*25,16,True)
            c.box(166,39+i*25,16,1,"ece6f9")
        if directory:old.folder(c,90,90,88,True)
        else:
            # A borderless film, violet Q and floating charcoal scrub panel.
            quick(c,91,69,37)
            hud(c,20,111,152,41)
            for i in range(3):
                transport(c,True,76+21*i,125,10 if i==1 else 7.4,False,i-1,True)
            track(c,True,28,140,136,4)
            track(c,True,28,140,47,4,True)
            c.circle(75,142,2.6,"f1f3f7")
            for j in range(4):
                c.box(32+3*j,127-j*1.6,2,2+j*1.6,"b7bcc1")
            c.box(143,121,16,10,"c1c5d1",2)
            c.box(144,122,14,8,"292934",1)
    else:
        for i in range(2):
            if i:old.folder(c,14,43,16,False)
            else:old.icon(c,8,14,14,8.4)
            c.box(6,24+i*28,16,1.3,"d6f2ff")
        if directory:old.folder(c,96,85,86,False)
        else:
            bloom(c,95,78,68)
            # A live thumbnail with previous / play / next under a glass rim.
            c.box(17,112,100,53,alpha("041b37",85),5)
            c.box(16,109,100,54,alpha("e3fbff",176),5)
            c.box(17,110,98,52,alpha("689dcb",178),4)
            c.box(20,113,92,33,"2a6288",1)
            c.box(21,114,90,31,["fcffff","d7ecff"])
            studio(c,36,129,10.5)
            for i in range(3):
                c.box(53,120+i*6,46-5*i,2.3,"427a9c" if not i else "8aacc5")
            c.box(20,147,92,12,["edf9ff","91bae3","caefff"],2)
            for i in range(3):
                transport(c,False,49+i*17,153,7.3 if i==1 else 6,False,i-1,True)
        superbar(c,0,168,192,24)
    return c.finish((side,side))


def chrome(t,part,down,controls):
    mac=t.id=="snowleo"
    c=Sheet(256,192,t.bg)
    wallpaper(c,mac)
    pale=["fdffff","eff7ff","d8eafb"]
    dark=["51505a","292933","1d1d22"]
    if part.startswith("top"):
        c.box(0,0,256,16,["52525f","21222b","07080b"] if mac else ["f1fbff","b9e1fb","9bcaeb"])
        c.box(0,15,256,1,"9797a6" if mac else "70a7cf")
        rim="ffffff" if mac else "144367"
        c.box(222,4,24,9,rim,1.75)
        c.box(223,5,22,7,t.status,1.07)
        c.box(246,7,2,3,rim)
        if part=="top_now":
            if mac:
                hud(c,4,19,104,105)
                hud(c,110,20,142,78)
                c.box(111,96,140,27,alpha("0a0911",179),4)
                hud(c,3,125,250,65)
            else:
                c.box(2,18,252,107,alpha("f4fcff",201),6)
                c.box(3,19,250,105,alpha("a6d6fc",179),5)
                c.poly([(23,19),(79,19),(41,123),(4,123)],alpha("e8f9ff",124))
                c.box(110,22,140,99,"5087ac",3)
                c.box(111,23,138,97,pale,2)
                glass(c,3,126,250,64)
                c.box(4,149,248,39,pale,4)
            c.box(6,22,100,100,["acafbf","060607"] if mac else ["5d92bf","e5faff"],2)
            c.box(7,23,98,98,"09090c" if mac else "6297bb",1.2)
            stripe(c,mac,115,98,132,20)
            track(c,mac,8,128,240,6)
            c.box(6,155,244,33,t.line,3)
            c.box(7,156,242,31,t.panel,2)
        else:
            if mac:hud(c,3,19,250,170)
            else:c.box(4,19,248,170,pale,4)
            c.box(6,38,244,149,t.panel,2)
            c.box(8,36,240,1,t.line)
        return c
    for x in range(0,256,64):tab(c,t,x,False)
    if part=="bot_play":
        c.box(0,22,256,52,dark if mac else pale)
        c.box(0,22,256,.82,"878e95" if mac else "ffffff")
        track(c,mac,12,44,232,8)
        if mac:
            hud(c,7,78,242,56)
            for x in (79,176):
                c.box(x,89,.8,34,"0d0d13")
                c.box(x+1,89,.8,34,"53535c")
            for x in (18,233):
                c.box(x,85,5,1,"91939c")
                c.box(x,85,1,4,"91939c")
        else:
            glass(c,10,85,236,43)
            for j in range(4):
                for x in (81,174):
                    c.circle(x,98+j*5.4,1.22,"ffffff")
                    c.circle(x,97.56+j*5.4,1.08,"7ca5d1")
        c.box(0,136,256,56,dark if mac else pale)
        c.box(0,136,256,.92,"9999a4" if mac else "ffffff")
        if controls:
            for x,d in [(44,-1),(128,0),(212,1)]:
                transport(c,mac,x,106,21.4 if d else 29.25,down,d)
    elif part in ("bot_list","bot_flow"):
        c.box(0,22,256,18,dark if mac else pale)
        c.box(0,39,256,1,t.line)
        if part=="bot_list":
            c.box(0,40,246,152,t.panel)
            for y in range(40,192,28):
                c.box(0,y,246,14,"292931" if mac else "eff8ff")
            c.box(246,40,10,152,["333238","17171b"] if mac else ["edf6fc","daeaf9"])
            c.box(246,40,1,152,t.line)
        else:
            c.box(0,40,256,84,alpha("171423" if mac else "d7ebff",131))
            c.box(0,118,256,24,["25232d","17161c"] if mac else ["8cb8d9","ceeaff"])
            c.box(8,145,240,43,t.panel,5)
    else:
        c.box(2,22,252,169,t.panel,4)
        c.box(3,23,250,22,dark if mac else pale,3)
        if part=="bot_settings":
            for i in range(1,5):c.box(8,48+i*28,240,.88,t.line)
        elif part=="bot_eq":
            for y in (67,74,96,118,140,162):c.box(8,y,240,1,t.edge if y==118 else t.line)
            for x in range(20,240,24):
                c.box(x-3,71,6,94,t.line,2)
                c.box(x-1.75,72,3.5,92,"14141c" if mac else "d2e9f8",1.5)
        else:raise ValueError(part)
    return c
