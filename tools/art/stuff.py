# SPDX-License-Identifier: MIT
"""What things are made of, painted: pictures (h, w, 3) of floats 0..255 for the atlas of a toy. Drawn four times as large and made
smaller, with the noise of real surfaces, wear where hands and tables touch, printing and moulded letters.

    p = Paint(9.0, 9.4, 29, (46, 78, 156), seed=1)      # 9 x 9.4 cm, 29 points to the centimetre, middle at (0, 0), y up
    p.grain(.05, .06)                                   # fine and blotchy unevenness: plastic
    p.box(-3.5, -4.7, 3.5, .8, (243, 238, 222), r=.1)   # paper, bed of a label
    p.text(0, 1.2, 'HD', 'Galmuri11-Bold', 1, (240, 240, 230))
    p.pressed(2.9, 3.0, 'HD')                           # letters moulded into plastic: light on the lower edge, dark on the upper
    p.worn(p.rim(.13), (150, 146, 136), .55)            # where hands have rubbed it
    p.under(mask, .07, .3)                              # shade in the corner beside something raised
    toy.skins(CASE=(p, ...))

Light is never painted, only what light never reaches (folds, beds, gaps), and edges that are worn pale."""
import math
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, gaussian_filter

FONTS = Path(__file__).resolve().parents[4] / 'fonts'
S = 4


def noise(w, h, size, seed):
    """Soft blotches of about `size` points, middle 0, about -1 to 1"""
    n = gaussian_filter(np.random.default_rng(seed).standard_normal((h, w)), size, mode='wrap')
    return n / np.abs(n).max()


def mix(a, b, t):
    return a + (np.asarray(b, float) - a) * np.clip(t, 0, 1)[..., None]


