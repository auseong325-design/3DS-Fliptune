# SPDX-License-Identifier: MIT
"""Crystal. Section profiles, cuts and reflected light in screen points.
No stochastic rays. The same art is packed for a study and the release.
"""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, starter, star, tint, moved

RIM = (3, 3, 4, 5)
WHITE = 0xfffefa


def rgb(c):
    return np.array([c >> 16, c >> 8 & 255, c & 255]) / 255


def mix(a, b, u):
    return a + (b - a) * np.clip(u, 0, 1)[..., None]


def grid(w, h):
    y, x = np.mgrid[:h, :w] + .5
    return x, y


def cut(x, y, w, h, corner):
    u, v = abs(x) - w / 2, abs(y) - h / 2
    return np.maximum(np.maximum(u, v), (u + v + corner) * .7071)


def paint(im, mask, c):
    im[:] = mix(im, rgb(c) if isinstance(c, int) else c, mask)


def band(d, a, b):
    return np.clip(np.minimum(d - a, b - d) + .5, 0, 1)


def pane(w, h, deep=False):
    x, y = grid(w, h)
    # Frost over opal. A second cut, displaced inside the glass.
    a = mix(rgb(0xf6fbff), rgb(0xb9dff8), .15 + .8 * y / h + .1 * x / w)
    if deep:
        a = mix(rgb(0x8fdefc), rgb(0x136db0), .3 + .6*y/h + .19*np.sin(x/97))
    for k in (0, 10, 84, 88, 248, 310):
        paint(a, band(x + y * .74, k, k + (4 if k % 4 else 26)) * .16, WHITE)
    return a


def cutout(a, x, y, w, h, k, face, lip=3):
    d = -cut(x, y, w, h, k)
    edge = np.where(abs(x)-w/2 > abs(y)-h/2, x, y)
    paint(a, .5 + d, mix(rgb(0x487694), rgb(WHITE), edge > 0))
    paint(a, d - .5, mix(rgb(0x97bcd4), rgb(0x578ab1), edge > 0))
    paint(a, d - lip + 1.5, 0xeaffff)
    paint(a, d - lip + .5, face)


def staff(a, baseline, pitch, strength):
    x, y = grid(a.shape[1], a.shape[0])
    wave = baseline + pitch * np.sin(x / 54. + .78) - 0.027*x
    for i in range(5):
        d = y - wave - i * 5.5
        paint(a, (1.1-abs(d-1)).clip(0, 1)*strength*.38, 0x318fc6)
        paint(a, (1.1-abs(d)).clip(0, 1)*strength, WHITE)


def linkage(a,x,y):
    # A return spring under each side key, visible only in the clear part.
    u,v = abs(x-160),y-134
    cutout(a,u-71,v,88,18,7,0x246da0,3)
    paint(a,band(u,38,105)*band(v,-4,4),brass(v/4))
    for i in range(6):
        d = u-53-i*4-.25*v
        paint(a,band(d,-1.4,1.4)*band(v,-5,5),0x375477)
        paint(a,band(d,-1.,.7)*band(v,-5,5),0xf1f9fd)
    for k in (54,71):
        paint(a,band(u,k,k+2)*band(v,-6,6),brass(v/6))
    paint(a,band(u,49,78)*band(v,-5,-2)*.25,WHITE)
    for cx,cy in [(13,88),(307,88),(13,187),(307,187)]:
        screw(a,x-cx,y-cy,.16*cx-.20*cy,3.3)


def optic():
    # A sliding rod lens. End reflections curl around the turned nose.
    x,y = grid(79,30)
    u,v = x-39,y-14.5
    end = np.maximum(abs(u)-29,0)
    d = np.hypot(end,v)-11.5
    profile_y = v + .026*end*end
    face = profile(profile_y, [(-12,0x347aaa),(-10,0x92e1ff),(-8,0xf9ffff),(-4,0xb4edff),
                              (3,0x83c9ee),(7,0xa8eaff),(9,0xedffff),(12,0x0c619b)])
    paint(face,band(abs(u)-v*.33,24,28)*.22,WHITE)
    paint(face,band(abs(u)-v*.33,22,23)*.56,WHITE)
    paint(face,band(d,-1.1,.2),0x146490)
    paint(face,band(d,-2,-1)*.8,WHITE)
    paint(face,band(d,-4,-2)*band(abs(u),35,42),0x589ab4)
    # The last 4 points at each end are the brass runners.
    paint(face,band(abs(u),35,38)*band(v,-6,6),brass(v/6))
    alpha = np.maximum(.33*np.clip(3.0+d*-.85,0,1),np.clip(.5-d,0,1))
    return np.dstack((face,alpha))


def channel():
    x,y = grid(57,6)
    d = y - np.maximum(0, 9-np.minimum(x,57-x))*.25
    a = profile(d, [(0,0xd9f5ff),(1,0x98c3da),(2,0x588aac),(3,0xb4d9ec),(4,WHITE),(5,0xdcf2fc)])
    op = np.clip(1.-abs(d-2.8)*.26,0,1)*np.clip(np.minimum(x,57-x)/9,0,1)
    return np.dstack((a,op))


