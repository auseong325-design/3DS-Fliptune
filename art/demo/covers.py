# SPDX-License-Identifier: MIT
"""24 made-up covers, 128x128, for pictures and tests on the PC. Everything is drawn here; no real names, no real covers.

`COVERS`: name of the constant, album the cover was drawn for, painter. The number in the list is the number of the texture."""
import math
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

N, K = 128, 6                                               # size, and how much larger everything is drawn
FONTS = Path(__file__).resolve().parents[4] / 'fonts'
if not FONTS.exists():
    FONTS = Path(__file__).resolve().parents[3] / 'fonts'


def hexa(c):
    return tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))


class Card:
    """A square of 128 units, y down."""
    def __init__(self, ground):
        self.im = Image.new('RGB', (N * K, N * K), hexa(ground))
        self.d = ImageDraw.Draw(self.im)
        self.late = []

    def box(self, x0, y0, x1, y1, c, r=0):
        self.d.rounded_rectangle([v * K for v in (x0, y0)] + [v * K - 1 for v in (x1, y1)], r * K, fill=hexa(c))

    def disc(self, x, y, r, c, ry=None):
        ry = ry or r
        self.d.ellipse([v * K for v in (x - r, y - ry, x + r, y + ry)], fill=hexa(c))

    def poly(self, c, *p):
        self.d.polygon([(x * K, y * K) for x, y in p], fill=hexa(c))

    def line(self, c, w, *p):
        self.d.line([(x * K, y * K) for x, y in p], fill=hexa(c), width=round(w * K), joint='curve')
        for x, y in (p[0], p[-1]):
            self.disc(x, y, w / 2, c)

    def arc(self, x, y, r, a, b, c, w):
        self.d.arc([v * K for v in (x - r, y - r, x + r, y + r)], a, b, fill=hexa(c), width=round(w * K))

    def pie(self, x, y, r, a, b, c):
        self.d.pieslice([v * K for v in (x - r, y - r, x + r, y + r)], a, b, fill=hexa(c))

    def hill(self, c, height, swing, wave, phase):
        """Ground below a soft line"""
        top = [(x, height + swing * math.sin(x / wave + phase)) for x in range(-1, N + 2)]
        self.poly(c, *top, (N + 1, N + 1), (-1, N + 1))

    def text(self, x, y, s, c, size=1, font='Galmuri14', at='l'):
        """Point letters fall on whole points of the finished picture"""
        self.late.append((x, y, s, hexa(c), size, font, at))

    def pen(self, x, y, s, c, size, at='l'):
        f = ImageFont.truetype(str(FONTS / 'NanumPen.ttf'), size * K)
        w = self.d.textlength(s, font=f) / K
        self.d.text(((x - w * {'l': 0, 'm': .5, 'r': 1}[at]) * K, y * K), s, font=f, fill=hexa(c))

    def done(self, seed):
        im = self.im.resize((N, N), Image.LANCZOS)
        d = ImageDraw.Draw(im)
        d.fontmode = '1'
        for x, y, s, c, size, font, at in self.late:
            f = ImageFont.truetype(str(FONTS / f'{font}.ttf'), {'Galmuri14': 15, 'Galmuri11': 12, 'Galmuri11-Bold': 12, 'Galmuri9': 10}[font] * size)
            w = d.textlength(s, font=f)
            d.text((round(x - w * {'l': 0, 'm': .5, 'r': 1}[at]), y), s, font=f, fill=c)
        # ink on card: a little uneven, corners and edges rubbed lighter
        g = np.random.default_rng(seed)
        fine = g.normal(0, 1, (N, N, 1))
        soft = np.asarray(Image.fromarray(g.integers(0, 255, (18, 18), dtype=np.uint8)).resize((N, N), Image.BICUBIC), float)[..., None] / 255 - .5
        a = np.asarray(im).astype(float) * (1 + .012 * fine + .035 * soft)
        y, x = np.mgrid[0:N, 0:N]
        e = np.minimum(np.minimum(x, N - 1 - x), np.minimum(y, N - 1 - y))
        far = np.hypot(np.minimum(x, N - 1 - x), np.minimum(y, N - 1 - y))
        rub = np.where(e == 0, .20, np.where(e == 1, .07, 0)) + np.clip(1 - far / 7, 0, 1) * .28
        a += (np.array((246, 238, 222)) - a) * rub[..., None]
        return Image.fromarray(np.clip(a + .5, 0, 255).astype(np.uint8))


