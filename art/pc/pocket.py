# SPDX-License-Identifier: GPL-3.0-only
"""The six consoles beside the netbook, out of their measures (measure.py): the same line, the same edges, one colour for all.

Everything is turned while it is large and made small once; holes of a point's size are put in afterwards, each of them the
same, so that a group on the left looks like the one on the right."""
from math import cos, sin, pi
from PIL import Image, ImageDraw
import measure

K, SIZE, TURN = 8, .64, .10         # points drawn for one of the screen, points of the screen for a millimetre, radians
BODY, EDGE, DARK, KEY = '4eaca6', 'a0ede0', '1a2c33', '9dd5c0'


class Drawing:
    def __init__(self, c):
        w, h = c['shells'][-1][2], c['shells'][0][3]
        self.mid = (w / 2, h / 2)
        self.size = [round((a * cos(TURN) + b * sin(TURN)) * SIZE) + 10 for a, b in ((w, h), (h, w))]
        self.im = Image.new('RGBA', [n * K for n in self.size])
        self.d = ImageDraw.Draw(self.im)

    def at(self, x, y):
        """Millimetres to points of the screen"""
        x, y = (x - self.mid[0]) * SIZE, (y - self.mid[1]) * SIZE
        return self.size[0] / 2 - 1 + x * cos(TURN) - y * sin(TURN), self.size[1] / 2 - 2 + x * sin(TURN) + y * cos(TURN)

    def poly(self, p, c, down=0):
        self.d.polygon([(x * K, (y + down) * K) for x, y in (self.at(*q) for q in p)], '#' + c)

    def box(self, r, c, corner=0, down=0, grow=0):
        """`corner`: one radius, or four from the upper left on. `down` in points of the screen"""
        x0, y0, x1, y1 = r[0] - grow, r[1] - grow, r[2] + grow, r[3] + grow
        corner = [max(0, k + grow) for k in (corner if isinstance(corner, list) else [corner] * 4)]
        p = []
        for x, y, k, a in ((x0, y0, corner[0], 180), (x1, y0, corner[1], 270), (x1, y1, corner[2], 0), (x0, y1, corner[3], 90)):
            mx, my = x + (k if x == x0 else -k), y + (k if y == y0 else -k)
            p += [(mx + k * cos((a + t) * pi / 180), my + k * sin((a + t) * pi / 180)) for t in range(0, 91, 9)]
        self.poly(p, c, down)

    def dot(self, x, y, r, c, down=0):
        (x, y), r = self.at(x, y), r * SIZE
        self.d.ellipse([(x - r) * K, (y + down - r) * K, (x + r) * K, (y + down + r) * K], '#' + c)

    def line(self, p, c, w):
        self.d.line([(x * K, y * K) for x, y in (self.at(*q) for q in p)], '#' + c, round(w * K), joint='curve')

    def key(self, x, y, r, c=KEY):
        """A round key: its hole, its side, its top, the light on it"""
        self.dot(x, y, r + .9, '265355', .3)
        self.dot(x, y, r, '5f9f95', .2)
        self.dot(x, y, r - .3, c, -.35)


def holes(c):
    """Where the holes of one group lie, in whole points from its middle"""
    step = round(c['holes']['pitch'] * SIZE + .2)
    kind = c['holes']['kind']
    if kind == 'field':
        return [(x * step, y * step) for y in (-1, 0, 1) for x in (-1, 0, 1)]
    if kind == 'cross':
        return [(0, 0), (step, 0), (-step, 0), (0, step), (0, -step)]
    return [(0, 0), *((x * 3, y * 3) for x, y in ((1, 0), (-1, 0), (0, 1), (0, -1))), *((x * 2, y * 2) for x in (-1, 1) for y in (-1, 1))]


