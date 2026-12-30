# SPDX-License-Identifier: MIT
"""Vector drawing primitives for the record counter. Coordinates are in upper-screen pixels.
The art is compiled once. No fonts, procedural noise or image files are needed at runtime."""
from math import sin, cos, pi, sqrt, hypot, acos, atan2
from random import Random
from functools import lru_cache
from PIL import Image, ImageDraw
import numpy as np

S = 4
W, H = 416, 240

@lru_cache(maxsize=2048)
def rgb(c):
    if isinstance(c, int): return c >> 16 & 255, c >> 8 & 255, c & 255
    if isinstance(c, str): return rgb(int(c,16))
    return c

def tint(a,b,t=.5):
    return tuple(round(i*(1-t)+j*t) for i,j in zip(rgb(a),rgb(b)))

def steps(cs):
    return [tint(c,d,k/24) for c,d in zip(cs,cs[1:]) for k in range(24)] + [rgb(cs[-1])]

def xy(x,y): return round((x+8)*S),round(y*S)
def pts(ps): return [xy(*p) for p in ps]

class Print:
    def __init__(self, seed):
        self.i=Image.new('RGB',(W*S,H*S))
        self.d=ImageDraw.Draw(self.i,'RGBA')
        self.r=Random(seed)
        self.seed=seed
    def rect(self,x,y,w,h,c,r=0):
        x,y=xy(x,y)
        v=(x,y,x+max(0,round(w*S)-1),y+max(0,round(h*S)-1))
        if r: self.d.rounded_rectangle(v,round(r*S),rgb(c))
        else: self.d.rectangle(v,rgb(c))
    def poly(self,p,c): self.d.polygon(pts(p),rgb(c))
    def line(self,p,c,w=1):
        self.d.line(pts(p),rgb(c),max(1,round(w*S)),joint="curve")
    def arc(self,x,y,rx,ry,a,b,c,w=1):
        self.d.arc((*xy(x-rx,y-ry),*xy(x+rx,y+ry)),a,b,rgb(c),max(1,round(w*S)))
    def dot(self,x,y,r,c,ry=None):
        q=r if ry is None else ry
        self.d.ellipse((*xy(x-r,y-q),*xy(x+r,y+q)),rgb(c))
    def grad(self,x,y,w,h,cs,across=False):
        """A piece of opaque enamel, paper or glass."""
        a,b=xy(x,y)
        width,height=round(w*S),round(h*S)
        count=width if across else height
        palette=steps(cs)
        p=Image.new('RGB',(count,1) if across else (1,count))
        p.putdata([palette[round(k*(len(palette)-1)/max(1,count-1))] for k in range(count)])
        self.i.paste(p.resize((width,height),Image.Resampling.NEAREST),(a,b))
    def fill(self,*cs): self.grad(-8,0,416,240,cs)
    def light(self,x,y,r,c,alpha=100,ry=None):
        for i in range(20,0,-1):
            q=i/20
            self.dot(x,y,r*q,(*rgb(c),round(alpha*(1-q)**1.5/7)),(ry or r)*q)
    def star(self,x,y,r,c):
        p=[(x,y-r),(x+r*.18,y-r*.22),(x+r*.7,y),(x+r*.18,y+r*.22),
           (x,y+r),(x-r*.18,y+r*.22),(x-r*.7,y),(x-r*.18,y-r*.22)]
        self.poly(p,c)
    def screw(self,x,y,r=2.35,ink=0x243643,bright=0xF5F0D9,angle=.64):
        self.dot(x,y+.6,r+.55,(*rgb(bright),145))
        self.dot(x,y,r+.43,ink)
        self.dot(x,y,r-.1,tint(ink,bright,.48))
        self.arc(x,y,r-.22,r-.22,205,333,bright,.7)
        a,b=(r-.46)*cos(angle),(r-.46)*sin(angle)
        self.line([(x-a,y-b+.35),(x+a,y+b+.35)],bright,.45)
        self.line([(x-a,y-b),(x+a,y+b)],ink,.85)
    def led(self,x,y,c,case=0x35262F,s=2):
        self.dot(x,y+.55,s+1,0xB6A787)
        self.dot(x,y,s+1,case)
        self.dot(x,y,s,c)
        self.dot(x-.25*s,y-.32*s,s*.47,tint(0xffffff,c,.3))
        self.light(x,y,s*3,c,85)
    def seam(self,y,col,bright,w=1,lo=-8,hi=408):
        self.rect(lo,y,hi-lo,w,col)
        self.rect(lo,y+w,hi-lo,.8,bright)
    def slot(self,x,y,w,h,c,dark,top,r=3):
        self.rect(x-.7,y+.45,w+1.4,h+.8,top,r+.6)
        self.rect(x-.6,y-.6,w+1.2,h+1.1,dark,r+.5)
        self.rect(x+.9,y+1,w-1.8,h-2,c,r-.5)
    def studs(self,x,y,n,dx,c,c2,s=1.3):
        for i in range(n):
            a=x+i*dx
            self.dot(a,y+.55,s,c2)
            self.dot(a,y,s,c)
    def vent(self,x,y,n,dx,h,c,d):
        for i in range(n):
            a=x+i*dx
            self.rect(a+.4,y+.7,dx*.48,h,d,1)
            self.rect(a,y,dx*.48,h,c,1)
    def grain(self,amount=2,brush=0,wood=0,fibres=0):
        """Fine print, marbling and grain. Generated in screen space so the pattern never shimmers."""
        a=np.asarray(self.i.resize((W,H),Image.Resampling.LANCZOS),dtype=np.float32)
        r=np.random.default_rng(self.seed)
        y,x=np.indices((H,W))
        n=r.normal(size=(H,W))*amount
        if brush:n+=r.normal(size=(H,1))*brush
        if fibres:
            v=r.normal(size=(H,W))
            n+=(v+np.roll(v,1,0)+np.roll(v,1,1)+np.roll(v,2,1))*fibres
        if wood:
            k=y*2.8+1.2*np.sin(x/42+y*.27)+np.sin(x/96-y*.05)*2+np.sin(y*.13)*3
            n+=wood*(np.sin(k)+.52*np.sin(k*1.5)+.6*np.sin(k*.41)+r.normal(size=(H,1))*.38)
        a+=n[:,:,None]
        return np.clip(a+.5,0,255).astype(np.uint8)
    def edge(self,x,y,w,h,dark,mid,light,r=4):
        self.rect(x,y+1,w,h,dark,r)
        self.rect(x,y,w,h,light,r)
        self.rect(x+1,y+1,w-2,h-2,mid,r-1)
        self.rect(x+1,y+1,w-2,h-3,dark,r-1)
    def rule(self,x,y,w,n,c,h=3):
        for j in range(n+1):
            v=h if j%5 else h+2
            self.rect(x+w*j/n,y,.75,v,c)
    def plank(self,y,base,foot,ink,hi):
        self.grad(-8,y,416,240-y,[foot,base,base,foot])
        self.seam(y,ink,hi,1.25)
        for k in range(-320,361,62):
            self.line([(200+k,y),(200+k*1.6,241)],(*rgb(ink),120),1)
    def rail(self,y,cs,w=8,cap=True):
        self.grad(-8,y,416,w,cs)
        if cap:self.rect(-8,y+w,416,1,(0,0,0,85))
    def strings(self,ink,colors,y,drop,gap,bow,bulb=1.8):
        for start in range(-12,402,gap):
            points=[(start+gap*i/40,y+bow*(i/20-1)**2) for i in range(41)]
            self.line(points,ink,.85)
            for i in range(2,40,5):
                x,h=points[i]
                c=self.r.choice(colors)
                self.line([(x,h),(x,h+drop)],ink,.85)
                self.light(x,h+drop,6,c,150)
                self.dot(x,h+drop,bulb,c)
                self.dot(x-.4,h+drop-.5,.6,0xFFFFDC)
    def hills(self,y,points,c):
        self.poly([(-9,y+45)]+points+[(409,y+45)],c)
    def cloud(self,x,y,r,c):
        for dx,dy,q in [(-.9,-.24,.4),(-.54,-.38,.51),(0,-.56,.72),(.49,-.4,.5),(.95,-.24,.35)]:
            self.dot(x+dx*r,y+dy*r,q*r,c,q*r*.83)
        self.dot(x,y,r*1.52,c,r*.17)
    def pine(self,x,y,h,c,snow=None):
        self.rect(x-h*.03,y-h,h*.06,h,c)
        for i in range(3):
            w=h*(.15+.04*i)
            a=y-h*(1-i*.2)
            self.poly([(x,a),(x+w,a+h*.46),(x,a+h*.40),(x-w,a+h*.46)],c)
            if snow:self.poly([(x,a),(x+w*.72,a+h*.33),(x,a+h*.24),(x-w*.76,a+h*.35)],snow)
    def thread(self,x,y,w,c):
        for u in range(x,x+w,5): self.rect(u,y,3,.9,c)
    def stars(self,n,lo,hi,c,keepout=()):
        # Always take the same number of samples. Moving a star must not move the skyline.
        for i in range(n):
            x,y=self.r.uniform(-6,406),self.r.uniform(lo,hi)
            large=i%11==1
            radius=self.r.uniform(2.5,4.8) if large else self.r.uniform(.31,.95)
            if any(hypot(x-a,y-b)<r+radius for a,b,r in keepout):continue
            if large:self.star(x,y,radius,c)
            else:self.dot(x,y,radius,c)
    def crescent(self,x,y,r,light,tilt=-.63,phase=.54):
        # Two circular arcs sharing exact endpoints. The sky in the opening is untouched.
        a=acos(phase*.5)
        dx,dy=phase*cos(tilt),phase*sin(tilt)
        path=[]
        for i in range(73):
            t=tilt+a+(2*pi-2*a)*i/72
            path.append((x+r*cos(t),y+r*sin(t)))
        for i in range(1,48):
            t=tilt+pi+a*(1-i/24)
            path.append((x+r*(dx+cos(t)),y+r*(dy+sin(t))))
        self.poly(path,light)
    def globe(self,x,y,r,sun,shade):
        # A single spherical limb with a broad, soft terminator even at icon sizes.
        for i in range(31):
            t=i/31
            self.dot(x-r*.36*t,y-r*.5*t,r*(1-t),tint(shade,sun,1-(1-t)**2))
    def ringed(self,x,y,r,sun,shade,gold):
        # Orbit recedes behind the night side, then crosses the lit limb in front.
        def ring(start,end,width,colour):
            path=[]
            for i in range(65):
                t=pi*(start+(end-start)*i/64)
                u,v=2.12*r*cos(t),.39*r*sin(t)
                path.append((x+.921*u+.389*v,y-.389*u+.921*v))
            self.line(path,colour,width)
        ring(1,2,1.05,tint(gold,shade,.3))
        self.globe(x,y,r,sun,shade)
        self.arc(x,y,r-.3,r-.3,147,259,tint(gold,0xffffff,.28),.8)
        ring(0,1,2.2,shade)
        ring(0,1,1.1,gold)
    def ribbon(self,x,y,w,h,c,edge):
        self.poly([(x,y),(x+w,y),(x+w-3,y+.5*h),(x+w,y+h),(x,y+h),(x+3,y+h*.5)],edge)
        self.poly([(x+1,y+1),(x+w-1,y+1),(x+w-4,y+.5*h),(x+w-1,y+h-1),(x+1,y+h-1),(x+4,y+h*.5)],c)
