# SPDX-License-Identifier: MIT
"""Makes assets/keys.ftg:   bash tools/newtoy.sh keys
A tester for key switches as shops gave them away: four kinds in a case for the key ring, with a lamp and a slide switch.
Centimetres, real sizes: switches 19.05 mm apart, hole 14 mm, housing 15.6 mm, travel 4 mm (data sheets); caps 18 mm at the foot,
12.4 x 14.2 on top, 9.2 high. x right, y away from the hand, z up; the origin in the middle of the row, where the switches stand."""
import math
import sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, box, circle, dense, outward, plate, pushed, rounded, solid, tube, turned, unit, wall, weld
from stuff import Paint
from toy import Toy

P = 1.905
W, SOUTH, NORTH = 8.7, -1.62, 2.07                      # the case
MID = (NORTH + SOUTH) / 2
LOW, RIM = -.92, .26                                    # its underside, its upper face; the switches stand at 0
SLIDE, PLAYER, STEP = (-3.0, 1.40), (3.2, 1.40), .34     # as in crates/toys/src/keys.rs
LUG = (3.45, 2.17)
MAT = -1.0
CM = 33                                                 # points to the centimetre: as many as the lower screen shows of it
toy = Toy('keys')

# 1. Surfaces
BEIGE, INK, DARK = (206, 197, 174), (70, 62, 56), (46, 48, 54)
CAPS = dict(Y=(236, 228, 206), X=(206, 84, 66), B=(228, 176, 62), A=(82, 146, 168))
PRINT = dict(Y=(58, 62, 78), X=(82, 20, 18), B=(92, 50, 20), A=(18, 42, 60))
STEMS = ((196, 50, 46), (138, 90, 60), (58, 108, 196), (238, 236, 226))
KINDS = ('LINEAR', 'TACTILE', 'CLICKY', 'CLICK BAR')


def sign(d, p, name, x, y, r):
    """What a player's keys mean, `r` half as high as it is"""
    tri = lambda x0, x1, h=1.: d.polygon([p(x + x0 * r, y + h * r), p(x + x0 * r, y - h * r), p(x + x1 * r, y)], 255)
    bar = lambda x0, x1: d.rectangle([p(x + x0 * r, y + r), p(x + x1 * r, y - r)], 255)
    if name == 'Y':
        tri(-1.5, .1), bar(.35, .75), bar(1.1, 1.5)
    elif name == 'X':
        tri(.05, -1.0), tri(1.25, .1), bar(-1.45, -1.05)
    elif name == 'B':
        tri(-.05, 1.0), tri(-1.25, -.1), bar(1.05, 1.45)
    elif name == 'A':
        a = [(1.25 if i % 2 == 0 else .54) * r for i in range(10)]
        d.polygon([p(x + a[i] * math.sin(math.pi * i / 5), y - .1 * r + a[i] * math.cos(math.pi * i / 5)) for i in range(10)], 255)
    elif name == 'lamp':
        d.ellipse([p(x - .5 * r, y + .5 * r), p(x + .5 * r, y - .5 * r)], 255)
        for i in range(8):
            c, s = math.cos(math.pi * i / 4), math.sin(math.pi * i / 4)
            d.line([p(x + .75 * r * c, y + .75 * r * s), p(x + 1.2 * r * c, y + 1.2 * r * s)], 255, round(.24 * r * d.k))
    elif name == 'off':
        d.ellipse([p(x - .8 * r, y + .8 * r), p(x + .8 * r, y - .8 * r)], None, 255, round(.32 * r * d.k))
    elif name == 'note':
        d.ellipse([p(x - .95 * r, y - .35 * r), p(x + .1 * r, y - 1.15 * r)], 255)
        d.rectangle([p(x - .16 * r, y + 1.1 * r), p(x + .1 * r, y - .75 * r)], 255)
        d.polygon([p(x - .1 * r, y + 1.15 * r), p(x + .9 * r, y + .5 * r), p(x + .75 * r, y + .02 * r), p(x - .1 * r, y + .6 * r)], 255)


