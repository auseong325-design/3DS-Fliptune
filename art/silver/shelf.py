# SPDX-License-Identifier: MIT
"""A slot loader, a half-open disc wallet and the ornaments on the shelf."""
import numpy as np
from panel import WHITE, blank, brushed, clip, done, edge, grain, grid, lcd, paint, rgb, screw, stamp, tones
from parts import crate_mesh


def record(x, y):
    """The stationary spectrum from the window. The ink turns underneath it."""
    r, t = np.hypot(x, y), np.arctan2(y, x)
    f = np.sin(t * 3 + 1.25 + .22*r)
    a = tones(np.sin(2*t-.4), [(-1, 0x9299aa), (-.72, 0xc3cad5), (-.1, 0xf9f9ff), (.5, 0xb6bfce), (1, 0xedefeb)])
    rainbow = np.cos((t*19+2.8*r+1.6)[..., None] + np.array([0., 2., 4.]))
    a += rainbow * (12 + 30*clip((np.cos(t*4+1.45)-.6)*3))[..., None] + (6*f + 3*np.sin(186*r))[..., None]
    return a


def note(a, x, y, scale):
    """One blown-glass quaver. The long flag doubles back at the cut end."""
    u, v = x/scale, y/scale
    def shape(u, v):
        head = (1 - np.hypot((u-15)/14, (v-44+.2*(u-15))/10))*11
        stem = edge(u, v, 22, 1, 29, 44, 2)
        flag = np.minimum.reduce([u-27, 47-u, v-1-.30*(u-27), 20+.24*(u-27)-v,
                                  10.7 - np.abs(u-32-.56*v+.017*(v-11)**2)])
        return np.maximum.reduce([head, stem, flag])
    d = shape(u, v)
    paint(a, 0x153468, .27*clip(1+shape(u-2., v-2.5)*scale))
    paint(a, 0x16395d, .5+d*scale)
    c = tones(v, [(1, 0x5ecaff), (8, 0x1266c2), (15, 0x063d8c), (29, 0x139dec),
                  (35, 0x54c5fc), (43, 0x007ac8), (50, 0x003788), (57, 0x2399d8)])
    c += (44 * np.exp(-((u-24.8)/1.55)**2))[..., None]
    paint(a, c, d*scale-.60)
    paint(a, 0xabf5ff, clip(2.7-d*scale)*clip(d*scale-.6)*.62)
    paint(a, WHITE, clip(1.2 - np.abs(v-4-.31*(u-27)))*clip(d-1)*.9)
    paint(a, WHITE, clip(2.6 - np.hypot((u-12)*.44, v-39.4+.25*(u-12)))*.88)
    paint(a, WHITE, (u>23.5)*(u<25)*(v>4)*(v<31)*.62)


def sleeve():
    x, y = grid(128, 128)
    a = tones((x+y)/256, [(0, 0xf9fdff), (.62, 0xe3edf7), (1, 0xabbfd6)])
    u, v = (x-58)/51., (y-62)/51.
    r = np.hypot(u, v)
    paint(a, 0x113766, clip(1-np.hypot((x-60)/59, (y-115)/7)) * .53)
    paint(a, 0x56667b, (1.-r)*51+.5)
    paint(a, record(u, v), (1.-r)*51-1.)
    paint(a, WHITE, clip((1-r)*51-1)*clip(3-(1-r)*51)*.72)
    for radius, colour in ((.37, 0x8594ad), (.33, 0xeaf3ff), (.27, 0xb9c8df), (.23, 0xd5e4f4), (.16, 0x53657d), (.13, WHITE)):
        paint(a, colour, (radius-r)*51+.5)
    note(a, x-43, y-15, 1.68)
    return done(a)


def contact(a, x, y, bounds, depth):
    b = edge(x-3, y-2, *bounds, 2)
    paint(a, 0x1f2830, clip(.5+b/depth)*.39)
    paint(a, 0x101822, clip(.4+b/2)*.32)


