# SPDX-License-Identifier: MIT
"""Hard-surface model for 3DS Fliptune. Each part owns its local pivot.
The source side paintings are used at native resolution. The vinyl is
unwrapped in polar coordinates so the grooves don't swim with its label.
"""
import math
from math import cos, sin, pi, tau
from pathlib import Path

from PIL import Image, ImageDraw

from transport import PANELS, PITCH as P, UNIT, keys

HERE = Path(__file__).resolve().parent
# Keys go from the base of the moulding to the edge catching the light.
INK = ('080e16', '121b25', '1b2732', '253441', '30404f', '506171',
       '83909a', 'a2a9ad', '44332b', '866850', 'd99a52', 'ffdb96',
       'fff4d6', 'ac3019', 'eb4526', 'ff8240', '5c4b3d', '0a0d13')


def chip(i):
    return (182+(i % 3)*4, 199+(i//3)*4)


def sheet(brand):
    tape, record = (Image.open(brand/(file+'.png')).convert('RGBA') for file in ('smoke90', 'pressing'))
    page = Image.new('RGB', (256, 256), '#111922')
    page.paste(tape.crop((0, 0, 256, 168)), (0, 0))
    page.paste(tape.crop((5, 196, 195, 220)), (0, 169))
    # The old ink is a muted copper. The new ink lands in ivory and
    # vermilion from left to right, with no unprinted title at selection.
    def old_ink(source):
        copper = source.convert('RGB')
        for y in range(copper.height):
            for x in range(copper.width):
                r, g, b = copper.getpixel((x, y))
                if r > 74:
                    copper.putpixel((x, y), (round(.71*r), round(.60*g), round(.47*b)))
        return copper
    top = old_ink(tape.crop((33, 18, 223, 42)))
    page.paste(top.resize((132, 18), Image.Resampling.LANCZOS), (0, 196))
    bottom = old_ink(tape.crop((5, 196, 195, 220)))
    page.paste(bottom, (33, 42))
    page.paste(tape.crop((202, 170, 242, 210)), (136, 198))
    page.paste(record.crop((190, 2, 254, 66)), (192, 169))
    pen = ImageDraw.Draw(page)
    for i, color in enumerate(INK):
        x, y = chip(i)
        pen.rectangle((x-2, y-2, x+1, y+1), '#'+color)
    # The B-side carries the same die-cut badge with a new ink plate.
    page.paste(tape.crop((19, 78, 38, 97)), (138, 237))
    pen.rectangle((142, 240, 152, 251), '#eecc88')
    for row, bits in enumerate(['11110','11001','11001','11110','11001','11001','11110']):
        for col, c in enumerate(bits):
            if c == '1':
                pen.rectangle((143+col*2, 241+int(row*1.5), 144+col*2, 241+int((row+1)*1.5)-1), '#172333')
    # Each radial column is one cut across a pressing, with a run-in,
    # four lands, and a fine hot specular line on the outer rolled edge.
    for j in range(41):
        r = 31+60*j/40
        for i in range(132):
            a = tau*i/131
            x, y = 94+r*cos(a), 94-r*sin(a)
            rgb = record.getpixel((int(x), int(y)))[:3]
            spec = (abs(cos(a-2.48))**16 + .35*abs(cos(a-2.03))**74)
            v = (.26+.74*j/40)*spec*(24+10*cos(j*2.68))
            if j in (1, 7, 16, 26, 35, 38):
                v += (5+14*spec)
            if j == 39:
                v += 12 + 22*spec
            if j == 40:
                v -= 9
            page.putpixel((i, 215+j), tuple(min(255, max(0, round(c+v))) for c in rgb))
    return page.convert('RGBA')


def normal(a, b, c):
    x, y, z = (j-i for i, j in zip(a, b))
    u, v, w = (j-i for i, j in zip(a, c))
    n = (y*w-z*v, z*u-x*w, x*v-y*u)
    length = math.hypot(*n)
    assert length > 1e-5
    return tuple(round(d/length, 7) for d in n)


class Mesh:
    def __init__(self):
        self.vertices, self.ids, self.cache = [], [], {}

    def face(self, vs, uv, reverse=False, normals=None):
        if isinstance(uv, int):
            uv = [chip(uv)]*len(vs)
        assert len(vs) == len(uv)
        if reverse:
            vs, uv = vs[::-1], uv[::-1]
        ns = normals or [normal(*vs[:3])]*len(vs)
        idx = []
        for v, tex, n in zip(vs, uv, ns):
            row = tuple(round(x*UNIT, 7) for x in v), n, tuple(x/256 for x in tex)
            if row not in self.cache:
                self.cache[row] = len(self.vertices)
                self.vertices.append(row)
            idx.append(self.cache[row])
        for a, b in zip(idx[1:], idx[2:]):
            self.ids.extend([idx[0], a, b])

    def edge(self, front, back, ink, inside=False):
        for i, (a, b) in enumerate(zip(front, front[1:]+front[:1])):
            self.face([a, back[i], back[(i+1)%len(back)], b],
                      ink[i] if isinstance(ink, list) else ink, inside)


def shape(loop, z):
    return [(x*P, y*P, z) for x, y in loop]


def rounded(w, h, r):
    # CCW, starting in the top right corner.
    out = []
    for i, (x, y) in enumerate([(1, 1), (-1, 1), (-1, -1), (1, -1)]):
        for j in range(4):
            a = (i+j/3)*pi/2
            out.append((x*(w-r)+cos(a)*r, y*(h-r)+sin(a)*r))
    return out


def arc(n, length):
    return [(length*cos(i*tau/n), length*sin(i*tau/n)) for i in range(n)]


def band(m, outer, inner, paint, back=False):
    """Two concentric CCW contours with individual UVs."""
    for i in range(len(outer)):
        j = (i+1) % len(outer)
        points = [outer[i], outer[j], inner[j], inner[i]]
        m.face(points, paint(points, i) if callable(paint) else paint, back)


def box(x, y, a, b):
    return [(x, y), (x, b), (a, b), (a, y)]


def shell(m):
    # Smoked polycarbonate in two shells. Parting line and the narrow
    # satin chamfers are visible all the way around both sides.
    face = rounded(121.6, 76.4, 6.7)
    rim = rounded(124.4, 79.1, 9.5)
    cut = rounded(122.9, 77.6, 8)
    rings = [(face, 8.6), (rim, 6.7), (rim, .92), (cut, .45), (cut, -.45),
             (rim, -.92), (rim, -6.7), (face, -8.6)]
    shades = [[4, 5, 6, 6, 6, 5, 4, 3, 3, 2, 2, 2, 2, 3, 4, 4],
              [3, 4, 4, 4, 4, 4, 3, 2, 2, 1, 1, 1, 1, 2, 3, 3],
              2, 0, 4, [3, 4, 4, 4, 4, 4, 3, 2, 2, 1, 1, 1, 1, 2, 3, 3],
              [4, 5, 5, 6, 6, 5, 4, 3, 3, 2, 2, 2, 2, 3, 4, 4]]
    for (a, z), (b, w), ink in zip(rings, rings[1:], shades):
        m.edge(shape(a, z), shape(b, w), ink)

    def jacket(side):
        def place(loop, z):
            return [(side*x*P, y*P, side*z) for x, y in loop]

        def print_face(loop, z=8.6, paint=None):
            m.face(place(loop, z), paint if paint is not None else [(128+x, 84-y) for x, y in loop])

        # Solid printing interrupted by true openings for both spindles.
        # Divide the field into four border strips and two cutouts.
        print_face([(-121.6, 20), (121.6, 20)]+face[:8])
        print_face(face[8:]+[(121.6, -30), (-121.6, -30)])
        for left, right in ((-121.6, -70), (-20, 20), (70, 121.6)):
            print_face(box(left, 20, right, -30))
        for x in (-45, 45):
            circle, square = [], []
            for a, b in arc(24, 1):
                s = 25/max(abs(a), abs(b))
                circle.append((x+20*a, -5+20*b))
                square.append((x+s*a, -5+s*b))
            for i in range(24):
                print_face([square[i-1], square[i], circle[i], circle[i-1]])
            lip = [(x+a, -5+b) for a, b in arc(24, 18.6)]
            m.edge(place(circle, 8.6), place(lip, 7.15),
                   [2, 2, 2, 1, 1, 1, 1, 1, 1, 2, 2, 2, 3, 4, 4, 5, 5, 6, 6, 5, 5, 4, 3, 3], True)

        # Bottom halves sit behind the hinged leaves. At rest the title is
        # complete even when the animation clock has not started.
        print_face(box(-95, 66, 95, 42), 9.78, box(33.05, 18.05, 222.95, 41.95))
        lower = box(33.05, 42.05, 222.95, 65.95) if side == 1 else box(.05, 169.05, 189.95, 192.95)
        print_face(box(-95, 42, 95, 18), 9.78, lower)
        print_face(box(-96.5, 67.5, 96.5, 16.5), 9.43, 0)
        window = box(-96, 66.7, 96, 17.3)
        trim = box(-98, 68.7, 98, 15.3)
        m.edge(place(trim, 10.64), place(trim, 8.6), [3, 1, 3, 5])
        m.edge(place(window, 10.64), place(window, 8.6), [1, 4, 2, 0], True)
        band(m, place(trim, 10.64), place(window, 10.64), 2)
        if side < 0:
            print_face(box(-109, 6, -90, -13), 8.96, box(138, 237, 157, 256))
        # Moulded head guard, ridges, and the four slotted fasteners.
        hood = [(-59, -46), (-69, -76), (69, -76), (59, -46)]
        print_face(hood, 11.6)
        m.edge(place(hood, 11.6), place(hood, 8.6), [4, 1, 3, 5])
        for x in (-116, 116):
            for y in (-71, 71):
                ring = [(x+a, y+b) for a, b in arc(8, 3.55)]
                print_face(ring, 9.33)
                m.edge(place(ring, 9.33), place(ring, 8.6), [6, 7, 7, 5, 3, 2, 2, 4])
        for x in (-100, 99):
            for i in range(4):
                y = -53-4*i
                print_face(box(x-12, y, x+12, y-1.1), 9.1, 4 if i < 2 else 3)

    jacket(1)
    jacket(-1)
    # Side registration slots, vents, orange leader, write-protect tabs.
    for side in (-1, 1):
        for y, h, tone in [(43, 14, 0), (33, 2, 5), (-24, 19, 0), (-40, 3, 4),
                           (19, 3, 10), (15, 3, 15), (11, 5, 14)]:
            m.face([(side*124.65*P, a*P, b*side) for a, b in box(y, -4.2, y-h, 4.2)], tone)
        for x, w in ((-90, 21), (69, 21)):
            m.face([(a*P, side*79.35*P, b*side) for a, b in box(x, -4.7, x+w, 4.7)], 0)
    # Exposed tape and pressure pad on the underside.
    m.face([(a*P, -79.5*P, b) for a, b in box(-65, 5, 65, -5)], 0)
    for x, a, ink in [(-62, -43, 8), (-38, -20, 16), (-15, 15, 9), (20, 38, 16), (43, 62, 8)]:
        m.face([(u*P, -79.95*P, v) for u, v in box(x, 3, a, -3)], ink)


def spindle(m):
    # Six driving teeth are cut all the way through the wheel. A slightly
    # narrower dark core keeps the bearing legible above a pale HOME theme.
    edge, bore = [], []
    for i in range(6):
        for angle, r in ((-18, 9.4), (-11, 6.7), (11, 6.7), (18, 9.4)):
            a = math.radians(60*i+angle-90)
            bore.append((r*cos(a), r*sin(a)))
            edge.append((19.25*cos(a), 19.25*sin(a)))
    outer, inner = shape(edge, 7.55), shape(bore, 7.55)
    # Match the same tooth on both faces instead of mirroring the pivot.
    for side in (1, -1):
        reflect = lambda loop: [(x, y, side*z) for x, y, z in loop]
        def ivory(pts, _):
            return [(156+side*x/P*.93, 218-y/P*.93) for x, y, z in pts]
        band(m, reflect(outer), reflect(inner), ivory, side == -1)
        m.edge(reflect(inner), [(x*.78, y*.78, 0) for x, y, _ in inner],
               [8, 2, 1, 0]*6, side == 1)
    m.edge(outer, [(x, y, -z) for x, y, z in outer], 0)


def leaf(m, i):
    # A half-card printed on each side and hinged along the horizontal
    # seam. The inks are registered to the static lettering at both stops.
    a, b = PANELS[i], PANELS[i+1]
    loop = box(a-128+.08, 23.95, b-128-.08, .05)
    m.face(shape(loop, .34), box((a-32.92)*132/190, 196.08, (b-33.08)*132/190, 213.92))
    m.face(shape(loop, -.34), box(a-32.92, 192.95, b-33.08, 169.05), True)
    m.edge(shape(loop, .34), shape(loop, -.34), [2, 0, 2, 6])


def latch(m):
    # Sliding pawl over the centre of the head guard.
    for s in (-1, 1):
        loop = [(x, y) for x, y in box(-6, 2.2, 6, -2.2)]
        m.face(shape(loop, s*11.96), 0, s == -1)
        m.face(shape(box(-3.3, 1.15, 3.3, -1.15), s*12.4), 10, s == -1)


def pressing(m):
    n = 64
    rim, start = arc(n, 65), arc(n, 23)
    for s in (-1, 1):
        loop = lambda xy: [(x, y, s*.79) for x, y in xy]
        def grooves(pts, i):
            u, v = (.5+131*j/n for j in (i, i+1))
            return [(u, 255.5), (v, 255.5), (v, 215.5), (u, 215.5)]
        band(m, loop(rim), loop(start), grooves, s == -1)
    m.edge([(x, y, .79) for x, y in rim], [(x, y, -.79) for x, y in rim],
           [2+round(3*abs(cos(tau*i/n-2.45))**6) for i in range(n)])


def seal(m):
    outer, inner = arc(40, 23.38), arc(40, 1.42)
    for s in (-1, 1):
        loop = lambda xy: [(x, y, s*1.08) for x, y in xy]
        def print_label(pts, i):
            return [(224+s*x*1.27, 201-y*1.27) for x, y, _ in pts]
        band(m, loop(outer), loop(inner), print_label, s == -1)
    m.edge([(x, y, 1.08) for x, y in inner], [(x, y, -1.08) for x, y in inner], 8, True)


def model():
    for name, parent, samples in keys():
        m = Mesh()
        if name.startswith('Bank'):
            leaf(m, int(name[-1])-1)
        else:
            {'Cassette': shell, 'Takeup': spindle, 'Supply': spindle, 'Latch': latch,
             'Pressing': pressing, 'Label': seal}[name](m)
        yield name, parent, samples, m