def slip():
    x,y = grid(52,24)
    a = mix(rgb(0xebfbff),rgb(0xaecef0),.25+.34*np.cos(y/4))
    d = -cut(x-26,y-12,52,22,4)
    paint(a,d+.5,0x286197)
    paint(a,d-.5,0x86c7ea)
    paint(a,d-1.5,0xf6fbff)
    paint(a,band(x+.32*y,36,44)*band(d,2,16)*.54,0xc8e6f3)
    paint(a,band(x,2,5)*band(d,2,12),0xaddded)
    paint(a,band(y,3,4)*band(d,2,8),WHITE)
    return np.dstack((a,np.clip(d+.6,0,1)))


def ground(which):
    a = pane(320, 240)
    x, y = grid(320, 240)
    frost = mix(rgb(0xffffff), rgb(0xe5f5ff), .36 + .5*y/240)
    if which == 'PLAY':
        staff(a, 155, 17, .86)
        linkage(a,x,y)
        cutout(a, x-160, y-55, 306, 45, 6, frost)
        for dx in (56, 264):
            cutout(a, x-dx, y-134, 70, 66, 9, 0xb4cee0)
        # Turned collet, including the knurl on its outside.
        u, v = x-160, y-134
        d = np.hypot(u, v)
        phi = np.arctan2(v, u)
        metal = .53 + .35*np.cos(2*phi+1.85) + .18*np.sin(7*phi)
        for r, col in [(53, WHITE), (52, 0x7da4bd), (51, mix(rgb(0x587284), rgb(WHITE), metal+.23*np.sin(96*phi))),
                       (49, WHITE), (48, 0x6b8ca4), (47, 0x324e63)]:
            paint(a, r+.5-d, col)
        cutout(a, x-160, y-216, 308, 36, 5, 0x97b9d1)
        for dx in (84, 160, 235):
            paint(a, band(x, dx, dx+1)*band(y, 200, 232), WHITE)
    else:
        if which == 'LIST':
            # Deep glass plate with a quiet centre and fluted edges.
            field = mix(frost, pane(320,240), .41+.17*np.sin((x+.7*y)/13))
            paint(field, .16*band(x+.71*y,80,151), WHITE)
            bevel(a,x-160,y-114,320,178,8,7,field)
            for u in (7,312):
                paint(a,band(x,u,u+1)*band(y,48,191),0x83bcd7)
            cutout(a, x-160, y-219, 314, 36, 6, frost)
        else:
            cutout(a, x-160, y-132, 314, 212, 6, 0xb4d5e9)
    return a


def key(w, h, kind, down=False):
    # Every face has a polished table, a short bevel and an exposed heel.
    big = kind in ('big', 'round')
    blue = big or kind in ('dark', 'active', 'fader', 'pin')
    side = kind == 'side'
    tab = kind in ('active', 'tab')
    extra = 10 if big or side else 0 if tab else 6
    x, y = grid(w + extra, h + extra)
    x -= (w+extra)/2
    y -= (h+extra)/2
    if down:
        y -= 1
    d = w/2 - np.hypot(x, y) if big or kind == 'pin' else -cut(x, y, w, h, 7 if side else 2.4)
    u, v = 2*x/w, 2*y/h
    a = np.zeros((*d.shape, 4))
    if not tab:
        a[..., :3] = rgb(0x143353)
        a[..., 3] = (d+2.7+u*.7+v).clip(0, 3)*(.08 if down else .15)
    a[..., 3] = np.maximum(a[..., 3], (.5+d).clip(0, 1))
    m = a[..., :3]
    light = np.where(abs(u)>abs(v), -u, -v)
    if big:
        light = -u*.6-v*.8
    edge = mix(rgb(0x1b5073), rgb(0xc7eaff), .4+.57*light)
    paint(m, 1+d, edge)
    paint(m, d-.5, mix(rgb(0x6cafda), rgb(WHITE), .64+.7*light))
    lip = 4.7 if side or (big and w>50) else 1.85
    if side or (big and w>50):
        # polished facets see alternating parts of the nickel socket
        phase = np.arctan2(v,u)
        fac = .54+.3*np.cos(phase*5)+.2*np.cos(phase*12)
        paint(m, d-1.6, mix(rgb(0x659bc4), rgb(WHITE), fac))
        paint(m, d-3., mix(rgb(0x266d9d), rgb(WHITE), .59+.47*light))
    if blue:
        face = mix(rgb(0x164670), rgb(0x4aa4cf), .4+v*.63+.25*u)
        if big:
            paint(face, np.exp(-((u-.14)**2*3+(v-.69)**2*18))*.4, 0xb6ecfb)
    else:
        face = mix(rgb(0xf8fdff), rgb(0xc5e4f8), .34+v*.52+u*.1)
    if kind == 'slot':
        face[:] = rgb(0xd2e9f9)
    if kind == 'plate':
        face[:] = rgb(0xf6fcff)
    if kind == 'lens':
        face = mix(rgb(0x76c7fa), rgb(0xe3f8ff), .68+.64*v)
    if kind not in ('plate', 'slot'):
        split = v + .08 - (.19*u*u if big else .03*u)
        paint(face, (.5-split*h/2).clip(0, 1) * (.116-.22*v).clip(.10, .45), WHITE)
    if kind in ('active', 'dark'):
        face *= [.74,.72,.87]
    if down:
        face *= [.66,.75,.86]
        if big or side:
            paint(face, (1.-(d-lip)/5.).clip(0,1)*.7, 0x143b5c)
    paint(m, d-lip+.5, face)
    if side or big:
        paint(m, band(d,lip,lip+1.1) * (.38-.52*light).clip(0,1), WHITE)
        paint(m, band(u+.66*v,-.88,-.69)*band(d,lip,18)*.24, WHITE)
    if kind == 'lens':
        paint(m,band(d,1,2.1),0x498cb8)
        paint(m,band(y,-7.7,-6.6)*band(d,1.8,20),WHITE)
        paint(m,band(abs(x),8,10)*band(d,1,6),0x8ac5e5)
    if tab:
        paint(m, band(y, h/2-3, h/2-2), WHITE if blue else 0x85a8c0)
    return a