well = lambda grow=0.: rounded(4 * P + .06 + 2 * grow, 1.98 + 2 * grow, .10 + grow, 2)[0]
face = Paint(W, NORTH - SOUTH, CM, BEIGE, 3, at=(0, MID)).grain(.035, .05)
face.under(face.area(-2 * P - .03, -.99, 2 * P + .03, .99, .1), .05, .35)
for x, y in (SLIDE, PLAYER):
    face.under(face.area(x - .62, y - .16, x + .62, y + .16, .05), .04, .35)
for i in range(4):                                      # a little frame for each name: a switch can be another tomorrow (`Look::names`)
    x = (i - 1.5) * P
    face.box(x - .90, -1.50, x + .90, -1.08, tuple(v * .72 for v in BEIGE), .06).box(x - .87, -1.47, x + .87, -1.11, tuple(v + 14 for v in BEIGE), .05)
for i, name in enumerate(('off', 'lamp', 'note')):
    face.lay(face.mask(lambda d, p: sign(d, p, name, SLIDE[0] + (i - 1) * STEP, SLIDE[1] + .36, .115)), INK)
face.text(-2.02, 1.68, 'KEY SWITCH TESTER', 'Galmuri11-Bold', 1, INK, 'lm')
face.text(-2.02, 1.29, 'MADE IN KOREA', 'Galmuri9', 1, tuple(v + 30 for v in INK), 'lm')
face.box(.92, 1.10, 1.90, 1.48, INK, .06).text(1.41, 1.29, 'KT-4', 'Galmuri9', 1, BEIGE)
# only a key, or the key of a player
x, y = PLAYER[0] - STEP / 2, PLAYER[1] + .36
face.box(x - .12, y - .11, x + .12, y + .11, INK, .04).box(x - .07, y - .05, x + .07, y + .07, BEIGE, .03)
face.lay(face.mask(lambda d, p: d.polygon([p(x + STEP - .09, y + .12), p(x + STEP - .09, y - .12), p(x + STEP + .13, y)], 255)), INK)
face.worn(face.rim(.12), (232, 226, 208), .6)
around = Paint(14, RIM - LOW, 16, BEIGE, 5).grain(.035, .05).box(-9, -.012, 9, .012, tuple(v * .55 for v in BEIGE))
around.worn(around.rim(.10), (232, 226, 208), .5)

tops, sides = {}, {}
for i, (n, c) in enumerate(CAPS.items()):
    t = Paint(1.36, 1.52, CM + 1, c, 20 + i, at=(0, .05)).grain(.03, .03)
    pale = tuple(v + (255 - v) * .35 for v in c)
    t.worn(np.clip(1 - np.hypot(t.x / .55, (t.y + .05) / .6), 0, 1), pale, .35, 5)     # where fingers have polished it
    t.text(-.33, .37, n, 'Galmuri11-Bold', 1, PRINT[n])
    t.lay(t.mask(lambda d, p: sign(d, p, n, .10, -.27, .17)), PRINT[n], .92)
    tops[f'TOP_{n}'] = t
    sides[f'SIDE_{n}'] = Paint(3.4, .92, 16, c, 30 + i).grain(.03, .04)
steel = Paint(4.7, 1.5, 33, (151, 158, 166), 41, at=(-1.75, 0)).brushed(.10).grain(.03, .10)
steel.box(-3.9, .035, -1.05, .105, (89, 96, 103), .03, .8).box(-3.9, -.13, -1.05, -.08, (103, 109, 116), .02, .7)
steel.pressed(-.62, -.02, '207', 'Galmuri11-Bold', 1, turn=90, k=.45, raised=False)
steel.scratches(16, (221, 224, 225), (.2, .7), .4)
steel.lay(np.clip((.30 + .03 * np.sin(7 * steel.x) - np.hypot((steel.x + .60) * .8, steel.y - .62)) * 33, 0, 1), (116, 8, 22))   # its owner knows it by the nail polish
ring = Paint(3, 1, 16, (166, 170, 178), 43).brushed(.05).box(-2, -.10, 2, .10, (74, 76, 84))
house = Paint(1.5, 1.5, 24, (232, 226, 214), 45).grain(.02, .03)
house.box(-.34, -.30, .34, .28, (150, 144, 136), .06).box(-.22, .36, .22, .52, (255, 250, 236), .04)
house.under(house.area(-.34, -.30, .34, .28, .06), .05, .4)
knob = Paint(.5, .5, 40, (214, 206, 186), 47).grain(.05, .05)
for x in (-.12, -.04, .04, .12):
    knob.box(x - .012, -.13, x + .012, .13, (128, 120, 104))
