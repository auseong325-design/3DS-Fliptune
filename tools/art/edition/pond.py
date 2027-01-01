# SPDX-License-Identifier: MIT
"""Koi Pond. Fish and caudal fins below a surface of independent pads and rings."""
from math import sin, cos, pi
from random import Random
from .drawing import Sheet, curve, alpha, blend, petal

DEEP, FOG, MOSS, JADE = "123c3b", "fff6d9", "74a355", "146451"
TEA, RED, RICE = "a7763c", "ed4e2c", "fff9e7"
PAINT = ("f4f0d9", "e4e9c9", "fff8e1", "123e3b", "166852", "ac3926", "13393a", "8ea882")


def water(c, w, h):
    c.box(0, 0, w, h, ["13384a", "0c5963", "1a7975", "289181", "14534e", "143746"])
    rng = Random(621)
    for i in range(int(w*h/370)):
        x, y = rng.randrange(w), rng.randrange(h)
        r = rng.randint(2, 18)
        c.oval(x, y, r, r*.58, alpha(rng.choice(("061f29", "0b4952", "8ce2bc", "28434d")), rng.randrange(8, 31)))
    for j in range(9):
        x = j*61-88
        c.poly([(x, 0), (x+33, 0), (x+138, h), (x+47, h)], alpha("99e5c9", 15))
    # Broken reflections instead of continuous perspective lines.
    for i in range(23):
        x, y = rng.randrange(w), rng.randrange(h)
        for j in range(rng.randrange(2, 6)):
            dx = rng.randrange(16)
            c.line([(x+dx, y+4*j), (x+dx+3+j, y+4*j+.4), (x+dx+8+j, y+4*j)],
                   alpha("bffad9", rng.randrange(45, 110)), .82)
    for x, y, r in [(44, 69, 44), (268, 87, 34), (337, 171, 65), (140, 196, 31), (8, 136, 27)]:
        for i in (0, 6, 13):
            c.arc(x, y, r+i, (r+i)*.46, 185+i*7, 291+i*7, alpha("8becda", 82), .8)
            c.arc(x, y, r+i+3, (r+i+3)*.46, 12, 120, alpha("caf6d9", 74), .82)


def pad(c, x, y, r, a=0, pale=False):
    def p(theta, k, off=0):
        z = a+theta
        return x+r*k*cos(z), y+.716*r*k*sin(z)+off
    for off, col in [(3.5, alpha("072d33", 96)), (1, "32694a"), (0, "88b85c" if pale else "447b44")]:
        c.poly([(x, y+off)]+[p(i*pi/90, 1-.027*cos(i*pi/10), off) for i in range(6, 175)], col)
    c.arc(x, y, r*.96, r*.68, 183, 302, "bbe481" if pale else "91b955", max(.65, r*.042))
    for i in range(1, 14):
        theta = i*pi/7
        c.line([p(theta, .06), p(theta-.07, .52), p(theta-.11, .92)],
               "73a04c" if pale else "548c4a", max(.5, r*.033))
    c.circle(x, y, max(.64, .061*r), "e5ec91")
    if r > 16:
        c.oval(x-.45*r, y-.12*r, 2.12, 1.62, "2b694f")
        c.oval(x-.45*r, y-.15*r, 1.68, 1.32, "d2f6ba")
        c.circle(x-.47*r, y-.17*r, .64, "ffffff")


def flower(c, x, y, r):
    c.oval(x, y+3, r*.95, r*.49, alpha("113937", 108))
    for j, n in enumerate((12, 9, 6)):
        for i in range(n):
            a = i*2*pi/n+.47*j
            k = r*(1.12-.18*j)
            b = (x+k*cos(a), y+.64*k*sin(a)-j*.17*r)
            petal(c, (x, y), b, r*(.24-.026*j), ("dd5d81", "ff9aa3", "ffdbca")[j])
            b = (x+.93*k*cos(a)+.18, y+.56*k*sin(a)-j*.16*r)
            petal(c, (x, y), b, r*(.143-.018*j), ("ffb3be", "ffdfd3", "fff9e1")[j])
    c.oval(x, y-r*.09, r*.26, r*.16, "e88835")
    for i in range(10):
        c.circle(x+.188*r*cos(i*.628), y-.091*r+.115*r*sin(i*.628), .061*r, "ffec79")
    c.oval(x, y-r*.09, r*.09, r*.067, "fff7aa")


