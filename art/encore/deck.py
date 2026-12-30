# SPDX-License-Identifier: MIT
"""Pack the 3DS lower-screen turntable at native resolution.

One fixed plinth, two moving parts. The two RGBA5551 tiles meet at row 128.
They keep the specular lobe under the shop light still, even when the
translucent lacquer and its printed label turn on top. No run-time rasterizer.
"""
import numpy as np


def colour(value):
    return np.array([value >> 16, value >> 8 & 255, value & 255], float)


def plinth():
    y, x = np.mgrid[:192, :128] + .5
    dx, dy = x - 61., y - 84.
    radius, angle = np.hypot(dx, dy), np.arctan2(dy, dx)
    grain = 1.9*np.sin(y*.42+x*.08) + np.cos(y*2.1 + .3*np.cos(x*.17))
    face = np.empty((192, 128, 3))

    def coat(amount, ink):
        paint = colour(ink) if isinstance(ink, int) else ink
        a = np.clip(amount, 0., 1.)[:, :, None]
        face[:] = face*(1-a) + paint*a

    def box(x1, y1, x2, y2, ink, rounding=0.):
        u = np.abs(x-(x1+x2)*.5) - (x2-x1)*.5 + rounding
        v = np.abs(y-(y1+y2)*.5) - (y2-y1)*.5 + rounding
        coat(.5 + rounding - (np.hypot(u.clip(0), v.clip(0)) + np.minimum(0., np.maximum(u, v))), ink)

    def metal(u, v, r, dark, bright):
        d = np.hypot(u, v)
        b = ((.55-.35*(u+v)/r) + .24*np.cos(np.arctan2(v,u)*3 + .5)).clip(0, 1)
        coat(r+.5-d, colour(dark) + b[:,:,None]*(colour(bright)-colour(dark)))

    # Lacquered walnut, brass piping and a recessed, brushed charcoal panel.
    face[:] = [40, 23, 22]
    timber = (14*grain + 13*np.sin(x*.09) - .19*y)[:, :, None]
    box(2, 2, 126, 190, 0x201619, 6)
    box(2, 2, 126, 187, 0xbd7842, 6)
    box(2, 3, 126, 187, colour(0x8d4929) + timber*[.8, .53, .31], 6)
    box(3, 4, 125, 185, 0x47221d, 5)
    box(4, 4, 124, 184, 0xdaa360, 5)
    box(5, 5, 123, 184, 0x261c1d, 4)
    box(6, 6, 122, 183, 0x957361, 4)
    light = (15*np.exp(-((x-36)/70)**2) + grain - .075*y)[:, :, None]
    box(6, 7, 122, 182, [48, 43, 44] + light, 4)
    for sx, sy in [(11, 12), (117, 12), (11, 177), (117, 177)]:
        u, v = x-sx, y-sy
        coat(3.1-np.hypot(u,v), 0x140f13)
        metal(u, v, 1.8, 0x4c3023, 0xffdb91)
        coat((np.abs(u-v) < .6) & (np.hypot(u,v) < 1.65), 0x543421)

    # Pressing letter, the speed dial and a small jewel lamp.
    box(16, 10, 40, 28, 0xbc8850, 3)
    box(17, 11, 39, 27, 0x130f15, 2)
    box(46, 11, 86, 26, 0x86715c, 3)
    box(46, 10, 86, 25, 0x1a1619, 3)
    box(47, 11, 85, 24, 0x352b25, 2)
    # Stamped 33 1/3 speed marking, independent of the current language.
    three = ('11110','00001','00001','01110','00001','00001','11110')
    for ox, oy, glyph in [(53,14,three), (60,14,three),
                          (68,13,('010','110','010','010','111')),
                          (76,17,('111','001','011','001','111'))]:
        for j,row in enumerate(glyph):
            for i,dot in enumerate(row):
                if dot=='1':
                    face[oy+j,ox+i] = [244,211,143]
    coat((y>=13)&(y<=22)&(np.abs(x+.66*(y-17.5)-73.)<.65), 0xc5a578)
    metal(x-97,y-17,5.,0x261a18,0xbfb2a3)
    coat(4.-np.hypot(x-97,y-17),0x201515)

    # The stationary bearing, machined rings and the fixed reflections.
    coat((60.-np.hypot(dx-1.,dy-2.)).clip(0,4)*.19,0x0e090d)
    coat(56.5-radius,0x100f16)
    rim = .46 + .19*np.cos(2*angle+1.4) + .18*np.cos(3*angle+.5) - .14*np.sin(angle)
    coat(55.5-radius, colour(0x473a36) + rim[:,:,None]*[187,177,162])
    coat(.85-np.abs(radius-54.),0xffe6bc)
    coat(53.9-radius,0x15151b)
    coat((.8-np.abs(radius-52.8))*np.clip(2*np.cos(96*angle),0,1),0xe9d8c3)
    coat(52.5-radius,0x050608)
    band = np.cos(angle+.86)**14 + .26*np.cos(angle-.46)**28
    grooves = np.cos(radius*2.76)*.085+.025*np.cos(radius*.82)
    shine = (band*(.92+grooves) + grooves*.75 + .04*np.sin(3*angle))[:,:,None]
    coat(51.5-radius, [19,19,27] + shine*[85,85,97])
    for r in (22.,31.,40.,49.):
        coat((1.-np.abs(radius-r))*.68,0x05050b)
        coat((.8-np.abs(radius-r-.85))*.6, [64,60,73] + band[:,:,None]*[68,60,61])
    # Arm rest, pivot well and shadow of the counterweight.
    box(112, 71, 121, 77, 0x151218, 1)
    box(113, 71, 120, 74, 0xb59368, 1)
    coat(11.5-np.hypot(x-111,y-40),0x181219)
    metal(x-111,y-39,9.,0x322128,0xceae83)
    coat(8.-np.hypot(x-111,y-39),0x211e25)

    # Clock and seek scale share a common centre, below the platter.
    box(13, 143, 115, 178, 0x927158, 4)
    box(13, 142, 115, 177, 0x191317, 4)
    box(14, 143, 114, 176, 0x766255, 3)
    box(15, 144, 113, 175, [16,15,20] + ((175-y)*.32)[:,:,None], 2)
    for i in range(21):
        xx = 24+i*4
        box(xx, 168, xx+1, 172 if i%5==0 else 170, 0xb89563 if i%5==0 else 0x645049)
    box(22,162,107,167,0x08090d,1)
    box(24,164,105,166,0x695349)
    # Keep the walnut contour in the actual texture alpha. In particular,
    # the first and last texels of the four corner arcs reveal the desk.
    u = np.maximum(np.abs(x - 64.) - 56., 0.)
    v = np.maximum(np.abs(y - 96.) - 88., 0.)
    coverage = np.hypot(u, v) <= 6.
    return np.dstack((face.clip(0,255)/255., coverage))