class Paint:
    def __init__(self, wide, high, cm, colour, seed=1, at=(0., 0.)):
        self.cm, self.seed, self.at = cm, seed, at
        self.w, self.h = max(1, round(wide * cm)), max(1, round(high * cm))
        self.a = np.zeros((self.h, self.w, 3)) + np.asarray(colour, float)
        yy, xx = np.mgrid[:self.h, :self.w] + .5
        self.x, self.y = (xx - self.w / 2) / cm + at[0], (self.h / 2 - yy) / cm + at[1]       # of each point, in cm

    def more(self):
        self.seed += 1
        return self.seed

    # places as masks 0..1
    def mask(self, draw):
        """draw(d, p): d an ImageDraw, p(x, y) from cm to its points, d.k points to the centimetre; what is painted 255 counts"""
        im = Image.new('L', (self.w * S, self.h * S), 0)
        d = ImageDraw.Draw(im)
        d.k = self.cm * S
        draw(d, lambda x, y: (self.w * S / 2 + (x - self.at[0]) * d.k, self.h * S / 2 - (y - self.at[1]) * d.k))
        return np.asarray(im.resize((self.w, self.h), Image.BOX)).astype(float) / 255

    def area(self, x0, y0, x1, y1, r=0.):
        """A box with round corners: exact between the points"""
        cx, cy, hw, hh = (x0 + x1) / 2, (y0 + y1) / 2, abs(x1 - x0) / 2 - r, abs(y1 - y0) / 2 - r
        qx, qy = np.abs(self.x - cx) - hw, np.abs(self.y - cy) - hh
        return np.clip(.5 - (np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r) * self.cm, 0, 1)

    def round(self, x, y, r):
        return np.clip(.5 - (np.hypot(self.x - x, self.y - y) - r) * self.cm, 0, 1)

    def rim(self, wide):
        """1 at the edge of the picture, 0 `wide` cm further in"""
        w, h = self.w / 2 / self.cm, self.h / 2 / self.cm
        return np.clip(1 - np.minimum(w - np.abs(self.x - self.at[0]), h - np.abs(self.y - self.at[1])) / wide, 0, 1)

    # colours
    def lay(self, mask, colour, k=1.):
        self.a = mix(self.a, colour, mask * k)
        return self

    def box(self, x0, y0, x1, y1, colour, r=0., k=1.):
        return self.lay(self.area(x0, y0, x1, y1, r), colour, k)

    def disc(self, x, y, r, colour, k=1.):
        return self.lay(self.round(x, y, r), colour, k)

    def line(self, points, wide, colour, k=1.):
        return self.lay(self.mask(lambda d, p: d.line([p(*q) for q in points], 255, max(1, round(wide * d.k)), 'curve')), colour, k)

    def lettering(self, x, y, text, font='Galmuri11-Bold', size=1, at='mm', turn=0):
        """Where letters are. Pixel fonts are 12 points high (Galmuri9: 10) and stay crisp in whole `size`s."""
        whole = {'Galmuri9': 10, 'Galmuri14': 15}.get(font, 12)
        f = ImageFont.truetype(str(FONTS / f'{font}.ttf'), round(whole * size * S))

        def draw(d, p):
            q = p(x, y)
            q = tuple(round(v / S) * S for v in q) if font.startswith('Galmuri') and not turn else q
            if not turn:
                d.fontmode = '1' if font.startswith('Galmuri') else 'L'
                return d.text(q, text, 255, f, at)
            # with room on all sides, or what runs over the edge before it is turned is lost
            m = max(self.w, self.h) * S
            im = Image.new('L', (self.w * S + 2 * m, self.h * S + 2 * m), 0)
            q = (q[0] + m, q[1] + m)
            ImageDraw.Draw(im).text(q, text, 255, f, at)
            d.bitmap((-m, -m), im.rotate(turn, Image.BICUBIC, center=q), 255)
        return self.mask(draw)

    def text(self, x, y, text, font='Galmuri11-Bold', size=1, colour=(34, 38, 54), at='mm', turn=0, k=1.):
        return self.lay(self.lettering(x, y, text, font, size, at, turn), colour, k)

    # what a surface goes through
    def grain(self, fine=.05, soft=.06, where=1.):
        n = fine * noise(self.w, self.h, .8, self.more()) + soft * noise(self.w, self.h, min(self.w, self.h) / 8 + 1, self.more())
        self.a = self.a * (1 + (where * n)[..., None])
        return self

    def brushed(self, k=.06, along=(9, .5)):
        """Rolled or ground metal: fine lines along x; `along=(.5, 9)` along y"""
        n = gaussian_filter(np.random.default_rng(self.more()).standard_normal((self.h, self.w)), along[::-1], mode='wrap')
        self.a = self.a * (1 + k * (n / np.abs(n).max())[..., None])
        return self

    def worn(self, where, colour, k=.55, size=2.2):
        """Rubbed pale in uneven patches, most where `where` is 1"""
        return self.lay(np.clip(noise(self.w, self.h, size, self.more()) * .8 + .15 + where * .4, 0, 1) * where, colour, k)

    def scratches(self, n, colour, long=(.2, 1.), k=.4, where=1.):
        g = np.random.default_rng(self.more())
        w, h = self.w / 2 / self.cm, self.h / 2 / self.cm

        def draw(d, p):
            for _ in range(n):
                x, y, a, l = g.uniform(-w, w) + self.at[0], g.uniform(-h, h) + self.at[1], g.normal(.3, .5), g.uniform(*long)
                d.line([p(x, y), p(x + l * math.cos(a), y + l * math.sin(a))], int(g.uniform(80, 255)), 2)
        return self.lay(self.mask(draw) * where, colour, k)

    def under(self, mask, wide, k=.35, outside=True):
        """Darker close to the edge of something raised (or, `outside=False`, within the edge of something sunk)"""
        far = distance_transform_edt(mask < .5 if outside else mask >= .5) / self.cm
        self.a = self.a * (1 - (k * np.exp(-far / wide) * ((1 - mask) if outside else mask))[..., None])
        return self

    def pressed(self, x, y, text, font='Galmuri11-Bold', size=1, at='mm', k=.35, raised=True, turn=0):
        """Letters of the mould"""
        return self.relief(self.lettering(x, y, text, font, size, at, turn), k, raised)

    def relief(self, m, k=.35, raised=True):
        """Any mask as a low step: the light comes from above on the left"""
        up = np.roll(m, (-1, -1), (0, 1)) - m
        self.a = self.a * (1 + (k * up * (1 if raised else -1))[..., None])
        return self

    def times(self, mask, k):
        self.a = self.a * (1 + (np.asarray(k, float) - 1) * mask[..., None])
        return self

    def done(self):
        return np.clip(self.a, 0, 255)
