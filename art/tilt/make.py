# SPDX-License-Identifier: MIT
"""Makes assets/tilt.ftg:   bash tools/newtoy.sh tilt
A ribbed picture card that lies across a name pen and rocks on it. Centimetres, real sizes: x right, y away from the hand, z up; the
origin is the middle of the card, the pen lies by itself with its axis on y. The two pictures and the title come from the queue
(crates/view/src/toy/tilt.rs); here is the card, its ribs, and what it shows without music."""
import math
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, block, plate, pushed, rounded, turned, weld
from stuff import Paint
from toy import Toy

W, H, D = 5.9, 7.0, .22                                 # of the card
CM = 27                                                 # points to the centimetre: as many as the lower screen shows of it
RIB, SIDE = 3 / CM, 138 / CM                            # a rib is three points wide, the picture 46 ribs
MID = (0., 3.5 - 9 / CM - SIDE / 2)                     # of the picture
PEN, LONG, FOOT = .55, 13.7, -8.0                       # of the pen; where its end is
toy = Toy('tilt')

# 1. Surfaces
WHITE, YELLOW, BLUE, PALE = (238, 233, 217), (222, 200, 150), (52, 86, 158), (142, 164, 204)
front = Paint(W, H, CM, WHITE).grain(.008, .02)
x0, y0, x1, y1 = -SIDE / 2, MID[1] - SIDE / 2, SIDE / 2, MID[1] + SIDE / 2
front.box(x0, y0, x1, y1, (120, 118, 112)).under(front.area(x0, y0, x1, y1), .05, .30)
front.text(x0 + .02, -3.17, 'No.15', 'Galmuri9', 1, (118, 120, 130), 'lm')
front.text(x1 - .02, -3.17, 'MADE IN KOREA', 'Galmuri9', 1, (118, 120, 130), 'rm')
front.lay(front.round(2.95, 3.5, 1.5) * .5, YELLOW, .6)                # the sun was here
front.worn(front.rim(.09), (206, 202, 190), .5)
for a, b, k in (((2.95, 2.62), (2.15, 3.5), .75), ((2.90, 2.45), (2.62, 2.80), .35)):       # plastic that was bent once goes white
    front.line([a, ((a[0] + b[0]) / 2 + .03, (a[1] + b[1]) / 2 + .02), b], .07, (255, 255, 253), k)
back = Paint(W, H, 14, (186, 176, 156), seed=9).grain(.03, .05)
back.text(0, 1.9, '요술', 'Galmuri11-Bold', 1, (70, 78, 104)).text(0, .9, '그림 카드', 'Galmuri11-Bold', 1, (70, 78, 104)).text(0, -.4, 'No.15', 'Galmuri9', 1, (70, 78, 104)).text(0, -1.9, '값 300원', 'Galmuri9', 1, (70, 78, 104))
edge = Paint(8, .5, 24, (164, 142, 108), seed=3).grain(.04, .05)            # seen from the side: grey board of three sheets below,
edge.box(-9, -.075, 9, -.045, (128, 108, 82)).box(-9, .03, 9, .3, (178, 208, 214)).box(-9, .085, 9, .3, (226, 238, 240))         # and clear plastic
ROUND, SEEN = 2 * math.pi * PEN, 4.6                    # around the pen; how much of its lower end is printed
TOP = .25 * ROUND                                       # the line of the barrel that looks up
barrel = Paint(ROUND, SEEN, 24, BLUE, seed=5).grain(.04, .05)
barrel.box(TOP - .50, .82, TOP + .50, 2.02, (252, 240, 190), r=.05).under(barrel.area(TOP - .50, .82, TOP + .50, 2.02, .05), .05, .35)
barrel.text(TOP, 1.42, '민지', 'NanumPen', 1.3, (40, 42, 52), 'mm', 90)
barrel.text(TOP, -.75, '유성 F', 'Galmuri9', 1, (228, 232, 238), 'mm', 90)
barrel.under(barrel.area(-9, 2.2, 9, 2.5), .40, .55)      # the card lies above from here on
cap = Paint(ROUND, 5.0, 14, BLUE, seed=6).grain(.04, .05)
cap.box(-9, -2.5, 9, -2.38, tuple(v * .6 for v in BLUE)).worn(cap.area(-9, 2.2, 9, 2.5), PALE, .7)
s = toy.skins((512, 256), FRONT=front, BACK=back, EDGE=edge, BARREL=barrel, CAP=cap,
              BLUE=BLUE, PLUG=(44, 72, 134), CLIP=(60, 96, 170))

