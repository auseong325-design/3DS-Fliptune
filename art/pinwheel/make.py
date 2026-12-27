# SPDX-License-Identifier: MIT
"""Makes assets/pinwheel.ftg:   bash tools/newtoy.sh pinwheel
A quarter of a 15 cm sheet: 7.5 cm square, cut from the corners towards the middle, every second point brought over to the pin.
Half the diagonal, 5.30 cm, is the radius of the wheel (head of crates/toys/src/pinwheel.rs). A stick of 5 mm, a pin with a bead
of 8 mm, a small bead as a bearing behind the paper. Centimetres. The wheel turns about z; the stick lies behind it along y.

Paper bends but does not stretch: a point that is brought over is a cylinder, one curve, solved below."""
import math
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, rotate
from scipy.optimize import fsolve
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, block, shade, tube, turned
from stuff import Paint
from toy import PAD, Skin, Toy

toy = Toy('pinwheel')
SIDE, L = 7.5, 7.5 / 2 ** .5
STICK, TOP, LOW, WOOD = -.95, .62, -11.7, .25           # its middle behind the paper, its ends, its radius
HUB = (.44, .48, .52, .56)                              # four points on one pin, one on the other
OVER, THICK = .26, .03                                  # how far a point reaches past the pin; paper with both of its sides

# 1. The papers. Each is one sheet with two sides; both lie beside each other in a picture of their own.
CM = 33
CORE, PENCIL, RED = (250, 247, 236), (56, 56, 68), (204, 52, 46)
KIT = ((214, 72, 58), (238, 188, 62), (82, 152, 112), (62, 128, 184))


def sheet(colour, seed):
    return Paint(SIDE, SIDE, CM, colour, seed)


def vane(p, k, behind=False):
    """u towards the point that is brought over and v towards the flat one of vane k, for each dot of the picture"""
    x = -p.x if behind else p.x
    a = math.radians(45 + 90 * k)
    return x * math.cos(a) + p.y * math.sin(a), -x * math.sin(a) + p.y * math.cos(a)


def cut(p, wide=.05):
    """The white core of the paper where the scissors went and along its rim, a little uneven"""
    d = np.minimum(np.abs(p.x - p.y), np.abs(p.x + p.y)) / 2 ** .5
    d = np.where(np.hypot(p.x, p.y) > 1.5, d, 9)
    d = np.minimum(d, SIDE / 2 - np.maximum(np.abs(p.x), np.abs(p.y)))
    p.lay(np.clip(1 - (d - wide * .4) / wide, 0, 1), CORE, .8)
    return p.grain(.014, .022)


def along(p, k, tip, off, text, colour, font='Galmuri9', size=1, k_=1.):
    """Print beside the cut of vane k that stays flat and in sight, from its tip towards the pin"""
    a = math.radians(45 + 90 * k)
    u, v = off, L - tip
    p.text(u * math.cos(a) - v * math.sin(a), u * math.sin(a) + v * math.cos(a), text, font, size, colour, 'lm', 90 * k - 45, k_)


def kit():
    """Out of a bag from the stationer's: four colours, dashed lines to cut along, dots on the back"""
    a, b = sheet(CORE, 3), sheet((246, 239, 220), 4)
    for k, c in enumerate(KIT):
        u, v = vane(a, k)
        a.lay(np.clip(.5 + (np.minimum(u, v) - .085) * CM, 0, 1) * (1 - a.rim(.03)), c)
        u, v = vane(b, k, True)
        i = np.round(u / .62)
        q = v - .31 * (np.abs(i) % 2)
        d = np.hypot(u - i * .62, q - np.round(q / .62) * .62)
        b.lay(np.clip(.5 - (d - .15) * CM, 0, 1) * (np.minimum(u, v) > .1), c, .95)
    for k, off in enumerate((.05, -.03, .02, -.06)):     # nobody cuts exactly on the line
        t = math.radians(45 + 90 * k)
        c, s = math.cos(t), math.sin(t)
        for r in np.arange(1.5, 5.2, .26):
            a.line([(r * c - off * s, r * s + off * c), ((r + .14) * c - off * s, (r + .14) * s + off * c)], .035, (96, 92, 98))
    for k, text in enumerate(('No. 8', 'MADE IN KOREA', '100원', '75 x 75 mm')):
        along(a, k, .72, .34, text, CORE, 'Galmuri11-Bold', k_=.95)
    return a, b


