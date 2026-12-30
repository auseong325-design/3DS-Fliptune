# SPDX-License-Identifier: MIT
"""Two New Year keepsakes. All geometry is expressed in points on the LCD.

The village and the coastal view share their actual engraved artwork with
the small DS edition. The upper 3DS screen has room to show a moving model.
Keep motion separate from the print, so changing the song uploads no atlas.
"""
from math import sin
from random import Random

import numpy as np
import pack
from parts import crate_mesh, spot
from signs import starter, tint
from .paint import Sheet, alpha, pixels
from . import firstlight as day, winternight as eve


def letter(c, x, y, w, h):
    c.box(x, y, w, h, ["acd8d3", "dbefec", "9ac9cc"])
    c.poly([(x,y), (x+w*.5,y+.77*h), (x+w,y)], "72aaaf")
    c.poly([(x,y), (x+w*.5,y+.74*h), (x+w,y)], "d2ece4")
    for u, v in ((0, .36), (1, .64)):
        c.line([(x+u*w, y+h), (x+v*w, y+h*.55)], "629ea1", .95)
        c.line([(x+u*w, y+h-1), (x+v*w, y+h*.55-1)], "f5f9e8", .65)
    c.box(x,y+h-1,w,1,"779ea3")


def post_print(c, x, y, w, h):
    # Paper is punched before the colour layers go on it.
    c.box(x+1,y+2,w,h,"4c7d83")
    c.box(x,y,w,h,"fffced")
    for px in range(x+3,x+w,6):
        for py in (y,y+h):
            c.circle(px,py,1.5,"77a9a8")
    for py in range(y+3,y+h,6):
        for px in (x,x+w):
            c.circle(px,py,1.5,"77a9a8")
    c.box(x+4,y+4,w-8,h-8,day.INK)
    # Mask the branches extending past the print's edge.
    coast = Sheet(w-10,h-10,day.INK)
    day.coast(coast,0,0,w-10,h-10)
    c.im.paste(coast.im,c.point(x+5,y+5))


def postcard():
    c = Sheet(416,240,day.CARD)
    c.box(0,0,416,22,["105865","103848"])
    day.selvage(c,0,21,416,3)
    c.box(0,24,416,140,["b8e4dd","7aaab2"])
    post_print(c,16,27,384,132)
    c.box(0,164,416,1,"41858d")
    c.box(0,165,416,1,"fffff5")
    # A square photo mounted on the margin of the address side.
    c.box(21,169,66,66,day.INK)
    c.box(22,170,64,64,"fff8dd")
    c.box(89,169,1,66,"afcdc6")
    c.box(96,191,299,1,"b2d4c8")
    c.box(96,210,299,1,"b2d4c8")
    day.selvage(c,0,237,416,3)
    return c


def wood(c, x, y, w, h):
    c.box(x,y,w,h,["89504c","5e3245","41253b","251834"])
    for j in range(1,5):
        c.box(x,y+j*j*h/25,w,.5,"442336")
        c.box(x,y+j*j*h/25+.6,w,.5,"a05c58")
    rng=Random(1932)
    for j in range(56):
        c.box(x+rng.random()*w,y+rng.uniform(0,h-1),rng.uniform(5,28),.45,
              rng.choice(["5f2e41","8f4e53","49253a"]))