def sky(c):
    water(c, 416, 240)
    for i, (x, y, r, a) in enumerate([(24, 30, 44, 1.2), (67, 33, 18, 0),
                                     (92, 35, 12, .6), (370, 25, 31, 2.5), (403, 29, 29, 1.8),
                                     (395, 116, 40, -1.4), (395, 175, 23, 2.2),
                                     (365, 236, 30, 0), (405, 215, 37, 0),
                                     (18, 209, 28, 1.5), (8, 159, 23, .5),
                                     (45, 236, 38, -.3), (88, 230, 16, .5)]):
        pad(c, x, y, r, a, i%3 == 0)
    flower(c, 397, 150, 14)
    flower(c, 63, 235, 14)
    for x, y in ((93, 61), (164, 37), (262, 93), (312, 88), (122, 89), (303, 37)):
        petal(c, (x-3, y-2), (x+3, y+2), 2.6, "ffafb0", .12)
    for x, y, r in [(203, 45, 3.2), (181, 63, 2.5), (84, 82, 3), (285, 47, 3.5)]:
        c.sparkle(x, y, r, "e0fff2")


def fin(c, a, l, b, k):
    tip = (a[0]+l, a[1]+b)
    p = (a[0]+3, a[1]+.8*b)
    q = (a[0]+l*.72, a[1]+b*1.07)
    z = (a[0]+l+.19*l, a[1]+b*.34)
    c.poly(curve(a, p, q, tip)+curve(tip, z, (a[0]+l, a[1]), a), k)
    for i in range(1, 5):
        c.line(curve(a, (a[0]+i, a[1]+.28*b), (a[0]+l*.33, a[1]+b*.18*i), tip),
               alpha("fffcea", 128), .6)


def fish():
    c = Sheet(106, 48)
    # Long white fish, nose pointing right. The tail root is x=4, y=24.
    fin(c, (69, 16), -19, -14, "efb497")
    fin(c, (71, 32), -18, 14, "efc8ad")
    fin(c, (37, 15), -14, -7, "ffd4b6")
    fin(c, (37, 30), -11, 9, "ffe3bc")
    edge = curve((2, 21), (25, 21), (40, 7), (70, 9))+curve((70, 9), (87, 10), (97, 15), (101, 22))
    end = curve((101, 22), (103, 28), (87, 37), (69, 38))+curve((69, 38), (42, 40), (28, 27), (2, 27))
    c.poly(edge+end, "ebccb4")
    c.poly(edge+curve((101, 22), (93, 35), (70, 36), (52, 33))
           +curve((52, 33), (28, 27), (17, 25), (2, 26)), RICE)
    # Red markings follow the dorsal line. Slightly uneven boundaries.
    for layer, dx in [("d9411e", 1), ("f65d25", 0)]:
        c.poly([(23, 20+dx), (33, 16+dx), (35, 18+dx), (41, 19+dx), (40, 24+dx),
                (32, 29+dx), (29, 26+dx), (25, 25+dx)], layer)
        c.poly([(50, 13+dx), (59, 10+dx), (65, 10+dx), (64, 14+dx), (69, 18+dx),
                (65, 26+dx), (61, 24+dx), (55, 29+dx), (51, 24+dx), (44, 24+dx),
                (42, 21+dx), (49, 19+dx)], layer)
        c.oval(84, 21+dx, 8.4, 7.3, layer)
    for i, j, r in [(15, 23, 2.2), (37, 16, 1.55), (72, 26, 2.3), (61, 33, 2.6)]:
        c.circle(i, j, r, RED)
    for i, j in [(39, 27), (51, 16), (59, 17), (67, 31), (78, 13), (77, 30)]:
        for k in range(3):
            c.arc(i+k*3, j+.6*(k%2), 2.1, 2, 121, 236, alpha("cb8655", 107), .54)
    c.line(curve((7, 24), (30, 25), (42, 20), (69, 20)), alpha("ffecd1", 126), 1.45)
    c.arc(78, 23, 7, 9, 92, 249, "ebbd93", .83)
    for d in (-1, 1):
        y = 23+d*7.3
        c.circle(91, y, 2.15, "f2a64b")
        c.circle(91, y, 1.45, "233942")
        c.circle(91.5, y-.4, .51, "ffffff")
        c.line([(98, 23+d*2), (104, 23+d*5)], "fff0c7", .78)
    c.oval(98, 22.7, 1.6, 1, "f3bc93")
    return c