def flowers():
    """Folding paper with a pattern, one colour on the back"""
    a, b = sheet((52, 72, 122), 5), sheet((222, 128, 112), 6)
    pitch = .94
    row = np.round(a.y / (pitch / 2))
    x = a.x - pitch / 2 * (np.abs(row) % 2)
    dx, dy = x - np.round(x / pitch) * pitch, a.y - row * pitch / 2
    r, t = np.hypot(dx, dy), np.arctan2(dy, dx)
    a.lay(np.clip(.5 - (r - .175 - .055 * np.cos(5 * t + row)) * CM, 0, 1), (240, 226, 196))
    a.lay(np.clip(.5 - (r - .075) * CM, 0, 1), (222, 96, 78))
    return a, b


def sums():
    """A page of an exercise book, marked by the teacher"""
    def page(seed, rows, mark):
        p = sheet((241, 236, 219), seed)
        for i in np.arange(-3.5, 3.6, .5):
            p.line([(i, -4), (i, 4)], .03, (150, 188, 208), .8)
            p.line([(-4, i), (4, i)], .03, (150, 188, 208), .8)
        for x, y, s, right in rows:
            p.text(x, y, s, 'NanumPen', 1.9, PENCIL, 'lm', 2)
            if right:
                a = np.radians(np.linspace(70, 420, 30))
                p.line([(x - .1 + .34 * math.cos(t), y + .30 * math.sin(t)) for t in a], .055, RED, .9)
            else:
                p.line([(x - .45, y - .32), (x + .25, y + .34)], .06, RED, .9)
        return p.text(*mark, 'NanumPen', 3.4, RED, 'mm', 8)
    a = page(7, [(-2.9, 2.7, '7 × 8 = 56', 1), (.6, 2.75, '9 × 6 = 54', 1), (-3.0, 1.2, '12 × 4 = 48', 1), (.9, 1.1, '6 × 7 = 43', 0),
                 (-2.9, -.9, '8 × 8 = 64', 1), (.8, -.8, '36 ÷ 9 = 4', 1), (-3.0, -2.6, '5 × 13 = 65', 1), (.7, -2.7, '72 ÷ 8 = 9', 1)],
             (2.7, 1.9, '80'))
    b = page(8, [(-3.0, 2.6, '15 + 27 = 42', 1), (.8, 2.6, '81 - 36 = 45', 1), (-2.8, .8, '64 + 19 = 83', 1), (.9, -.6, '50 - 23 = 37', 0),
                 (-3.0, -1.2, '28 + 35 = 63', 1), (.6, -2.6, '90 - 42 = 48', 1), (-2.8, -2.8, '17 + 17 = 34', 1)], (-1.7, 1.8, '90'))
    return a, b


def music():
    """A leaf of an old book for the piano"""
    def leaf(seed, words):
        p, g = sheet((236, 224, 194), seed), np.random.default_rng(seed)
        ink = (52, 46, 46)
        for y in (3.0, 1.55, .1, -1.35, -2.8):
            for i in range(5):
                p.line([(-4, y - .18 * i + .36), (4, y - .18 * i + .36)], .028, ink, .62)
            for x in (-2.35, .15, 2.6):
                p.line([(x, y - .36), (x, y + .36)], .04, ink, .8)
            x, before = -3.5, None
            while x < 3.6:
                n = int(g.integers(-3, 5))
                at, up = (x, y + .09 * n), n < 1
                p.lay(p.mask(lambda d, q: d.ellipse([q(at[0] - .125, at[1] + .088), q(at[0] + .125, at[1] - .088)], 255)), ink, .95)
                s = (x + .11 if up else x - .11, at[1] + (.55 if up else -.55))
                p.line([(s[0], at[1]), s], .035, ink, .9)
                if before and before[1] == up and g.random() < .6:
                    p.line([before[0], s], .085, ink, .92)
                    before = None
                else:
                    before = (s, up)
                x += float(g.choice([.42, .42, .62]))
        for x, y, w, size in words:
            p.box(x - .1, y - .2, x + .16 * size * len(w), y + .2, (236, 224, 194), .1, .9)
            p.text(x, y, w, 'Galmuri11-Bold' if size > 1 else 'Galmuri9', 1, ink, 'lm', 0, .9)
        return p.lay(p.rim(1.4) ** 2, (196, 164, 112), .35)
    return leaf(9, [(-3.3, 2.28, 'dolce', 1), (.4, -.6, 'cresc.', 1)]), leaf(10, [(-3.2, .85, 'RONDO', 1.2), (.7, 2.28, 'a tempo', 1)])