def picture(c):
    g = Drawing(c)
    for shell in c['shells']:
        r = shell[4:]
        for down, colour in ((4, '18343a'), (2, '508e8a'), (1, '204348'), (0, EDGE)):
            g.box(shell[:4], colour, r, down)
        g.box(shell[:4], BODY, r, grow=-1.5)
        x0, y0, x1 = shell[:3]
        k = r[0] * .3
        g.line([(x0 + 2.2, y0 + r[0]), (x0 + 1 + k, y0 + 1 + k), (x0 + r[0], y0 + 2.2), (x1 - r[1], y0 + 2.2)], 'c4eee0', .8)
    slab = len(c['shells']) == 1

    pane, lid = c['pane'], c['shells'][-1]
    pane = [max(pane[0], 3), max(pane[1], 3), min(pane[2], lid[2] - 3), pane[3]]      # the light edge stays to be seen
    g.box(pane, '265555', c['pane_r'], grow=.6)
    g.box(pane, DARK, c['pane_r'])
    x0, y0, x1, y1 = c['top']
    g.box(c['top'], '101a23', 1, grow=1.6)
    g.box(c['top'], 'bed3d6', .6, grow=.8)
    g.box(c['top'], '498ab2')
    w, h = x1 - x0, y1 - y0
    land = lambda *p: [(x0 + w * x, y0 + h * y) for x, y in p]
    g.poly(land((0, .82), (.2, .42), (.6, .82), (.84, .38), (1, .66), (1, 1), (0, 1)), '77ab75')
    g.box([x0, y1, x1, y1 + 1.2], 'bed3d6')

    frame = [*c['frame'][:3], min(c['frame'][3], c['shells'][0][3] - 1.5)]
    g.box(frame, '34807c', c['frame_r'], grow=.5)
    g.box(frame, '46a09a', c['frame_r'], grow=-.4)
    g.box(c['window'], '173840', 1)
    x0, y0, x1, y1 = c['bottom']
    g.box(c['bottom'], 'd6ebe5', .5)
    w, h = (x1 - x0) / 3, (y1 - y0) / 2
    a = min(w, h) * .80
    for i, colour in enumerate(('db9852', '7faea3', '638bbc', 'c37953', '92af56', 'cdb676')):
        x, y = x0 + (i % 3 + .5) * w, y0 + (i // 3 + .5) * h
        g.box([x - a / 2, y - a / 2, x + a / 2, y + a / 2], colour, 1.4)
        g.box([x - a * .38, y - a * .40, x + a * .38, y - a * .30], 'f4e0c0')
        if i % 2:
            g.box([x - a * .22, y - a * .12, x + a * .24, y + a * .26], 'ffedd2')
        else:
            g.dot(x - a * .08, y + a * .22, a * .15, 'fff4db')
            g.box([x - a * .02, y - a * .18, x + a * .08, y + a * .24], 'fff4db')
            g.box([x - a * .02, y - a * .18, x + a * .24, y - a * .06], 'fff4db')

    if not slab:
        (y0, y1), (b0, b1), (e0, e1) = c['hinge']['y'], c['hinge']['bar'], c['hinge']['ends']
        g.box([e0, y0 - .4, e1, y1 + .8], '173840', 2.4)
        # the lid holds the middle on five of them, on the last one its ends
        for a, b in ((e0, b0), (b0, b1), (b1, e1)):
            g.box([a + .5, y0, b - .5, y1], '418580', 2)
            g.box([a + 1.4, y0 + 1, b - 1.4, y0 + 3], 'afe3cd', 1)

    x, y, r, well = c['pad']
    g.dot(x, y, well + 1, '2f6f6c')
    g.dot(x, y, r + .3, 'f4efdf', -.2)
    g.dot(x, y, r - .4, 'ddd9c9', .2)
    g.dot(x, y, r * .74, 'babdb8')
    x, y, long, wide = c['cross']
    for grow, colour in ((1., '34807c'), (0, '143434')):
        g.box([x - long / 2, y - wide / 2, x + long / 2, y + wide / 2], colour, .9, grow=grow)
        g.box([x - wide / 2, y - long / 2, x + wide / 2, y + long / 2], colour, .9, grow=grow)
    g.line([(x - long / 2 + 1, y - wide / 2 + .8), (x + long / 2 - 1, y - wide / 2 + .8)], '3c6663', .5)
    for k in c['keys'].values():
        g.key(*k)
    for name, k in c['small'].items():
        g.key(*k, 'babdb8' if name == 'STICK' else '7fc0b2')
    for b in c['bars']:
        g.box(b, '265555', 1, grow=.7)
        g.box(b, 'c9ddd2', .8, grow=-.2)
    if c['slide']:
        g.box(c['slide'], '16323a', 1)
        g.box(c['knob'], 'dff3ea', .8)
    for x, y, r in c['feet']:
        g.dot(x, y, r, '34807c')

    small = g.im.resize(g.size, Image.Resampling.LANCZOS)
    middles = [(s, holes(c)) for s in c['speakers']]
    marks = [(round(x - .5) + a, round(y - .5) + b) for (x, y), all_ in ((g.at(*s), h) for s, h in middles) for a, b in all_]
    hole, lit = ((2, 6, 8, 255), (52, 76, 84, 255)) if c['name'] == '3DS' else ((22, 58, 60, 255), (104, 190, 180, 255))
    for x, y in marks:
        small.putpixel((x, y + 1), lit)
    for x, y in marks:
        small.putpixel((x, y), hole)
    x, y = (int(v) for v in g.at(*c['camera'][:2]))
    d = ImageDraw.Draw(small)
    d.rectangle([x, y, x + 1, y + 1], '#0b151a')
    d.point((x, y), '#748e92')
    if c['lamp']:
        d.point([int(v) for v in g.at(*c['lamp'])], '#9fdfc8')
    return small


def all_six():
    return [(c, picture(c)) for c in measure.consoles()]