def winter_wall():
    c = Sheet(416,240,eve.MIDNIGHT)
    c.box(0,0,416,213,["14182e","1a2441","4a3057","824659"])
    c.box(0,0,416,22,["59365c","211930"])
    c.box(0,21,416,1,"cc995f")
    rng = Random(202701)
    for _ in range(114):
        eve.star(c,rng.randrange(7,403),rng.randrange(25,190),rng.uniform(.32,1.9),eve.ICE)
    # A dark treeline sets the silhouette off against a dusk window.
    for i in range(22):
        eve.spruce(c,i*11,204,rng.randrange(26,65),far=True)
    wood(c,0,199,416,41)
    c.oval(116,216,99,9,"23172a")
    c.oval(117,216,77,6,"140f26")
    # The rail at y=153 and the cover seat have the same origins as the scene.
    eve.village(c,117,112,87)
    eve.glass(c,117,112,87)
    eve.foot(c,117,176,122)
    # Moulded velvet photograph mount with a brass double fillet.
    c.box(218,30,185,205,"311c37",7)
    c.box(218,28,185,205,["ffdf92","88634a","d79663"],7)
    c.box(219,29,183,203,["28345c","121935","222242"],6)
    c.box(222,32,177,197,"81645a",4)
    c.box(223,33,175,195,["171e40","1e2b4d","191931"],3)
    for xx in (234,387):
        for yy in (43,218):
            c.circle(xx,yy,2,"7e614c")
            c.circle(xx,yy-.6,1.55,"f1ce8a")
            c.box(xx-1.25,yy-.4,2.5,.65,"5f4b41")
        eve.star(c,xx,76,2.7)
        eve.star(c,xx,65,1.2)
        eve.star(c,xx,87,1.2)
    c.box(270,37,81,81,"a77448",2)
    c.box(271,38,79,79,"fff1c7",1.5)
    c.box(272,39,77,77,"2c1929")
    for x in (234,337):
        c.box(x,179,50,.7,"b58e65")
        c.box(x,181,50,.45,"a3674e")
    for dx in (-10,0,10):
        eve.star(c,310.5+dx,180,3.9 if dx==0 else 2.1)
    return c


def ground(night, play):
    c = Sheet(320,240,eve.MIDNIGHT if night else day.CARD)
    if night:
        c.box(0,26,320,214,["2a3559","191f3f","13192e"])
        for a in (5,314):
            c.box(a,29,1,209,"aa8165")
        c.box(5,236,310,1,"d8aa6e")
    else:
        c.box(0,25,320,215,["ddf1e8","c4e3db","b4d4d5"])
        day.selvage(c,0,235,320,5)
    end = 71 if play else 204
    c.box(7,30,306,end-29,"976b53" if night else "648f95",3)
    c.box(8,31,304,end-31,"161e39" if night else day.CARD,2)
    if not play:
        c.box(10,53,300,1,"927959" if night else day.POST)
        return c
    if night:
        c.box(0,75,320,114,["171c3a","373666","b06473"])
        rng=Random(2701)
        for i in range(97):
            eve.star(c,1+rng.random()*318,79+rng.random()*81,rng.uniform(.41,1.6),eve.ICE)
        eve.wires(c,0,72,320)
        for i in range(25):
            eve.spruce(c,i*13,190,24+rng.random()*33,far=True)
        for i in [2,17,28,72,88,102,110,205,218,233,279,308,319]:
            eve.spruce(c,i,190,31+rng.random()*47,lights=i in [17,102,218,308])
        c.box(0,186,320,4,eve.SNOW)
        c.box(0,190,320,1,"ebb761")
        c.box(0,191,320,1,"56617f")
    else:
        letter(c,0,74,320,117)
        day.selvage(c,0,74,320,4)
        for j in (-1,0,1):
            c.line([(31+i,133+j*7+2.1*sin(.25*i)) for i in range(258)],"55878c",1.3)
        for x in (58,262):
            for y in (87,182):
                c.box(x-20,y,40,.8,"649c9d")
                c.circle(x,y,.95,day.POST)
        day.selvage(c,0,188,320,4)
    return c


def room(night):
    c=Sheet(416,240,eve.MIDNIGHT if night else day.CARD)
    if night:
        c.box(0,0,416,139,["191a37","313153","76537d","b57774"])
        rng=Random(1941)
        for i in range(120):
            eve.star(c,rng.uniform(0,416),rng.uniform(18,104),rng.uniform(.45,2.1),eve.SNOW)
        eve.wires(c,0,22,416)
        for i in range(23):
            eve.spruce(c,i*19,134,31+rng.random()*48,lights=i%4==1)
        c.box(0,127,416,6,eve.SNOW)
        wood(c,0,133,416,107)
    else:
        c.box(0,0,416,22,day.BLUE)
        day.coast(c,0,22,416,119,still=True,date=False)
        letter(c,0,141,416,99)
        day.selvage(c,0,140,416,5)
        day.selvage(c,0,235,416,5)
    return c