def bus():
    c = Card('F1DDB0')
    c.disc(100, 26, 13, 'FFF6DC')
    c.hill('9DB08A', 84, 3, 22, 1.2)
    c.box(0, 95, 128, 128, '6F8D6C')
    c.box(0, 103, 128, 105, 'E9DDB6')
    c.box(20, 43, 108, 96, 'C9483A', 9)
    c.box(20, 78, 108, 84, 'F8E9CF')
    c.box(24, 84, 104, 92, 'AE3A30')
    for i in range(3):
        c.box(28 + i * 26, 51, 48 + i * 26, 71, 'A9D3E0', 4)
        c.poly('C6E4EA', (31 + i * 26, 71), (39 + i * 26, 51), (45 + i * 26, 51), (37 + i * 26, 71))
    c.box(103, 84, 109, 89, 'FFE59A', 1)
    for x in (42, 86):
        c.disc(x, 96, 11, '2C2A32')
        c.disc(x, 96, 4.6, 'E3E0D6')
    return c


def sea():
    c = Card('EFE2C6')
    c.disc(97, 34, 15, 'E2603F')
    for j in range(7):
        y = 58 + j * 11
        for i in range(-1, 9):
            x = i * 18 + (9 if j % 2 else 0)
            c.pie(x, y + 9, 10, 180, 360, ('2B6E96', '23587F', '2F86A3')[j % 3])
            c.pie(x, y + 9, 6, 180, 360, 'EFE2C6')
            c.pie(x, y + 9, 3, 180, 360, ('2B6E96', '23587F', '2F86A3')[j % 3])
    c.text(9, 9, '파도', '26324A')
    return c


def room():
    c = Card('7C9A86')
    c.box(0, 101, 128, 128, '52695E')
    c.box(0, 99, 128, 102, '93AF9A')
    c.box(34, 22, 98, 88, '4B3A32')
    c.box(38, 26, 94, 84, 'F6DE98')
    c.poly('FBEBBB', (38, 84), (38, 60), (72, 26), (94, 26), (94, 34), (50, 84))
    c.box(64, 26, 68, 84, '4B3A32')
    c.box(38, 53, 94, 57, '4B3A32')
    c.box(30, 88, 102, 93, '5E493D')
    c.poly('C4643F', (76, 88), (74, 77), (87, 77), (85, 88))
    for a in (-.5, 0, .5):
        c.line('3E6B4B', 2.4, (80.5, 78), (80.5 + 10 * a, 66 + 6 * abs(a)))
    c.poly('9FB592', (30, 128), (52, 102), (86, 102), (104, 128))
    c.text(9, 9, '방', 'F3EED8')
    return c


def walk():
    c = Card('9FCDD6')
    c.disc(30, 30, 9, 'FFF4D2')
    for x, y, r in ((86, 26, 8), (96, 23, 10), (106, 27, 7)):
        c.disc(x, y, r, 'EEF6F2')
    c.box(74, 29, 116, 40, '9FCDD6')
    c.hill('83B08A', 76, 9, 26, 2.2)
    c.hill('5D9470', 92, 7, 20, .3)
    c.poly('F1E3BB', (60, 128), (92, 128), (72, 106), (84, 96), (77, 88), (74, 88), (77, 96), (61, 106))
    for x, y, s in ((24, 84, 1.), (36, 88, .8), (108, 84, 1.1)):
        c.box(x - 1.4 * s, y, x + 1.4 * s, y + 13 * s, '5B4636')
        c.poly('2F6650', (x - 9 * s, y + 5 * s), (x, y - 21 * s), (x + 9 * s, y + 5 * s))
    c.text(9, 107, '산책', 'F6F3DE')
    return c