def moving_parts(label):
    """The first 108x108 square turns around (54,54). Pivot and tip of
    the 20x100 arm strip are (10,21) and (10,89). Allow for linear filtering."""
    atlas = np.zeros((128,128,4))
    y,x = np.mgrid[:108,:108] + .5 - 54.
    r,a = np.hypot(x,y),np.arctan2(y,x)
    film = atlas[:108,:108]
    film[:,:,:3] = [13,14,20]
    film[:,:,3] = (51.5-r).clip(0,1)*.14
    # Tiny, uneven stamper marks catch the light on each revolution.
    for rad,theta,length in [(49.4,.38,.10), (46.4,2.57,.21), (39.,-1.36,.081),
                             (28.5,1.2,.49), (48.1,-2.6,.06), (36.3,.16,.18)]:
        mask=(1.-np.abs(r-rad)).clip(0,1)*(1-((a-theta)/length)**2).clip(0,1)
        film[mask>0,:3] = [157,148,144]
        film[:,:,3] = np.where(mask>0,mask*.52,film[:,:,3])
    # Area-sample the same print the room used on its original record.
    # The label, fine paper edge and cue mark rotate together.
    paper = np.asarray(label,dtype=float)[:,:,:3]
    assert paper.shape == (186,186,3)
    paint = np.zeros((108,108,3))
    for j in np.arange(-.4,.5,.2):
        for i in np.arange(-.4,.5,.2):
            u=np.clip(((x+i)*186/37+93).astype(int),0,185)
            v=np.clip(((y+j)*186/37+93).astype(int),0,185)
            paint += paper[v,u]/25
    film[r<20] = [8,9,16,1]
    film[r<19.4] = [242,169,85,1]
    film[r<18.65,:3] = paint[r<18.65]
    film[(np.abs(x)<1)&(y < -16)&(y > -20)] = [255,242,185,1]
    film[r<3] = [76,32,16,1]

    # Draw a chrome arm and two fittings on a four-times finer grid.
    yy,xx = (np.mgrid[:400,:80]+.5)/4
    arm=np.zeros((400,80,4))
    def fill(m,c):
        arm[m,:3]=colour(c)
        arm[m,3]=1
    def box(x,y,w,h,c):
        fill((xx>=x)&(xx<x+w)&(yy>=y)&(yy<y+h),c)
    def ring(x,y,r,c):
        fill(np.hypot(xx-x,yy-y)<r,c)
    box(7,3,6,23,0x151315)
    box(4,3,12,11,0x1e1818)
    for start,w,col in [(5,10,0x695949),(6,6,0xb7a188),(7,2,0xfbe0b0),(12,2,0x44383a)]:
        box(start,4,w,9,col)
    box(4,8,12,1,0x544030)
    ring(10,21,7,0x171319)
    ring(10,21,6,0x8e7763)
    # A short S bend before the headshell. Keep high contrast at 320x240.
    u=xx-10.-2.3*np.sin(np.pi*((yy-47)/34).clip(0,1))**2
    for lo,hi,col in [(-2.55,2.55,0x14131c),(-2.,1.75,0xa4927c),(-1.4,.1,0xfef5d9),(.5,1.4,0x62585a)]:
        fill((yy>21)&(yy<82)&(u>lo)&(u<hi),col)
    box(5,75,11,3,0x2d2123)
    box(6,75,10,1,0xffdfa6)
    box(5,79,10,12,0x200f16)
    box(6,80,8,9,0xe8cc90)
    box(7,80,2,8,0xfff9ca)
    box(6,86,8,4,0xaf3222)
    box(7,86,6,1,0xff8048)
    box(9,90,2,2,0xd9c7a1)
    ring(10,21,5,0x3d3231)
    ring(10,21,4,0xd4af6d)
    ring(9.5,20.5,2.8,0x70523d)
    ring(9,20,1.8,0xfdf3cc)
    pix=arm.reshape(100,4,20,4,4).mean((1,3))
    pix[:,:,:3] /= np.maximum(pix[:,:,3:],1/16)
    atlas[:100,108:] = pix
    # A nine-slice under the foot. Keep its clear edge within the atlas
    # and away from the rotating record so neither can bleed into the other.
    y, x = np.mgrid[:18,:18] + .5 - 9.
    distance = np.hypot(np.maximum(0.,np.abs(x)-1.), np.maximum(0.,np.abs(y)-1.))
    atlas[109:127,1:19,3] = ((8.-distance)/4.).clip(0,1)
    atlas[:,:,:3] /= 255
    return atlas.clip(0,1)


def pack(group, label):
    base = plinth()
    group.texture('DECK', base[:128], 'rgba5551')
    group.texture('DECK_FOOT', base[128:], 'rgba5551')
    group.texture('VINYL', moving_parts(label), 'rgba4', dither=False)