def tail():
    c = Sheet(52, 42)
    for d in (-1, 1):
        p = (50, 21+d*2.6)
        q = (2, 21+d*18)
        c.poly(curve(p, (27, 21+d*2), (19, 21+d*22), q)
               + curve(q, (14, 21+d*8), (18, 21), (30, 21))+[(49, 21-d)], "fff1d7")
        for j in (4, 8, 12):
            c.line(curve((45, 21+d), (26, 21+d*3), (15, 21+d*j), q), "ebbfa2", .75)
    c.poly([(22, 18), (34, 19), (34, 23), (21, 27), (27, 21)], "ffa773")
    return c


def goldfish():
    c = Sheet(82, 36)
    fin(c, (22, 12), 13, -10, "eb9441")
    fin(c, (22, 24), 17, 10, "ed7e31")
    c.poly(curve((3, 19), (3, 11), (19, 4), (31, 7))
           +curve((31, 7), (47, 10), (54, 25), (80, 6))
           +curve((80, 6), (76, 15), (68, 21), (62, 20))
           +curve((62, 20), (72, 23), (72, 27), (76, 33))
           +curve((76, 33), (61, 17), (47, 23), (31, 28))
           +curve((31, 28), (17, 31), (6, 24), (3, 19)), "f9a136")
    c.poly(curve((4, 18), (10, 3), (33, 9), (55, 18))
           +curve((55, 18), (33, 17), (14, 31), (4, 18)), "ffde66")
    for x, y in ((20, 17), (33, 14), (39, 22), (54, 18)):
        c.oval(x, y, 4, 2.8, "594435")
        c.circle(x-4, y+2, 1.5, "d76f29")
    for y in (13, 23):
        c.circle(12, y, 1.52, "302f2e")
    c.line(curve((15, 16), (34, 16), (30, 17), (54, 18)), "fff6ab", .99)
    return c


def sprites():
    yield "FISH", fish()
    yield "GOLD", goldfish()
    yield "TAIL", tail()
    c = Sheet(100, 64)
    pad(c, 47, 32, 40, 2.35, True)
    pad(c, 75, 44, 21, -.5)
    flower(c, 39, 28, 27)
    yield "PADS", c
    c = Sheet(70, 55)
    pad(c, 24, 27, 30, -.75)
    pad(c, 48, 23, 17, 1.1, True)
    flower(c, 37, 27, 15)
    yield "BUD", c
    c = Sheet(80, 40)
    for j in range(3):
        c.arc(40, 20, 38-j*5, 18-j*2.4, 127+j*48, 363+j*48, "e7ffed", 1.26-j*.24)
    yield "RING", c


def band(c):
    c.box(0, 0, c.w, 23, ["153a3a", "1a514b"])
    c.box(0, 21, c.w, 1, "bda76a")
    c.box(0, 22, c.w, 1, "102c37")


def card():
    c = Sheet(350, 124)
    # Silk binding with eight little segments of gold leaf.
    for x, y, w, h, ink, r in [(0, 4, 350, 120, alpha("052c32", 201), 16),
                                (0, 0, 350, 120, "164140", 16), (2, 2, 346, 116, "c4a86c", 14),
                                (3.42, 3.42, 343.16, 113.16, "fffbea", 13),
                                (5, 5, 340, 110, ["fffbea", "fff9e4", "f7efd4"], 12)]:
        c.box(x, y, w, h, ink, r)
    for x in (9, 224):
        c.box(x, 16, .7, 86, "d9ce9d")
    c.box(20, 80, 198, .8, "d6cdad")
    for x in (11, 226):
        for y in (11, 101):
            c.poly([(x, y), (x+3, y+3), (x, y+6), (x-3, y+3)], "d69456")
    for i in range(4):
        c.arc(224, 61, 9+i*2, 23+i*5, 280, 459, "ead4a7", .8)
    c.box(232, 10, 104, 104, JADE, 5)
    c.box(233, 11, 102, 102, "d5b472", 4)
    c.box(235, 13, 98, 98, "eeedc2")
    return c