def night():
    c = Card('1B2145')
    r = random.Random(4)
    for _ in range(20):
        c.disc(r.uniform(4, 124), r.uniform(28, 60), r.choice((.6, .8, 1.1)), 'E9E3C8')
    c.disc(76, 40, 19, 'F6EBC2')
    c.disc(84, 34, 17.5, '1B2145')
    c.box(0, 68, 128, 128, '24507A')
    c.box(0, 68, 128, 70, '3C6F97')
    for y, w in ((75, 17), (80, 12), (86, 21), (93, 14), (101, 24), (109, 16), (118, 28)):
        c.box(70 - w / 2, y, 70 + w / 2, y + 1.8, 'E9DFB4', .9)
    for x, y in ((14, 80), (106, 84), (22, 118), (110, 112), (96, 122)):
        c.line('3C6F97', 1.4, (x - 6, y), (x, y - 1.6), (x + 6, y))
    c.line('E8B893', 6, (47, 95), (61, 84), (70, 92))
    c.box(18, 92, 46, 102, 'E8B893', 5)
    c.disc(47, 97, 7, 'E8B893')
    c.pie(47, 97, 7.6, 130, 330, 'C94A3B')
    for x, y in ((13, 95), (8, 99), (15, 101)):
        c.disc(x, y, 2.4, 'CFE2E6')
    c.text(9, 9, 'NIGHT SWIM', 'F6EBC2', font='Galmuri11')
    return c


def bars():
    c = Card('F1E9D8')
    for i, (h, col, top) in enumerate(((62, 'CB473A', 'DE6B5B'), (96, '3F8A80', '5FA59A'), (78, 'E8963F', 'F3B267'))):
        x = 12 + i * 36
        c.box(x, 119 - h, x + 32, 119, col)
        c.box(x, 119 - h, x + 7, 119, top)
        c.disc(x + 19.5, 131 - h, 5, 'F1E9D8')
    c.text(9, 9, '셋', '33303A')
    return c


def disc():
    c = Card('C2473B')
    c.disc(64, 64, 52, '222127')
    for r in range(28, 52, 4):
        c.arc(64, 64, r, 0, 360, '35333B', .7)
    for a in (205, 25):
        c.pie(64, 64, 51, a, a + 26, '3C3A44')
    c.disc(64, 64, 22, 'EFD9A9')
    c.arc(64, 64, 17, 0, 360, 'C2473B', 1)
    c.disc(64, 64, 3.4, 'C2473B')
    return c


def rain():
    c = Card('6E8AA2')
    r = random.Random(12)
    for i in range(46):
        x, y = r.uniform(-4, 132), r.uniform(-8, 124)
        c.line('A9C0CF' if i % 3 else 'CFDDE4', 1.2, (x, y), (x - 4.6, y + 14))
    c.box(0, 113, 128, 128, '4D6478')
    for x, w in ((30, 16), (92, 22)):
        c.disc(x, 120, w, '7F9BB0', 2.4)
    c.pie(64, 74, 38, 180, 360, 'E5AE38')
    for k, col in ((1, 'E5AE38'), (0, 'CB8F27')):
        for i in range(4):
            if (i + k) % 2:
                c.pie(64, 74, 38, 180 + i * 45, 225 + i * 45, col)
    for i in range(4):
        c.pie(35.5 + i * 19, 74, 9.5, 180, 360, '6E8AA2')
    c.box(63, 32, 65.4, 40, '3A3038')
    c.line('3A3038', 2.6, (64, 66), (64, 106))
    c.arc(58, 106, 6, 0, 180, '3A3038', 2.6)
    c.text(9, 9, '비', 'F4F1E4')
    return c


def picnic():
    c = Card('F7EEDF')
    for i in range(8):
        for j in range(8):
            if (i + j) % 2:
                c.box(i * 16, j * 16, i * 16 + 16, j * 16 + 16, 'CB4A48')
            elif i % 2:
                c.box(i * 16, j * 16, i * 16 + 16, j * 16 + 16, 'EBC3B4')
    c.box(28, 45, 100, 83, 'F7EEDF')
    c.box(31, 48, 97, 80, 'CB4A48')
    c.box(32, 49, 96, 79, 'F7EEDF')
    c.text(64, 57, '소풍', '3A2F33', at='m')
    return c


