# SPDX-License-Identifier: MIT
"""2009 panels. The desktop sits eight pixels behind the 3DS LCD edge."""
import numpy as np
from . import period07 as old, period09 as new
from .paint import Sheet, alpha
from .desktop import brand


def seven():
    c=Sheet(416,240)
    new.wallpaper(c,False)
    new.bloom(c,350,92,63)
    # A media-library window, light list and an expansive glass surround.
    for i in range(7,0,-1):
        c.box(18-i,47-i,292+2*i,145+2*i,alpha("002761",13+3*(7-i)),i+6)
    c.box(18,40,292,148,"29557e",7)
    c.box(19,41,290,146,alpha("f6fcff",149),6)
    c.box(20,42,288,144,alpha("9ad3fb",149),5)
    old.titlebar(c,19,41,290,22,False)
    new.studio(c,33,52,8)
    brand(c,47,48,"Fliptune","22324b",1.16)
    c.box(24,63,280,119,"6198bf",2)
    c.box(25,64,278,117,["ffffff","f1f8fe","e8f3ff","c3e5ff"],1)
    c.box(26,64,276,1,"ffffff")
    c.box(33,76,102,99,alpha("335c8b",88),2)
    c.box(32,72,102,102,"86a6bf",2)
    c.box(33,73,100,100,"ffffff",1)
    c.box(34,74,98,98,"75a4c6")
    c.box(144,136,148,1,"b9d7ee")
    c.box(144,137,148,1,"ffffff")
    for i in range(2):
        x=339+41*i
        if i: old.icon(c,8,x,157,12)
        else: old.folder(c,x,156,29,False)
        brand(c,x-12,171,"Disc" if i else "Music","fcffff")
    new.superbar(c,0,204,416,36)
    # A full inset Start orb (the stereo margins are cropped by 8 pixels).
    c.box(0,204,48,36,["c3f1ff","5d9cc8","487699","195681","2e75a9"])
    c.box(0,204,48,1,"ffffff")
    new.start(c,29,222,16.4)
    return c


def snowleo():
    c=Sheet(416,240)
    new.wallpaper(c,True)
    # The translucent title strip and the black floating inspector have no
    # outer window frame. The violet flare between them is left uncovered.
    new.hud(c,47,31,322,24)
    old.title_pearls(c,61,43,5.25)
    new.quick(c,171,43,7.4)
    brand(c,185,39,"Fliptune","f8f9ff",1.25)
    c.box(339,39,15,8,"cbd0d9",4)
    c.box(340,40,13,6,["0c0c13","505563"],3)
    new.hud(c,46,73,324,119)
    c.box(55,82,102,102,"06060a",3.25)
    c.box(56,83,100,100,["73747a","1e1d23","4b4b4f"],2.3)
    c.box(57,84,98,98,"090912")
    c.box(168,150,186,.74,"06060a")
    c.box(168,151,186,.81,"51525c")
    # A volume glyph in the corner of the overlay.
    for q in range(3):
        c.box(342+4*q,91-3*q,2.15,3+3*q,"f2f4f9",.55)
    new.shelf(c,37,192,342,47)
    return c


def top(kind,room=False):
    mac=kind=="snowleo"
    if room:
        c=Sheet(416,240)
        new.wallpaper(c,mac)
        if not mac:new.bloom(c,335,84,57)
        c.box(0,132,416,108,alpha("080819" if mac else "0a4b87",166))
        c.box(0,132,416,1,alpha("f0ffff",168))
        c.box(0,133,416,15,alpha("e1e7ff",33))
    else:
        c=snowleo() if mac else seven()
    c.box(0,0,416,23,["4d4c57","231e30","0d0d15"] if mac else ["effcff","cce9ff","8dc3ea"])
    c.box(0,22,416,1,"706b7b" if mac else "3b789e")
    return c