def quaver(w=12, h=14, joined=False):
    return (Big(w,h).oval(.04*w,.67*h,.6*w,.98*h).box(.49*w,.03*h,.60*w,.83*h)
            .poly([(.54*w,.03*h),(.97*w,.19*h),(.97*w,.37*h),(.54*w,.23*h)], 0 if joined else 255).done())


def glyphs():
    icons = starter()
    skip = (Big(36,24).poly([(2,4),(3.5,4),(16,12),(3.5,20),(2,20)]).poly([(15,4),(16.5,4),(29,12),(16.5,20),(15,20)])
            .round(30,3,34,21,1).done())
    icons.update(S_NEXT=skip, S_PREV=skip[:,::-1],
                 S_PAUSE=Big(32,34).round(4,1,13,33,2).round(19,1,28,33,2).done(),
                 S_PLAY=Big(34,36).poly([(4,2),(6,2),(31,17),(31,19),(6,34),(4,34)]).done(),
                 DOT=quaver(10,12), PLAYS=quaver(14,16),
                 STAR=star(8,4.55,18), STAR_OFF=(star(8,4.55,18)-star(5.5,2.9,18)).clip(0,1),
                 STAR_ROW=star(5.4,3,12))
    return icons


def screw(a, x, y, angle, r=3.6):
    radius = np.hypot(x, y)
    axis = x*np.cos(angle) + y*np.sin(angle)
    nickel = mix(rgb(0x605541), rgb(0xfffce9), .55-.55*(x+y)/r)
    paint(a, r+1-radius, 0x426381)
    paint(a, r+.25-radius, nickel)
    paint(a, band(axis, -.6, .6)*band(radius, 0, r-1), 0x514935)


def bevel(a, x, y, w, h, k, rim, face):
    # The broad face is polished. Mitres reflect the blue foot of the box.
    d = -cut(x, y, w, h, k)
    corner = (abs(x)>w/2-k) & (abs(y)>h/2-k)
    along = np.where(abs(x)-w/2>abs(y)-h/2,y,x)
    u = np.where(abs(x)-w/2>abs(y)-h/2,x/w,y/h)
    edge = .51 - .61*u + .21*np.cos(along*.083) + .16*np.cos(along*.21)
    edge = np.where(corner, .48+np.sin(d*.54)*.38, edge)
    for start, tone in [(0,0x5687a3), (1,WHITE),(2,mix(rgb(0x2882bc),rgb(0xeeffff),edge)),
                        (rim-2,0x568cba),(rim-1,WHITE),(rim,face)]:
        paint(a, .5+d-start, tone)


