# SPDX-License-Identifier: GPL-3.0-only
"""What is flat on the desk: the cutting mat, paper, labels, tape, corners for photographs, pencil, the figures of the date stamp."""
import math
import numpy as np
from PIL import Image, ImageDraw


def rgb(c):
    return np.array([(c >> 16) & 255, (c >> 8) & 255, c & 255]) / 255


def noise(h, w, size, seed, along=1.0):
    """Cloudy noise that repeats, about -1 to 1; `size` in points; `along` > 1: drawn out sideways"""
    g = np.random.default_rng(seed)
    fy, fx = np.fft.fftfreq(h)[:, None], np.fft.fftfreq(w)[None]
    k = np.exp(-((fx * size * along) ** 2 + (fy * size) ** 2) * 6)
    a = np.fft.ifft2(np.fft.fft2(g.standard_normal((h, w))) * k).real
    return np.clip(a / (a.std() * 2.5), -1, 1)


def mix(a, b, t):
    t = np.asarray(t, float)
    t = t[..., None] if t.ndim == 2 else t
    return a + (np.asarray(b, float) - a) * t


def shape(w, h, f, k=8):
    """Covered part of every point; `f(draw, k)` draws k times as large"""
    im = Image.new('L', (w * k, h * k), 0)
    f(ImageDraw.Draw(im), k)
    return np.asarray(im.resize((w, h), Image.BOX), float) / 255


def flat(colour, mask):
    a = np.zeros(mask.shape + (4,))
    a[..., :3], a[..., 3] = rgb(colour) if isinstance(colour, int) else colour, mask
    return a


def mat():
    """An inch mat: fine lines each quarter, stronger ones each inch, traces of knives. Repeats each 512 x 256 points."""
    w, h, k = 512, 256, 2
    a = np.zeros((h, w, 3)) + rgb(0x2C7461)
    a *= (1 + .022 * noise(h, w, 1, 31) + .045 * noise(h, w, 46, 32) + .03 * noise(h, w, 9, 33))[..., None]
    fine, thick = np.zeros((h, w)), np.zeros((h, w))
    fine[:, 8::16] = fine[8::16] = 1
    thick[:, 40::64] = thick[24::64] = 1
    a = mix(a, rgb(0x5E9F8C), fine * .30)
    a = mix(a, rgb(0x7DB8A5), thick * .42)
    im = Image.new('L', (w * k, h * k), 0)
    d = ImageDraw.Draw(im)
    g = np.random.default_rng(12)
    for i in range(26):
        x, y, t, l = g.uniform(0, w * k), g.uniform(0, h * k), g.normal(.5, .25) + (i % 3 == 0) * 1.6, g.uniform(20, 200)
        for ox in (-w * k, 0, w * k):
            for oy in (-h * k, 0, h * k):
                d.line((x + ox, y + oy, x + ox + l * math.cos(t), y + oy - l * math.sin(t)), fill=int(g.uniform(30, 110)), width=1)
    cuts = np.asarray(im.resize((w, h), Image.BOX), float) / 255
    a = mix(a, rgb(0x184E40), cuts * .7)
    a = mix(a, rgb(0x78B09E), np.roll(cuts, 1, 0) * .3)
    return np.clip(a, 0, 1)


def paper(colour, seed, tooth, clouds, fibres=0.0, specks=None):
    """128 x 128 points that repeat"""
    n = 128
    a = np.zeros((n, n, 3)) + rgb(colour)
    v = tooth * noise(n, n, 1.4, seed) + clouds * noise(n, n, 34, seed + 1)
    v += fibres * (noise(n, n, 1.6, seed + 2, 7) + noise(n, n, 1.6, seed + 3, 7).T) / 2
    a *= (1 + v)[..., None]
    if specks:
        g = np.random.default_rng(seed + 9)
        im = Image.new('L', (n * 4, n * 4), 0)
        d = ImageDraw.Draw(im)
        for _ in range(90):
            x, y, t, l = g.uniform(0, n * 4), g.uniform(0, n * 4), g.uniform(0, math.pi), g.uniform(4, 22)
            for ox in (-n * 4, 0, n * 4):
                for oy in (-n * 4, 0, n * 4):
                    d.line((x + ox, y + oy, x + ox + l * math.cos(t), y + oy + l * math.sin(t)), fill=int(g.uniform(50, 160)), width=2)
        a = mix(a, rgb(specks), np.asarray(im.resize((n, n), Image.BOX), float) / 255 * .5)
    return np.clip(a, 0, 1)


