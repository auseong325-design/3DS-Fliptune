# SPDX-License-Identifier: MIT
"""Canyon Trail. Block-printed sandstone, brass, a trail map and a sewn park patch."""
from math import cos, sin, pi
from random import Random
from .drawing import Sheet, alpha, blend, curve, bolt, radial

DARK, GREEN, SPRUCE, IVORY, GOLD = "122f30", "204848", "386751", "fff1c8", "ffce6a"
SKY, RUST, ROSE, EMBER, OCHRE = "1a828e", "8b3932", "b7452d", "ee652f", "ffad4a"
# Body, bevel, field, ink, selected, accent, dark, edge.
PAINT = (GREEN, "385c50", "214746", IVORY, GOLD, "ffc46a", DARK, "a19a64")


def mesa(c, x, baseline, w, h, light, shade, mid, reverse=False):
    """Contour offsets are in strata, with the sun on the inner wall."""
    def p(i, j):
        return x+w*(100-i if reverse else i)/100, baseline-h*j/100
    def shape(points, ink):
        c.poly([p(*a) for a in points], ink)
    edge = [(0, 0), (0, 13), (10, 16), (13, 26), (17, 30), (19, 46), (24, 51),
            (27, 85), (30, 88), (31, 97), (35, 97), (36, 100), (58, 100),
            (60, 92), (64, 91), (67, 63), (71, 62), (74, 38), (80, 33),
            (83, 25), (88, 23), (91, 14), (100, 6), (100, 0)]
    shape(edge, shade)
    shape([(36, 99), (58, 99), (60, 92), (64, 91), (67, 63), (71, 62), (74, 38),
           (80, 33), (83, 25), (88, 23), (91, 14), (100, 6), (100, 0), (60, 0),
           (50, 25), (57, 24), (50, 35), (49, 56), (45, 47), (42, 64), (45, 80),
           (43, 93)], mid)
    shape([(58, 99), (60, 92), (64, 91), (67, 63), (71, 62), (74, 38),
           (80, 33), (83, 25), (88, 23), (91, 14), (100, 6), (100, 0),
           (89, 8), (84, 19), (72, 21), (78, 27), (69, 30), (66, 50), (62, 49),
           (63, 74), (60, 71)], light)
    for i, j, a, b in [(29, 88, 24, 2), (32, 96, 24, 2), (30, 65, 16, 2),
                       (26, 58, 20, 2), (41, 70, 16, 1), (23, 43, 31, 3), (10, 19, 27, 3)]:
        shape([(i, j), (i+a, j), (i+a-7, j-b), (i+5, j-b)], mid)
    shape([(50, 86), (58, 83), (56, 52), (53, 78)], shade)
    shape([(28, 40), (36, 56), (33, 27), (34, 13), (21, 10)], mid)