def sleeve(n=128):
    """The star that is cut into the bottom of a crystal bowl: eight long points, eight short ones between them, a button in
    the middle. Every face is flat and has one tone, by the way it leans to the lamp at the upper left."""
    m = 4
    x, y = grid(n*m, n*m)
    x, y = (x/m - n/2) * 128/n, (y/m - n/2) * 128/n
    r, way = np.hypot(x, y), np.arctan2(y, x)
    a = mix(rgb(0x3a9fd6), rgb(0x05386f), (x + y + 110) / 210)

    def lit(turn, lean):
        """Tone of a face that looks to `turn`: 0 in the shade, 1 white"""
        return .5 + lean * np.cos(turn + 2.36)

    def face(mask, t):
        c = profile(np.broadcast_to(t, r.shape), [(0,0x06427e),(.3,0x1672b4),(.52,0x5cbbe8),(.75,0xc3efff),(1,0xffffff)])
        paint(a, mask, c)

    def points(count, shift, long, waist):
        """A star: each point is a ridge from the middle to its tip, with a face on either side"""
        step = 2*np.pi / count
        k = np.round((way - shift) / step)
        mid = k*step + shift
        u, v = r*np.cos(way - mid), r*np.sin(way - mid)
        # from the tip to where two points meet
        wide = waist*np.sin(step/2)
        meet = waist*np.cos(step/2)
        inside = np.where(u > meet, (long - u) / (long - meet) * wide, 99.) - abs(v)
        side = np.where(v > 0, 1., -1.)
        face((inside > 0) * 1., lit(mid + side*1.25, .5))
        paint(a, np.clip(1 - abs(v)/.8, 0, 1) * (inside > 0) * .5, WHITE)

    # the rim: narrow cuts like the milled edge of a coin
    ring = band(r, 53, 60)
    face(ring, .5 + .37*np.cos(way*32) * np.cos(way + 2.36))
    # A fine secondary bevel refracts light back onto each point.
    face(band(r,48.5,51),.54+.37*np.cos(way*16+.1)*np.cos(way+2.36))
    paint(a, np.clip(1.2 - abs(r - 52), 0, 1) * .55, WHITE)
    paint(a, np.clip(1.2 - abs(r - 61), 0, 1) * .4, 0x04305f)
    points(8, np.pi/8, 46., 30.)
    points(8, 0., 50., 23.)
    # the button: eight faces that fall away from a flat middle
    k = np.round(way / (np.pi/4)) * np.pi/4
    d = r*np.cos(way - k)
    face((d < 17.) * 1., lit(k + np.pi, .46))
    face((d < 9.) * 1., .74 + .02*(-x - y))
    paint(a, np.clip(1 - abs(d - 17.), 0, 1) * .6, 0x0a4a88)
    paint(a, np.clip(1 - abs(d - 9.), 0, 1) * .7, WHITE)
    return a.reshape(n, m, n, m, 3).mean((1, 3))


def window():
    """Light scattered by the folded blue lining behind the lid."""
    x, y = grid(416, 240)
    q = x + y*.71
    light = (.24 + .25*np.sin(q/69) + .17*np.cos(q/22) + .25*np.cos(q/9.2))
    a = mix(rgb(0x052d5c), rgb(0x197fb2), light*.73 + y*.002)
    # The patches of refracted daylight start below the status line.
    for k in (48, 62, 166, 193, 264, 311, 340, 409, 436):
        p = np.abs(q-k-8*np.sin(y/15+k))
        paint(a, np.maximum(0.,1-p/14)*band(y,21,238)*.27, 0x94efff)
    return a


def profile(at, stops):
    return np.stack([np.interp(at, [i for i,c in stops], [rgb(c)[k] for i,c in stops])
                     for k in range(3)], axis=-1)


def brass(d):
    return profile(d, [(-1,0x694225),(-.9,0xba8346),(-.73,0xd9ab62),(-.48,0xf2d894),
                       (-.39,0xffefc6),(-.24,0xf1d086),(.07,0xd3a55e),(.42,0xa77037),
                       (.7,0x833c0f),(.86,0x552e1c),(.96,0xdd993d),(1,0x93521f)])


def crown(a, x, y, r):
    """Spun rim and counterbore around a blued shoulder screw."""
    d = np.hypot(x,y)
    u = (x+y)/r
    for rad, c in [(r+2,0x122b41),(r,brass(u)),(r-2,brass(-u)),(r-3,0x482513)]:
        paint(a,rad+.5-d,c)
    screw(a,x,y,.66,r*.49)


def wheel():
    # Open spokes, milled teeth, three small timing holes. The pivot stays still.
    x,y = grid(70,70)
    x,y = x-35,y-35
    r,phi = np.hypot(x,y), np.arctan2(y,x)
    d = 31.8+np.clip(3*np.cos(phi*32),-1,1)*1.5-r
    gaps = np.minimum(np.minimum(r-10,24-r), r*(.48-abs((phi+.6283)%1.25664-.62832)))
    d = np.minimum(d, -gaps)
    for angle in (.32,.56,.80):
        d = np.minimum(d, np.hypot(x-27*np.cos(angle),y-27*np.sin(angle))-1.5)
    a = mix(rgb(0xb56719),rgb(0xffda74),.71+.14*np.cos(r*4)+.11*np.sin(5*phi))
    paint(a,1.8-d,0xffed99)
    paint(a,1.-d,0x74431b)
    paint(a, band(r,29,30),0x8d5422)
    paint(a, band(r,28,29),0xffed9c)
    paint(a, 3.6-np.hypot(x+16,y),0x703719)
    paint(a, 2.6-np.hypot(x+16,y),0x186692)
    paint(a, 1.3-np.hypot(x+16.7,y+.7),WHITE)
    return np.dstack((a, np.clip(d+.5,0,1)))