def back(a, x, y, u, v, w, c, accent):
    """A case turned outwards. Its folded insert has a spine, colophon and barcode."""
    dx = x-u
    dy = y-v - dx/w*9
    t = 121 + 14*dx/w
    f = dx/w
    k = np.minimum.reduce([dx*np.sign(w), (w-dx)*np.sign(w), dy, t-dy])
    paint(a, 0x182435, .36*clip(k*.09+.9))
    paint(a, 0x35404d, k+.5)
    paint(a, 0xd4deea, k-.5)
    paint(a, c, k-2)
    paint(a, 0x182a3b, clip(k-1.8)*clip((8+v-y)*.04+.2))
    paint(a, accent, clip(k-2.)*clip(4-np.abs(dy-t*.23)))
    paint(a, 0x293848, clip(k-1.7)*clip(1-np.abs(f-.21)*6)*.88)
    # Fine registration lines follow the perspective of the booklet.
    for i in range(10):
        q = (.76 + .12 * np.sin(i*2.8) - f)*abs(w)
        paint(a, WHITE, clip(1.1 - np.abs(dy - (i*4.3+41))) * clip(q)*(f>.31)*.61)
    paint(a, WHITE, clip(k-4)*(dy>t-27)*(dy<t-16)*(f>.3))
    paint(a, 0x203141, clip(k-5)*(dy>t-26)*(dy<t-17)*(f>.34)*(np.cos(dx*2.8+np.sin(dx))>.05))
    paint(a, WHITE, clip(k-1)*(np.mod(dx, 2.5)<.8)*(f<.21)*.39)
    paint(a, WHITE, clip(k-1) * clip(1.2-np.abs(dy-2.5))*.84)
    paint(a, WHITE, clip(k-1)*clip((dy + 1.45*dx - 72)/7)*clip((93 - 1.45*dx - dy)/6)*.18)
    # Reflection in the shelf beneath the back edge.
    paint(a, c, clip((dy-t)*.5)*clip((t+24-dy)/27)*(f>=0)*(f<1)*.24)


def jewel(a, x, y):
    """Frame for the 128-point cover, whose four edges do not move during a change."""
    contact(a, x, y, (10, 62, 158, 201), 15)
    stamp(a, x, y, (11, 60, 157, 199), 0x455057, 1)
    stamp(a, x, y, (12, 61, 156, 198), 0xe5edf2)
    stamp(a, x, y, (13, 62, 155, 197), 0x9aa9ba)
    stamp(a, x, y, (14, 63, 154, 196), 0x303d4b)
    stamp(a, x, y, (22, 64, 153, 195), 0xe0e6ec)
    stamp(a, x, y, (15, 65, 21, 193), 0x283341)
    for u in (15, 18, 20):
        stamp(a, x, y, (u, 64, u+1, 194), 0x718195)
    for v in (63, 179):
        stamp(a, x, y, (13, v, 21, v+16), 0x7e8996, 1)
        stamp(a, x, y, (14, v, 20, v+13), 0xe0e9ed, 1)
        stamp(a, x, y, (16, v+2, 20, v+10), 0x67727e, 1)
    for v in (75, 164):
        stamp(a, x, y, (153, v, 156, v+17), WHITE, .7)
        stamp(a, x, y, (154, v+1, 156, v+15), 0x778999, .5)
    for v in (61, 195):
        for u, w in [(27, 34), (126, 16), (69, 8)]:
            stamp(a, x, y, (u, v, u+w, v+1), WHITE, opacity=.93)
    # A strip of translucent binding tape holds a cracked hinge.
    tape = edge(x, y+.17*(x-18), 11, 150, 22, 171, .5)
    paint(a, 0xecbe6b, .78*clip(tape+.4))
    paint(a, 0xfff4c7, .50*clip(tape)*clip(1.9-tape))
    paint(a, 0x865d37, .34*clip(tape)*(np.mod(y+.17*x,3.)<.9))
    # The bottom edge repeats in the lacquer before the mirrored photograph.
    paint(a, 0x3e5164, clip(1-np.hypot((x-84)/98, (y-201)/8))*.49)
    stamp(a, x, y, (11, 199, 157, 201), 0x293b53, 1., opacity=.68)
    stamp(a, x, y, (12, 202, 156, 204), 0x8396ac, 1., opacity=.36)
    stamp(a, x, y, (13, 204, 22, 228), 0x869db6, opacity=.19)
    stamp(a, x, y, (153, 204, 156, 223), 0x9cafbf, opacity=.23)
    paint(a, 0x71879b, clip(1-np.abs(y-201)/4)*(x>11)*(x<157)*.30)


