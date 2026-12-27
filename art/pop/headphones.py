# SPDX-License-Identifier: MIT
"""Folding headphones, detachable leads, the carton and the mat they sit on."""
from rubber import Mold, curve, shade, pimples, cos, sin, pi, MINT, JAM, EGG, MILK, SEA, INK, RED, STEEL


def plug(m, x, y):
    # Three black insulating rings between the four contacts.
    m.rect((x-44, y-3.5, x+3, y+3.5), 'E5B76C', 2, cast=3, bevel=2)
    m.line([(x-43, y-1), (x, y-1)], 1.4, 'FFFBE2')
    for dx in (-35, -25, -15):
        m.rect((x+dx-1, y-3.5, x+dx+1, y+3.5), INK)
    m.rect((x-4, y-8, x+27, y+8), INK, 4, bevel=3, cast=3)
    m.rect((x-1, y-8, x+24, y+8), JAM, 3, bevel=4)
    m.rect((x+23, y-5, x+37, y+5), INK, 2, bevel=2)
    for dx in range(25, 37, 3):
        m.rect((x+dx, y-4, x+dx+1.6, y+4), STEEL, .75, bevel=.8)
    pimples(m, x+6, y, 3, 5, 1.35, RED)


def waiting():
    m = Mold(172, 82)
    m.cable(curve((137, 30), (179, 23), (158, 88), (42, 58)), 6, INK)
    m.rect((16, 21, 52, 61), SEA, 9, bevel=5, cast=4)
    m.dot(34, 40, 12, MILK, bevel=2)
    m.dot(34, 40, 9, INK, bevel=4, recessed=True)
    plug(m, 106, 30)
    return m.finish(1)


def mat():
    m = Mold(416, 240, 'A2E8CE')
    for j in range(10):
        for i in range(15):
            x, y = 30*i+15*(j%2), 33+25*j
            m.dot(x, y, 5.5, 'BEF5DD', bevel=1.8, recessed=True)
    m.rect((-5, -7, 421, 24), 'DBF8E9', bevel=1.5, cast=1)
    return m


def wall():
    m = mat()
    # The open-back card is slid partway out of a sleeve, past its crease.
    m.rect((222, 38, 441, 197), '076260', 2, cast=9)
    m.rect((226, 35, 434, 191), '008B80', 2, bevel=2)
    m.rect((232, 35, 434, 187), 'FFFAE5', 1, bevel=1.4)
    for x, c in ((232, 'E1D4B5'), (234, 'FFFFF4'), (245, 'EEDFC4')):
        m.rect((x, 35, x+1, 186), c)
    for x, y, r, c in [(255, 42, 10, JAM), (277, 47, 5, SEA), (292, 39, 4, EGG),
                         (386, 39, 13, MINT), (402, 52, 6, JAM)]:
        m.dot(x, y, r, c)
    m.rect((232, 32, 416, 36), SEA)
    for i, c in enumerate([JAM, EGG, SEA]):
        m.rect((247+55*i, 177, 302+55*i, 187), c)
    for x, y in [(254, 177), (257, 183), (250, 179), (259, 182), (260, 180)]:
        m.line([(x,y),(x+4,y-1)], .8, MILK, fade=.84)
    # The flap was opened here. The lead passes through two slits in the carton.
    m.poly([(232,35), (252,35), (232,55)], 'D5B589')
    m.poly([(232,35), (250,35), (232,50)], 'FCEBCA')
    for x in (254,400):
        m.oval((x-3,136,x+3,149), '745C43', bevel=1, recessed=True)
    m.cable([(254, 142), (400, 142)], 6, INK)
    m.cable(curve((31, 169), (23, 264), (159, 221), (209, 198)) +
            curve((209, 198), (286, 155), (247, 261), (166, 245)), 6, INK)
    m.cable(curve((60, 247), (146, 192), (359, 283), (393, 221)) +
            curve((393, 221), (407, 196), (376, 209), (360, 210)), 6, INK)
    plug(m, 325, 210)
    # Spring steel bow over a soft pad, with a sliding keeper on each arm.
    arc = [(128-100*cos(a*pi/144), 135-99*sin(a*pi/144)) for a in range(145)]
    m.line(arc, 20, INK, cast=8, bevel=5)
    m.line(arc, 12, STEEL, bevel=3)
    m.line(arc[18:-18], 23, INK, bevel=5)
    m.line(arc[22:-22], 17, JAM, bevel=5)
    m.line(arc[26:-26], 10, RED, bevel=2, recessed=True)
    for x,y in arc[27:-26:4]:
        m.dot(x,y,1.7, 'FF8694', bevel=1)
    for sign in (-1, 1):
        x = 128+sign*99
        for j in range(4):
            m.line([(x-4-sign*j, 119-5*j), (x+4-sign*j, 119-5*j)], 2, INK)
        m.rect((x-13, 114, x+13, 157), INK, 7, bevel=4, cast=4)
        m.rect((x-12, 118, x+12, 153), SEA, 6, bevel=4)
        m.dot(x, 130, 7, INK, bevel=1)
        m.dot(x, 130, 4, 'DCEAD9', bevel=2)
        m.line([(x-2,129), (x+2,131)], 1, STEEL)
    return m.finish(2)