def peg():
    x,y = grid(10,10)
    d = np.hypot(x-4.3,y-3.4)
    shadow = .65*np.clip(1.25-np.hypot((x-6)/4,(y-6)/4),0,1)
    a = np.zeros((*x.shape,3))+rgb(0x592410)
    paint(a,2.4-np.hypot(x-4.5,y-5.3),0x542605)
    paint(a,2.5-d,0x693417)
    paint(a,1.8-d,0xffd36b)
    paint(a,1.35-np.hypot(x-3.6,y-2.75),0xfff3cf)
    return np.dstack((a,np.maximum(shadow,np.clip(3.4-np.hypot(x-4.5,y-4.4),0,1))))


def tine():
    x,y = grid(14,28)
    d = -cut(x-6,y-14,9,28,1.5)
    steel = profile(x, [(1,0x273346),(2,0x8cabbf),(3,0xfdfdf5),(4,0xdce6ed),
                        (8,0x8aa9be),(9,0x63718a),(10,0x152234)])
    steel *= (.89 + .15*np.sin(y*.26)+.023*np.cos(y*1.59))[...,None]
    a = np.zeros_like(steel)+rgb(0x171f2e)
    paint(a,d+.5,steel.clip(0,1))
    paint(a,band(y,0,2)*band(x,2,10),0xfff6e1)
    paint(a,band(y,2,3)*band(x,2,10),0x52627a)
    alpha = .72*np.clip(.8-cut(x-8,y-17,10,29,1.5),0,1)
    return np.dstack((a,np.maximum(alpha,np.clip(d+1.,0,1))))


def stud():
    x,y = grid(16,16)
    d = abs(x-8)+abs(y-7.5)*1.06
    a = mix(rgb(0x72341b),rgb(0xffed97),.55-(x+y-16)*.2)
    paint(a,6.2-d,0x422418)
    paint(a,5.1-d, mix(rgb(0xff5121),rgb(0x840e13),(x+y-11)*.11))
    paint(a,2.-np.hypot(x-7,y-6),0xfff8de)
    return np.dstack((a, np.clip(8-d,0,1)))


def keyhole(a,x,y):
    # A brass winding key left lying in the empty recess.
    u,v = (x*.82+y*.57, y*.82-x*.57)
    ring = np.abs(np.hypot(abs(u)-12,v+14)-10)-3.3
    d = np.minimum(np.minimum(ring,cut(u,v-9,8,42,1)), cut(u,v+8,20,7,2))
    paint(a, .55*np.clip(1.-cut(u,v-9,15,46,4)/6,0,1),0x194873)
    paint(a, 1.5-d, 0x123554)
    paint(a, .5-d, brass(d*.59+.75))
    paint(a, band(u,-6,6)*band(v,21,26),brass((v-23)/3))


