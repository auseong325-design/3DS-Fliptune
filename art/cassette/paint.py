# SPDX-License-Identifier: MIT
"""The colours of the cassette and of what lies around it. Everything is drawn here, larger than needed, and made smaller."""
import math
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter

FONTS = Path(__file__).resolve().parents[4] / 'fonts'
W, H, D = 10.04, 6.38, .87                  # ECMA-34: 100.4 x 63.8 x 8.7 mm, 12.0 at the end with the head
HX, HY = 2.125, 3.48 - H / 2                # hubs 42.5 mm apart, 34.8 mm from the open edge
K = 29                                      # points to the centimetre: as many as the lower screen shows of the label
U = lambda x: x * K + 148
V = lambda y: 94 - y * K
S = 4
SHELL, PAPER, INK = (46, 48, 53), (241, 231, 205), (34, 38, 54)
STRIPES = ((194, 62, 44), (230, 118, 52), (238, 178, 68))
HEAD, HEAD_UP = 3.4, 1.5                    # the thick part: half its width at the edge, how far it reaches up
HEAD_IN = HEAD - HEAD_UP * math.tan(math.radians(12))
LABEL = (-4.55, 2.74, 4.55, -1.36)          # left, top, right, bottom
WINDOW = (3.08, .77, .24)                   # half width, half height, corner
HOLES = ((-2.4, .55, .225), (2.4, .55, .225), (-1.4, .95, .19), (1.4, .95, .19))     # x, height above the edge, radius
SCREWS = ((-4.62, 2.8), (4.62, 2.8), (-4.62, -2.8), (4.62, -2.8), (0, -1.98))
END = 128 / K                                # so far out the other side has a paper of its own
STAR = (-4.03, -2.02)
TABS = (-3.72, 3.72)                        # write protection: middle; .62 wide, from the far edge .26 in