def ear(right):
    m = Mold(78, 100)
    m.mirror = right
    m.rect((13, 12, 61, 91), INK, 23, cast=6, bevel=7)
    m.rect((9, 9, 53, 85), RED, 21, bevel=7)
    m.rect((8, 8, 49, 82), JAM, 20, bevel=9)
    m.rect((15, 22, 36, 68), 'D71950', 10, bevel=3, recessed=True)
    for j in range(6):
        pimples(m, 20+j%2*2, 30+j*6, 2, 4, 1.35, '86123E')
    m.rect((30, 9, 58, 85), MILK, 14, bevel=3)
    m.rect((35, 7, 70, 87), INK, 17, bevel=9, cast=2)
    m.rect((41, 11, 68, 81), '32435A', 13, bevel=7)
    m.oval((52, 20, 69, 73), '0E2335', bevel=6, recessed=True)
    for j in range(12):
        x = 47 + (1 if right and j in (7,8) else 0) + 5*((j-5.5)/5.5)**4
        m.line([(x, 15+5.5*j), (x, 18+5.5*j)], .85, 'A4A9AD')
    for y in range(28, 65, 4):
        pimples(m, 57, y, 2, 5, 1.1, '08182A')
    if right:
        m.line([(13, 58), (14, 65), (16, 69)], 1, 'FFA5A1', fade=.63)
    return m.finish(4)


def badge():
    m = Mold(104, 104, 'F6D766')
    m.poly([(0, 0), (61, 0), (0, 79)], '65E2CA')
    m.poly([(0, 70), (104, 48), (104, 104), (0, 104)], SEA)
    m.dot(94, 85, 18, JAM)
    m.dot(14, 13, 6, MILK)
    m.rect((14, 10, 90, 91), MILK, 22, cast=3)
    m.line([(52-24*cos(i*pi/60), 51-24*sin(i*pi/60)) for i in range(61)], 6, INK, bevel=1)
    m.line([(72, 63), (72, 80), (61, 80), (61, 97), (103, 97)], 3, INK)
    for x in (29, 75):
        m.rect((x-9, 45, x+9, 71), INK, 8, cast=2)
        m.rect((x-9, 43, x+9, 67), JAM, 8, bevel=3)
        m.rect((x-5, 47, x+5, 51), 'FF9BA0', 2)
    m.dot(48, 57, 7, '007F7A')
    m.poly([(51, 59), (51, 38), (65, 43), (65, 50), (55, 46), (55, 59)], '007F7A')
    return m.finish(2)


def peel():
    m = Mold(124, 124)
    m.rect((5, 6, 118, 119), 'B6A98F', 6, cast=3)
    m.rect((5, 5, 118, 118), 'FFFEF1', 6, bevel=.8)
    return m.finish()


def crate():
    m = Mold(256, 128, '008878')
    for y, c in [(0, '21E5BB'), (64, '00AF9A')]:
        for k in range(2):
            a = y+31*k
            m.rect((-5, a, 265, a+31), c if k==0 else JAM, bevel=4)
            for x in range(5, 255, 19):
                m.rect((x, a+6, x+12, a+24), '126166' if k==0 else RED, 5, bevel=3, recessed=True)
            for x in (13, 71, 176, 234):
                m.rect((x, a, x+7, a+30), c if k==0 else JAM, 2, bevel=2)
            m.rect((-4, a, 262, a+5), c if k==0 else JAM, bevel=2)
    m.rect((-1, 52, 258, 64), '60EBC9', bevel=3)
    return m.finish(2)
