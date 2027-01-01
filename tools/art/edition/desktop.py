# SPDX-License-Identifier: MIT
"""Desktop music players. Coordinates include eight extra pixels at each
outer edge of the top LCD for stereo. Touch targets come from skin::at.
Background, jacket, lights, controls and live text are separate layers.
"""
import numpy as np
import pack
from parts import crate_mesh, spot
from signs import starter, tint
from .paint import Sheet, alpha, pixels, blend
from . import period07 as desk, period09

# A small ink stamp for the brand and decorative application menu in the art.
# These are not OS fonts. The real title and all labels use ft-view typesetting.
STAMP = {
    'F':(127,9,9,9,1), 'l':(65,127,64), 'i':(125,), 'p':(252,36,36,24),
    't':(4,63,68,64), 'u':(60,64,64,124), 'n':(124,4,4,120),
    'e':(56,84,84,24), 'M':(127,2,4,2,127), 's':(72,84,84,36),
    'c':(56,68,68,40), 'a':(32,84,84,120), 'y':(28,160,160,124),
    'r':(124,8,4), 'V':(7,24,96,24,7),'w':(60,64,48,64,60),
    'A':(124,18,17,18,124),'o':(56,68,68,56), 'd':(56,68,68,127),
    'E':(127,73,73,65), 'D':(127,65,65,62), 'b':(127,68,68,56),
    'h':(127,4,4,120), ' ': (0,0)
}


def brand(c,x,y,text,col,s=1):
    for ch in text:
        data=STAMP[ch]
        for i,bits in enumerate(data):
            for j in range(8):
                if bits>>j&1: c.box(x+i*s,y+j*s,s,s,col)
        x+=(len(data)+1)*s
    return x


def gadget(c,x):
    # Sidebar CPU meter and a glass-framed photo, in the space beyond the window.
    desk.clock(c,x,60,25)
    for xx,y,r in [(x-5,111,18),(x+11,119,10)]:
        c.circle(xx,y+1,r,"172b35")
        c.circle(xx,y,r,["efffff","405965","bfdddd"])
        c.circle(xx,y,r-2,["043039","204447","0b292c"])
        c.dial(xx,y,r-4,13,r*.135,"f1fcf1",a=137,total=300,width=.8)
        c.arc(xx,y,r-3,r-3,302,399,"ff9355",r*.10)
        c.line([(xx, y),(xx-r*.56,y-r*.43)],"ff7536",1.3)
        c.circle(xx,y,r*.13,["f4fffb","987669"])
    c.box(x-25,146,50,46,"262d31",1.5)
    c.box(x-24,147,48,44,"bfc1bf",1)
    c.box(x-23,148,46,42,"232c39",1)
    c.box(x-21,150,42,38,["3175b5","a1ccea","fff8bf","fdc98c"])
    c.circle(x+11,167,5,"fffbd7")
    for i,col in enumerate(("467599","154261","0c2431")):
        c.poly([(x-21,171+5*i),(x-10+i*3,160+8*i),(x+7,174+i*4),
                (x+21,164+i*7),(x+21,188),(x-21,188)],col)


def vista_bar(c):
    # Keep the rim and shadow inside the stereo crop. Paint the glass strip
    # continuously behind a single orb on both the player and cover rails.
    desk.taskbar(c,0,207,416,33,start=(28.5,222.5,16),placeholder=False)
    brand(c,129,222,"Fliptune","f0fdff",1.12)


def aero():
    c=Sheet(416,240)
    desk.wallpaper(c,False)
    c.box(342,22,74,196,alpha("052237",82))
    c.box(342,22,.65,196,alpha("edfdff",102))
    gadget(c,375)
    # Lifted glass window and bright caption reflection. A real piece of
    # the desktop remains visible between the inner and outer strokes.
    for i in range(7,0,-1):
        c.box(25-i,44-i,302+2*i,150+2*i,alpha("052036",12+4*(7-i)),i+5)
    c.box(25,38,302,152,"122d45",7)
    c.box(26,39,300,150,["d3f7ff","7eb8ce","7ac6e9","40769a","9bc5d6"],6)
    c.box(27,40,298,148,"478291",5.3)
    desk.wallpaper(c,False,28,41,296,146)
    c.box(28,41,296,146,alpha("aee3f0",136),4)
    desk.titlebar(c,26,39,300,22,False)
    c.box(32,61,288,123,"042137",2)
    c.box(33,62,286,121,["486a85","183652","0b2842","051425","122f45"],1)
    c.poly([(34,62),(319,62),(319,71),(34,108)],alpha("dbf6ff",22))
    desk.orb(c,40,50,7.7,"ed7812","ffdc61","1b5487")
    desk.tri(c,40,50,3.8,1,"ffffff")
    brand(c,53,47,"Fliptune","173143",1.07)
    c.box(38,69,101,101,"041924",2)
    c.box(39,70,99,99,["ebffff","5287a4"],1)
    c.box(40,71,97,97,"0c1820")
    c.box(147,134,163,1,"395367")
    c.box(147,135,163,1,"0a2033")
    vista_bar(c)
    c.box(310,218,1,15,"7692a7")
    return c