# The plate under one switch as its lamp lights it. Drawn darker when that is off.
# The underside, seen from there: x runs the other way. The openings for the switches are cut into it below.
back = Paint(W, NORTH - SOUTH, 28, tuple(v * .93 for v in BEIGE), 51, at=(0, MID)).grain(.045, .06)
dim = tuple(v + 24 for v in INK)
for i in range(4):
    x = (i - 1.5) * P
    back.under(back.area(x - .70, -.70, x + .70, .70, .08), .05, .35)
    back.text(x, -.98, f'SW{4 - i}', 'Galmuri9', 1, dim)
back.text(0, 1.72, 'KEY SWITCH TESTER  KT-4', 'Galmuri9', 1, INK).text(0, 1.28, 'DC 3V  CR2032', 'Galmuri9', 1, dim)
back.text(0, -1.38, 'MADE IN KOREA', 'Galmuri9', 1, dim)
for x in (-3.05, 3.05):                                 # screws that hold both halves
    back.disc(x, 1.42, .20, (96, 90, 82)).disc(x, 1.42, .16, (176, 178, 184)).box(x - .11, 1.395, x + .11, 1.445, (70, 72, 78)).box(x - .025, 1.31, x + .025, 1.53, (70, 72, 78))
back.worn(back.rim(.12), (232, 226, 208), .6).scratches(16, (226, 220, 202), (.3, 1.4), .4)
floor = Paint(P + .1, 1.98, 24, (255, 214, 146), 49).grain(.04, .05)
edge = np.hypot(np.maximum(np.abs(floor.x) - .62, 0), np.maximum(np.abs(floor.y) - .62, 0))
floor.lay(np.clip(edge / .40, 0, 1) ** .6, (120, 74, 34), .9)
for x, y in ((-.86, .86), (.86, -.86)):                 # rivets
    floor.disc(x, y, .055, (92, 60, 32))
s = toy.skins((512, 512), BACK=back, PALE=(255, 255, 255), COPPER=(204, 150, 92), FACE=face, AROUND=around, STEEL=steel, RING=ring, HOUSE=house, KNOB=knob, FLOOR=floor, DARK=(28, 28, 32), PIT=(62, 60, 64),
              **tops, **sides)

# 2. Shapes
p, n = rounded(W, NORTH - SOUTH, .34, 4, 0, MID)
slots = [rounded(1.24, .32, .05, 1, *at)[0] for at in (SLIDE, PLAYER)]
side = lambda i, t: s.AROUND.part((i / len(p)) % 1.0001, t)
case = solid(p, n, LOW, RIM, .07, s.FACE, lambda x, y: s.AROUND.flat, side, step=2, puff=.06, gloss=.32)
case.t = case.t[~np.all(np.abs(case.t[:, :, 2] - RIM) < 1e-6, 1)]                       # the upper face again, with its openings
case.t = case.t[~np.all(np.abs(case.t[:, :, 2] - LOW) < 1e-6, 1)]                       # and the lower one
holes = [rounded(1.40, 1.40, .08, 1, (i - 1.5) * P, 0) for i in range(4)]
under = plate(pushed(p, n, .07)[::-1] * (-1, 1), -LOW, 1, s.BACK, [h for h, _ in holes], step=2, puff=.06, gloss=.32)
for h, m in holes:                                      # below each a pit with what is under a switch
    under += wall(h, m, -LOW - .30, -LOW, lambda i, t: s.DARK.flat, inward=True, gloss=.2)