SHEETS, FRONT, BACK = [], None, None
for i, make in enumerate((kit, flowers, sums, music)):
    both = [cut(p).done() for p in make()]
    n = both[0].shape[0]
    im = np.zeros((256, 512, 3))
    skins = []
    for j, p in enumerate(both):
        x = PAD + 256 * j
        im[PAD:PAD + n, x:x + n] = p
        im[:, x - PAD:x + 256 - PAD] = np.pad(p, ((PAD, 256 - n - PAD), (PAD, 256 - n - PAD), (0, 0)), 'edge')
        skins.append(Skin((x, PAD, n, n), (512, 256), CM, (0, 0)))
    (FRONT, BACK) = skins
    SHEETS.append(im / 255)
    toy.picture(f'PAPER{i}', im / 255, 'etc1', mips=True)

# 2. The stick and what holds the wheel
long = TOP - LOW
wood = Paint(long, 1.57, 22, (206, 168, 114), 11).brushed(.10, (30, .8)).grain(.03, .06)
wood.lay(np.clip(1 - np.abs(wood.x + 3.2) / 3.4, 0, 1) ** .7, (150, 112, 72), .30)        # where hands have held it
wood.scratches(26, (120, 84, 50), (.3, 1.4), .5)
for y in (.39, -.39):                                   # where the pin goes through it has split
    wood.line([(-(TOP + LOW) / 2 - .5, y), (long / 2, y + .02)], .03, (96, 66, 40), .55).disc(-(TOP + LOW) / 2, y, .065, (52, 36, 26))
tape = (226, 206, 152)
flag = Paint(2.5, .9, 29, tape, 12).grain(.02, .05)
for x in (0, .035):                                     # a thick pen
    flag.text(-1.0 + x, .02, '3-2 민아', 'NanumPen', 2.1, (44, 48, 96), 'lm', 1)
flag.lay(flag.rim(.05), (196, 172, 116), .5)
straw = Paint(long, 1.76, 14, (246, 243, 236), 15)      # a drinking straw: a red stripe goes round it
straw.lay(np.clip(.5 + (.17 - np.abs((straw.x / 1.76 - straw.y / 1.76) % 1 - .5)) * 24, 0, 1), (206, 66, 58)).grain(.01, .015)
s = toy.skins((512, 64), WOOD=wood, STRAW=straw, HOLE=(96, 40, 38), FLAG=flag, TAPE=Paint(1, 1, 12, tape, 13).grain(.02, .06), AMBER=Paint(1, 1, 12, (190, 146, 78), 14).grain(.02, .1),
              END=(196, 158, 106), BEAD=(206, 46, 44), SMALL=(238, 190, 66), STEEL=(168, 172, 180))
flat = lambda skin: lambda *_: skin.flat
down = lambda path: [(0, y, STICK) for y in path]
stick = tube(down((LOW, LOW + .03, -10.5, -8.4, -6.2, -4.6, -3, -1.6, -.6, .1, TOP - .03, TOP)), [.20] + [WOOD] * 10 + [.20], 10,
             lambda t, a: s.WOOD.part(t, a), gloss=.25)
# split at the pin and held together with tape; a strip with class and name further down
stick += tube(down((-1.25, -.42)), WOOD + .012, 10, lambda t, a: s.AMBER.part(a, t), gloss=.8)
FLAG = -8.3
stick += tube(down((FLAG - .44, FLAG + .44)), WOOD + .014, 10, lambda t, a: s.TAPE.part(a, t), gloss=.12)
name = block(2.5, .88, .05, .02, lambda f, x, y: s.FLAG(x, y) if f == 'front' else s.TAPE.flat, bevel=.012, k=1, gloss=.12)
stick += name.at(T(1.27, FLAG, STICK + .03) @ R('y', 11.8))                    # its end lies on the mat
# The straw, of 5.6 mm: one looks into it at the end. Its place in the middle is that of the wood.
DEEP = STICK - .005
cane = tube([(0, y, DEEP) for y in (LOW, -9.4, -7, -4.6, -2.2, TOP - .1, TOP + .1)], .28, 12, lambda t, a: s.STRAW.part(t, a), gloss=.75)
for y, e in ((LOW, 90), (TOP + .1, -90)):               # a rim, and a dark floor a little way in
    cane += turned([(.265, -.06), (.286, 0), (.235, -.004), (.225, -.5), (0, -.5)], 12, lambda i, *_: s.STRAW.flat if i < 2 else s.HOLE.flat, hard=(1, 2, 3), gloss=.3).at(T(0, y, DEEP) @ R('x', e))

pin = turned([(0, -1.21), (.03, -1.18), (.045, -1.1), (.045, .8)], 6, flat(s.STEEL), gloss=1.)
bead = ball(.41, 16, 8, flat(s.BEAD), gloss=.9).at(T(0, 0, .985))
pin += turned([(0, -.69), (.20, -.68), (.30, -.55), (.32, -.38), (.28, -.18), (.16, -.07), (0, -.06)], 10, flat(s.SMALL), gloss=.7)