# 2. The card
skin = lambda side, x, y: {'front': s.FRONT(x, y), 'back': s.BACK(-x, y)}[side] if side != 'side' else s.EDGE.part(x, y)
BEND = .02
card = weld(block(W, H, D, .28, skin, bevel=BEND, k=5, step=9, gloss=.55))
toy.whole(card)
# where a picture always lies, nothing is drawn below it
z = card.t[..., 2].min(1) > D / 2 - 1e-6
card.t = card.t[~z]
p, n = rounded(W, H, .28, 5)
e = .05                                                 # the picture reaches over the edge of this opening
bed = np.array([(x0 + e, y0 + e), (x1 - e, y0 + e), (x1 - e, y1 - e), (x0 + e, y1 - e)])
card += plate(pushed(p, n, BEND), D / 2, 1, s.FRONT, [bed], step=9, gloss=.55)

# 3. Its ribs, a sheet of clear plastic: each one has a bright line that wanders when the card tilts
def sheet(rib, off, outer=.28):
    ribs, end = Mesh(), 26 * RIB
    top = lambda x: H / 2 - .02 - (outer - math.sqrt(max(outer ** 2 - max(abs(x) - (W / 2 - outer), 0) ** 2, 0)))
    for i in range(-27, 27):
        a, b = max((i - off) * rib, -end), min((i + 1 - off) * rib, end)
        if b - a < .01:
            continue
        m = (a + b) / 2
        for l, r, zl, zr, nl, nr, ul, ur in ((a, m, .006, .016, -.4, 0, 0, .5), (m, b, .016, .006, 0, .4, .5, 1)):
            z = D / 2
            ribs.face([(l, -top(l), z + zl), (r, -top(r), z + zr), (r, top(r), z + zr), (l, top(l), z + zl)],
                      [(ul, .1), (ur, .1), (ur, .9), (ul, .9)],
                      [(math.sin(n), 0, math.cos(n)) for n in (nl, nr, nr, nl)], gloss=.8)
    return ribs
u = (np.arange(16) + .5) / 16
a = np.clip(.11 - .6 * np.minimum(u, 1 - u), .0, 1)
line = np.stack([np.full(16, .12)] * 3 + [a + .015], 1)
toy.picture('RIBBED', np.repeat(line[None], 16, 0), 'la4', mips=True)

# 4. The pen: barrel, cap, and its clip, on which it lies so that it does not roll away
def lathe(profile, look, k=18, **s_):
    """`turned`, but look(i, t, z) has the place along the axis instead of x and y"""
    m = turned(profile, k, lambda i, t, x, y: (t, i), **s_)
    for tri in m.t:
        i = int(round(tri[0, 7]))
        for c in tri:
            c[6:8] = look(i, c[6], c[2])
    return m
flat = lambda skin: lambda i, t, z: skin.flat
pen = lathe([(0, 0), (.40, 0), (.47, .07), (.47, .34), (.53, .36), (.53, SEEN), (.53, 8.8)],
            lambda i, t, z: s.BARREL.part(t, z / SEEN) if i == 4 else (s.BLUE if i == 5 else s.PLUG).flat, hard=(1, 3, 4), gloss=.5)
pen += lathe([(.50, 8.6), (.55, 8.6), (PEN, 8.75), (PEN, 13.4), (.47, 13.62), (.40, LONG), (0, LONG)],
             lambda i, t, z: s.CAP.part(t, (z - 8.6) / 5) if i == 2 else s.BLUE.flat, hard=(1, 2, 5), gloss=.5)