def snow():
    c = Card('A9C3D2')
    c.hill('D9E6EA', 78, 8, 24, 3.6)
    c.hill('F3F6F3', 96, 5, 17, .4)
    c.box(74, 70, 98, 92, 'B9503F')
    c.poly('F7F9F6', (69, 73), (86, 55), (103, 73))
    c.box(92, 56, 96, 66, '8D3D33')
    c.box(82, 78, 90, 87, 'F6D27A')
    for x, y, s in ((26, 92, 1.1), (44, 98, .8)):
        c.box(x - 1.5, y, x + 1.5, y + 9 * s, '5B4A40')
        for k in range(3):
            c.poly('3F6C68', *((x + a * s, y + (b - k * 8) * s) for a, b in ((-11 + k * 2.4, 3), (0, -12), (11 - k * 2.4, 3))))
            c.poly('F3F6F3', *((x + a * s, y + (b - k * 8) * s) for a, b in ((-4.4, -5.6), (0, -12), (4.4, -5.6), (0, -3.6))))
    r = random.Random(8)
    for _ in range(46):
        c.disc(r.uniform(2, 126), r.uniform(2, 110), r.choice((.8, 1.1, 1.6)), 'FBFCFA')
    c.text(119, 9, '겨울', '33475C', at='r')
    return c


def tent():
    c = Card('1F3F55')
    r = random.Random(21)
    for _ in range(34):
        c.disc(r.uniform(3, 125), r.uniform(28, 92), r.choice((.6, .8, 1.2)), 'DDE4D6')
    for x, y, n in ((104, 20, 30), (66, 33, 20), (28, 50, 15)):
        for i in range(12):
            c.disc(x - n * i / 12, y + n * .55 * i / 12, 1.9 * (1 - i / 13), 'F6E7B0')
    c.hill('17303F', 98, 5, 19, 2)
    c.poly('EFCF96', (22, 118), (63, 60), (68, 118))
    c.poly('CF6D42', (63, 60), (110, 118), (67, 118))
    c.poly('A84F34', (63, 60), (67, 118), (86, 118))
    c.poly('FBE7A6', (48, 118), (61.6, 78), (62, 118))
    c.line('F4E6C8', 1.2, (63, 60), (63, 54))
    c.box(0, 118, 128, 128, '10242F')
    c.text(9, 9, '별똥별', 'F1E7C6', font='Galmuri11')
    return c


def road():
    c = Card('E5935A')
    c.disc(64, 60, 24, 'F9D789')
    for i in range(4):
        c.box(36, 52 + i * 5, 92, 53 + i * 6.2, 'E5935A')
    c.hill('8E5A62', 58, 6, 11, 1)
    c.box(0, 66, 128, 128, '5A4654')
    c.poly('332E3A', (59, 66), (69, 66), (116, 128), (12, 128))
    for y0, y1 in ((69, 73), (78, 85), (92, 103), (112, 128)):
        a, b = (y0 - 60) / 26, (y1 - 60) / 26
        c.poly('F3DFA8', (64 - a, y0), (64 + a, y0), (64 + b, y1), (64 - b, y1))
    for x, h in ((108, 26), (94, 13), (87, 7)):
        c.box(x, 72 - h, x + max(1, h / 14), 70 + h * .3, '332E3A')
        c.box(x - h * .28, 74 - h, x + h * .36, 74 - h + max(.8, h / 16), '332E3A')
    c.text(9, 9, '길', '3C2C38')
    return c


def spring():
    c = Card('4B3563')
    c.disc(66, 56, 29, 'F6D3C2')
    c.disc(58, 50, 5, 'F0C3B4')
    c.disc(74, 66, 7, 'F0C3B4')
    c.line('2F2340', 4, (-2, 104), (30, 88), (64, 84), (104, 62), (130, 58))
    c.line('2F2340', 2.2, (40, 87), (52, 70), (58, 52))
    c.line('2F2340', 2, (84, 73), (92, 90), (106, 98))
    r = random.Random(5)
    for x, y in ((8, 98), (22, 91), (34, 84), (52, 70), (58, 54), (50, 84), (68, 82), (84, 74), (92, 88), (104, 98), (100, 64), (118, 58), (74, 78), (46, 76)):
        for q in range(5):
            a = q * math.tau / 5 + r.random()
            c.disc(x + 3.2 * math.cos(a), y + 3.2 * math.sin(a), 2.5, 'F2A9B8')
        c.disc(x, y, 1.3, 'FBE6C0')
    for _ in range(9):
        c.disc(r.uniform(6, 122), r.uniform(104, 124), 1.8, 'F2A9B8', 1.1)
    c.text(9, 9, '봄밤', 'F8E4D8')
    return c