# 3. The wheel
def curve(hub, bend=4.75, n=17):
    """The way of a point, from the middle outwards and back over it to the pin: places u on the paper with x, z and the normal"""
    q = np.linspace(0, L, 600)

    def run(p):
        t = np.clip((q - p[0]) / (bend - p[0]), 0, 1)
        a = p[1] * t * t * (3 - 2 * t)
        x, z = (np.concatenate([[0], np.cumsum((f(a[1:]) + f(a[:-1])) / 2 * q[1])]) for f in (np.cos, np.sin))
        return x, z, a
    p = fsolve(lambda p: (run(p)[0][-1] + OVER, run(p)[1][-1] - hub), (1.2, 3.4))
    x, z, a = run(p)
    far = np.cumsum(np.abs(np.gradient(a)) + np.gradient(q) * .28)
    i = np.searchsorted(far / far[-1], np.linspace(0, 1, n)).clip(0, 599)
    i[0], i[-1] = 0, 599
    return np.stack([q[i], x[i], z[i], -np.sin(a[i]), np.cos(a[i])], 1)


def leaf(k, across=5):
    """One vane, a thin body: print outside, back inside, white core at its edges"""
    c, m, turn = curve(HUB[k]), Mesh(), R('z', 90 * k)
    a45 = math.radians(45 + 90 * k)

    def uv(u, v, front):
        x, y = u * math.cos(a45) - v * math.sin(a45), u * math.sin(a45) + v * math.cos(a45)
        return FRONT(x, y) if front else BACK(-x, y)
    at = lambda r, v, up: (r[1] + r[3] * up, v, r[2] + r[4] * up)
    for r, o in zip(c, c[1:]):
        for j in range(across):
            q = [(r, (L - r[0]) * j / across), (o, (L - o[0]) * j / across), (o, (L - o[0]) * (j + 1) / across), (r, (L - r[0]) * (j + 1) / across)]
            for front in (True, False):
                w, sign = (q, 1) if front else (q[::-1], -1)
                if L - o[0] < 1e-6:
                    w = [e for n, e in enumerate(w) if n != (2 if front else 1)]
                m.face([at(a, v, 0 if front else -THICK) for a, v in w], [uv(a[0], v, front) for a, v in w], [(a[3] * sign, 0, a[4] * sign) for a, v in w], gloss=.16)
        # the cut and the rim
        m.face([at(r, 0, -THICK), at(o, 0, -THICK), at(o, 0, 0), at(r, 0, 0)], [uv(e[0], 0, True) for e in (r, o, o, r)], gloss=.05)
        m.face([at(o, L - o[0], -THICK), at(r, L - r[0], -THICK), at(r, L - r[0], 0), at(o, L - o[0], 0)], [uv(e[0], L - e[0], True) for e in (o, r, r, o)], gloss=.05)
    m.face([at(c[0], L, -THICK), at(c[0], 0, -THICK), at(c[0], 0, 0), at(c[0], L, 0)], [uv(0, v, True) for v in (L, 0, 0, L)], gloss=.05)
    return m.at(turn)


wheel = sum((leaf(k) for k in range(4)), Mesh())

toy.whole(wheel, pin, bead, stick)
toy.whole(cane)
toy.part('STICK', stick, deep=.7)
toy.part('STRAW', cane, deep=.7)
toy.part('PIN', pin, near=[wheel, bead])
toy.part('BEAD', bead)
toy.part('WHEEL', wheel, near=[pin, bead], deep=.8, reach=1.8)


# 4. Turning fast: what an eye sees then is worked out here once, from the wheel itself seen from above. One step of the way
# as far as the vanes can still be told, and all of it, in which some of the four colours is left.
def seen(mesh, im, half, n):
    """Colour and opacity (n, n, 4), without light"""
    out, deep = np.zeros((n, n, 4)), np.full((n, n), -9.)
    h, w, _ = im.shape
    for t in mesh.t:
        (ax, ay), (bx, by) = t[1, :2] - t[0, :2], t[2, :2] - t[0, :2]
        if ax * by - ay * bx <= 1e-9:
            continue
        p = np.stack([(t[:, 0] / half + 1) * n / 2, (1 - t[:, 1] / half) * n / 2], 1)
        (x0, y0), (x1, y1) = np.floor(p.min(0)).astype(int), np.ceil(p.max(0)).astype(int) + 1
        yy, xx = np.mgrid[y0:y1, x0:x1] + .5
        A = np.linalg.inv(np.concatenate([p.T, np.ones((1, 3))]))
        b = np.einsum('ij,jyx->iyx', A, np.stack([xx, yy, np.ones_like(xx)]))
        z = np.einsum('iyx,i->yx', b, t[:, 2])
        ok = (b.min(0) >= -1e-6) & (z > deep[y0:y1, x0:x1])
        uv = np.einsum('iyx,ij->jyx', b, t[:, 6:8])
        c = im[(uv[1] * h).astype(int).clip(0, h - 1), (uv[0] * w).astype(int).clip(0, w - 1)] * np.einsum('iyx,ij->yxj', b, t[:, 8:11])
        out[y0:y1, x0:x1][ok] = np.concatenate([c, np.ones((*c.shape[:2], 1))], 2)[ok]
        deep[y0:y1, x0:x1][ok] = z[ok]
    return out


