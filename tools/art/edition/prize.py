# SPDX-License-Identifier: MIT
"""Star Catcher. A glass prize crane full of stitched toys and a two-piece jaw."""
from math import sin, cos, pi
from .drawing import Sheet, alpha, blend, radial, curve, bolt

INK, RAIL, PINK, LIME, LILAC, CYAN = "3b335f", "5d4e96", "f75485", "fff273", "aca6ff", "35daec"
PAINT = ("f3ecff", "ded9ff", "fffbff", INK, "6446b2", "b82863", "43366d", "aaa2de")


def face(c, x, y, r, k):
    for d in (-1, 1):
        u = x+d*r*.37
        c.oval(u, y, r*.069, r*.101, INK)
        c.circle(u-r*.013, y-r*.039, r*.024, "ffffff")
        c.oval(x+d*r*.57, y+r*.18, r*.113, r*.067, "ff9eac")
    if k%3 == 0:
        c.oval(x, y+.13*r, .13*r, .11*r, INK)
        c.oval(x, y+.17*r, .068*r, .058*r, "ed87a4")
    elif k%3 == 1:
        for d in (-1, 1):
            c.arc(x+d*r*.086, y+.087*r, .098*r, .111*r, 0, 177, INK, max(.9, r*.049))
        c.oval(x, y+.08*r, .087*r, .063*r, INK)
    else:
        c.arc(x, y+.043*r, .133*r, .119*r, 10, 170, INK, max(1, r*.061))


def plush(c, x, y, r, k):
    coats = [("ffeada", "ffc687", "ed956a"), ("dbfbff", "92dce7", "4fa2c9"),
             ("fff9fe", "ffe0e1", "f9b9d2"), ("e5dcff", "c6a4ff", "9473cf"),
             ("fffade", "ffdf94", "eda252"), ("dffff0", "8cdec7", "56bfa8")]
    light, main, base = coats[k%len(coats)]
    rim = blend(base, INK, .26)
    def lobe(a, b, w, h, colour):
        c.oval(x+r*a, y+r*b, w*r, h*r, colour)
    for d in (-1, 1):
        if k%3 == 1:
            lobe(.622*d, -.68, .353, .351, rim)
            lobe(.622*d, -.69, .307, .302, main)
            lobe(.622*d, -.69, .188, .203, base)
        elif k%3 == 2:
            lobe(.38*d, -.98, .201, .624, rim)
            lobe(.38*d, -.98, .16, .59, light)
            lobe(.38*d, -1.01, .086, .43, "f5a7bd")
    lobe(0, .38, .8, .88, [main, base])
    lobe(0, .55, .53, .49, [light, main])
    lobe(0, -.043, 1.01, .885, rim)
    lobe(0, -.059, .968, .836, [light, main, main, base])
    lobe(-.18, -.6, .39, .113, alpha("ffffff", 89))
    if k%3 == 1:
        lobe(0, .14, .333, .26, "fff2de")
    if k%3 == 0:
        for d in (-1, 1):
            lobe(.53*d, -.6, .26, .265, light)
            lobe(.53*d, -.6, .111, .144, INK)
        lobe(0, -.81, .34, .18, light)
    face(c, x, y-.059*r, r, k)
    for d in (-1, 1):
        lobe(.77*d, .62, .237, .215, [light, main, base])
        lobe(.42*d, 1., .26, .199, [light, main, base])
    for j in range(-2, 3):
        lobe(.23*j, .619-.073*j*j, .042, .015, rim)