def status(a, x, y):
    stamp(a, x, y, (-10, 0, 410, 25), tones(y, [(0, 0x616772), (8, 0x49515c), (23, 0x303841)]))
    stamp(a, x, y, (-10, 23, 410, 24), 0x111b28)
    stamp(a, x, y, (-10, 24, 410, 25), WHITE)


def tray():
    """An open, empty jewel case, seen from the label side."""
    x, y = grid(128, 128)
    dx, dy = x-64, y-64
    r, theta = np.hypot(dx, dy), np.arctan2(dy, dx)
    high = np.cos(theta+.72)
    a = rgb(0x828f9e)+(5*grain(x,y) + 9*np.sin(.14*x))[...,None]
    # Four raised corners and two cutouts for the fingers.
    for s in (-1, 1):
        for t in (-1, 1):
            u, v = s*dx, t*dy
            d = np.minimum(np.minimum(u,v)-26, 61-np.maximum(u,v))
            paint(a, 0x566372, d+.3)
            paint(a, 0xb0bfce, d-.9)
            stamp(a,u,v,(47,47,59,59),0x4c5c6c,2.2)
            stamp(a,u,v,(48,48,58,58),0x8695a5,1.8)
            paint(a,0x414c5b,clip(5.-np.abs(u-v))*clip(np.minimum(u,v)-51)*.62)
    paint(a,rgb(0x949eaa)+(73*high)[...,None],63-r)
    paint(a,0x344353,61.5-r)
    shade = rgb(0x687484) + (13*high + 2.6*grain(x,y) + 7*np.cos(.09*r))[...,None]
    paint(a,shade,59.5-r)
    paint(a,0x101b2c,clip((r-53)*.18)*clip(60-r)*clip(.26-high)*.77)
    for radius, level, k in ((57, .53, 1), (55, .35, -1), (29, .4, 1), (27, .45, -1),
                             (23, .53, 1), (21, .78, -1), (14, .86, 1)):
        c=rgb(0x92a0ae)+(89*high*k)[...,None]
        paint(a,c,clip(1.25-np.abs(r-radius))*level)
    for s in (-1, 1):
        scoop=np.hypot((dx-61*s)*.86,dy)
        paint(a,0xc2ceda,13.-scoop)
        paint(a,0x344351,12.-scoop)
        paint(a,0x212b37,10.-scoop)
    # Castellation around a smaller, hollow, spring hub.
    paint(a,0x283544,15.-r)
    teeth=np.cos(theta*11.)
    paint(a,rgb(0x9ba8b9)+(47*high)[...,None],clip(13.-r)*clip(1.5+teeth*3.))
    paint(a,0x34404d,9.-r)
    paint(a,0x222b34,7.-r)
    paint(a,rgb(0x7f8d9b)+(40*high)[...,None],5.-r)
    return done(a)


def wall():
    a, (x, y) = brushed(416, 240, 45), grid(416, 240)
    x -= 8
    status(a, x, y)
    # The top cover rolls over the extrusion. The seam continues behind the cases.
    for v, c in [(27, 0xe0e3e6), (28, 0x808790), (29, 0xf8fafb), (169, 0x606873), (170, 0xfafafa), (174, 0x66707b)]:
        stamp(a, x, y, (-8, v, 408, v+1), c)
    for i in range(20):
        u = 15 + i*6
        stamp(a, x, y, (u, 36, u+3, 46), WHITE, 1.4)
        stamp(a, x, y, (u, 35, u+3, 45), 0x5c6872, 1.4)
        stamp(a, x, y, (u, 36, u+2, 43), 0x343c42, 1.)
    for u, v in ((159, 40), (396, 40), (396, 162)):
        screw(a, x, y, u, v, u-.35*v)
    lcd(a, x, y, (177, 35, 388, 140), 6)
    stamp(a, x, y, (174, 148, 389, 160), WHITE, 5)
    stamp(a, x, y, (174, 147, 389, 159), 0x67717e, 5)
    stamp(a, x, y, (176, 148, 387, 157), 0x38404a, 4)
    stamp(a, x, y, (177, 149, 386, 155), 0x12181f, 3)
    stamp(a, x, y, (180, 150, 383, 151), 0x061016)
    floor = tones(y, [(175, 0x3d4650), (180, 0x69747c), (186, 0xd1d8df), (211, 0xfffffb), (240, 0xe3edf8)])
    paint(a, floor, y-174.5)
    back(a, x, y, -24, 49, 52, 0x3d6280, 0xefb84c)
    back(a, x, y, 176, 49, -42, 0x993f35, 0xf2ac6d)
    jewel(a, x, y)
    return done(a)