def wall():
    a = window()
    xx,y = grid(416,240)
    x = xx-8
    # Open lid. The right return recedes behind the face and the hinge.
    u = (x-202)*(1-.00067*(y-28))
    bevel(a,u-6,y-84,377,117,12,7,pane(416,240,True))
    frost = mix(rgb(0xfaffff),rgb(0x9ad7f1),.09+.56*(y-36)/97+.11*np.sin(x*.028))
    for k,w in [(141,12),(220,34),(259,4),(389,36),(462,9)]:
        paint(frost,band(x+.72*y,k,k+w)*.23,WHITE)
    bevel(a,u,y-81,376,115,11,7,frost)
    # An engraved ear of wheat at the narrow end of the lid.
    stem = x - 370 - .055*(y-39)
    paint(a,band(stem,0,1)*band(y,49,114)*.65,0x629eb8)
    paint(a,band(stem,1,2)*band(y,49,114),WHITE)
    for j in range(7):
        side = 1 if j%2 else -1
        u,v = stem*side-3.3,y-48-j*9
        leaf = np.hypot((u+.42*v)*.57, v*.16)
        paint(a,(1.4-leaf)*.71,0x5095b2)
        paint(a,(1.08-leaf)*1.66,WHITE)
    # Cobalt recess seen through the polished sloping edge.
    edge = (x-200)*(1.0-.0025*(y-126))
    bevel(a,edge,y-178,386,106,15,8,0x143963)
    velvet = mix(rgb(0x081b3b),rgb(0x0d6297),.42+.37*np.cos(x*.14)+.12*np.sin(x*2.1+y))
    paint(a,.5-cut(edge,y-176,367,84,9),velvet)
    for cx in (175,277):
        dx = x-cx
        paint(a,band(dx,-21,21)*band(y,125,134),brass((y-129)/5))
        for k in (-15,-11,11,15):
            paint(a,band(dx,k,k+1)*band(y,125,134),0x713f1e)
    # Shadow and cut edges of the photograph standing forward of the lid.
    paint(a,.31*np.clip(1-cut(x-85,y-86,119,116,12)/14,0,1),0x0b3a66)
    paint(a,.44*np.clip(1-np.hypot((x-85)/92,(y-144)/8),0,1),0x071e39)
    bevel(a,x-84,y-87,126,120,11,9,0x4e9fce)
    bevel(a,x-81,y-84,126,120,10,8,0x2b5579)
    recess = mix(rgb(0x436e90),rgb(0x16314e),.26+.49*np.cos(y/29))
    paint(a,band(x,29,133)*band(y,32,136),recess)
    keyhole(a,x-81,y-83)
    # A folded blue photo corner, repaired with a strip of brass foil.
    paint(a,band(y,136,138)*band(x,29,133),0x0d4268)
    paint(a,band(x,132,136)*band(y,117,133),brass((x-134)/2))
    for j in (122,128,129):
        paint(a,band(x,132,136)*band(y,j,j+.7)*.65,0x73401d)
    # Mill the end bearing, rocker and axle on the right.
    v = y-166
    paint(a,band(x,29,382)*band(v,-6,6),brass(v/6))
    # A polished shoe holds the spindle. Its brass edge is nicked by the key.
    foot = x-361
    cutout(a,foot,y-194,51,12,4,brass((y-194)/6),2)
    cutout(a,foot*(1-.018*v),y-171,32,42,7,brass(foot/17),2)
    crown(a,foot,v,16)
    for cx in (343,379):
        screw(a,x-cx,y-194,cx*.13,3.3)
    paint(a, band(foot+.53*v,24,31)*band(y,189,192),0x996232)
    # The barrel is round in section. The foreshortened ends catch a second highlight.
    h = np.sqrt(np.maximum(0.,1.-(v/28)**2))
    u = x+8*h
    inside = band(v,-28,28)*band(u,65,331)
    metal = brass(v/28)
    wash = .97+.039*np.sin(x*.056)+.012*np.sin(x*2.1)+.019*np.cos(y*2.57)
    paint(a,inside,(metal*wash[...,None]).clip(0,1))
    for cx in (74,321):
        dx = u-cx
        paint(a,inside*band(dx,-8,8),brass(-v/28))
        for k,c in [(-8,0x8e551c),(-7,0xfff7b0),(-4,0xab651c),(0,0xffdf82),(5,0x87461e),(7,0xffefaf)]:
            paint(a,inside*band(dx,k,k+1),c)
    # Twenty tracks share their centres with the moving pins and tongues.
    # Texture extends eight pixels to the left of the physical display.
    for k in range(92,321,12):
        strip=inside*band(v,-25,12)
        paint(a,strip*band(x,k-1,k)*.20,0x85532a)
        paint(a,strip*band(x,k,k+1)*.14,0xffedd0)
    paint(a,29-np.hypot((x-330)*3.7,v),brass(-v/28))
    paint(a,24-np.hypot((x-330)*4,v),brass(v/28))
    # Bright lip, shadow of the comb and the two winding bearings.
    paint(a,band(x,71,322)*band(y,181,198)*.47,0x231c28)
    paint(a,36-np.hypot(x-40,y-173),0x09213d)
    crown(a,x-39,y-171,28)
    # Comb bed and calibrated bridge. The jewel rides on the track below the roots.
    cutout(a,x-198,y-201,265,16,4,brass((y-201)/8),2)
    paint(a,band(x,82,314)*band(y,202,204),0x6e3a1b)
    for i in range(41):
        u = x-88-i*5.5
        paint(a,band(u,-.5,.5)*band(y,196 if i%5==0 else 199,201),0x77441d)
    for cx in (75,321):
        screw(a,x-cx,y-201,cx*.32,4.6)
    # Engraving on the front facet, closer than the barrel.
    front = mix(rgb(0x085591),rgb(0x199edb),.36+.23*np.cos(x/17)+.22*np.sin((y-210)*.29))
    paint(a,band(y,209,240),front)
    for j,c in enumerate((0x164265,0x73c9f1,WHITE,0x347dae,0x9fdaff)):
        paint(a,band(y,209+j,210+j),c)
    for j,c in enumerate((0x52addb,0xb6edff,0x337ca5,0x0b4268)):
        paint(a,band(y,236+j,237+j),c)
    for j in range(5):
        d = y-220-2.4*j-3.7*np.sin(x/47)
        paint(a,np.clip(.9-abs(d),0,1)*.52,0xbeedff)
    for cx in (31,369):
        screw(a,x-cx,y-225,.77*cx,4)
    # Narrow facets of window light cross the glass and the hardware under it.
    for k,w in [(112,6),(219,20),(243,3),(390,9),(439,34),(481,5)]:
        paint(a,band(x+y*.54,k,k+w)*band(y,133,235)*.15,WHITE)
    return a