def tangerine():
    c = Card('2E7F78')
    c.disc(64, 74, 42, 'E77E2A')
    c.disc(64, 74, 37.5, 'F9E3BA')
    for i in range(10):
        a = i * math.tau / 10 + .12
        p = [(64 + r * math.cos(a + b), 74 + r * math.sin(a + b)) for r, b in ((7, 0), (32, -.20), (35, 0), (32, .20))]
        c.poly('F19A35', *p)
        c.line('F19A35', 3, p[0], p[1], p[2], p[3], p[0])
        c.line('FBC46C', 1.4, (64 + 18 * math.cos(a), 74 + 18 * math.sin(a)), (64 + 29 * math.cos(a), 74 + 29 * math.sin(a)))
    c.poly('9CC48D', (88, 33), (114, 14), (110, 35))
    c.poly('78A873', (88, 33), (114, 14), (100, 22))
    c.pen(10, 5, '토요일', 'F7EBCB', 26)
    return c


def laundry():
    c = Card('D8D3C4')
    for i in range(9):
        for j in range(9):
            c.box(i * 15 - 3, j * 15 - 3, i * 15 + 11, j * 15 + 11, 'E4E0D3')
    c.box(17, 16, 111, 122, '8FB0B8', 5)
    c.box(17, 16, 111, 36, 'EFF1EA', 5)
    c.box(17, 30, 111, 36, 'EFF1EA')
    for x in (28, 40):
        c.disc(x, 26, 4, 'CB5A43' if x == 28 else 'A9ADA6')
    c.box(66, 22, 103, 30, '3E5A62', 1)
    c.disc(64, 79, 35, 'EFF1EA')
    c.disc(64, 79, 28, '2F4850')
    c.pie(64, 79, 25, 10, 200, '6FA6B4')
    for x, y, r, col in ((52, 82, 9, 'E3B24A'), (68, 90, 11, 'CB5A43'), (78, 79, 8, 'F3EBDA'), (60, 95, 7, '58779A')):
        c.disc(x, y, r, col)
    c.arc(64, 79, 21, 200, 260, 'DDEBEC', 2.6)
    c.text(84, 21, '0:28', 'F3D27A', font='Galmuri9', at='m')
    return c


def plane():
    c = Card('E9E4D6')
    for i in range(1, 8):
        c.box(0, i * 16 - .3, 128, i * 16 + .3, 'BFD0D8')
    c.box(18, 0, 18.7, 128, 'E0A79C')
    pts = [(10 + t * 74, 104 - 46 * math.sin(t * 1.5) - 14 * math.sin(t * 6.3) * (1 - t)) for t in (i / 26 for i in range(27))]
    for i in range(0, 26, 2):
        c.line('5E7C98', 1.5, pts[i], pts[i + 1])
    c.poly('C9483A', (64, 58), (118, 24), (90, 72))
    c.poly('8E2F2A', (77, 63), (118, 24), (80, 80))
    c.poly('E56A4F', (64, 58), (118, 24), (77, 63))
    c.poly('B33F34', (80, 80), (118, 24), (90, 72))
    c.pen(27, 6, '여름방학', '3A4A5E', 21)
    c.pen(27, 22, '숙제', '3A4A5E', 21)
    return c


def cat():
    c = Card('DDA63A')
    q = lambda x, y: (100 + x * .82 + y * .57, 36 - x * .57 + y * .82)
    for x, y, s in ((-3, 23, 3.4), (3, 28, 2.6), (-1, 34, 1.8)):
        c.disc(*q(x, y), s, 'F6DE9B')
    c.poly('C94A3B', q(-9, 17), q(-4, 6), q(-4, 17))
    c.poly('C94A3B', q(9, 17), q(4, 6), q(4, 17))
    c.poly('F6EDD6', q(-5, 16), q(-6, 2), q(-4, -8), q(0, -16), q(4, -8), q(6, 2), q(5, 16))
    c.poly('C94A3B', q(-4, -8), q(0, -16), q(4, -8))
    c.disc(*q(0, 0), 2.7, '4B7F94')
    c.box(0, 100, 128, 128, '8C3F33')
    for i in range(8):
        c.box(i * 18 + 2, 103, i * 18 + 18, 112, 'A24E3D', 1)
        c.box(i * 18 - 7, 115, i * 18 + 9, 124, 'A24E3D', 1)
    c.disc(56, 82, 23, '26232B', 25)
    c.box(33, 82, 79, 101, '26232B')
    c.disc(56, 50, 15, '26232B', 13.5)
    c.poly('26232B', (42, 47), (43, 28), (55, 39))
    c.poly('26232B', (57, 39), (69, 28), (70, 47))
    pts = [(74 + 26 * math.sin(t * 1.9), 98 - 34 * t + 6 * math.sin(t * 5)) for t in (i / 20 for i in range(21))]
    c.line('26232B', 7, *pts)
    c.text(9, 9, '로켓', '4A2A22')
    return c