# places in the texture of 512 x 256 (left, top, width, height)
PACK, HUB, EDGE, SIDE = (300, 4, 100, 100), (404, 4, 68, 68), (300, 110, 208, 30), (0, 238, 512, 16)
PENCIL, SCREW, TIP, STAR_AT = (300, 146, 160, 36), (476, 4, 24, 24), (476, 34, 24, 24), (404, 76, 32, 32)
DARK, BLACK, TAPE, FELT, ROLLER, COPPER, FERRULE, RUBBER, WOOD = ((476 + 8 * (i % 4), 64 + 8 * (i // 4), 8, 8) for i in range(9))
BACK = (4, 192, 64, 40)


def mid(box):
    return box[0] + box[2] / 2, box[1] + box[3] / 2


def noise(w, h, size, seed):
    """Soft blotches of about `size` points, middle 0, about -1 to 1"""
    n = gaussian_filter(np.random.default_rng(seed).standard_normal((h, w)), size, mode='wrap')
    return n / np.abs(n).max()


def mix(a, b, t):
    return a + (np.asarray(b, float) - a) * np.clip(t, 0, 1)[..., None]


def font(name, size):
    return ImageFont.truetype(str(FONTS / f'{name}.ttf'), size)


def small(im, k=S):
    return np.asarray(im.resize((im.width // k, im.height // k), Image.BOX)).astype(float)


def print_(text, k=8):
    """The bold round print of tape labels, 15 points high: opacity 0..1"""
    w, h, t, gap = 9.5, 15, 2.9, 2.2
    ims = []
    for c in text:
        cw = 5.2 if c == '1' else w
        im = Image.new('L', (round(cw * k), h * k), 0)
        d = ImageDraw.Draw(im)
        loop = lambda x0, y0, x1, y1, q, v=255: d.rounded_rectangle([i * k for i in (x0, y0)] + [i * k - 1 for i in (x1, y1)], q * k, outline=v, width=round(t * k))
        line = lambda *p: d.line([v * k for v in p], fill=255, width=round(t * k))
        cut = lambda *p: d.rectangle([v * k for v in p], fill=0)
        if c in '069':
            loop(0, 0, w, h, 4.4)
            if c == '6':
                cut(w - t - .1, 4.4, w, 8)
                loop(0, 5.8, w, h, 4.4)
            if c == '9':
                cut(0, h - 8, t, h - 4.4)
                loop(0, 0, w, h - 5.8, 4.4)
        elif c == '8':
            loop(.4, 0, w - .4, 8.4, 3.9)
            loop(0, 6, w, h, 4.2)
        elif c == '1':
            line(cw - t / 2, 0, cw - t / 2, h)
            d.polygon([v * k for v in (0, 2.4, cw - t, 0, cw - t + .2, 3.2, 0, 5.4)], fill=255)
        elif c == '2':
            loop(0, 0, w, 9.6, 4.4)
            cut(0, 4.8, w - 4.4, 9.7), cut(0, 4.8, t + .2, 9.7)
            d.polygon([v * k for v in (w - 4.6, 6.6, w - .6, 7.4, 3.9, h - t + .1, 0, h - t + .1)], fill=255)
            d.rectangle([0, (h - t) * k, w * k, h * k], fill=255)
        elif c == 'N':
            line(t / 2, 0, t / 2, h), line(w - t / 2, 0, w - t / 2, h)
            d.polygon([v * k for v in (0, 0, t, 0, w, h, w - t, h)], fill=255)
        elif c == 'R':
            loop(0, 0, w, 9.2, 4)
            line(t / 2, 0, t / 2, h)
            d.rectangle([0, 0, 4 * k, t * k], fill=255), d.rectangle([0, (9.2 - t) * k, 4 * k, 9.2 * k], fill=255)
            d.polygon([v * k for v in (3.6, 8, 6.8, 8, w + .2, h, w - 3.1, h)], fill=255)
        ims.append(im)
    out = Image.new('L', (math.ceil(sum(i.width / k for i in ims) + gap * (len(ims) - 1)) * k, h * k), 0)
    x = 0
    for i in ims:
        out.paste(i, (round(x), 0))
        x += i.width + gap * k
    return np.asarray(out.resize((out.width // k, h), Image.BOX)).astype(float) / 255


def face(letter='A'):
    """The front as seen straight on; the other side has the same one with another letter"""
    w, h = 300, 190
    im = Image.new('RGB', (w * S, h * S), SHELL)
    d = ImageDraw.Draw(im)
    b = lambda x0, y0, x1, y1: tuple(round(v * S) for v in (U(x0), V(y0), U(x1), V(y1)))
    l, t, r, u = LABEL
    # the shallow bed of the label, then the paper
    d.rounded_rectangle(b(l - .07, t + .07, r + .07, u - .07), .25 * K * S, fill=(30, 31, 35))
    d.rounded_rectangle(b(l, t, r, u), .2 * K * S, fill=PAPER)
    y = V(u + .20)
    for i, c in enumerate(STRIPES[::-1]):
        d.rectangle((U(l) * S, round(y - 5 * (i + 1)) * S, U(r) * S - 1, round(y - 5 * i) * S - 1), fill=c)
    d.rounded_rectangle((round(U(l + .15)) * S, 21 * S, round(U(l + .15)) * S + 18 * S - 1, 41 * S - 1), 2 * S, fill=(30, 30, 34))
    d.line((round(U(-3.62)) * S, 57.5 * S, U(4.32) * S, 57.5 * S), fill=(178, 169, 148), width=S)
    d.fontmode = '1'
    text = lambda x, y, s, k, c: d.text((round(U(x)) * S, round(V(y)) * S), s, font=font('Galmuri11-Bold', 12 * k * S), fill=c, anchor='mm')
    text(l + .15 + 9 / K, V(0) / K - 31 / K, letter, 1, (244, 240, 226))
    wx, wy, wr = WINDOW
    d.rounded_rectangle(b(-wx - .17, HY + wy + .17, wx + .17, HY - wy - .17), (wr + .15) * K * S, fill=(25, 25, 29))
    a = small(im)
    nr = print_('NR')
    nx, ny = round(U(3.90) - nr.shape[1] / 2), round(V(HY) - 7.5)
    a[ny:ny + 15, nx:nx + nr.shape[1]] = mix(a[ny:ny + 15, nx:nx + nr.shape[1]], INK, nr)
    yy, xx = np.mgrid[:h, :w] + .5
    x, y = (xx - U(0)) / K, (V(0) - yy) / K
    paper = (np.abs(a - np.array(SHELL)).sum(2) > 60) & (x > l) & (x < r) & (y < t) & (y > u)
    # paper has a tooth and one corner that has seen the sun; plastic is a little uneven
    a = a * (1 + np.where(paper, .012 * noise(w, h, .7, 1) + .018 * noise(w, h, 9, 2), .05 * noise(w, h, .8, 3) + .07 * noise(w, h, 14, 4)))[..., None]
    sun = np.clip(1 - np.hypot((x - 4.4) / 4.2, (y - 2.7) / 2.2), 0, 1) * paper
    a *= 1 - sun[..., None] * np.array((.02, .06, .17))
    worn = np.clip(1 - np.hypot((x - 4.6) / .5, (y - u) / .35), 0, 1) * paper
    a = mix(a, (252, 246, 230), worn * .7)
    # the raised part: lighter from grinding, with a dark line where it meets the shell
    foot = (y + H / 2) / HEAD_UP
    head = np.abs(x) < HEAD - np.clip(foot, 0, 1) * (HEAD - HEAD_IN)
    head &= foot < 1
    a = np.where(head[..., None], a * (1.24 + .10 * foot[..., None]), a)
    line = head & (gaussian_filter(head.astype(float), .8) < .93) & (y > .02 - H / 2)
    a = mix(a, (128, 130, 134), line * (.42 + .3 * noise(w, h, 3, 6)))
    edge = gaussian_filter(head.astype(float), 1.6)
    a = np.where(head[..., None], a, a * (1 - .55 * edge[..., None]))
    # shade under the frame of the window and around the screws
    o = wr + .15                                # its corners are round
    qx, qy = np.abs(x) - (wx + .17 - o), np.abs(y - HY) - (wy + .17 - o)
    q = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - o
    a *= 1 - (.30 * np.exp(-np.clip(q, 0, 9) / .07) * np.clip(.5 + q * K, 0, 1))[..., None]
    for sx, sy in SCREWS:
        rr = np.hypot(x - sx, y - sy)
        a *= 1 - (.6 * np.exp(-np.clip(rr - .19, 0, 9) / .05))[..., None]
    for tx in TABS:                             # the hole that a tongue closes
        q = np.maximum(np.abs(x - tx) - .31, H / 2 - .27 - y)
        a *= 1 - (.72 * np.clip(.5 - q * K / 1.5, 0, 1) * (y < H / 2 - .02))[..., None]
    # where hands have held it the corners are pale
    rim = np.minimum(W / 2 - np.abs(x), H / 2 - np.abs(y))
    near = np.exp(-np.clip(np.hypot(np.abs(x) - W / 2, np.abs(y) - H / 2) - .5, 0, 9) / .8)
    rub = np.clip(noise(w, h, 2.2, 7) * .8 + .15 + near * .5, 0, 1) * np.clip(1 - rim / .13, 0, 1) * ~paper
    a = mix(a, (150, 146, 136), rub * .55)
    return np.clip(a, 0, 255)


def label_b():
    """The paper of the other side from END to END, 256 x 128 points; its narrow ends are those of the first side"""
    x, y = round(U(-END)), round(V(LABEL[1]))
    a = face('B')[y:, x:x + 256]
    return np.pad(a, ((0, max(0, 128 - len(a))), (0, 0), (0, 0)), 'edge')[:128] / 255


def pack():
    """The side of the wound tape: thousands of layers, a few stand out"""
    n = PACK[2]
    yy, xx = (np.mgrid[:n, :n] + .5) / n * 2 - 1
    r, a = np.hypot(xx, yy), np.arctan2(yy, xx)
    g = np.random.default_rng(12)
    ring = np.interp(r * 1.02, np.linspace(0, 1.45, 90), gaussian_filter(g.standard_normal(90), .7))
    k = 1 + .10 * ring + .05 * np.sin(a * 3 + r * 5) + .04 * np.sin(a * 5 - r * 9 + 1) + .02 * noise(n, n, .7, 13)
    c = np.array((92, 58, 40)) * k[..., None]
    c = mix(c, (128, 84, 58), np.exp(-((r - .72) / .012) ** 2) * .7)          # one layer wound looser than the rest
    return mix(c, (44, 26, 18), np.clip((r - .95) / .05, 0, 1) * .6)


def hub():
    n, k = HUB[2], 6
    im = Image.new('RGB', (n * k, n * k), (226, 222, 208))
    d = ImageDraw.Draw(im)
    c, cm = n * k / 2, n * k / 2 / 1.11                                         # the flange has a radius of 10.85 mm
    at = lambda r, a: (c + r * cm * math.cos(math.radians(a)), c - r * cm * math.sin(math.radians(a)))
    d.ellipse((*at(1.41, 135), *at(1.41, -45)), outline=(188, 183, 168), width=k)
    for a in range(0, 360, 60):                                                 # ribs, and the wedge that holds the end of the tape
        d.line((*at(.6, a + 30), *at(.98, a + 30)), fill=(186, 181, 166), width=round(.07 * cm))
        d.line((*at(.6, a + 31.5), *at(.98, a + 31)), fill=(240, 237, 226), width=round(.03 * cm))
    d.polygon([at(.72, 74), at(1.09, 78), at(1.09, 102), at(.72, 106)], fill=(204, 199, 184), outline=(150, 145, 132))
    a = small(im, k)
    return a * (1 + .02 * noise(n, n, 1, 5))[..., None]


def side():
    """All around the edge: bevel, side with the seam of the two halves, bevel"""
    _, _, w, h = SIDE
    v = np.arange(h)[:, None] * np.ones((1, w))
    a = np.array(SHELL) * (1 + .05 * noise(w, h, 1, 8) + .05 * noise(w, h, 12, 9))[..., None]
    # both halves take the upper rows: the line where they meet, and the lip beside it that catches the light
    a[[7, 8]] *= .28
    a[[6, 9]] *= 1.45
    # the two tongues of the write protection, cut free on three sides; both belong to the front half and hide the seam
    around = W + 2 * H + W - 2 * HEAD - (8 - 2 * math.pi) * .36
    for x in TABS:
        c = round(w * (.5 + x / around))
        a[4:12, c - 7:c + 7] = np.array(SHELL) * .16
        a[5:11, c - 5:c + 5] = np.array(SHELL) * 1.25
        a[5:11, c - 5] = a[5:11, c + 4] = np.array(SHELL) * 1.7
    a[[2, 3, 12, 13]] *= 1.75                   # the bevel is rubbed smooth
    rub = np.clip(gaussian_filter(np.random.default_rng(10).standard_normal(w), 7, mode='wrap') * 7 + .25, 0, 1)
    rub = np.maximum(rub * .8, np.clip(noise(w, h, 1.5, 11) * 1.4, 0, 1) * .5)
    bevel = np.where((v < 3) | (v > 12), 1., np.where((v < 4) | (v > 11), .4, 0))
    return mix(a, (168, 163, 150), rub * bevel * .62)


def edge():
    """The open edge, seen from below; the holes are cut out of the shape"""
    _, _, w, h = EDGE
    a = np.array(SHELL) * (1.12 + .05 * noise(w, h, .8, 14) + .05 * noise(w, h, 9, 15))[..., None]
    a[h // 2 - 1] *= .4
    a[h // 2] *= 1.35
    rub = np.clip(noise(w, h, 2, 16) * 1.2 + .1, 0, 1)
    v = np.abs(np.arange(h) - h / 2 + .5)[:, None]
    return mix(a, (160, 156, 144), rub * np.clip((v - 12.5) / 2, 0, 1) * .6)


def pencil():
    """Six sides beside each other from the point to the end, 5.6 cm of paint"""
    _, _, w, h = PENCIL
    a = np.zeros((h, w, 3)) + np.array((240, 180, 42))
    for i in range(6):
        t = (np.arange(h // 6) + .5) / (h // 6) * 2 - 1
        a[i * 6:i * 6 + 6] *= (1 + .05 * (1 - np.abs(t)))[:, None, None]
        a[i * 6] = a[i * 6] * .55 + np.array((255, 220, 130)) * .45             # the paint is thin on the edges
    a *= (1 + .025 * noise(w, h, 1.2, 17) + .03 * noise(w, h, 10, 18))[..., None]
    bite = np.clip(noise(w, h, 1.6, 19) * 3 - 1.35, 0, 1) * np.clip((np.arange(w) - w * .6) / (w * .3), 0, 1)
    a = mix(a, (224, 188, 134), bite)                                            # somebody chews on it
    a[:, -7:-4] = np.array((92, 120, 86))
    return a


def tip():
    n = TIP[2]
    x = np.arange(n) / n
    a = np.zeros((n, n, 3)) + np.array((231, 196, 146))
    a *= (1 + .10 * np.sin(np.arange(n) * 2.1 + 3 * x)[:, None] * (.4 + .6 * x) + .04 * noise(n, n, 1, 20))[..., None]
    a[:, :6] = np.array((58, 58, 66))
    return a


def screw():
    n, k = SCREW[2], 8
    im = Image.new('RGB', (n * k, n * k), (150, 153, 158))
    d = ImageDraw.Draw(im)
    c = n * k / 2
    d.ellipse((c - 11 * k, c - 11 * k, c + 11 * k, c + 11 * k), outline=(108, 111, 118), width=k)
    for a, b in ((2, 7), (7, 2)):
        d.rectangle((c - a * k, c - b * k, c + a * k, c + b * k), fill=(62, 64, 72))
    for a, b in ((1, 6), (6, 1)):
        d.rectangle((c - a * k, c - b * k, c + a * k, c + b * k), fill=(36, 37, 43))
    return small(im, k)


def star():
    """A sticker: paper around, yellow inside"""
    n, k = STAR_AT[2], 8
    im = Image.new('RGB', (n * k, n * k), (252, 249, 240))
    d = ImageDraw.Draw(im)
    p = [(n * k / 2 + math.sin(math.pi / 5 * i) * r * n * k / 2, n * k / 2 - math.cos(math.pi / 5 * i) * r * n * k / 2)
         for i, r in ((i, .80 if i % 2 == 0 else .42) for i in range(10))]
    d.polygon(p, fill=(247, 194, 58))
    d.polygon(p[:6] + [(n * k / 2, n * k / 2)], fill=(251, 209, 92))
    return small(im, k)


def atlas():
    a = np.zeros((256, 512, 3)) + np.array(SHELL)
    f = face()
    a[:190, :300] = f
    for box, im in ((PACK, pack()), (HUB, hub()), (EDGE, edge()), (SIDE, side()), (PENCIL, pencil()), (SCREW, screw()), (TIP, tip()),
                    (STAR_AT, star())):
        x, y, w, h = box
        a[y:y + h, x:x + w] = im
    a[236:238], a[254:256] = a[238], a[253]
    for box, c in ((DARK, (24, 24, 28)), (BLACK, (25, 25, 29)), (TAPE, (96, 62, 44)), (FELT, (196, 170, 128)), (ROLLER, (226, 224, 214)),
                   (COPPER, (198, 140, 84)), (FERRULE, (150, 156, 160)), (RUBBER, (226, 112, 112)), (WOOD, (206, 170, 122))):
        x, y, w, h = box
        a[y:y + h, x:x + w] = c
    x, y, w, h = BACK
    a[y:y + h, x:x + w] = np.array(SHELL) * (1 + .05 * noise(w, h, .8, 21) + .06 * noise(w, h, 9, 22))[..., None]
    return np.clip(a, 0, 255) / 255


def pane():
    """The clear window: a breath of grey, a scale printed on it. 192 x 48 points of 256 x 64, the middle at (96, 24)"""
    im = Image.new('RGBA', (256 * S, 64 * S), (52, 62, 68, 74))
    d = ImageDraw.Draw(im)
    d.fontmode = '1'
    ink = (238, 238, 232, 235)
    for i in range(-5, 6):
        x = 96 + i * 7
        d.rectangle((x * S, 5 * S, (x + 1) * S - 1, (13 if i % 5 == 0 else 9) * S - 1), fill=ink)
    a = np.asarray(im.resize((256, 64), Image.BOX)).astype(float)
    return a / 255


def room():
    """What gloss mirrors: a mirror ball in a room with one tall window on the left above, a lamp far right, a floor"""
    n = 64
    yy, xx = (np.mgrid[:n, :n] + .5) / n * 2 - 1
    y = -yy
    a = np.zeros((n, n, 3)) + np.array((.10, .11, .13))
    a = mix(a, (.30, .32, .36), np.clip(y * .9 + .1, 0, 1))
    a = mix(a, (.05, .05, .05), np.clip(-y * 1.6 - .2, 0, 1))
    for x0, x1, y0, y1 in ((-.62, -.38, .30, .72), (-.33, -.09, .34, .78)):       # two panes
        d = np.maximum(np.maximum(x0 - xx, xx - x1), np.maximum(y0 - y, y - y1))
        a = mix(a, (1., .98, .92), np.clip(.5 - d * 22, 0, 1))
    a += (np.array((.30, .22, .12)) * np.exp(-((xx - .74) ** 2 + (y - .1) ** 2) / .02)[..., None])
    return np.clip(a, 0, 1)


def mat():
    """A cutting mat, 20 cm to a side, which repeats: lines each centimetre, heavier ones each five, traces of knives"""
    n, k = 512, 2
    s = n * k / 20
    im = Image.new('RGB', (n * k, n * k), (0, 0, 0))
    d = ImageDraw.Draw(im)
    for i in range(20):
        v = round(i * s)
        w = 3 if i % 5 == 0 else 2
        for q in ((v - w // 2, 0, v - w // 2 + w - 1, n * k), (0, v - w // 2, n * k, v - w // 2 + w - 1)):
            d.rectangle(q, fill=(255, 0, 0) if i % 5 == 0 else (110, 0, 0))
    lines = np.asarray(im.resize((n, n), Image.BOX)).astype(float)[..., 0] / 255
    im = Image.new('L', (n * 2, n * 2), 0)
    d = ImageDraw.Draw(im)
    g = np.random.default_rng(31)
    for i in range(46):
        x, y, a, l = *g.uniform(0, n * 2, 2), g.normal(.5, .25) + (i % 3 == 0) * 1.6, g.uniform(20, 260)
        for ox in (-n * 2, 0, n * 2):
            for oy in (-n * 2, 0, n * 2):
                d.line((x + ox, y + oy, x + ox + l * math.cos(a), y + oy - l * math.sin(a)), fill=int(g.uniform(40, 130)), width=1)
    cuts = np.asarray(im.resize((n, n), Image.BOX)).astype(float) / 255
    a = np.zeros((n, n, 3)) + np.array((44, 116, 97))
    a *= (1 + .035 * noise(n, n, 1, 32) + .06 * noise(n, n, 40, 33) + .03 * noise(n, n, 8, 34))[..., None]
    a = mix(a, (112, 178, 156), lines * .62)
    a = mix(a, (24, 78, 64), cuts * .8)
    a = mix(a, (120, 176, 158), np.roll(cuts, 1, 0) * .35)
    return np.clip(a, 0, 255) / 255


def marks():
    """Small things in one colour, opacity only"""
    out = {}
    for n in (60, 90, 120, 180):                # on the label
        out[f'NUM{n}'] = np.pad(print_(str(n)), 1)
    k = 8
    def shape(w, h, *what):
        im = Image.new('L', (w * k, h * k), 0)
        d = ImageDraw.Draw(im)
        for kind, *a in what:
            {'disc': lambda: d.ellipse([v * k for v in a], fill=255), 'box': lambda: d.rectangle([a[0] * k, a[1] * k, a[2] * k - 1, a[3] * k - 1], fill=255),
             'poly': lambda: d.polygon([(x * k, y * k) for x, y in zip(a[::2], a[1::2])], fill=255)}[kind]()
        return im.resize((w, h), Image.BOX)
    out['DISC'] = shape(20, 20, ('disc', 0, 0, 20, 20))
    out['PAUSE'] = shape(8, 8, ('box', 0, 0, 3, 8), ('box', 5, 0, 8, 8))
    out['PLAY'] = shape(8, 10, ('poly', 0, 0, 8, 5, 0, 10))
    out['ARROW'] = shape(7, 11, ('poly', 7, 0, 7, 11, 0, 5.5))
    return out


def plates():
    """Rounded pieces of any size: (picture, corner)"""
    k, out = 8, {}
    for name, n, radius in (('ROUND', 12, 4), ('CARD', 8, 1.5)):
        im = Image.new('L', (n * k, n * k), 0)
        ImageDraw.Draw(im).rounded_rectangle((0, 0, n * k - 1, n * k - 1), radius * k, fill=255)
        out[name] = (im.resize((n, n), Image.BOX), n // 2 - 1)
    im = Image.new('L', (24, 24), 0)
    ImageDraw.Draw(im).rounded_rectangle((6, 6, 17, 17), 3, fill=255)
    out['SOFT'] = (np.clip(gaussian_filter(np.asarray(im).astype(float) / 255, 2.2), 0, 1), 10)
    return out


def shadows():
    """Soft shadows, opacity only: of the shell (4 points to the centimetre, 3 cm of room around) and of a rod"""
    k, room_ = 5, 1.6
    w, h = round((W + 2 * room_) * k), round((H + 2 * room_) * k)
    im = Image.new('L', (w * 4, h * 4), 0)
    ImageDraw.Draw(im).rounded_rectangle([v * k * 4 for v in (room_, room_, room_ + W, room_ + H)], .35 * k * 4, fill=255)
    a = np.asarray(im).astype(float) / 255
    a = np.maximum(gaussian_filter(a, .60 * k * 4) * .75, gaussian_filter(a, .16 * k * 4))
    a = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).resize((w, h), Image.BOX)).astype(float) / 255
    y, x = np.mgrid[:16, :32]
    rod = np.clip(1 - np.hypot(y + .5 - 8, np.clip(x + .5 - 22, 0, 32) * .8) / 7.5, 0, 1)      # a round end on the right
    return dict(SHADE=a, ROD=rod * rod * (3 - 2 * rod))


if __name__ == '__main__':
    import sys
    Image.fromarray((atlas() * 255).astype(np.uint8)).resize((1536, 768), Image.NEAREST).save(sys.argv[1])