def turning(a, span, n):
    """The mean of all places on the way through `span` degrees, of light and not of numbers for it: that would be too dark"""
    a = np.concatenate([a[..., :3].clip(0, 1) ** 2.2, a[..., 3:]], 2)
    return np.mean([rotate(a, t, reshape=False, order=1) for t in np.linspace(-span / 2, span / 2, n, endpoint=False)], 0)


def small_one(a, n):
    k = a.shape[0] // n
    a = a.reshape(n, k, n, k, 4).mean((1, 3))
    return np.concatenate([(a[..., :3] / np.maximum(a[..., 3:], .02)).clip(0, 1) ** (1 / 2.2), a[..., 3:]], 2).clip(0, 1)


HALF, N = 5.6, 256
dark = shade(wheel, [wheel, pin, bead], 1.8, deep=.8)
for i, im in enumerate(SHEETS):
    a = seen(dark, im, HALF, N)
    toy.g.sprite(f'STIR{i}', small_one(turning(a, 26, 13), 128), 'rgba4')
    toy.g.sprite(f'BLUR{i}', small_one(turning(a, 360, 72) * .5 + turning(a, 74, 24) * .5, 64) ** (1, 1, 1, .8), 'rgba4')

# 5. Shadows: of the wheel as it stands and as it goes round, and of the stick
k, half = 5, 6.2
n = round(2 * half * k)
still = np.pad(a[..., 3], round((half - HALF) / (2 * HALF) * N))
for key, im in (('SHADE', still), ('SHADE_ROUND', np.mean([rotate(still, t, reshape=False, order=1) for t in range(0, 90, 6)], 0))):
    c = im.shape[0] / n
    im = np.maximum(gaussian_filter(im, .55 * k * c) * .8, gaussian_filter(im, .28 * k * c) * .9)
    toy.g.sprite(key, np.asarray(Image.fromarray((im * 255).clip(0, 255).astype(np.uint8)).resize((n, n), Image.BOX)).astype(float) / 255, 'a4')
print(f'  SHADE, SHADE_ROUND: half {half:.2f}')
mid = (TOP + LOW) / 2
off = 1.17                                             # the flag stands out on one side only
x0, x1, x2, y0, f0, f1 = -WOOD - off, WOOD - off, 2.6 - off, long / 2, FLAG - .44 - mid, FLAG + .44 - mid
toy.shadow('SHADE_STICK', [(x0, -y0), (x1, -y0), (x1, f0), (x2, f0), (x2, f1), (x1, f1), (x1, y0), (x0, y0)], room=.8, soft=(.34, .12))
toy.shadow('SHADE_STRAW', [(-.28, -y0), (.28, -y0), (.28, y0), (-.28, y0)], room=.8, soft=(.34, .12))

# 6. The switch of the microphone on the lower screen
for key, lit in (('MIC', True), ('MIC_OFF', False)):
    p = Paint(12, 14, 1, (0, 0, 0), at=(6, 7))
    a = p.mask(lambda d, q: d.rounded_rectangle([q(4, 14), q(8, 6)], 8, 255))
    a = np.maximum(a, p.mask(lambda d, q: d.arc([q(1.6, 12.2), q(10.4, 3.4)], 0, 180, 255, 5)))
    a = np.maximum(a, p.area(5.4, .8, 6.6, 3.9))
    a = np.maximum(a, p.area(3.4, 0, 8.6, 1.2))
    if not lit:
        a = np.clip(a - p.mask(lambda d, q: d.line([q(-.4, 1.4), q(11.2, 13.2)], 255, 14)), 0, 1)
        a = np.maximum(a, p.mask(lambda d, q: d.line([q(.6, .8), q(11.6, 12)], 255, 5)))
    toy.g.sprite(key, a, 'a4')
toy.save()