def floor(kind,play):
    mac=kind=="snowleo"
    c=Sheet(320,240)
    new.wallpaper(c,mac)
    bg=["4c4b56","29272e","19181e"] if mac else ["feffff","ebf5fc","d1e9fa"]
    c.box(0,28,320,46 if play else 212,bg)
    c.box(0,28,320,1,"9093a3" if mac else "ffffff")
    if not play:
        c.box(6,53,308,147,"53535f" if mac else "8db5de",2)
        c.box(7,54,306,145,"1f2027" if mac else "f9fcff",1)
        c.box(8,55,304,1,"353640" if mac else "d8e5f5")
        return c
    if mac:
        new.hud(c,11,91,298,86)
        for x in (99,220):
            c.box(x,111,.94,46,"0d0d16")
            c.box(x+1,111,.86,46,"5c5c64")
        for i in range(5):
            c.box(20+3*i,102-i*1.3,1.5,1.5+i*1.3,"b3b3b9")
        # Two expansion corners, like the controls in the original HUD.
        for x,d in [(287,1),(298,-1)]:
            y=103 if d==1 else 96
            c.line([(x,y-d*4),(x,y),(x+d*4,y)],"e2e3e7",1.25)
    else:
        new.glass(c,10,101,300,66)
        for u in (101,218):
            for i in range(6):
                c.circle(u,120+i*5.7,1.5,"ffffff")
                c.circle(u,119.3+i*5.7,1.35,"80a2ca")
    c.box(0,194,320,46,bg)
    c.box(0,194,320,1,"72727d" if mac else "ffffff")
    return c


def cap(mac,name):
    c=Sheet(24,18)
    if name in ("KEY","KEY_DOWN"):
        new.button(c,mac,0,0,24,18,name=="KEY_DOWN")
    elif name=="SLOT":
        c.box(0,0,24,18,"595966" if mac else "729ec0",2)
        c.box(1,1,22,16,"111218" if mac else "cee6f9",1)
    else:
        c.box(0,0,24,18,"77767e" if mac else "6c98b7",2)
        c.box(1,1,22,16,"253646" if name=="DARK" else "262730" if mac else "f4faff",1)
    return c


def transport(c,mac,tag,down):
    cx,cy=c.w*.5,c.h*.5
    if tag=="ROUND":
        if mac:
            c.circle(cx,cy,9.5,["d6d9df","676c78","b2bed0"])
            c.circle(cx,cy,8,"30384a" if down else "16171d")
        else: old.orb(c,cx,cy,9.6,"1487d6","8cffff","235f8b",down)
    elif tag=="SIDE" and mac:
        # The glyphs in the floating control well stay white. Only the
        # pressed state gets a solid background, just as on the DS screen.
        if down:
            c.circle(cx,cy,26,alpha("04050a",173))
            c.arc(cx,cy,26,26,8,172,"484950",1.15)
        else:
            c.oval(cx,cy,24,20,alpha("fffaff",4))
    elif tag=="SIDE":
        c.box(1,14,68,48,"fafcff",20)
        c.box(1,13,68,48,"5a8abb",20)
        c.box(2,14,66,46,["9fdcff","3b9ed7","a5e2ff"] if down else
              ["faffff","d0e6f7","98c4e6","eaf9ff"],19)
        c.box(6,16,58,18,alpha("ffffff",134),10)
    else:
        new.transport(c,mac,cx,cy,40 if mac else 45,down)


def collection(kind):
    mac=kind=="snowleo"
    c=top(kind,True)
    if mac:
        for i in range(3):
            old.folder(c,371,48+i*52,31,True)
            if i==1:new.quick(c,44,101,16)
            else:old.icon(c,2+i,44,48+i*52,15)
        new.shelf(c,15,183,386,56)
    else:
        for i in range(3):
            if i==1:new.studio(c,42,106,14.5)
            else:old.folder(c,42,50+i*56,33,False)
        new.superbar(c,0,206,416,34)
    front=np.asarray(c.finish().convert("RGB"))
    for j in range(7):
        for x in (87-j,328+j):c.box(x,0,1,240,alpha("020716",104-14*j))
    edges=np.asarray(c.finish().convert("RGB"))
    return front,edges[:,8:88],edges[:,328:408]
