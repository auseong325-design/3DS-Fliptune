# SPDX-License-Identifier: MIT
"""Writes assets/crates.ftg: the shape of a record in its sleeve and the paper of sleeves without a cover (`scene::crates`).

A sleeve stands on y = 0 with its middle at x = 0, is 1 wide and high, and looks towards +z. All of it lies in the glass part of the
mesh: that part takes opacity from the corners, so the outline can fade over one point of the screen and has no steps. It writes no
depth, therefore the faces come from the back to the front, and there is no back: it is never seen (a sleeve leans 40 degrees at
most, and the eye looks down 23). The edges take their colour from the outermost row of the cover."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / 'tools'))
import pack

THICK = .029
FADE = .0088                                                # one point of the screen at the distance of the records
SIDE = .06                                                  # a record behind stands out at the side by less than this
RIM = .5 / 128                                              # middle of the outermost row


class Shape:
    def __init__(self):
        self.corners, self.numbers = [], []

    def quad(self, p, n, uv, shade, clear=(1, 1, 1, 1)):
        """Corners against the clock, seen from outside"""
        first = len(self.corners)
        for (x, y, z), (u, v), s, a in zip(p, uv, shade, clear):
            self.corners.append((x, y, z, *n, u, v, s, s, s, a))
        self.numbers += [first, first + 1, first + 2, first, first + 2, first + 3]


def sleeve(whole=0, down=0):
    """All of the front, or what shows behind another record: down to `whole`, and from there to `down` only its two sides"""
    s, h, f, b, e = Shape(), .5, THICK / 2, -THICK / 2, FADE
    low = lambda y: .80 + .20 * y                           # darker towards the floor of the box
    for x, side in ((-h, -1), (h, 1)):
        u = RIM if side < 0 else 1 - RIM
        if whole:                                           # too narrow to see that it has a side
            s.quad([(x, down, f), (x + side * e, down, f), (x + side * e, 1, f), (x, 1, f)], (0, 0, 1),
                   [(u, 1 - down), (u, 1 - down), (u, RIM), (u, RIM)], [low(down), low(down), 1, 1], (1, 0, 0, 1))
            continue
        s.quad([(x, down, b), (x + side * e, down, b), (x + side * e, 1, b), (x, 1, b)], (side, 0, 0),
               [(u, 1 - down), (u, 1 - down), (u, RIM), (u, RIM)], [low(down) * .8, low(down) * .8, .8, .8], (1, 0, 0, 1))
        s.quad([(x, down, f), (x, down, b), (x, 1, b), (x, 1, f)], (side, 0, 0),
               [(u, 1 - down), (u, 1 - down), (u, RIM), (u, RIM)], [low(down) * .8, low(down) * .8, .8, .8])
        s.quad([(x, 1, b), (x + side * e, 1, b), (x + side * e, 1 + e, b), (x, 1 + e, b)], (0, 1, 0),
               [(u, RIM)] * 4, [1] * 4, (1, 0, 0, 0))
    s.quad([(-h, 1, b), (h, 1, b), (h, 1 + e, b), (-h, 1 + e, b)], (0, 1, 0), [(0, RIM), (1, RIM), (1, RIM), (0, RIM)], [1] * 4, (1, 1, 0, 0))
    s.quad([(-h, 1, f), (h, 1, f), (h, 1, b), (-h, 1, b)], (0, 1, 0), [(0, RIM), (1, RIM), (1, RIM), (0, RIM)], [1] * 4)
    for x0, x1, y0, y1 in ((-h, h, whole, 1), (-h, -h + SIDE, down, whole), (h - SIDE, h, down, whole)):
        if y1 > y0:
            s.quad([(x0, y0, f), (x1, y0, f), (x1, y1, f), (x0, y1, f)], (0, 0, 1),
                   [(x0 + h, 1 - y0), (x1 + h, 1 - y0), (x1 + h, 1 - y1), (x0 + h, 1 - y1)], [low(y0)] * 2 + [low(y1)] * 2)
    # the fold between the front and the top, one point wide
    s.quad([(-h, 1 - e, f), (h, 1 - e, f), (h, 1, f), (-h, 1, f)], (0, 1, 0), [(0, RIM), (1, RIM), (1, RIM), (0, RIM)], [1] * 4, (0, 0, 1, 1))
    return s


def paper(n=128, k=6):
    """Sleeve of plain paper with a round window: grey, coloured by the album. The label in the window has its own colour."""
    im = Image.new('L', (n * k, n * k), 236)
    d = ImageDraw.Draw(im)
    q = lambda *v: [a * k for a in v]
    d.rectangle(q(0, 0, 128, 3.4), fill=250)                # the opening, folded once
    d.rectangle(q(0, 3.4, 128, 4.1), fill=196)
    for x, a in ((5.2, 206), (122.2, 206)):                 # glued at the sides
        d.rectangle(q(x, 4, x + .8, 128), fill=a)
    c = (64, 72)
    soft = Image.new('L', im.size, 0)
    ImageDraw.Draw(soft).ellipse(q(c[0] - 25, c[1] - 25, c[0] + 25, c[1] + 25), fill=150)
    im.paste(255, (0, 0), Image.new('L', im.size, 0))
    d.ellipse(q(c[0] - 24.6, c[1] - 24.6, c[0] + 24.6, c[1] + 24.6), fill=252)
    d.ellipse(q(c[0] - 23.4, c[1] - 23.4, c[0] + 23.4, c[1] + 23.4), fill=46)
    for r in (22.4, 20.6):
        d.ellipse(q(c[0] - r, c[1] - r, c[0] + r, c[1] + r), outline=66, width=k // 2)
    a = np.asarray(im.resize((n, n), Image.LANCZOS)).astype(float)
    g = np.random.default_rng(3)
    y, x = np.mgrid[:n, :n]
    ring = np.exp(-((np.hypot(x - 63.5, y - 63.5) - 55) / 2.2) ** 2)                # where the record has rubbed from inside
    fold = np.asarray(Image.fromarray(g.integers(0, 255, (9, 9), dtype=np.uint8)).resize((n, n), Image.BICUBIC), float) / 255 - .5
    a = a * (1 - .055 * ring) * (1 + .05 * fold + .014 * g.normal(0, 1, (n, n)))
    a[0], a[-1], a[:, 0], a[:, -1] = 252, 252, 244, 244
    return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))


def label(n=64, k=8):
    """The label of the record in the window, and the ring round its hole"""
    im = Image.new('RGBA', (n * k, n * k), (255, 255, 255, 0))
    d = ImageDraw.Draw(im)
    ring = lambda r, c, w=0: d.ellipse([(32 - r) * k, (32 - r) * k, (32 + r) * k, (32 + r) * k], **(dict(outline=c, width=w) if w else dict(fill=c)))
    ring(30, (255, 255, 255, 255))
    ring(27, (222, 222, 222, 255), k)
    ring(12, (214, 214, 214, 255), k)
    for i in range(3):
        d.rectangle([(18 + i * 2) * k, (42 + i * 4) * k, (46 - i * 2) * k, (43 + i * 4) * k], fill=(206, 206, 206, 255))
    ring(4.4, (58, 54, 56, 255))
    ring(2.4, (26, 24, 28, 255))
    return im.resize((n, n), Image.LANCZOS)


def shade(n=32):
    """Soft shadow of a square, for the record that is pulled out"""
    d = np.abs(np.arange(n) + .5 - n / 2) - (n / 2 - 5)
    x, y = np.meshgrid(d, d)
    out = np.hypot(np.maximum(x, 0), np.maximum(y, 0))
    return np.clip(1 - out / 4.6, 0, 1) ** 1.3


def disc(size, middle):
    """A square on the front of a sleeve, a hair before it: the label in the window"""
    s, r, z = Shape(), size / 2, THICK / 2 + .002
    s.quad([(-r, middle - r, z), (r, middle - r, z), (r, middle + r, z), (-r, middle + r, z)], (0, 0, 1),
           [(0, 1), (1, 1), (1, 0), (0, 0)], [.92, .92, 1, 1])
    return s


if __name__ == '__main__':
    g = pack.Group('crates')
    g.texture('PAPER', paper(), fmt='l8')
    g.texture('LABEL', label(), fmt='rgba4')
    g.texture('SHADE', shade(), fmt='a4')
    for name, s in (('SLEEVE', sleeve()), ('SLEEVE_TOP', sleeve(.62, .12)), ('SLEEVE_RIM', sleeve(.86, .12)),
                    ('MIDDLE', disc(.24, 1 - 72 / 128))):
        g.mesh(name, s.corners, [], s.numbers)
    g.save()