def sky(c, h=240):
    c.box(0, 0, 416, h, ["116f84", "3ca9ad", "b1dbbe", "ffcd78", "ffab4f", "f16d38"])
    # Small overlaps in the ink blocks make the strata read at native scale.
    c.circle(251, 72, 34, "ffdc85")
    c.circle(251, 72, 31, "ffeb9e")
    c.circle(251, 72, 28, "fff5c6")
    for x, y, w in [(86, 43, 92), (154, 51, 55), (230, 56, 44), (289, 42, 64), (36, 65, 60)]:
        c.poly([(x-w*.5, y+3), (x-w*.34, y+1), (x-w*.18, y+1), (x-w*.1, y-1.6),
                (x+w*.09, y-2), (x+w*.19, y+.7), (x+w*.42, y+.7), (x+w*.52, y+3)], "ffeac1")
        c.box(x-w*.32, y+5.2, w*.25, .8, "fff0ca")
    for j in range(4):
        c.box(195+j*18, 68+j*5, 23+j*4, .75, "ffd681")
    c.poly([(0, 70), (50, 69), (90, 86), (144, 75), (156, 76), (168, 84),
            (200, 89), (222, 79), (242, 82), (260, 90), (325, 62), (380, 77),
            (416, 70), (416, 240), (0, 240)], "d9834f")
    for x, y, w, hh in [(126, 101, 39, 37), (190, 99, 43, 22), (250, 100, 69, 43)]:
        mesa(c, x, y, w, hh, "ffd082", "b25f48", "ed9052", x > 200)
    c.box(0, 92, 416, 148, ["ffb460", "e36837", "b64029", "682e2f"])
    # A winding river, narrowing into the valley.
    for dy, col in [(3, "b34b36"), (1, "ffe29b"), (0, "5cbab0")]:
        c.poly([(191, 92+dy), (225, 95+dy), (207, 98+dy), (238, 100+dy),
                (271, 106+dy), (236, 111+dy), (212, 114+dy), (211, 121+dy),
                (299, 133+dy), (240, 166+dy), (178, 131+dy), (197, 110+dy),
                (253, 104+dy), (219, 100+dy), (198, 98+dy), (215, 95+dy)], col)
    mesa(c, 92, 110, 54, 50, "ffba54", "983737", "ec602c")
    mesa(c, 274, 117, 143, 69, "ffaf50", "873033", "df542d", True)
    for x, y, w in [(172, 96, 22), (130, 101, 34), (278, 93, 16), (159, 104, 44), (206, 87, 12)]:
        c.box(x, y, w, 1.4, "ffc678")
    for right in (False, True):
        def side(points, ink):
            c.poly([(416-i if right else i, j+(6 if right else 0)) for i, j in points], ink)
        side([(0, 36), (22, 39), (29, 55), (32, 73), (43, 75), (52, 98), (80, 103),
              (114, 137), (168, 171), (168, 239), (0, 239)], "6b2931")
        side([(0, 83), (44, 94), (81, 117), (115, 124), (150, 176), (0, 208)], "a83d2a")
        side([(0, 108), (31, 111), (44, 123), (58, 131), (71, 152), (160, 192),
              (232, 200), (240, 240), (0, 240)], "442937")
        for j in (0, 24, 32):
            side([(0, 41+j), (21, 42+j), (27, 46+j), (11, 45+j)], "d65831")
    c.box(0, 208, 416, 32, "422a32")
    # Fine, deliberately incomplete ink speckle.
    rng = Random(150)
    for i in range(340):
        x, y = rng.randrange(416), rng.randrange(26, 239)
        if y > 105 and 33 < x < 380:
            continue
        c.box(x, y, rng.randrange(1, 4)*.5, .65, alpha("ffeaaf", 55))


def cactus(c, x, y, h, color=DARK):
    s = h/70
    def arm(u, v, r, length):
        c.box(x+u*s, y-v*s, r*s, length*s, color, r*s*.5)
    arm(-4, 70, 8, 75)
    for d, start in [(-1, 52), (1, 45)]:
        arm(12*d-3.2, start, 6.4, 22)
        c.line(curve((x+12*s*d, y-(start-18)*s), (x+12*s*d, y-(start-26)*s),
                     (x+6*s*d, y-(start-26)*s), (x, y-(start-26)*s)), color, 6*s)
    c.box(x-2.8*s, y-66*s, .96*s, 48*s, "5f8260")
    for i in range(6):
        c.box(x+1.2*s, y-(61-8*i)*s, 1.5*s, 2*s, "3a604c")


def yucca(c, x, y, r):
    for j in range(13):
        a = -pi+.17+j*.238
        h = r*(.62+.37*sin(j*5)**2)
        c.poly([(x, y), (x+h*cos(a)-3.7*sin(a), y+h*sin(a)), (x+5.25*cos(a+.58), y-2)],
               (DARK, "45614c", "253e32")[j%3])
        c.line([(x+h*cos(a)-3.7*sin(a), y+h*sin(a)), (x+4*cos(a), y-7)], "a9904c", .64)


def sprites():
    c = Sheet(101, 78)
    mesa(c, 2, 76, 97, 74, "ffbb54", "8f3b35", "d9532d")
    yield "BUTTE", c
    c = Sheet(48, 22)
    # Slight dihedral, four separated primaries and a red tail.
    c.poly([(19, 10), (12, 6), (7, 6), (1, 2), (4, 7), (1, 6), (5, 10),
            (2, 9), (6, 12), (13, 11), (19, 13), (23, 16), (30, 11), (34, 8),
            (41, 7), (47, 3), (40, 5), (46, 1), (32, 4), (24, 9)], "392934")
    c.poly([(19, 11), (21, 15), (18, 20), (25, 20), (24, 13)], RUST)
    c.oval(24, 10, 3.5, 2.7, "302331")
    c.poly([(25, 8.6), (29, 9.2), (26, 10.5)], GOLD)
    c.line([(8, 7), (14, 8), (19, 11)], "a55c3b", .89)
    yield "HAWK", c
    c = Sheet(65, 116)
    cactus(c, 21, 100, 85)
    cactus(c, 43, 110, 47, "163739")
    yucca(c, 24, 108, 26)
    c.poly([(0, 78), (28, 103), (65, 111), (65, 116), (0, 116)], DARK)
    yield "SAGUARO", c
    c = Sheet(62, 100)
    c.poly([(0, 98), (27, 91), (42, 76), (62, 67), (62, 100), (0, 100)], DARK)
    yucca(c, 41, 89, 42)
    c.line([(40, 83), (41, 51), (44, 19)], "384431", 1.75)
    for j in range(5):
        c.oval(43+(-1)**j*2, 18+j*4, 2, 3, EMBER if j%2 else GOLD)
    yield "YUCCA", c