def wires():
    c = Card('D98A7E')
    c.box(0, 0, 128, 46, 'C8788A')
    c.box(0, 46, 128, 74, 'D98A7E')
    c.box(0, 74, 128, 96, 'EBB187')
    c.disc(30, 90, 13, 'FBE3AE')
    c.box(0, 96, 128, 128, '3F3348')
    c.box(93, 28, 98, 128, '3F3348')
    for y, w in ((36, 24), (48, 18)):
        c.box(95.5 - w, y, 95.5 + w, y + 3, '3F3348')
    for x0, y0, sag in ((74, 36, 16), (84, 36, 13), (80, 48, 13), (110, 36, 0), (118, 36, 0)):
        end = (-2, y0 + 4) if sag else (130, y0 + 6)
        c.line('3F3348', 1, *((x0 + (end[0] - x0) * t, y0 + (end[1] - y0) * t + sag * 4 * t * (1 - t)) for t in (i / 24 for i in range(25))))
    for x, y in ((22, 52.5), (30, 54.6), (47, 55.8)):
        c.disc(x, y - 3, 3.2, '3F3348', 2.5)
        c.poly('3F3348', (x - 7, y - 1), (x - 2, y - 5), (x, y - 1))
        c.disc(x + 2.6, y - 5.4, 1.7, '3F3348')
    c.pen(9, 6, 'the long way home', 'F6E3D0', 16)
    return c


def radio():
    c = Card('F0D3BE')
    c.line('8D8F92', 1.8, (92, 44), (114, 13))
    c.disc(114, 13, 2.2, '8D8F92')
    c.box(12, 42, 116, 104, '2F6A8C', 7)
    c.box(12, 42, 116, 50, '3F7FA3', 4)
    c.box(22, 104, 34, 108, '23465C')
    c.box(94, 104, 106, 108, '23465C')
    c.disc(42, 77, 21, 'EADFC8')
    for i in range(-3, 4):
        for j in range(-3, 4):
            if i * i + j * j < 12:
                c.disc(42 + i * 5, 77 + j * 5, 1.5, '5A5148')
    c.box(70, 57, 108, 70, 'F6E7B4', 1.5)
    for i in range(8):
        c.box(74 + i * 4.2, 60, 74.8 + i * 4.2, 63 + 2 * (i % 2), '5A5148')
    c.box(90, 58, 91.6, 69, 'CB473A')
    for x in (78, 99):
        c.disc(x, 86, 7.6, 'EADFC8')
        c.line('2F4454', 1.6, (x, 86), (x + 4 * (1 if x > 90 else -1), 81))
    c.text(12, 12, 'WEEKEND', '6A4038', font='Galmuri11-Bold')
    c.text(12, 25, 'WEATHER', '6A4038', font='Galmuri11-Bold')
    return c


def lighthouse():
    c = Card('24425E')
    c.poly('3C5F78', (74, 38), (-10, 4), (-10, 46))
    c.poly('5D8193', (74, 38), (-10, 16), (-10, 36))
    c.poly('3C5F78', (74, 38), (138, 26), (138, 56))
    r = random.Random(9)
    for _ in range(14):
        c.disc(r.uniform(4, 124), r.uniform(4, 60), .8, 'D8E2DC')
    c.poly('EFE6D2', (66, 48), (82, 48), (87, 104), (61, 104))
    for a, b in ((58, 68), (80, 91)):
        q = lambda y: 8 + (y - 48) * 5 / 56
        c.poly('C24B3C', (74 - q(a), a), (74 + q(a), a), (74 + q(b), b), (74 - q(b), b))
    c.box(63, 44, 85, 48, '2A2F3A')
    c.box(68, 32, 80, 44, 'FBE39A')
    c.poly('C24B3C', (65, 32), (74, 22), (83, 32))
    c.poly('17293D', (44, 104), (58, 97), (94, 99), (112, 108), (128, 110), (128, 128), (30, 128))
    for j in range(3):
        for i in range(-1, 9):
            c.arc(i * 16 + j * 7, 118 + j * 6, 8, 200, 340, '4C7489', 1.3)
    c.text(9, 9, '두 번째 정거장', 'EFE6D2', font='Galmuri11')
    return c