def soft_star(c, x, y, r, tilt=-pi/2):
    # The points have rounded seams. Use quadratic corner rounding rather
    # than straight spikes, including on the tiny detachable patch.
    def outline(radius, dy, ink):
        v = radial(x, y+dy, radius, 5, tilt, .57)
        p = []
        for i, b in enumerate(v):
            a, d = v[i-1], v[(i+1)%10]
            p.extend(curve(tuple((2*j+k)/3 for j, k in zip(b, a)), b, b,
                           tuple((2*j+k)/3 for j, k in zip(b, d)), 7))
        c.poly(p, ink)
    for s, v, col in [(1.06, .049, "8b4b5a"), (1.01, .04, "f89239"), (.982, 0, "ffc133"),
                       (.93, -.039, "ffdf40"), (.84, -.096, "ffed65")]:
        outline(s*r, v*r, col)
    for a in range(5):
        theta = a*pi*.4+tilt
        for k in range(-2, 3):
            h = theta+k*.18
            p = (.703-.047*abs(k))*r
            c.oval(x+cos(h)*p, y+sin(h)*p-.057*r, .043*r, .026*r, "ee9d40")
    c.oval(x-r*.022, y-r*.65, r*.066, r*.091, "fffacb")
    face(c, x, y-.025*r, r*.704, 5)


def candy(c, x, y, w, h, ramp, outer=INK, r=6):
    c.box(x, y, w, h, outer, r)
    c.box(x+1.23, y+1.23, w-2.46, h-2.46, ramp, r-1)
    c.box(x+2.84, y+2.24, w-5.68, h*.27, alpha("ffffff", 122), r*.54)


def bulbs(c, y, x0, n, step, radius):
    for i in range(n):
        x = x0+i*step
        c.circle(x, y+.4, radius+.88, "55357b")
        c.circle(x, y, radius, ["ffffff", ("ffed4c", "ff98d8", "86faff")[i%3]])
        c.oval(x-radius*.19, y-radius*.28, .43*radius, .3*radius, "ffffff")


def sky(c):
    c.box(0, 0, 416, 240, ["4e3d96", "8a81e7", "d59dff", "ffd5da"])
    for x in range(11, 416, 19):
        c.box(x, 22, 9, 205, alpha("f3f0ff", 24))
    for i in range(28):
        x, y = (i*74+11)%414, 44+(i*37%110)
        if i%3:
            c.sparkle(x, y, 2.44+1.42*(i%4), "d2deff")
        else:
            c.poly(radial(x, y, 7, 5, .2*i), alpha("ecbeff", 121))
    for i in range(8):
        x = 17+54*i
        # Bunting also marks the back wall when the stereo slider is high.
        c.poly([(x-24, 40), (x+24, 40), (x, 64)], ("ff679c", "55e6df", "ffe16c")[i%3])
        c.poly(radial(x, 48, 5.8, 5), "fffaf8")
    for x, y, r, n in [(12, 114, 29, 3), (53, 97, 25, 0), (99, 116, 29, 4),
                       (135, 106, 24, 2), (179, 107, 23, 1), (222, 100, 27, 3),
                       (267, 108, 24, 5), (306, 147, 25, 1), (403, 155, 34, 2)]:
        plush(c, x, y, r, n)
    for j in range(2):
        for i in range(8):
            plush(c, 9+59*i+13*j, 151+57*j+(i%3)*9, 37, (i+j+1)%6)
    c.box(0, 216, 416, 24, ["d55193", "fc93c1", "ff69a5", "9f4289"])
    bulbs(c, 228, 9, 23, 18, 4.25)
    for x in (5, 393):
        candy(c, x, 24, 18, 195, ["60cdd7", "acdbfa", "379ac7"], RAIL, 3)
        for y in range(51, 216, 16):
            c.circle(x+9, y, 4.7, "6b67b3")
            c.circle(x+9, y-.6, 3.56, ["f4ffff", "7afafb"])
    c.box(0, 22, 416, 19, "40386c")
    c.box(0, 23, 416, 12, ["9ae5ff", "708bdd", "3e4984"])
    c.box(0, 35, 416, 3, "e5f8ff")
    c.box(0, 38, 416, 1, "6cb0dd")
    bulbs(c, 28, 8, 26, 16, 2.95)


def band(c):
    c.box(0, 0, 416, 23, ["fffafc", "ffecff", "e8dcfe"])
    c.box(0, 21, 416, 1.25, "9a609e")