def disc():
    """Label ink, separate from the light fixed on the lacquer."""
    x, y = grid(196, 196)
    a = blank(196, 196)
    u, v = x-98, y-98
    r, t = np.hypot(u, v), np.arctan2(v, u)
    mask = clip(95-r)*clip(r-13)
    paint(a, 0x144b87, clip(73-r)*clip(r-35))
    paint(a, 0x347ec1, clip(69-r)*clip(r-46))
    # A printed arc and its two register tracks, with a break at the catalogue mark.
    for low, high, start, stop, c in [(29, 39, -.8, 1.65, 0xfbd660), (50, 72, .3, 1.86, 0xd8edff),
                                      (41, 52, .1, .9, 0x0b355d), (57, 64, 2.4, 4.6, 0x78cae2),
                                      (77, 81, 4.1, 5.6, 0x15366f), (84, 86, .48, 1.05, 0x126eba),
                                      (50, 72, 2., 2.19, 0xf8b54f), (40, 46, 5., 6.4, 0xe7eff3)]:
        angle = (t-start) % (2*np.pi)
        paint(a, c, clip(high+.5-r)*clip(r-low+.5)*clip((stop-start-angle)*r))
    paint(a, 0xf1f7ff, clip(70.-r)*clip(r-65.)*(t<-1.)*(t>-2.5)*(np.cos(96*t)>.1))
    # Three offset windows on the printed side let the metal show through.
    for u,v,radius in ((24,54,9.5),(6,59,6.5),(-7,59,3.5)):
        hole = np.hypot(x-98-u,y-98-v)
        paint(a,0x214777,clip(radius+1.-hole))
        a[...,3] *= clip(hole-radius+.6)
    paint(a,0xe99c36,clip(4.-np.abs(y-56))*clip(x-57.)*clip(86.-x))
    a[..., 3] *= mask
    return done(a)


def prism():
    x, y = grid(208, 68)
    a = blank(208, 68)
    u, v = (x-104)/96, (y+1)/41
    r = np.hypot(u, v)
    paint(a, 0x203143, clip((1.23-np.hypot(u-.05, (y-10)/41))*4.4)*.35)
    paint(a, 0x2d3b4e, clip((1.15-np.hypot(u-.02, (y-4)/41))*7.4)*.44)
    for shift, c in [(3., 0x314158), (2., 0xe8f0f6), (1., 0x718190)]:
        paint(a, c, (1-np.hypot(u, (y+1-shift)/41))*52+.5)
    paint(a, record(u, v), (1-r)*52+.5)
    for radius, c in [(.99, WHITE), (.969, 0x818795), (.83, 0x909cba), (.36, 0xdfe8f3), (.29, 0x515e78), (.27, 0xe3f0f7)]:
        paint(a, c, clip(1.1-np.abs(r-radius)*48)*.75)
    paint(a, 0x9daabb, (.24-r)*52+.5)
    paint(a, 0xd4e0e7, (.217-r)*52+.5)
    paint(a, 0x454c5c, (.166-r)*52+.5)
    paint(a, 0x131c2c, (.142-r)*52+.5)
    return done(a)