def leopard():
    c=Sheet(416,240)
    desk.wallpaper(c,True)
    # These objects sit behind the live text and jacket; never bake either
    # the music library's images or the user's linguistic choice into the art.
    for i in range(9,0,-1):
        c.box(27-i,46-i,329+2*i,138+2*i,alpha("080419",15+(9-i)*3),6+i)
    c.box(27,40,329,139,"221928",6)
    c.box(28,41,327,137,["eeeeee","b4b4b4","c8c8c8"],5.5)
    desk.titlebar(c,28,41,327,23,True)
    desk.music(c,164,53,8.2,"435268")
    brand(c,175,49,"Fliptune","2c2b2e",1.1)
    c.box(29,64,326,107,"f7f8fa")
    c.box(29,64,116,107,["dbe5ee","b7cbdc"])
    c.box(144,64,.84,107,"8499ae")
    c.box(37,69,100,100,alpha("172536",152),2)
    c.box(38,69,98,98,"ffffff")
    c.box(152,67,196,77,"a5a7aa",3)
    c.box(153,68,194,75,["e3e5d8","f2f5e9","e3e5d8"],2.4)
    c.box(29,171,326,1,"95969b")
    c.box(29,172,326,1,"eeeeee")
    # Hard disk, music folder, disc. The reflected dock is physically
    # separate from the active marks animated under its icons.
    x=381
    c.box(x-12,36,24,24,["f8f9fb","a4a9af","9ca4af","e0e6ee","5f6474"],2)
    c.box(x-10,55,20,3,"4b4a53",1)
    c.box(x+5,55,3,1,"a8ff70")
    brand(c,x-9,63,"Disc","ffffff")
    desk.folder(c,x,99,27,True)
    brand(c,x-12,112,"Music","ffffff")
    desk.icon(c,4,x,146,13)
    desk.dock(c,27,184,362,55)
    return c


def top(kind,room=False):
    mac=kind=="leopard"
    if room:
        c=Sheet(416,240)
        desk.wallpaper(c,mac)
        c.box(0,133,416,107,alpha("111832" if mac else "102633",141))
        c.box(0,132,416,1,"8da0ac" if mac else "b7ecf9")
        for i in range(4):
            c.box(0,134+i*3,416,.72,alpha("ccffff",72-17*i))
    else:
        c=leopard() if mac else aero()
    c.box(0,0,416,23,["f5f2fe","cec8d5","bab7c3"] if mac else ["254365","173151","0b213b"])
    c.box(0,22,416,1,"615567" if mac else "8cdaf9")
    return c


def floor(kind,play):
    mac=kind=="leopard"
    c=Sheet(320,240)
    desk.wallpaper(c,mac)
    pale=["f1f1f1","c1c1c4"]
    dark=["314e6b","0b2135"]
    c.box(0,28,320,46 if play else 212,pale if mac else dark)
    c.box(0,28,320,1,"ffffff" if mac else "82aec6")
    if not play:
        c.box(6,53,308,147,"818894" if mac else "496987",2)
        c.box(7,54,306,145,"f6f9ff" if mac else "0b2137",1)
        c.box(8,55,304,1,"d8e5f3" if mac else "194162")
        return c
    if mac:
        c.box(12,100,296,77,alpha("070719",129),13)
        c.box(12,96,296,77,"353538",13)
        c.box(13,97,294,75,["fbfbfb","d0d0d0","acacac","c5c5c5"],12)
        desk.title_pearls(c,24,105,3.1)
        for x in (97,222):
            c.box(x,108,1,52,"86868b")
            c.box(x+1,108,1,52,"f0f0f0")
    else:
        c.box(7,103,306,66,alpha("032033",145),31)
        c.box(7,101,306,66,alpha("d3faff",225),31)
        c.box(8,102,304,64,["587ea1","243950","051321","0b243f","5f879f"],31)
        c.box(15,103,290,23,alpha("e1f9ff",69),12)
        for d in [-1,1]:
            for j in range(5):
                hh=[15,20,12,16,9][j]
                c.box(159+d*(52+3*j),134-hh/2,1.6,hh,"6aaccb")
    c.box(0,194,320,46,pale if mac else dark)
    c.box(0,194,320,1,"f6f4f5" if mac else "77b6d1")
    return c