def jaw(side):
    c = Sheet(38, 58)
    def path(pts):
        return [(x if side < 0 else 38-x, y) for x, y in pts]
    a = curve((33, 4), (20, 6), (1, 18), (6, 36))
    b = curve((6, 36), (7, 42), (12, 50), (20, 53))
    for ink, w in [(INK, 9), ("eceaff", 6), ("9394c6", 3.5)]:
        c.line(path(a+b), ink, w)
    c.line(path([(x+.78, y) for x, y in a+b]), "ffffff", 1.34)
    c.poly(path([(8, 46), (12, 40), (25, 54), (20, 57)]), "623d7c")
    c.poly(path([(9, 45), (12, 42), (23, 53), (20, 55)]), PINK)
    for x, y in [(6, 34), (19, 11)]:
        bolt(c, x if side < 0 else 38-x, y, 3.3, INK)
    return c


def sprites():
    c = Sheet(8, 50)
    c.box(1, 0, 6, 50, INK)
    c.box(2, 0, 4, 50, "859ed7")
    c.box(3, 0, 1, 50, "f4faff")
    for i in range(0, 50, 5):
        c.line([(2, i+2), (6, i)], "655588", .8)
    yield "CABLE", c
    c = Sheet(44, 17)
    candy(c, 1, 1, 42, 14, ["f1f8ff", "aaa7de", "7063ab"], INK, 4)
    for x in (7, 37):
        bolt(c, x, 8, 3, RAIL)
    c.box(15, 4, 14, 7, PINK, 2)
    c.box(18, 6, 8, 2, "fffaa0")
    yield "CART", c
    yield "LEFT", jaw(-1)
    yield "RIGHT", jaw(1)
    c = Sheet(50, 38)
    candy(c, 15, 1, 20, 12, ["f8faff", "8d8cbb", "dcdafb"], INK, 4)
    candy(c, 2, 8, 46, 27, ["ffb3db", "fd69a2", "e13775"], INK, 12)
    c.oval(25, 21, 11, 10, ["8b406b", "ffbbca"])
    c.oval(25, 21, 9.7, 8.7, ["ffebf7", "ffffff"])
    c.poly(radial(25, 21, 7.65, 5, -1.89), "f8992b")
    for x in (9, 41):
        c.circle(x, 22, 2.5, "903b76")
        c.circle(x, 21, 1.95, "afffee")
    yield "HEAD", c
    c = Sheet(68, 68)
    soft_star(c, 34, 34, 31.5)
    yield "STAR_TOY", c
    c = Sheet(48, 158)
    c.poly([(2, 83), (47, 6), (47, 42), (2, 118)], alpha("cbfcff", 42))
    c.poly([(2, 124), (47, 48), (47, 56), (2, 132)], alpha("d8faff", 61))
    c.sparkle(32, 52, 7, "fbffff")
    c.sparkle(38, 59, 3.5, "fdf7ff")
    yield "GLASS", c


def card():
    c = Sheet(276, 124)
    # A perforated prize ticket in a separate acrylic holder.
    for k, y, h, ink, r in [(0, 4, 120, "66377d", 13), (0, 0, 121, "4c3c7c", 13),
                             (1.5, 1.5, 117, ["c8edff", "b6b3fb", "8280db"], 11),
                             (4, 4, 112, "ffffff", 9), (6, 6, 108, "fff6fc", 8)]:
        c.box(k, y, 276-2*k, h, ink, r)
    c.box(9, 10, 102, 102, RAIL, 5)
    c.box(10, 11, 100, 100, "ffa8cf", 4)
    c.box(11, 12, 98, 98, "fff5e7")
    for y in range(12, 110, 6):
        c.box(113.7, y, .9, 3, "e495b9")
    for x in range(119, 262, 7):
        c.box(x, 81, 4, 1, "bac2e7")
    for i in range(9):
        c.box(230+4*i, 6, 3, 2, ("ffd152", "ff7da4", "57dccf")[i%3])
    return c