def key(night, name):
    slot = name == "SLOT"
    c=Sheet(24,18)
    if night:
        outer, inner, high, shade="090e24","94694f","ffecba","0f1734"
        colours={"KEY":["425681","2a406c","243254"],
            "KEY_DOWN":["111e38","213452"],"DARK":["713950","562143"],
            "PLATE":["26385a","1a2746"],"SLOT":["0c142a","131938"]}
    else:
        outer, inner, high, shade="315f69","458690","ffffff","82b7b3"
        colours={"KEY":["faffed","e4f2e8","cae8de"],
            "KEY_DOWN":["a7cfc7","b3dbd4"],"DARK":["175665","123e56"],
            "PLATE":["f9fbed","edf5e9"],"SLOT":["c3e3d8","ebf4e4"]}
    r=1 if slot else 2
    c.box(.5,.5,23,17,outer,r)
    c.box(1,1,22,16,inner,r)
    c.box(1.75,1.75,20.5,14.5,colours[name],max(0,r-1))
    if name=="KEY":
        c.box(2,1.5,20,.75,high)
        c.box(2,15.25,20,.8,shade)
    if name=="KEY_DOWN" or slot:
        c.box(2,1.5,20,.8,shade)
    return c


def tab(night, state):
    active=state=="TAB_ON"
    down=state=="TAB_DOWN"
    c=Sheet(64,28)
    if night:
        col=["fff4cb","ffd588","df995e"] if active else ["141c34","293763"] if down else ["383e62","1a2744"]
        frame,upper,edge,line="10152b","fff6d0" if active else "6574a0","8b5c50","fff0af"
    else:
        col=["238591","12496a"] if active else ["add9cf","bfdbda"] if down else ["feffef","c2e4dc"]
        frame,upper,edge,line="215465","99f0de" if active else "ffffff","358187",day.VERMILION
    c.box(0,0,64,28,frame)
    c.box(.75,.75,62.5,26,col)
    c.box(1,1,62,.8,upper)
    c.box(0,26,64,2,edge)
    if active:
        c.box(0,25,64,3,line)
        if night:
            c.box(26,25,12,3,"79423f")
    return c


def pack_controls(g, night):
    for name in ("KEY","KEY_DOWN","PLATE","DARK","SLOT"):
        g.nine(name,pixels(key(night,name).finish()),(2,2,2,2),fmt="rgba8")
    stamp=eve.gem if night else day.postage
    for name,diameter in (("BIG",92),("SIDE",66)):
        for down in (False,True):
            c=Sheet(diameter+4,diameter+8)
            stamp(c,c.w/2,c.h/2,diameter,diameter,down,int(name=="SIDE"))
            g.sprite(name+("_DOWN" if down else ""),pixels(c.finish()),fmt="rgba8")
    for name in ("ROUND","ROUND_DOWN"):
        c=Sheet(24,24)
        c.circle(12,12,11.5,eve.INK if night else day.BLUE)
        c.circle(12,12,10.5,["ffedac","b06e40"] if night else ["ffffff","508589"])
        c.circle(12,12,9.5,["314470","161e37"] if night else ["efffee","a9dacf"])
        if name=="ROUND_DOWN":
            c.circle(12,12,9.5,"23314e" if night else "a4c9c7")
        g.sprite(name,pixels(c.finish()),fmt="rgba8")
    for name,w in [("FADER",21),("KNOB",13)]:
        c=Sheet(w,15)
        if night:
            for radius,tone in ((7.5,eve.INK),(6.5,"ffe196"),(5.25,"933d59"),(3.5,"c1374c")):
                p=w*.5
                c.poly([(p,7.5-radius),(p+radius*.8,7.5),(p,7.5+radius),(p-radius*.8,7.5)],tone)
            c.line([(w*.5-3,7),(w*.5,3)],"fff7e0",.9)
        else:
            c.box(.5,.5,w-1,14,day.INK,2)
            c.box(1.5,1.5,w-3,12,["fff4c2","ffd38c","f29456"],1)
            for j in range(-1,2):
                c.box(w*.5-.5+j*2.2,3,1,9,day.VERMILION if not j else "b26949")
        g.sprite(name,pixels(c.finish()),fmt="rgba8")
    for name in ("TAB","TAB_ON","TAB_DOWN"):
        g.sprite(name,pixels(tab(night,name).finish()),fmt="rgb565",smooth=False)
    for name,mask in starter().items():
        g.sprite(name,mask,fmt="a4")
    g.sprite("BLANK",np.ones((4,4,4)),fmt="rgba8")