def cap(mac, name):
    c=Sheet(24,18)
    if name in ("KEY","KEY_DOWN"):
        if mac:
            # Use a silver inset, not selected blue: the caller draws dark ink.
            c.box(0,0,24,18,"77797c",2)
            c.box(1,1,22,16,["aeafb1","e0e0e2"] if name=="KEY_DOWN" else
                  ["ffffff","ededed","d9d9db"],1)
        else: desk.button(c,False,0,0,24,18,name=="KEY_DOWN")
    elif name=="SLOT":
        c.box(0,0,24,18,"878d94" if mac else "020f15",2)
        c.box(1,1,22,16,"bcc0c7" if mac else "254668",1)
    else:
        c.box(0,0,24,18,"6a7682" if mac else "5f99b9",2)
        c.box(1,1,22,16,"173859" if name=="DARK" else "f2f4fa" if mac else "10253b",1)
    return c


def draw(name):
    from . import desktop09
    newer = name in period09.NAMES
    mac = name in ("leopard", "snowleo")
    pen = period09 if newer else desk
    base, above, plate = (desktop09.floor, desktop09.top, desktop09.cap) if newer else (floor, top, cap)
    g=pack.Group(name)
    # The gallery, play and selected-cover pages share ONE group per theme.
    # Only the large quiescent areas use ETC1. Lettering is always live.
    for tag,img,fmt in [
        ("G_PLAY",base(name,True),"rgb565"),("G_LIST",base(name,False),"etc1"),
        ("WALL",above(name),"rgb565"),("ROOM",above(name,True),"etc1")]:
        g.sprite(tag,pixels(img.finish()),fmt=fmt,smooth=False)
    for tag in ("KEY","KEY_DOWN","PLATE","DARK","SLOT"):
        g.nine(tag,pixels(plate(mac,tag).finish()),(2,2,2,2),fmt="rgba8")
    for tag,diameter in (("BIG",92),("SIDE",66),("ROUND",20)):
        for down in (False,True):
            c=Sheet(diameter+4,diameter+8 if tag!="ROUND" else 24)
            cx,cy=c.w/2,c.h/2
            if newer:
                desktop09.transport(c,mac,tag,down)
            elif tag=="SIDE" and not mac:
                # The masks for previous and next are drawn over this wing.
                c.box(1,13,68,48,"011328",20)
                c.box(2,14,66,46,["eaffff","3a6c96","88badd"],20)
                c.box(3,15,64,44,["2b7a9f","06416f","0383bd"] if down else
                      ["647d95","283b51","0c192c","071120","163753"],19)
                c.box(6,16,58,18,["90b4d0","34526d"],10)
                c.box(22,56,26,.8,"53bdff")
            else:
                desk.transport(c,mac,cx,cy,diameter*.49,down)
            g.sprite(tag+("_DOWN" if down else ""),pixels(c.finish()),fmt="rgba8")
    for tag,w in (("FADER",21),("KNOB",13)):
        c=Sheet(w,15)
        if newer and mac:
            c.circle(w/2,7.5,6.38,"080812")
            c.circle(w/2,7.5,5.72,["ffffff","cecfdb","858797"])
            c.oval(w/2,5,3.8,1.6,"fafaff")
        elif newer:
            c.box(0,0,w,15,"1c6cac",3)
            c.box(1,1,w-2,13,["ffffff","b7e0ff","439deb","b9f0ff"],2)
            c.box(w*.5-.5,4,1,7,"2e6095")
        elif mac:
            c.box(0,1,w,13,"454c55",3)
            c.box(1,2,w-2,11,["ffffff","c2c5ca"],2)
            c.box(w*.5-.6,3,1.2,9,"767c82")
        else:
            desk.orb(c,w*.5,7.5,6.4,"04a2dc","d8ffff")
        g.sprite(tag,pixels(c.finish()),fmt="rgba8")
    for tag in ("TAB","TAB_ON","TAB_DOWN"):
        c=Sheet(64,28,("30313c" if mac else "badcf5") if newer else "b7babd" if mac else "162c42")
        pen.button(c,mac,.2,.2,63.7,27.5,tag=="TAB_ON",True)
        if tag=="TAB_DOWN": c.box(2,2,60,24,alpha("15436a",54),3)
        g.sprite(tag,pixels(c.finish()),fmt="rgb565",smooth=False)
    for tag,mask in starter().items(): g.sprite(tag,mask,fmt="a4")
    g.sprite("BLANK",np.ones((4,4,4)),fmt="rgba8")
    c=Sheet(20,20)
    for r,op in [(10,14),(7,35),(5,63),(2,167)]:
        c.circle(10,10,r,alpha("b9edff",op))
    c.sparkle(10,10,9,"ffffff")
    g.sprite("GLEAM",pixels(c.finish()),fmt="rgba8")
    c=Sheet(128,64)
    if newer:
        c.box(0,0,128,64,["575968","16151e","333340"] if mac else ["c2ddf6","f8fcff","90c3e8"])
    else:
        c.box(0,0,128,64,["f5f6f7","a8acb1","c8cacc"] if mac else ["8096b0","213a54","02122b","2e6379"])
    c.box(0,0,128,1,"edfaff")
    c.box(0,63,128,1,"375667")
    for x in (3,5,122,124):
        c.box(x,1,1,62,"74777a" if mac else "094969")
    g.texture("BOX_SIDE",pixels(c.finish()),fmt="rgb565")
    g.mesh("BOX",*crate_mesh())
    g.sprite("SPOT",tint(spot(),(20,24,34)),fmt="rgba8")
    # The jacket remains legible inside the player instead of nesting windows.
    from .jacket import sleeve
    cover=pixels(sleeve(name,96))
    g.sprite("SLEEVE",cover,fmt="rgb565")
    g.sprite("JACKET",cover,fmt="rgb565")
    c=Sheet(120,76)
    desk.folder(c,60,37,68,mac)
    g.sprite("EMPTY",pixels(c.finish()),fmt="rgba4")
    g.save()
    # Leave space for the sleeve, library and meter atlas (art/records).
    assert (pack.ROOT / f"assets/{name}.ftg").stat().st_size + 131200 <= pack.LIMIT