def sleeve():
    c = Sheet(192, 192, "5840a2")
    c.box(0, 0, 192, 192, ["633a9d", "9187eb", "d6bcff"])
    for i in range(15):
        c.poly([(96, 108)]+[(96+137*cos(a), 108+137*sin(a))
                           for a in (i*pi/7.5, (i+.47)*pi/7.5)], alpha("c3e1ff", 60))
    for x, y in [(64, 45), (30, 81), (156, 140), (128, 34), (163, 67), (45, 147)]:
        c.sparkle(x, y, 9, "fffccd")
    # The fallback is the prize itself. Showing another crane inside the
    # window made two sets of jaws seem to move against one another.
    c.circle(96, 91, 74, "4e4389")
    c.circle(96, 89, 72, "fff1cf")
    c.circle(96, 89, 66, ["79dbf7", "718ce7"])
    for j in range(22):
        x, y = 96+69*cos(j*pi/11), 89+69*sin(j*pi/11)
        c.circle(x, y, 2.16, "f89991")
    soft_star(c, 96, 86, 62, -1.38)
    c.sparkle(51, 72, 9, "ffffff")
    c.sparkle(124, 43, 7, "ffffff")
    plush(c, 41, 164, 32, 2)
    plush(c, 149, 163, 30, 1)
    plush(c, 88, 184, 36, 3)
    for x in (14, 178):
        candy(c, x-9, 0, 18, 192, ["2cb2dc", "70e5ef", "9fa2ff"])
        for y in range(8, 192, 22):
            c.circle(x, y, 5, "ffffff")
            c.circle(x, y, 4, "ffeda6")
    c.box(0, 0, 192, 9, "ff83bc")
    c.box(0, 183, 192, 9, "ff83bc")
    return c.finish((96, 96))


def play(c):
    c.box(0, 74, 320, 120, ["a292ef", "746ac8", "6c5cb3", "493775"])
    for k in range(-60, 320, 23):
        c.poly([(k, 74), (k+9, 74), (k+66, 194), (k+57, 194)], alpha("f2bdff", 33))
    for y in (75, 181):
        c.box(0, y, 320, 12, "5d3a8e")
        c.box(0, y+1, 320, 10, ["8e71db", "75519c"])
        bulbs(c, y+6, 8, 20, 16, 2.97)
    for x in (13, 101, 219, 307):
        for y, r in ((99, 7.43), (168, 6.22)):
            c.poly(radial(x, y, r, 5, -1.8), "fff4a9")
    for x in (102, 218):
        candy(c, x-6, 120, 12, 28, ["67e5ff", "b6daff"], INK, 4)
        c.box(x-1.8, 124, 3.6, 19, "282953", 1.43)


def transport(c, tag, down):
    x, y, r = c.w/2, c.h/2, c.w/2-2
    if tag == "ROUND":
        c.circle(x, y, r, "6463a2")
        c.circle(x, y, r*.86, "c2b4ee" if down else ["ffffff", "f1d8ff", "cabffc"])
        c.arc(x, y, r*.69, r*.69, 200, 336, "ffffff", 1.28)
        return
    big = tag == "BIG"
    for f, col in [(1, "453265"), (.95, ["fffdff", "e2eafd", "8286c5", "ffcaff"]),
                   (.869, "ffffff"), (.821, "80538a" if big else "3f4c8a"),
                   (.752, ["b91f5e", "f94971"] if big else ["312f92", "128bcc"])]:
        c.circle(x, y+1.64, r*f, col)
    y += .027*r if down else -.087*r
    a = ["d71c56", "ee4275", "fb6d91"] if down else ["ff9bcc", "fc4b88", "e82a60", "ff5b75"]
    b = ["254998", "2f81c6", "328bd1"] if down else ["70e4ff", "379ae0", "245fc0", "2c98f1"]
    c.circle(x, y, r*.725, a if big else b)
    c.oval(x, y-.376*r, r*.522, r*.248, alpha("fffbe9", 56))
    c.arc(x, y, r*.637, r*.643, 203, 285, "fff7fb", r*.067)
    c.arc(x, y, r*.631, r*.643, 12, 88, "ffb6d1" if big else "76e2ff", r*.046)
    c.oval(x+.375*r, y-.481*r, .086*r, .058*r, "fffbfc")


def room(c):
    sky(c)
    c.box(8, 138, 400, 76, alpha("493577", 110), 9)
    for x in (44, 371):
        c.box(x-3, 41, 6, 58, INK)
        c.box(x-2, 41, 2, 58, "a6bfff")
        soft_star(c, x, 94, 22, -1.4)