def label():
    """A sticker with its red frame; repeats and stretches in the middle"""
    w, h = 32, 24
    sheet = shape(w, h, lambda d, k: d.rounded_rectangle((0, 0, w * k - 1, h * k - 1), 2 * k, fill=255))
    a = np.zeros((h, w, 3)) + rgb(0xFBF7EC)
    # its cut edge: light where the lamp is, a little shade on the other side
    a[0], a[:, 0] = rgb(0xFFFFFF), rgb(0xFFFFFF)
    a[-1], a[:, -1] = rgb(0xCFC8B6), rgb(0xD9D3C2)

    def frame(d, k):
        d.rounded_rectangle((2 * k, 2 * k, (w - 2) * k - 1, (h - 2) * k - 1), 2.5 * k, outline=255, width=k)
    a = mix(a, rgb(0xC5402F), shape(w, h, frame) * .92)
    # a clear rim, so that it has soft edges when it lies askew
    out = np.zeros((h + 2, w + 2, 4))
    out[1:-1, 1:-1, :3], out[1:-1, 1:-1, 3] = a, sheet
    out[..., :3] = np.where(out[..., 3:] > 0, out[..., :3], rgb(0xE8E2D2))
    return out


def tape(seed, w=46, h=15):
    """Cellophane: clear, a little yellow, streaks along it, ends torn over teeth"""
    g = np.random.default_rng(seed)
    tooth = 2.5

    def ends(d, k):
        left = [(1.2 + (i % 2) * 1.3, i * tooth / 2) for i in range(int(h / tooth * 2) + 2)]
        right = [(w - 1.2 - ((i + seed) % 2) * 1.3, i * tooth / 2) for i in range(int(h / tooth * 2) + 2)]
        d.polygon([(x * k, y * k) for x, y in left + right[::-1]], fill=255)
    m = shape(w, h, ends)
    m[0] *= .5
    m[-1] *= .5
    y, x = np.mgrid[:h, :w]
    streak = noise(h, w, 1.6, seed + 4, 14)
    shine = np.clip(.6 * np.exp(-((y - 3.4 - .03 * x) / 1.6) ** 2) + .3 * np.exp(-((y - 10.8 + .015 * x) / 1.0) ** 2), 0, 1)
    c = np.zeros((h, w, 3)) + rgb(0xF3E6B8)
    c = mix(c, rgb(0xFFFDF2), shine * .9)
    alpha = .36 + .05 * streak + .30 * shine
    alpha[[0, -1]] += .12
    alpha += .10 * (g.uniform(size=(h, w)) > .985)
    return np.concatenate([c, (np.clip(alpha, 0, 1) * m)[..., None]], 2)


def corner(n=17):
    """Black paper, folded round the corner of a photograph; upper left"""
    def tri(d, k):
        d.polygon([(0, 0), ((n - 2.5) * k, 0), (0, (n - 2.5) * k)], fill=255)
    m = shape(n, n, tri)
    y, x = np.mgrid[:n, :n] + .5
    d = (n - 2.5 - x - y) / math.sqrt(2)
    c = np.zeros((n, n, 3)) + rgb(0x2C2A2E)
    c *= (1 + .10 * noise(n, n, 1.5, 5))[..., None]
    c = mix(c, rgb(0x6A666C), np.clip(1 - abs(d - .8) / .8, 0, 1) * .6)
    c = mix(c, rgb(0x514D54), ((x < 1) | (y < 1)) * .3)
    # the shade it throws on the photograph
    s = np.clip(1 + d / 2.2, 0, 1) * (d < .3) * .42
    a = np.clip(m + (1 - m) * s, 0, 1)
    c = np.where((m > .02)[..., None], c * 1, 0)
    return np.concatenate([c, a[..., None]], 2)


def lead():
    """The stroke of a soft pencil, 64 x 8, repeats along itself"""
    w, h = 64, 8
    y = (np.mgrid[:h, :w][0] + .5 - h / 2) / (h / 2)
    body = np.clip((1 - np.abs(y)) * 2.2, 0, 1)
    grain = .72 + .42 * noise(h, w, 1.2, 8) + .16 * noise(h, w, 7, 9)
    return np.clip(body * grain, 0, 1)