def band(c):
    c.box(0, 0, c.w, 23, DARK)
    c.box(0, 21, c.w, 1, "956633")
    c.box(0, 22, c.w, 1, GOLD)


def card():
    c = Sheet(352, 124)
    for x, y, w, h, ink, r in [(0, 3, 352, 121, "4a2824", 11), (0, 0, 352, 120, DARK, 11),
                                (2, 2, 348, 116, "f3c878", 9), (3.7, 3.7, 344.6, 112.6, GREEN, 8)]:
        c.box(x, y, w, h, ink, r)
    for x in (8, 344):
        for y in (8, 111):
            bolt(c, x, y, 2.6)
    for f, ink in [(2.6, "957d4e"), (1.55, "ffdc91"), (.8, DARK)]:
        c.box(15-f, 14-f, 96+2*f, 96+2*f, ink, 1.5)
    c.box(118, 14, .8, 94, "53745b")
    c.box(127, 83, 205, .82, "798357")
    for j in range(11):
        x = 225+j*9
        c.poly([(x, 6), (x+3, 9), (x+6, 6)], "6f8d62" if j%2 else "53735d")
    return c


def sleeve():
    # An embroidered souvenir. Two passes of narrow stitches along the edge.
    c = Sheet(192, 192, "192e2c")
    for i in range(-192, 193, 5):
        c.line([(i, 192), (i+192, 0)], "2c4543", 2.4)
    base = [(16, 50), (36, 24), (62, 25), (96, 9), (130, 25), (156, 24),
            (176, 50), (171, 108), (148, 151), (96, 184), (44, 151), (21, 108)]
    for k, color in [(1.04, "112525"), (1, GOLD), (.95, "f5d78c"), (.9, DARK), (.83, "186672")]:
        c.poly([(96+(x-96)*k, 96+(y-96)*k) for x, y in base], color)
    c.circle(100, 80, 37, "ffb03e")
    c.circle(100, 80, 33, "ffda63")
    for i in range(4):
        c.box(68+i, 82+i*6, 64-2*i, 2.5, "f98531")
    c.poly([(35, 103), (53, 73), (71, 90), (92, 65), (120, 99), (149, 74), (158, 113),
            (138, 142), (96, 168), (56, 141), (36, 110)], EMBER)
    c.poly([(37, 105), (60, 91), (71, 95), (92, 65), (89, 85), (98, 80), (117, 108),
            (152, 105), (150, 118), (133, 143), (96, 167), (58, 144)], "a83d29")
    for i in range(3):
        c.poly([(52+i*3, 119+i*5), (141-i*4, 116+i*4), (132-i*5, 121+i*5)], RUST)
    c.poly([(37, 106), (99, 131), (153, 105), (138, 141), (96, 169), (56, 140)], DARK)
    for x, y, h in [(55, 134, 66), (131, 141, 61), (145, 125, 67)]:
        c.box(x-2, y-h, 4, h, DARK)
        for j in range(4):
            c.poly([(x, y-h-2+j*10), (x+6+j*2, y-h+20+j*10), (x-6-j*2, y-h+20+j*10)], DARK)
    c.poly([(65, 141), (89, 111), (107, 111), (130, 141)], GOLD)
    c.poly([(89, 111), (111, 141), (65, 141)], IVORY)
    c.poly([(89, 114), (89, 141), (78, 141)], "773426")
    for x, y in ((46, 47), (65, 38), (135, 43)):
        c.poly(radial(x, y, 5.2, 5), IVORY)
    for (x, y), (u, v) in zip(base, base[1:]+base[:1]):
        n = max(3, round(((x-u)**2+(y-v)**2)**.5/4))
        for i in range(n):
            a, b = x+(u-x)*i/n, y+(v-y)*i/n
            c.line([(a, b), (96+(a-96)*.918, 96+(b-96)*.918)], "b77431", .96)
    return c.finish((96, 96))