def room():
    a = window()
    x,y = grid(416,240)
    # A folded lining and the polished table beneath the case.
    staff(a, 64, 19, .47)
    table = mix(rgb(0x84c8e4),rgb(0xdaf7ff),.54+.23*np.sin(x*.06+y*.03)+.2*np.cos(x*.022-y*.016))
    paint(a, band(y,114,240), table)
    for j,c in enumerate((0x5391af,0xb4f1ff,WHITE,0x479ace,0x2d6a92)):
        paint(a,band(y,113+j,114+j),c)
    for k in (68,120,276,321,486):
        paint(a,band(x+y*.65,k,k+16)*band(y,118,240)*.24,WHITE)
    for j,c in enumerate((WHITE,0x4a99cd,0x186cb3,0x0b4268)):
        paint(a,band(y,232+j,240),c)
    return a


def tray():
    x,y = grid(256,128)
    v = y%64
    a = mix(rgb(0xe7fbff),rgb(0x55b8e1),.43+.34*np.sin(.1*v)+.23*np.sin(.08*x+.09*v))
    for u,w in [(19,17),(43,3),(73,22),(161,8),(183,3),(220,31)]:
        paint(a,band(x+.66*v,u,u+w)*.69,WHITE)
    for j,c in [(0,0x1581c3),(2,0x82ecff),(3,WHITE),(6,0x3587b6),(9,WHITE),
                (51,0x377aa6),(54,WHITE),(57,0x239fda),(60,0x095389),(63,0x73cfff)]:
        paint(a,band(v,j,j+1.5),c)
    for cx in (46,210):
        u = abs(x-cx)
        for j,c in [(3,0x13689d),(1,WHITE)]:
            paint(a,band(u,0,j)*band(v,1,61),c)
    return a


def rack():
    # The first quad is the long outer face at the front. Keep the closed
    # inner wall behind it. The records pass between that wall and the glass.
    v, triangles = crate_mesh()
    front = triangles[:2]
    assert np.allclose(v[front,2],.79) and np.allclose(v[front,5],1.)
    v[:,8:11] = .48 + .52*v[:,8:11]
    v[:,3:6] = .45*v[:,3:6] + [-.42,.92,.2]
    # A solid sill in the first pass hides the bottom of each record.
    # Share the cut exactly with the pane, including the texture coordinates.
    sill = v[:4].copy()
    edge = .66*sill[:2] + .34*sill[[3,2]]
    sill[2:] = edge[::-1]
    sill[:,8:11] *= [.42,.72,.99]
    v[:2] = edge
    v[:4,11] = [.76,.76,.49,.49]
    solid = np.vstack((front+len(v),triangles[2:]))
    return np.vstack((v,sill)), solid, front


def label_glass():
    x,y = grid(48,32)
    a = pane(48,32)
    face = mix(rgb(0xf7ffff),rgb(0xd5effb),y/32)
    bevel(a,x-24,y-16,48,32,5,3,face)
    for cx,cy in [(6,6),(42,26)]:
        screw(a,x-cx,y-cy,cx*.7,1.9)
    return np.dstack((a,np.clip(.5-cut(x-24,y-16,48,32,5),0,1)))


def empty():
    # A key in the blue felt tool recess, with two turned retainers.
    x,y = grid(124,64)
    a = pane(124,64)
    u,v = x-62,y-32
    face = mix(rgb(0x123154),rgb(0x3f83ac),.56+.36*np.cos(x*.061-y*.013))
    bevel(a,u,v,118,62,11,7,face)
    keyhole(a,u*1.06,(v-1)*1.24)
    for cx in (-43,43):
        crown(a,u-cx,v,6)
    return np.dstack((a,np.clip(.5-cut(u,v,118,62,11),0,1)))


def sound_board():
    # The comb seen end-on. Two slots cut above the reeds carry the
    # channel traces. The sockets are inset, so silence still has a shape.
    a = window()
    xx,y = grid(416,240)
    x = xx-8
    face = pane(416,240,True)
    bevel(a,x-200,y-133,401,216,14,8,face)
    for cy in (46,79):
        u = x-201
        cutout(a,u,y-cy,364,31,6,0x093258)
        paint(a,band(x,48,369)*band(y,cy+9,cy+11),0x436e8c)
        for j in range(17):
            dx = x-48-j*20
            paint(a,band(dx,-.5,.5)*band(y,cy+6,cy+11),0x7aadc5)
        screw(a,x-376,y-cy,cy,2.5)
    cutout(a,x-200,y-162,368,128,9,0x0b3350)
    for i in range(24):
        dx = x-39-i*14
        paint(a,band(dx,-6,6)*band(y,103,214),mix(rgb(0x346c92),rgb(0x123657),.45+.43*np.sin(dx/2)))
        paint(a,band(dx,-6,6)*band(y,106,213)*band(y%10,0,1),0x49799b)
    cutout(a,x-200,y-221,364,14,5,brass((y-221)/7),2)
    for cx in (26,118,282,374):
        screw(a,x-cx,y-221,cx*.71,3.3)
    for cx in (24,376):
        for j in range(11):
            paint(a,band(x,cx-2,cx+2)*band(y,107+j*10,108+j*10),0x91ccdf)
    return a