case += under.at(R('y', 180))
case += plate(pushed(p, n, .07), RIM, 1, s.FACE, [well(), *slots], step=1.6, puff=.06, gloss=.32)
q, m = rounded(4 * P + .06, 1.98, .10, 2)
case += wall(q, m, -.02, RIM, lambda i, t: s.AROUND.part(.5, .5), inward=True, gloss=.2)
for at_, slot in zip((SLIDE, PLAYER), slots):
    q0, m0 = rounded(1.24, .32, .05, 1, *at_)
    case += wall(q0, m0, .02, RIM, lambda i, t: s.DARK.flat, inward=True, gloss=.2)
    case += plate(slot, .02, 1, lambda x, y: s.DARK.flat, step=2, gloss=.2)
for x in (-3.6, 3.6):                                   # rubber feet, too far in to be seen from the front
    for y in (-1.1, 1.6):
        case += turned([(.27, MAT + .02), (.30, LOW + .01)], 8, lambda i, t, x, y: s.DARK.flat, gloss=.05).at(T(x, y))
        case += plate(circle(.27, 8), MAT + .02, -1, lambda x, y: s.DARK.flat, gloss=.05).at(T(x, y))
# The eye for the ring stands upright: the ring goes through it from side to side.
eye, out = rounded(.62, .72, .22, 3, .13, 0)
grip = solid(eye, out, -.17, .17, .05, *[lambda x, y: s.AROUND.part(.3 + x * .02, .3 + y * .3)] * 2, lambda i, t: s.AROUND.part(.4 + .01 * i, .5), holes=[circle(.17, 10, .17, 0)], step=.5, gloss=.32)
grip += wall(circle(.17, 10, .17, 0), outward(circle(.17, 10, .17, 0)), -.17, .17, lambda i, t: s.DARK.flat, inward=True, gloss=.2)
EYE_Z = -.45
lug = grip.at(T(LUG[0], LUG[1] - .17, EYE_Z) @ np.array([[0, 0, 1, 0], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 1.]]))
case += lug

# A switch: a milky housing with its lamp window, the opening for the stem and two pins of the case
w = P / 2 + .035
ground = Mesh()
ground.face([(-w, -1.0, 0), (w, -1.0, 0), (w, 1.0, 0), (-w, 1.0, 0)], [s.FLOOR(x, y) for x, y in ((-w, -.98), (w, -.98), (w, .98), (-w, .98))], (0, 0, 1), gloss=.2)
a, na = rounded(1.40, 1.40, .10, 1)
b, nb = rounded(1.14, 1.10, .10, 1)
hs = lambda i, t: s.HOUSE.part(.04 + .9 * (i / len(a)), .06 + .10 * t)
switch = wall(a, na, -.02, .14, hs, gloss=.35) + wall(a, na, .14, .54, hs, n0=.3, n1=.5, q=b, gloss=.35) + plate(b, .54, 1, s.HOUSE, step=2, puff=.1, gloss=.35)


def dish(x):
    """A cap is hollow across: lower in the middle, for the finger"""
    return .075 * (1 - min(1., (x / .60) ** 2))


def cap(n):
    H = .92
    top, wal = (getattr(s, name) for name in (f'TOP_{n}', f'SIDE_{n}'))
    p0, n0 = rounded(1.80, 1.80, .13, 2)
    p1, n1 = rounded(1.60, 1.67, .20, 2, 0, .02)
    p2, n2 = rounded(1.30, 1.48, .24, 2, 0, .05)
    p3, p4 = pushed(p2, n2, .025), pushed(p2, n2, .075)
    around = lambda lo, hi: lambda i, t: wal.part(i / len(p0), lo + (hi - lo) * t)
    m = wall(p0, n0, 0, .06, around(.02, .07), n0=.0, n1=.15, gloss=.30) + wall(p0, n0, .06, .44, around(.07, .5), n0=.15, n1=.26, q=p1, gloss=.30)
    m += wall(p1, n1, .44, H - .075, around(.5, .92), n0=.26, n1=.42, q=p2, gloss=.30)
    m += wall(p2, n2, H - .075, H - .02, around(.92, .97), n0=.5, n1=1.3, q=p3, gloss=.34) + wall(p3, n2, H - .02, H, around(.97, 1), n0=1.3, n1=4, q=p4, gloss=.34)
    lid = plate(p4, H, 1, top, step=.31, gloss=.34)
    for c in lid.t.reshape(-1, 12):
        c[3:6] = unit(np.array((-c[0] * .42, -.05, 1.)))
    m = weld(m + lid)
    for c in m.t.reshape(-1, 12):                       # the hollow, and the rim follows it
        if c[2] > H - .03:
            c[2] -= dish(c[0])
    # From below it is a cup with walls 1.4 mm thick
    rim = Mesh()
    for j in range(len(p0)):
        q = (j + 1) % len(p0)
        rim.face([(*p0[q], 0), (*p0[j], 0), (*i0[j], 0), (*i0[q], 0)], [wal.part(.5, .1)] * 4, (0, 0, -1), gloss=.1)
    return m + rim