def shadow(n=40, soft=5.0):
    """Under things: dense where they stand, fading `soft` points beyond"""
    y, x = np.abs(np.mgrid[:n, :n] + .5 - n / 2)
    q = np.maximum(np.stack([x, y]) - (n / 2 - 14), 0)
    d = np.hypot(*q)
    return np.clip(1 - d / 13.0, 0, 1) ** 2 * (3 - 2 * np.clip(1 - d / 13.0, 0, 1))


# the figures of a date stamp, narrow, with straight ends: 7 x 11
FIGURES = '''
.#####. ...##.. .#####. .#####. ....##. ####### .#####. ####### .#####. .#####. ...
##...## ..###.. ##...## ##...## ...###. ##..... ##...## ##...## ##...## ##...## ...
##...## .####.. ##...## .....## ..####. ##..... ##..... .....## ##...## ##...## ...
##...## ...##.. .....## .....## ..#.##. ##..... ##..... ....##. ##...## ##...## ...
##...## ...##.. ....##. ..####. .##.##. ######. ######. ....##. .#####. ##...## ...
##...## ...##.. ...##.. .....## ##..##. .....## ##...## ...##.. ##...## .###### ...
##...## ...##.. ..##... .....## ####### .....## ##...## ...##.. ##...## .....## ...
##...## ...##.. .##.... .....## ....##. .....## ##...## ..##... ##...## .....## ...
##...## ...##.. ##..... ##...## ....##. ##...## ##...## ..##... ##...## ##...## .##
.#####. .###### ####### .#####. ....##. .#####. .#####. ..##... .#####. .#####. .##
'''


def figures(seed):
    """0 to 9 and the point: ink thicker at the edge of the rubber, thin or missing somewhere"""
    rows = [r.split(' ') for r in FIGURES.strip().split('\n')]
    out = []
    for i in range(11):
        bits = np.array([[c == '#' for c in r[i]] for r in rows], float)
        h, w = bits.shape
        big = np.kron(bits, np.ones((6, 6)))
        im = Image.new('L', ((w + 2) * 6, (h + 2) * 6), 0)
        im.paste(Image.fromarray((big * 255).astype(np.uint8)), (6, 6))
        a = np.asarray(im, float) / 255
        # printed: corners run a little round
        from PIL import ImageFilter
        soft = np.asarray(im.filter(ImageFilter.GaussianBlur(2.2)), float) / 255
        a = np.clip((soft - .40) * 5, 0, 1)
        H, W = a.shape
        # the noise in one piece over the whole date would show the seams of the figures
        v = noise(H, W, 9, seed * 31 + i) * .30 + noise(H, W, 60, seed * 17 + i) * .16
        rim = np.clip(1 - np.abs(soft - .62) * 3, 0, 1)
        a = a * np.clip(.74 + v + rim * .22, .12, 1)
        out.append(np.asarray(Image.fromarray((a * 255).astype(np.uint8)).resize((w + 2, h + 2), Image.BOX), float) / 255)
    return out


# what is printed on keys beside letters, point for point as thick as the letters of the fonts
SIGNS = dict(
    SIGN_BACK='''
....#########
...#........#
..#...#...#.#
.#.....#.#..#
#.......#...#
.#.....#.#..#
..#...#...#.#
...#........#
....#########
''', SIGN_SHIFT='''
.....#.....
....#.#....
...#...#...
..#.....#..
.#.......#.
####...####
...#...#...
...#...#...
...#...#...
...#####...
''', SIGN_SHIFTED='''
.....#.....
....###....
...#####...
..#######..
.#########.
###########
...#####...
...#####...
...#####...
...#####...
''', SIGN_ENTER='''
..........#
..........#
..........#
...#......#
..#.......#
.#........#
###########
.#.........
..#........
...#.......
''', SIGN_SPACE='''
#.............#
#.............#
#.............#
###############
''')


def sign(rows):
    return np.array([[c == '#' for c in r] for r in rows.strip().split('\n')], float)


def tick():
    """A pencil's tick, larger than its box"""
    w, h = 15, 14

    def f(d, k):
        p = [(1.6, 7.2), (3.2, 8.6), (5.0, 11.6), (6.4, 9.4), (9.0, 5.2), (13.2, 1.2)]
        for (a, b), r in zip(zip(p, p[1:]), (.75, .95, 1.0, .85, .7)):
            for t in np.linspace(0, 1, 60):
                x, y = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
                d.ellipse(((x - r) * k, (y - r) * k, (x + r) * k, (y + r) * k), fill=255)
    m = shape(w, h, f)
    return np.clip(m * (.86 + .3 * noise(h, w, 1.2, 4)), 0, 1)