def sleeve():
    c = Sheet(192, 192, "fff2ce")
    for x, y, r in [(3, 6, 47), (168, 182, 57), (156, 13, 28), (13, 152, 38)]:
        for j in range(8):
            c.circle(x, y, r-4*j, "dda668" if j%2 else "ffeccd")
    for r, col in [(90, "d8ae64"), (87, DEEP), (83, "fff1c8"), (80, ["124b51", "197b74", "0e4b52"])]:
        c.circle(96, 96, r, col)
    for i in range(9):
        c.arc(96, 96, 73-5*i, 73-5*i, 97+31*i, 244+31*i, "529c86", 1.75)
    pad(c, 66, 70, 34, .23)
    pad(c, 114, 65, 32, 1.2, True)
    flower(c, 96, 54, 28)
    # A white carp folded around the medallion. Keep its silhouette clear at 32px.
    c.poly(curve((47, 75), (11, 132), (81, 185), (132, 133))
           +curve((132, 133), (162, 103), (126, 76), (116, 109))
           +curve((116, 109), (99, 148), (37, 131), (47, 75)), RICE)
    c.poly(curve((44, 93), (41, 65), (44, 66), (61, 40))
           +curve((61, 40), (69, 68), (47, 81), (44, 93)), RICE)
    c.poly([(46, 89), (43, 57), (32, 68), (31, 79)], "f2d39f")
    petal(c, (122, 125), (111, 84), 14, RICE, -.26)
    petal(c, (131, 122), (142, 149), 9, RICE, -.42)
    c.oval(129, 114, 9, 10, RED)
    for x, y, u, v in [(97, 140, 16, 12), (76, 134, 14, 7), (52, 115, 9, 7), (48, 103, 5, 3)]:
        c.oval(x, y, u, v, "ec612e")
    for x in (121, 139):
        c.circle(x, 106, 2.5, DEEP)
    for x, y in [(146, 82), (77, 106), (90, 93)]:
        c.sparkle(x, y, 6, "fff3b8")
    return c.finish((96, 96))


def play(c):
    water(c, 320, 240)
    for x, y, r, a in [(8, 99, 23, 1.7), (90, 172, 24, .6), (128, 192, 17, -.94),
                       (207, 94, 18, 2.6), (229, 78, 23, 2.45), (303, 183, 29, .4)]:
        pad(c, x, y, r, a, x%2 == 1)
    flower(c, 96, 168, 17)
    flower(c, 216, 89, 17)
    for x, y in [(117, 93), (207, 172), (21, 91), (299, 94)]:
        petal(c, (x-5, y+1), (x+6, y-3), 3.4, "ffbabe", .25)


def transport(c, tag, down):
    x, y, r = c.w/2, c.h/2, c.w/2-2
    if tag == "ROUND":
        c.circle(x, y, r, TEA)
        c.circle(x, y, r*.91, ["fffcee", "d8e4be"] if not down else "c4d7aa")
        return
    c.oval(x, y+.071*r, r, r*.979, alpha("071f20", 165))
    c.circle(x, y, r, "1c4b47")
    c.circle(x, y, r*.96, ["fff4b4", "c59847", "f6ca78"])
    c.circle(x, y, r*.916, ["d7f2c4", "87bb9c", "296d62"])
    c.circle(x, y, r*.815, "124840")
    y += .061*r if down else -.046*r
    c.circle(x, y, r*.78, ["15493d", "0e7061", "29927a"] if down else
             ["51c6a6", "169680", "086450", "12775b"] if tag == "BIG" else
             ["5cbda4", "238976", "1d6050", "216e61"])
    c.oval(x, y-.403*r, r*.526, r*.274, alpha("cbffe3", 41))
    c.arc(x, y, r*.72, r*.715, 210, 304, "baf5cd", .045*r)
    c.arc(x, y, r*.69, r*.68, 43, 157, "4ac394", .03*r)
    if tag == "BIG":
        for d in (-1, 1):
            for j in range(5):
                a = -.84+j*.42
                u = cos(a)*r*d
                v = sin(a)*r
                petal(c, (x+u*.83, y+v*.83), (x+u*.97, y+v*.97), .041*r, "efe496")


def room(c):
    sky(c)
    pad(c, 44, 162, 28, .3, True)
    pad(c, 357, 144, 28, 2.4)
    flower(c, 34, 154, 20)
    flower(c, 368, 140, 14)