def moving_parts(g, night):
    if night:
        c=Sheet(73,18)
        eve.railway(c,1,16.5,14)
        g.sprite("TRAIN",pixels(c.finish()),fmt="rgba8")
        c=Sheet(170,36)
        for side in (-1,1):
            for u, v, h in ((.69,.691,.42),(.521,.68,.232)):
                eve.spruce(c,85+side*u*87,87*v-25,87*h)
        # The front trees hide the ends of the viaduct.
        g.sprite("GROVE",pixels(c.finish()),fmt="rgba8")
        c=Sheet(8,8)
        c.circle(4,4,3.85,"ffffff")
        g.sprite("FLAKE",pixels(c.finish()),fmt="a8")
    else:
        c=Sheet(374,54)
        day.shore(c,0,-68,374,122)
        row=pixels(c.finish())
        g.sprite("EAST",row[:,246:],fmt="rgba4")
        g.sprite("WEST",row[:,:118],fmt="rgba4")
        c=Sheet(34,30)
        day.yacht(c,17.5,25,24)
        g.sprite("YACHT",pixels(c.finish()),fmt="rgba8")
        c=Sheet(42,15)
        for x,y,r in [(7,9,5.8),(24,5,4.5),(36,10,3)]:
            day.bird(c,x,y,r,day.INK)
        g.sprite("GULLS",pixels(c.finish()),fmt="rgba8")
    c=Sheet(13,13)
    c.sparkle(6.5,6.5,6.3,"fff3ae")
    g.sprite("GLEAM",pixels(c.finish()),fmt="rgba8")


def draw(name):
    night = name=="year2027n"
    theme = eve if night else day
    g=pack.Group(name)
    for label,c in (("G_PLAY",ground(night,True)), ("G_LIST",ground(night,False)),
                    ("WALL",winter_wall() if night else postcard()), ("ROOM",room(night))):
        g.sprite(label,pixels(c.finish()),fmt="rgb565",smooth=False)
    pack_controls(g,night)
    moving_parts(g,night)
    side=Sheet(128,64,eve.BLUE if night else day.MINT)
    if night:
        for y in range(3,64,6):
            side.box(0,y,128,1,"6a5670")
    else:
        side.box(0,0,128,64,["bddbd2","99bdbc"])
        side.box(0,0,128,1,"f1f7e8")
        side.box(0,63,128,1,"5a8387")
        for x in [6,10,118,122]:
            side.box(x,1,1,62,"789e9c")
    g.texture("BOX_SIDE",pixels(side.finish()),fmt="rgb565")
    g.mesh("BOX",*crate_mesh())
    g.sprite("SPOT",tint(spot(),(24,22,31) if night else (36,62,58)),fmt="rgba8")
    g.sprite("SLEEVE",pixels(theme.sleeve(96,True)),fmt="rgb565")
    g.sprite("JACKET",pixels(theme.sleeve(96,False)),fmt="rgb565")
    empty=Sheet(136,76)
    if night:
        for p in (24,105):
            eve.spruce(empty,p,74,31)
        eve.belfry(empty,66,74,67)
    else:
        letter(empty,16,10,104,58)
        day.cancellation(empty,83,24,20,10)
        day.selvage(empty,16,65,104,4)
    g.sprite("EMPTY",pixels(empty.finish())[:,8:128],fmt="rgba4")
    g.save()
    assert (pack.ROOT / f"assets/{name}.ftg").stat().st_size <= pack.LIMIT