# White: the player gives these the colour of their cap and of their kind
pale = s.PALE.flat
# What is in the cup, walls and a roof: drawn while it is out. In its place it is only shut, which is all that
# can be seen of it between cap and case.
i0, _ = rounded(1.52, 1.52, .05, 2)
i1, m1 = rounded(1.10, 1.24, .12, 2, 0, .04)
cup = wall(i0, m1, 0, .64, lambda *a: pale, inward=True, q=i1, gloss=.1) + plate(i1, .64, -1, lambda *a: pale, step=2, gloss=.1)
cup = weld(cup)
lid = plate(i0, 0, -1, lambda *a: pale, step=2, gloss=.1)
stem = weld(box(.60, .50, .60, pale, gloss=.3).at(T(0, 0, -.34)) + box(.42, .13, .3, pale, gloss=.3).at(T(0, 0, .05)) + box(.13, .42, .3, pale, gloss=.3).at(T(0, 0, .05)))
# What is seen of a switch from below, as it looks from there: its floor, the post in the middle, two pegs, two copper pins
grey, copper = s.PIT.flat, s.COPPER.flat
floor_ = rounded(1.46, 1.46, .08, 1)[0]
pins = plate(floor_, 0, 1, lambda x, y: grey, step=2, gloss=.35)
pins += turned([(.20, 0), (.18, .25), (0, .25)], 7, lambda *a: grey, hard=(1,), gloss=.4)
for x in (-.51, .51):
    pins += turned([(.085, 0), (.085, .20), (0, .20)], 4, lambda *a: grey, hard=(1,), gloss=.4).at(T(x, 0, 0))
for x, y in ((-.38, .25), (.25, .51)):
    pins += box(.15, .045, .27, copper, gloss=.9).at(T(x, y, .135))
caps = {n: weld(cap(n)) for n in CAPS}
# four corners are enough for something so small
knob4 = [(.15, .12), (-.15, .12), (-.15, -.12), (.15, -.12)]
button = solid(np.array(knob4), outward(np.array(knob4)), .02, .42, .03, s.KNOB, s.KNOB, lambda i, t: s.KNOB.part(.1, .5), gloss=.3)

# The ring: two turns of flat wire look like one with a groove. It slopes from the eye down to the mat.
R0, WIRE = 1.0, .062
FALL = math.asin((EYE_Z - (MAT + WIRE + .035)) / (2 * R0))
turns = [(R0 * math.sin(a), R0 * (1 - math.cos(a)), 0) for a in np.linspace(0, 2 * math.pi, 24, endpoint=False)]
loop = tube(turns, WIRE, 5, lambda t, a: s.RING.part(t * 6 % 1, abs(2 * a - 1)), closed=True, gloss=1.)
loop.t[:, :, 2] *= 1.5
loop.t[:, :, 5] /= 1.5
loop = loop.at(T(0, 0, EYE_Z) @ R('x', -math.degrees(FALL)))

# A small flat key: bow with a hole, shoulder, blade with its cuts. The origin is where it hangs on the ring.
bow = [(-.50 + .66 * math.cos(math.radians(d)), .66 * math.sin(math.radians(d))) for d in range(-150, 151, 30)]
blade = [(-1.18, .33), (-1.30, .22), (-1.55, .22), (-1.72, .09), (-1.86, .22), (-2.05, .22), (-2.22, .02), (-2.38, .16), (-2.60, .16), (-2.76, .04),
         (-2.92, .20), (-3.12, .20), (-3.27, .06), (-3.40, .16), (-3.62, .16), (-3.84, -.06), (-3.72, -.24), (-1.30, -.24), (-1.18, -.33)]