def tint_glass():
    x, y = grid(208, 48)
    a = blank(208, 48)
    u, v = (x-104)/96, (y+1)/41
    t, r = np.arctan2(v, u), np.hypot(u, v)
    m = clip((.997-r)*45)*clip((r-.154)*52)
    paint(a, 0x182534, clip(1-y/12)*.72*m)
    paint(a, 0xffffff, .48*clip((np.cos(4*t-1.8)-.63)*2.6)*m)
    paint(a, 0x1e283c, .22*clip((np.sin(t*3.1)+.2))*m)
    return done(a)


def ornament():
    a = blank(72, 85)
    x, y = grid(72, 85)
    paint(a, 0x1b405d, .42*clip(1-np.hypot((x-36)/37, (y-61)/7)))
    paint(a, 0x405575, clip(1.-np.hypot((x-34)/32, (y-63)/5))*.5)
    stamp(a, x, y, (11, 60, 64, 64), 0x1e3c59, 2, opacity=.63)
    stamp(a, x, y, (9, 54, 62, 62), 0x4b6d86, 3)
    stamp(a, x, y, (10, 55, 61, 61), 0xa6d7ee, 2)
    stamp(a, x, y, (11, 56, 60, 58), WHITE, 1)
    note(a, x-10, y-2, 1.02)
    below = a[40:62][::-1].copy()
    below[..., 3:] *= (np.linspace(.35, 0, 22))[:, None, None]
    paint(a[63:], below[..., :3], below[..., 3]/255)
    return done(a)


def room():
    a = brushed(416, 240, 94)
    x, y = grid(416, 240)
    x -= 8
    status(a, x, y)
    for v, c in [(29, 0x838893), (30, WHITE), (107, 0x6b737d), (108, WHITE), (118, 0x475060)]:
        stamp(a, x, y, (-9, v, 409, v+1), c)
    for u in (9, 391):
        screw(a, x, y, u, 39, 1.2*u)
        screw(a, x, y, u, 100, 1.3*u)
    paint(a, tones(y, [(119, 0x858f9c), (134, 0xeef5fd), (212, 0xfdfbf7), (240, 0xc0c7d0)]), y-118.5)
    return done(a)


def box_side():
    a = brushed(256, 128, 29)*1.1
    x, y = grid(256, 128)
    for v, c in [(17, 0xfafafa), (18, 0x747f8a), (23, WHITE), (25, 0x748295), (52, 0x555f6c), (53, 0xe7edf4), (60, WHITE), (62, 0x485461)]:
        stamp(a, x, y, (0, v, 256, v+1), c)
    for u in (58, 198):
        for v in (30, 48):
            screw(a, x, y, u, v, (u+v)*.43)
    # The metal turns over the lip and meets padded slate blue lining.
    rim = tones(y, [(52, 0x414c5f), (54, 0xb4bfcd), (56, 0xfffefa), (58, 0xc7ced6),
                    (60, 0x909db0), (62, 0x49556a)])
    paint(a, rim + (grain(x,y)*4)[...,None], clip(y-51.5)*clip(63.5-y))
    paint(a, rgb(0x8799ab) + (7*grain(x, y)+9*np.cos(x*.65))[..., None], y-64.5)
    for v,c in [(72,0x5e6e80),(74,0xc4ced9),(80,0x657080)]:
        stamp(a, x, y, (0, v, 256, v+1),c)
    stamp(a, x, y, (0, 65, 256, 69), 0xbcc5d0)
    stamp(a, x, y, (0, 69, 256, 71), 0x323b47)
    return done(a)


def cabinet(g):
    g.sprite('ROOM', room(), fmt='etc1')
    g.sprite('WALL', wall(), fmt='etc1')
    g.sprite('SLEEVE', sleeve(), fmt='rgb565')
    g.sprite('TRAY', tray(), fmt='etc1')
    g.sprite('INK', disc(), fmt='etc1a4')
    g.sprite('DISC', prism(), fmt='etc1a4')
    g.sprite('GLINT', tint_glass(), fmt='etc1a4')
    g.sprite('GLASS_NOTE', ornament(), fmt='etc1a4')
    g.texture('BOX_SIDE', box_side(), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh((1., .995, .98), .16))