clip = block(.32, 3.5, .12, .10, lambda side, x, y: s.CLIP.flat, bevel=.03, k=2, gloss=.5).at(T(0, 0, .83))
clip += block(.24, .5, .36, .03, lambda side, x, y: s.CLIP.flat, bevel=.02, k=1, gloss=.5).at(T(0, 1.4, .61))
low = math.asin(PEN / math.hypot(.16, .89)) - math.atan(.16 / .89)                      # its lower edge touches the mat
pen = pen.at(R('x', -90)) + clip.at(R('y', 90 + math.degrees(low)) @ T(0, 11.6, 0))
pen = weld(pen.at(T(0, FOOT, 0)))

# 5. What the ribs show without music: a bus by day, the same bus at night. And the record out of the sleeve, for a next song that has the
# same cover: the cover is seen through its label.
def scene(night, n=512):
    """A printed picture of 128 points, drawn four times as large"""
    im = Image.new('RGB', (n, n)); d = ImageDraw.Draw(im); q = n / 128
    b = lambda x, y, w, h, c, r=0: d.rounded_rectangle((x * q, y * q, (x + w) * q - 1, (y + h) * q - 1), r * q, c)
    o = lambda x, y, r, c: d.ellipse(((x - r) * q, (y - r) * q, (x + r) * q, (y + r) * q), c)
    sky = ((24, 34, 74), (74, 78, 128)) if night else ((122, 186, 214), (246, 226, 178))
    for y in range(96):                                 # flat bands, as in a silk-screen print
        t = (y // 16) / 5
        d.rectangle((0, y * q, n, (y + 1) * q), tuple(int(a + (e - a) * t) for a, e in zip(*sky)))
    if night:
        o(100, 24, 12, (248, 236, 190)), o(94, 20, 11, (36, 45, 85))
        for x, y in ((14, 14), (34, 32), (58, 12), (76, 38), (22, 50), (116, 48), (48, 44)):
            o(x, y, 1.3, (244, 238, 210))
    else:
        o(98, 26, 13, (240, 110, 70))
        for x, y in ((20, 30), (62, 18)):
            b(x, y, 26, 7, (250, 248, 238), 3.5), b(x + 6, y - 5, 13, 9, (250, 248, 238), 4.5)
    hill, wood, road, line = ((34, 60, 66), (26, 46, 56), (48, 50, 66), (170, 166, 130)) if night else ((132, 172, 98), (92, 140, 86), (118, 116, 118), (244, 236, 210))
    o(24, 118, 48, hill), o(112, 124, 52, wood)
    b(0, 96, 128, 32, road), b(0, 94, 128, 3, tuple(v * 3 // 4 for v in road))
    for x in (-4, 32, 68, 104):
        b(x, 114, 20, 3, line)
    red, cream, glass, dark = ((172, 52, 52), (206, 190, 160), (255, 214, 112), (22, 24, 34)) if night else ((212, 62, 48), (250, 240, 214), (178, 220, 232), (42, 44, 50))
    b(18, 48, 92, 50, red, 8), b(18, 77, 92, 5, cream), b(24, 44, 80, 6, cream, 3)
    for x in (25, 43, 61):
        b(x, 56, 15, 16, dark, 3), b(x + 1, 57, 13, 14, glass, 2)
    b(80, 56, 11, 38, dark, 2), b(81.5, 57.5, 8, 16, glass, 1), b(81.5, 76, 8, 16, glass, 1), b(95, 56, 15, 18, dark, 3), b(96.5, 57, 14, 16, glass, 2)
    b(107, 84, 5, 6, (255, 244, 190) if night else (252, 246, 220), 2)
    if night:
        d.polygon([(112 * q, 86 * q), (128 * q, 80 * q), (128 * q, 104 * q)], (120, 112, 92))
    for x in (38, 90):
        o(x, 98, 10, dark), o(x, 98, 4.5, (150, 150, 152)), o(x, 98, 1.6, dark)
    return np.asarray(im.resize((128, 128), Image.LANCZOS)).astype(float) / 255
toy.picture('HOUSE', np.concatenate([scene(False), scene(True)], 1), 'rgb565')

def disc(n=512):
    y, x = (np.mgrid[0:n, 0:n] + .5) / n * 128 - 64
    r, a = np.hypot(x, y), np.arctan2(y, x)
    im = np.ones((n, n, 3)) * np.array((222, 170, 84.)) / 255
    im *= (1 - .06 * (np.hypot(x - 2, y - 2) < 61))[..., None]
    groove = .115 + .016 * np.sin(r * 2 * math.pi / 2.6) - .03 * np.isin(np.floor(r), (33, 44, 51))
    shine = np.exp(-((np.abs(np.angle(np.exp(1j * 2 * (a + .9)))) / .42) ** 2))
    vinyl = (groove + .20 * shine)[..., None] * (1, 1.02, 1.08)
    im = np.where((r < 59)[..., None], vinyl, im)
    im = np.where((r < 24.4)[..., None], .10, im)
    im = np.where((r < 2.2)[..., None], np.array((222, 170, 84.)) / 255, im)
    hole = (r < 23.4) & (r > 2.2)
    im = np.dstack([im, 1. - hole])
    return im.reshape(128, n // 128, 128, n // 128, 4).mean((1, 3))
toy.picture('DISC', disc(), 'rgba4')

def sleeve(n=128, k=6):
    """For an album without a cover: the paper that a record comes in, grey, coloured by the album. Its opening is at the top, the
    record is seen through the round window, but for its label, and it has rubbed a ring into the paper from inside."""
    MIDDLE = 82
    im = Image.new('L', (n * k, n * k), 238); d = ImageDraw.Draw(im)
    b = lambda x, y, w, h, c: d.rectangle((x * k, y * k, (x + w) * k - 1, (y + h) * k - 1), c)
    o = lambda r, c, w=0: d.ellipse([(64 - r) * k, (MIDDLE - r) * k, (64 + r) * k, (MIDDLE + r) * k], **(dict(outline=c, width=w) if w else dict(fill=c)))
    b(0, 0, 128, 4, 252), b(0, 4, 128, .8, 190), b(5, 5, .8, 123, 212), b(122, 5, .8, 123, 212)
    o(33.4, 200), o(32.6, 252), o(31.4, 40), o(28.4, 70, 2), o(25.2, 62, 2), o(21.6, 66, 2)
    y, x = np.mgrid[:n, :n]
    g = np.random.default_rng(3)
    folds = np.asarray(Image.fromarray(g.integers(0, 255, (9, 9), dtype=np.uint8)).resize((n, n), Image.BICUBIC), float) / 255 - .5
    ring = np.exp(-((np.hypot(x - 63.5, y - MIDDLE + .5) - 44) / 1.8) ** 2)
    a = np.asarray(im.resize((n, n), Image.LANCZOS)).astype(float) * (1 - .07 * ring) * (1 + .06 * folds + .016 * g.normal(0, 1, (n, n)))
    away = np.hypot(x - 63.5, y - MIDDLE + .5)
    a = np.clip(np.where(away < 3, 40, a), 0, 255)
    clear = np.clip(18.5 - away, 0, 1) * np.clip(away - 1.7, 0, 1) * (1 - .35 * np.exp(-((away - 14.5) / .6) ** 2))
    return np.dstack([a, a, a, 255 * (1 - clear)]) / 255
toy.picture('SLEEVE', sleeve(), 'la8')

# 6. Parts
toy.whole(pen)
toy.part('CARD', card, painted=True)
toy.glass('RIBS', sheet(RIB, 0))
toy.glass('RIBS_FAR', sheet(2 * RIB, .5))               # each one stands for two: for the upper screen, which sees them smaller
toy.part('PEN', pen, only=lambda c: c[:, 2] < -.2)
toy.shadow('SHADE', rounded(W, H, .28)[0])
toy.shadow('SHADE_PEN', np.array([(-.5, FOOT), (.5, FOOT), (.55, FOOT + LONG), (-.55, FOOT + LONG)]), soft=(.30, .10))
toy.save()