line = np.array(bow + blade)
hole = circle(.20, 10, -.10, 0)
key = solid(line, outward(line), -.09, .09, .025, s.STEEL, s.STEEL, lambda i, t: s.STEEL.part(.4, .8), holes=[hole], step=.6, puff=.05, gloss=.9)
key += wall(hole, outward(hole), -.09, .09, lambda i, t: s.STEEL.part(.4, .1), inward=True, gloss=.6)

# 3. Parts
G4 = [ground.at(T((i - 1.5) * P, 0, 0)) for i in range(4)]
S4 = [switch.at(T((i - 1.5) * P, 0, 0)) for i in range(4)]
C4 = [caps[n].at(T((i - 1.5) * P, 0, .62)) for i, n in enumerate(CAPS)]
I4 = [pins.at(R('y', 180) @ T((i - 1.5) * P, 0, -LOW - .30)) for i in range(4)]
T4 = [stem.at(T((i - 1.5) * P, 0, .62)) for i in range(4)]
U4 = [cup.at(T((i - 1.5) * P, 0, .62)) for i in range(4)]
for down in (0, .4):
    toy.whole(case, *I4, button.at(T(*SLIDE)), button.at(T(*PLAYER)), loop.at(T(*LUG)), key.at(T(LUG[0] - 1, LUG[1] + 1, -.7)), *G4, *S4, *[c.at(T(0, 0, -down)) for c in C4 + T4 + U4])
for n in CAPS:
    toy.whole(caps[n], cup, stem)
    toy.whole(caps[n], lid)
case = weld(case)
toy.part('CASE', case, near=C4, only=lambda c: (c[:, 2] < RIM - .01) & (c[:, 2] > LOW + .08))
toy.part('PLATE', ground, painted=True)
toy.part('SWITCH', weld(switch), near=[caps['Y'].at(T(0, 0, .62))], deep=.25)
for i, n in enumerate(CAPS):
    toy.part('CAP_' + n, caps[n], near=[case.at(T((1.5 - i) * P, 0, -.62))], only=lambda c: c[:, 2] < .85, deep=.6)
toy.part('KNOB', button)
toy.part('STEM', stem)
toy.part('CUP', cup, near=[caps['Y']])
toy.part('LID', lid)
toy.part('PINS', weld(pins), deep=.5)
toy.part('RING', weld(loop), deep=.4)
toy.part('KEY', weld(key), deep=.4)
toy.shadow('SHADE', p)
inner, outer = circle(R0 - WIRE, 24), circle(R0 + WIRE, 24)
toy.shadow('RING_SHADE', [*outer, outer[0], inner[0], *inner[::-1]], .4, 9, (.16, .05))
toy.shadow('KEY_SHADE', line, .6, 6, (.35, .10))
signs = Paint(4 * .56, .56, 57, (0, 0, 0))
for i, n in enumerate(CAPS):
    signs.lay(signs.mask(lambda d, p: sign(d, p, n, (i - 1.5) * .56, 0, .17)), (255, 255, 255))
toy.picture('SIGNS', np.dstack([np.ones((32, 128, 3)), signs.done()[:32, :128, 0] / 255]), 'la4')
# A mesh for each: what stands before it hides it. It lies in the hollow of its cap, which runs one way only: four strips.
for i, n in enumerate(CAPS):
    x, y, r = .10, -.27, .28
    on, xs = Mesh(), np.linspace(x - r, x + r, 5)
    for a, b in zip(xs, xs[1:]):
        c = [(a, y - r), (b, y - r), (b, y + r), (a, y + r)]
        on.face([(u, v, .925 - dish(u)) for u, v in c],
                [((i + .5 + (u - x) / .56) / 4, .5 - (v - y) / .56) for u, v in c], [(0, 0, 1)] * 4, gloss=1)
    toy.glass('SIGN_' + n, on)
toy.save()