def collection(kind):
    """A desktop shelf and both strips next to a large square album."""
    if kind in period09.NAMES:
        from . import desktop09
        return desktop09.collection(kind)
    mac=kind=="leopard"
    c=top(kind,True)
    if mac:
        desk.dock(c,20,183,376,56)
        for i in (0,1,2):
            desk.folder(c,370,44+i*48,29,True)
            desk.icon(c,(3,4,5)[i],43,44+i*48,14)
        for x in (13,340):
            c.box(x,161,61,12,alpha("ecf4ff",181),5.5)
            desk.title_pearls(c,x+14,167,4.3)
    else:
        vista_bar(c)
        gadget(c,375)
        for i in range(3):
            if i==0: desk.icon(c,8,39,50,15)
            else: desk.folder(c,39,50+i*52,32,False)
    left=np.asarray(c.finish().convert("RGB"))
    # The rail has to finish at a square cover, with its own contact shadow.
    for x in (80,328):
        for j in range(7):
            c.box(x+(7-j if x==80 else j),0,1,240,alpha("000011",105-14*j))
    rails=np.asarray(c.finish().convert("RGB"))
    return left,rails[:,8:88],rails[:,328:408]


def make_sounds(group):
    # Short, original contact noises. No startup tune or system sound samples.
    from strike import pack as sounds, struck, touch, mix
    glass=group in ("aero","seven")
    def press(freq, release=False):
        hz=freq*{"aero":1.24,"leopard":.89,"seven":1.06,"snowleo":.78}[group]
        ring=struck(.066 if glass else .042,[(hz,.009,.8),(2.37*hz,.016 if glass else .006,.24),
                                           (4.12*hz,.007,.17)],.00045)
        air=touch(.021,1180,4400,.003)
        return mix((0.,.20 if glass else .29,air),(.005 if release else .0015,1.,ring))
    specs=[('TAB',675),('ROW',382),('OPEN',792),('CLOSE',487),('PRESS',332),('RELEASE',552),
           ('ON',940),('OFF',701),('PUSH',819),('UNPUSH',640),('KEY',524),('STAR',1028),
           ('FLIP',433),('STOP',283)]
    sounds(group,{k:(.115 if k=='ROW' else .213,lambda i=i,k=k:press(i,k in ('RELEASE','OPEN')))
                  for k,i in specs})