def bike():
    c = Card('F4E3C4')
    c.poly('E7A24A', (0, 128), (0, 74), (128, 112), (128, 128))
    c.poly('C97F35', (0, 128), (0, 92), (128, 122), (128, 128))
    for i in range(5):
        c.line('EBCB9C', 2, (6 + i * 9, 18 + i * 9), (34 + i * 9, 26 + i * 9))
    q = lambda x, y: (66 + x * .958 - y * .287, 66 + x * .287 + y * .958)
    for x in (-23, 23):
        a, b = q(x, 12)
        c.disc(a, b, 15.4, '2E3440')
        c.disc(a, b, 12.6, 'F4E3C4')
        for k in range(6):
            t = k * math.pi / 6
            c.line('8C8478', .6, (a - 12 * math.cos(t), b - 12 * math.sin(t)), (a + 12 * math.cos(t), b + 12 * math.sin(t)))
        c.disc(a, b, 2, '2E3440')
    red = 'C8402F'
    c.line(red, 3.2, q(-23, 12), q(-8, -12), q(14, -12), q(-3, 12), q(-23, 12))
    c.line(red, 3.2, q(-3, 12), q(-10, -17))
    c.line('2E3440', 2.6, q(23, 12), q(13, -20), q(20, -23))
    c.line('2E3440', 4, q(-15, -18), q(-5, -18))
    c.disc(*q(-3, 12), 4, '2E3440')
    c.text(119, 9, '자전거', '5A3C28', font='Galmuri11-Bold', at='r')
    return c


def camera():
    c = Card('D9C7A8')
    for i in range(9):
        c.box(i * 16 - 4, 0, i * 16 + 4, 128, 'E3D4B8')
    for a in range(12):
        t = a * math.tau / 12
        c.line('F6EDD6', 2.6, (92 + 17 * math.cos(t), 34 + 17 * math.sin(t)), (92 + 25 * math.cos(t), 34 + 25 * math.sin(t)))
    c.disc(92, 34, 13, 'FBF4DE')
    c.box(80, 30, 104, 48, '51433C', 2)
    c.box(83, 33, 101, 45, 'F6E7B4', 1)
    c.box(20, 46, 44, 54, '51433C', 2)
    c.box(14, 50, 114, 106, '7A4A3A', 6)
    c.box(14, 58, 114, 96, '51433C')
    c.box(14, 58, 114, 60, 'B9B1A2')
    c.box(14, 94, 114, 96, 'B9B1A2')
    c.disc(58, 78, 25, 'CFC8B8')
    c.disc(58, 78, 21, '2B2A30')
    c.disc(58, 78, 13, '3C5E70')
    c.disc(58, 78, 6.5, '1E2A34')
    c.disc(52, 71, 3.6, 'C9DDE0')
    c.box(92, 66, 107, 74, 'F1E3C2', 1)
    c.disc(33, 46, 0.1, '51433C')
    c.text(9, 9, '사진관', '51433C')
    return c


