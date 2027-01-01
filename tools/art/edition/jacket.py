# SPDX-License-Identifier: MIT
"""Small desktop media sleeves, separate from the handheld desktop scenes.

Draw in a 160-point square. The image can be replaced by the player's live
cover, with identical UVs and no change to any other part of the window.
"""
from math import cos, sin, pi
from .paint import Sheet, alpha, blend
from . import period07 as old, period09 as new


def record(c,x,y,r):
    """An optical disc, with a pair of opposing reflected spectra."""
    c.circle(x,y+3,r+1,alpha("02051c",102))
    c.circle(x,y,r+1,"263850")
    c.circle(x,y,r,["ffffff","8194b4","f4faff"])
    c.circle(x,y,r-2,["adc8e9","f4f9f9","c8c6dc","9a9dbf","e5f7ff","9eb2d0"])
    for phase in (0,pi):
        for j,color in enumerate(("7b9cd9","9be5ff","b5ffe4","fffab0","ffbea2","da91d7","8a84f9")):
            a=phase+.18+j*.085
            c.poly([(x,y)]+[(x+(r-3)*cos(a+q*.03),y+(r-3)*sin(a+q*.03)) for q in range(4)],alpha(color,167))
        a=phase+1.785
        c.poly([(x,y)]+[(x+(r-3)*cos(a+q*.044),y+(r-3)*sin(a+q*.044)) for q in range(10)],
               alpha("ffffff",153))
    for z in (.47,.51,.65,.735,.755,.85,.87,.93):
        c.arc(x,y,r*z,r*z,0,360,alpha("66789b",52),.44)
    for z,color in [(15,"8293b4"),(14,"e3eaf0"),(11,"96acc4"),(7,"343544"),(6,"4a5264")]:
        c.circle(x,y,r*z/48,color)


def sleeve(name,side):
    mac=name in ("leopard","snowleo")
    c=Sheet(160,160)
    art=new if name in new.NAMES else old
    art.wallpaper(c,mac)
    if name=="aero":
        # A glass library of overlapping record sleeves, with a copper lens.
        for dx,dy,col in [(0,0,"9b5ddf"),(11,10,"9dc53d"),(22,20,"2182c9")]:
            x=18+dx; y=20+dy
            c.box(x+2,y+4,93,92,alpha("0c214b",110),9)
            c.box(x,y,93,92,blend(col,"080e2a",.54),9)
            c.box(x+1.5,y+1.4,90,89,["ffffff",col,"f1ffff"],7)
            c.box(x+4,y+4,85,84,[blend(col,"ffffff",.49),col,blend(col,"041530",.61)],5)
            c.box(x+6,y+5,81,31,alpha("f9ffff",71),4)
        old.orb(c,86,86,37,"f4760e","ffc343","29455e")
        old.tri(c,90,88,17,1,"903508")
        old.tri(c,90,86,17,1,"ffffff")
        c.sparkle(45,40,11)
    elif name=="leopard":
        # Blue glass musical note over a cool silver disc.
        record(c,73,88,60)
        old.music(c,94,78,91,alpha("140e34",129))
        old.music(c,91,73,91,"022d62")
        c.poly([(64,88),(64,38),(129,21),(129,83),(120,85),(120,42),(74,54),(74,91)],"062e70")
        c.poly([(66,96),(66,39),(127,23),(127,83),(121,84),(121,40),(72,52),(72,96)],"147bdd")
        c.line([(67,42),(126,26)],"69cdff",4)
        c.line([(68,49),(68,97)],"a3e4ff",1.5)
        c.line([(123,43),(123,81)],"6cd2ff",1.5)
        for x,y in [(53,99),(109,84)]:
            c.oval(x,y+1,21.5,15.6,"0e376d")
            c.oval(x,y,20.6,14.8,["a7edff","0177e5","06459e","32baff"])
            c.oval(x-3,y-6.1,14,5.6,alpha("ffffff",92))
            c.oval(x-6,y-8,6,2.2,alpha("ffffff",184))
        c.sparkle(126,25,8.5)
    elif name=="seven":
        # A tilted light shaft, cool white sides and a floating orange button.
        c.box(24,31,116,109,alpha("02305b",100),7)
        c.box(20,25,119,110,"16518e",6)
        c.box(21.6,26.6,115.8,106.8,["ffffff","88c6f1","275c96","c8ebff"],5)
        c.box(26,31,107,97,["effbff","59b2ea","0184d9","104f9c"],2)
        c.poly([(27,32),(114,32),(67,97),(27,117)],alpha("ffffff",80))
        c.box(27,117,105,10,["68c7f9","184989"])
        for i in range(9):
            c.box(32+11*i,120,6,3,"d2eeff",1)
        old.orb(c,79,75,38,"fa840c","ffcc3e","9f4a0a")
        old.tri(c,82,76,19,1,"985310")
        old.tri(c,82,74,19,1,"fcffff")
        c.sparkle(129,33,9)
    else:
        new.quick(c,77,74,57)
        c.sparkle(105,27,8.4,"ffffff")
        c.sparkle(51,94,4.5,"fff6ff")
    return c.finish((side,side))