def brass(c, x, y, r, col):
    c.circle(x, y, r, "143333")
    c.circle(x, y, r*.89, col)
    for i in range(4):
        a = i*pi/2
        c.poly([(x+.83*r*cos(a), y+.83*r*sin(a)), (x-.21*r*sin(a), y+.21*r*cos(a)),
                (x, y)], "fff3b1")
        c.poly([(x+.83*r*cos(a), y+.83*r*sin(a)), (x+.21*r*sin(a), y-.21*r*cos(a)),
                (x, y)], "a55631")
    c.circle(x, y, .125*r, DARK)


def map_print(c, x, y, w, h):
    c.box(x, y, w, h, "ebce8e")
    for i in range(0, int(w), 22):
        c.box(x+i, y, .65, h, "dcc187")
    for i in range(0, int(h), 22):
        c.box(x, y+i, w, .65, "dcc187")
    for u, v, r in [(23, 39, 52), (162, 100, 55), (274, 35, 56), (99, -3, 51), (226, 94, 35)]:
        for j in range(4, r, 6):
            points = []
            for a in range(0, 365, 6):
                t = a*pi/180
                s = j*(.98+.12*cos(3*t)+.068*sin(7*t+.04*j))
                points.append((x+u+1.23*s*cos(t), y+v+.78*s*sin(t)))
            c.line(points, "b78e51", .78)
    for i in range(52):
        u = x+6*i
        v = y+.49*h+23*sin(.071*u)
        c.line([(u, v), (u+3, y+.49*h+23*sin(.071*(u+3)))], "9c4628", 1.5)
    brass(c, x+103, y+21, 13, "345853")
    for u, v in [(211, 158), (218, 177), (8, 112), (305, 90)]:
        c.poly([(u-6, v+4), (u, v-6), (u+6, v+4)], "437259")
        c.poly([(u-3, v-1), (u, v-6), (u+3, v-1), (u, v-2)], IVORY)


def play(c):
    map_print(c, 0, 74, 320, 120)
    for x in (10, 310):
        bolt(c, x, 82, 3)
        bolt(c, x, 186, 3)


def transport(c, tag, down):
    x, y, r = c.w/2, c.h/2, c.w/2-2
    if tag == "ROUND":
        for f, color in [(1, DARK), (.91, "8d9d68"), (.78, "15362e" if down else "325955")]:
            c.circle(x, y, r*f, color)
        return
    c.circle(x, y+r*.036, r*1.02, "6c4e2d")
    c.circle(x, y, r, DARK)
    c.circle(x, y, r*.943, ["fff1b6", "c28938", "ffec97", "915328"])
    c.circle(x, y, r*.89, DARK)
    y += r*(.026 if down else -.042)
    c.circle(x, y, r*.82, ["1e372d", "2c5c4b"] if down else
             ["4f7e59", "295749", "18403a"] if tag == "BIG" else ["3e6860", "184746", "163c3b"])
    c.arc(x, y, r*.79, r*.79, 190, 345, "99af76", 1.25)
    c.arc(x, y, r*.79, r*.79, 27, 159, "0a3030", 1.2)
    c.dial(x, y, r*.727, 36, r*.04, "c5b269", width=1.2)
    if tag == "BIG":
        for u in (-1, 1):
            c.poly(radial(x+u*28.5, y, 3.3, 4), GOLD)


def room(c):
    sky(c)
    mesa(c, 32, 118, 97, 74, "ffbb54", "8f3b35", "d9532d")
    c.poly([(0, 146), (154, 153), (208, 171), (299, 133), (416, 124),
            (416, 240), (0, 240)], "4c3132")
    c.poly([(0, 151), (84, 165), (194, 192), (220, 190), (386, 155),
            (416, 151), (416, 240), (0, 240)], DARK)
    cactus(c, 38, 188, 99, "173633")
    cactus(c, 64, 193, 65)
    yucca(c, 373, 197, 51)
    for x in range(0, 416, 12):
        c.poly([(x, 224), (x+6, 230), (x+12, 224), (x+6, 232)], "c77f44")