def whale():
    c = Card('3B7A92')
    c.box(0, 0, 128, 52, 'BFD9D6')
    c.disc(100, 26, 10, 'F4E9C4')
    for x in range(-1, 7):
        c.pie(x * 22 + 8, 58, 12, 180, 360, '3B7A92')
    body = [(18, 78), (22, 60), (40, 48), (64, 48), (84, 60), (98, 72), (108, 66), (104, 54), (116, 60), (126, 52), (122, 68), (110, 80), (92, 92), (66, 100), (38, 99), (22, 92)]
    # corners rounded twice
    for _ in range(3):
        body = [q for a, b in zip(body, body[1:] + body[:1]) for q in ((a[0] * .75 + b[0] * .25, a[1] * .75 + b[1] * .25), (a[0] * .25 + b[0] * .75, a[1] * .25 + b[1] * .75))]
    c.poly('F4F1E6', *body)
    c.poly('CFDEDC', *[(x, max(y, 85 - max(x - 66, 0) * .15)) for x, y in body])      # the belly runs out towards the tail
    for i in range(4):
        c.line('A9C2C4', 1.1, (30 + i * 9, 88 + i), (38 + i * 9, 94))
    c.poly('DCE6E1', (56, 84), (72, 82), (66, 104), (54, 98))
    c.disc(34, 74, 2.2, '2A3A46')
    c.arc(28, 74, 14, 50, 100, '8FA9AE', 1.4)
    for x, y0 in ((44, 28), (50, 24), (56, 28)):
        c.line('F4F9F6', 2.4, (50, 45), (50 + (x - 50) * .7, y0 + 6), (x + (x - 50) * .8, y0 + 4))
    for x, y in ((14, 112), (52, 116), (92, 110), (116, 118)):
        c.line('5E9BB0', 1.8, (x - 8, y), (x, y - 2.4), (x + 8, y))
    c.text(9, 9, '하얀 고래', '26485A', font='Galmuri11-Bold')
    return c


def fireworks():
    c = Card('2A2140')
    for x, y, r, col, n in ((42, 48, 25, 'E8694A', 16), (92, 40, 18, 'F2C45E', 14), (76, 74, 13, '6FB7B0', 12)):
        for i in range(n):
            a = i * math.tau / n
            for q in range(5):
                t = .34 + q * .16
                c.disc(x + r * t * math.cos(a), y + r * t * math.sin(a) + 3 * t * t, .7 + q * .26, col)
        c.disc(x, y, 2, 'FBEFD0')
    c.box(0, 98, 128, 128, '1B1730')
    c.box(0, 98, 128, 99, '4A3B5E')
    for x, col in ((42, 'E8694A'), (92, 'F2C45E'), (76, '6FB7B0')):
        for i in range(5):
            w = (10, 6, 12, 7, 4)[i]
            c.box(x - w / 2, 103 + i * 5, x + w / 2, 104.4 + i * 5, col, .7)
    for x, h in ((12, 9), (17, 8), (112, 9)):
        c.disc(x, 97 - h, 2, '120F22')
        c.box(x - 2.3, 99 - h, x + 2.3, 99, '120F22', 1.6)
    c.text(9, 9, 'AFTER', 'F1E2C6', font='Galmuri9')
    return c


# in the order of `Is(…)` in crates/view/src/demo.rs
COVERS = [
    ('BUS', '퇴근길 모음', bus), ('SEA', '파도', sea), ('ROOM', '방', room), ('LAUNDRY', 'Coin Laundry Sessions', laundry),
    ('WALK', '산책', walk), ('NIGHT', 'Night Swim', night), ('BARS', '셋', bars), ('DISC', 'Turntable', disc),
    ('RAIN', '비 오는 날의 정류장', rain), ('PICNIC', '소풍', picnic), ('SNOW', '겨울 방학', snow), ('PLANE', '여름방학 숙제', plane),
    ('ROAD', '길 위에서', road), ('SPRING', '봄밤', spring), ('CAMERA', '골목 사진관', camera), ('LIGHT', '두 번째 정거장…', lighthouse),
    ('CAT', '로켓과 고양이', cat), ('TENT', '별똥별 세는 밤', tent), ('BIKE', '자전거', bike), ('TANGERINE', '토요일', tangerine),
    ('WHALE', '하얀 고래', whale), ('FIREWORKS', 'After the Fireworks', fireworks), ('WIRES', 'Everything We Left…', wires),
    ('RADIO', 'Weekend Weather', radio)]


def all_covers():
    return [(name, album, paint().done(i)) for i, (name, album, paint) in enumerate(COVERS)]


if __name__ == '__main__':
    import sys
    sheet = Image.new('RGB', (8 * 136 + 8, 3 * 136 + 8), (60, 60, 64))
    for i, (_, _, im) in enumerate(all_covers()):
        sheet.paste(im, (8 + i % 8 * 136, 8 + i // 8 * 136))
    sheet.resize((sheet.width * 2, sheet.height * 2), Image.NEAREST).save(sys.argv[1])