def reed():
    x,y = grid(12,40)
    a = profile(x,[(0,0x0b3e62),(1,0x85dbfb),(2,WHITE),(4,0xb5e7fb),
                   (8,0x539bc0),(10,0x286895),(11,0xa2c2db),(12,0x10334b)])
    a *= (.87+.12*np.cos(y*.26))[...,None]
    paint(a,band(y,0,6),brass((y-3)/3))
    paint(a,band(y,6,7),0x13476e)
    paint(a,band(y,37,40),0x27628b)
    return np.dstack((a,np.clip(.5-cut(x-6,y-20,12,40,1.6),0,1)))


def draw():
    g = pack.Group('crystal')
    # The keyboard bed is unmarked, so only its corners need storing.
    keys = ground('KEYS')
    g.nine('G_KEYS',keys[np.ix_(np.r_[0:40,218:240],np.r_[0:17,303:320])],(16,39,16,21),fmt='etc1')
    # Fit the full-size board alongside the existing backgrounds.
    board = sound_board()
    g.sprite('BOARD',board[:,:360],fmt='etc1')
    g.sprite('RETURN',board[:,360:],fmt='etc1')
    g.nine('REED',reed(),(0,8,0,4),fmt='rgba4')
    for name in ('PLAY','LIST'):
        g.sprite('G_'+name, ground(name), fmt='etc1')
    g.sprite('WALL', wall(), fmt='etc1')
    g.sprite('ROOM', room(), fmt='etc1')
    g.texture('BOX_SIDE', tray(), fmt='etc1', mips=True)
    g.mesh('BOX', *rack())
    g.nine('LOZENGE',label_glass(),(10,10,10,10),fmt='rgba8')
    g.sprite('EMPTY', empty(), fmt='etc1a4')
    g.sprite('SLEEVE', sleeve(104), fmt='etc1')
    for name,shape in [('RATCHET',wheel()), ('PEG',peg()), ('TINE',tine()), ('STUD',stud())]:
        g.sprite(name,shape,fmt='rgba4')
    x,y = grid(18,18)
    boss = np.zeros((*x.shape,3))
    crown(boss,x-9,y-9,6)
    g.sprite('BOSS',np.dstack((boss,(8.5-np.hypot(x-9,y-9)).clip(0,1))),fmt='rgba4')
    g.sprite('INTAGLIO',quaver(15,19),fmt='a4')
    eighth = (Big(25,19).oval(0,12,8,18).box(6,3,8,15).oval(16,10,24,16)
              .box(22,1,24,13).poly([(6,3),(24,1),(24,4),(6,6)]))
    g.sprite('PAIR',eighth.done(),fmt='a4')
    g.sprite('CROTCHET',quaver(15,19,True),fmt='a4')
    x,y = grid(36,22)
    g.sprite('REFLEX',band(x+.71*y,18,29)*band(y,1,21)*.24,fmt='a4')
    for name in ('key', 'key_down', 'plate', 'dark', 'slot', 'lens'):
        # RIM includes the cast shadow; the caps of the cut remain unstretched.
        im = key(24,18,name.split('_')[0],name.endswith('_down'))
        im = np.pad(im, ((0,2),(0,1),(0,0)))
        g.nine(name.upper(), im, (7,7,8,9), fmt='rgba8')
    for name,w,h in [('big',92,92),('side',64,60),('round',24,24),('tab',64,28)]:
        for down in (False, True):
            g.sprite(name.upper()+('_DOWN' if down else ''),key(w,h,name,down),fmt='rgba8')
    g.nine('OPTIC',optic(),(29,10,30,11),fmt='rgba8')
    g.nine('CHANNEL',channel(),(17,0,17,0),fmt='rgba8')
    g.nine('SLIP',slip(),(10,6,17,6),fmt='rgba8')
    g.sprite('TAB_ON', key(64,28,'active'), fmt='rgba8')
    g.sprite('KNOB', key(13,15,'key'), fmt='rgba8')
    g.sprite('FADER', key(21,13,'fader'), fmt='rgba8')
    g.sprite('PIN', key(10,10,'pin'), fmt='rgba8')
    glint = Big(22,22).poly([(10.9,0),(12.3,9.6),(22,11),(12.3,12.4),(11,22),
                               (9.6,12.4),(0,11),(9.6,9.6)]).oval(8,8,14,14)
    g.sprite('LIGHT',glint.done(),fmt='a4')
    for name,mask in glyphs().items():
        g.sprite(name,mask,fmt='a4')
    g.sprite('SPOT',tint(spot(),(24,54,86)),fmt='rgba8')
    g.sprite('BLANK',np.ones((4,4,4)),fmt='rgba8')
    g.save()


if __name__ == '__main__':
    draw()
