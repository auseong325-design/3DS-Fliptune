# SPDX-License-Identifier: MIT
"""Makes assets/cd.ftg:   bash tools/newtoy.sh cd
The disc after ECMA-130 (120 mm, hole 15, 1.2 thick, recorded from 50 to 116 across), its case as sold (142 x 125 x 10.4 mm, booklet
120 x 120). The origin is the axis of the hub in the middle of the case's height; the hinge at the left; z up. The lid is made around
its hinge, the disc around its own middle, the stub of pencil upright with its point in the origin."""
import math
import sys
from pathlib import Path
import numpy as np
from scipy.ndimage import gaussian_filter, rotate
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, circle, outward, plate, pushed, rounded, solid, turned, unit, wall, weld
from stuff import Paint, noise
from toy import Toy

CM = 16                                                 # as many points as the lower screen shows of it
X0, X1, H = -7.75, 6.45, 6.23                           # left and right edge, half of the height
Z0, Z1 = -.52, .52
RIM, WELL = .20, .02                                    # the tray: its rim, and the round bed of the disc
HINGE = (-7.45, 0.)
STRIP = -6.22                                           # the ribbed strip beside the hinge ends here
BED, PRESS = 6.12, .10                                  # radius of the bed; the ring that carries the disc: its height
IN, DATA, END, OUT = 2.25, 2.5, 5.55, 5.90              # the disc: mirror, first track, last track, edge of the metal
THICK = .06                                             # half of the disc
BOOK = (-5.72, 6.20, 5.98, .25, .40)                    # the booklet: left, right, half of the height, back and front
MID = (X0 + X1) / 2
TRAY, SILVER, PAPER = (52, 54, 61), (156, 159, 166), (238, 229, 206)
NIGHT, CORAL = (36, 54, 92), (206, 78, 58)
toy = Toy('cd')
polar = lambda p: (np.hypot(p.x, p.y), np.degrees(np.arctan2(p.y, p.x)) % 360)


# ---- surfaces
def tray():
    p = Paint(X1 - X0, 2 * H, CM, TRAY, seed=1, at=(MID, 0)).grain(.035, .05)
    r, a = polar(p)
    bed = p.round(0, 0, BED)
    for q, k in ((5.3, .9), (4.2, .93), (3.0, .9)):     # steps of the mould in the bed
        p.relief(p.round(0, 0, q), .22, raised=False)
        p.times(p.round(0, 0, q), k)
    p.relief(p.round(0, 0, 1.75), .5)
    p.scratches(10, (82, 85, 94), (.4, 1.8), .4, bed)
    notch = np.clip(1 - ((np.abs((a + 45) % 90 - 45 - 0) - 45) / 8.5) ** 2, 0, 1) ** .5 * .62
    p.lay(np.exp(-((r - BED - notch - .05) / .035) ** 2) * (np.abs(p.y) < H - .2), (112, 115, 124), .75)
    for i in range(27):                                 # ribs beside the hinge
        p.relief(p.area(-7.12, -5.72 + i * .44, -6.50, -5.50 + i * .44, .04), .55)
    word = Paint(2.5, 1.25, CM, TRAY)                   # downwards: the corner beside the bed is narrow
    word = np.maximum(*(word.lettering(1.2, y, t, 'Galmuri9', 1, 'rm') for y, t in ((.31, 'MADE IN'), (-.31, 'KOREA'))))
    on = np.zeros((p.h, p.w))
    on[-43:-3, -24:-4] = np.rot90(word, -1)
    p.lay(on, (92, 95, 105))
    # the lid stands on the outermost edge: that is dark, and rubbed is what stands up beside it
    return p.worn(p.rim(.30) * (1 - p.area(X0 + .17, -H + .17, X1 - .17, H - .17) < .5), (118, 121, 130), .4).times(p.rim(.16) > 0, .66)


def label():
    """Two colours on bare metal, as in the years when each colour cost"""
    p = Paint(12, 12, CM, SILVER, seed=20)
    r, a = polar(p)
    turned_ = np.interp(r, np.linspace(0, 6.2, 150), noise(150, 1, .8, 21)[0])
    p.a *= (1 + .035 * turned_)[..., None]
    low = np.clip((-1.30 - p.y) * CM + .5, 0, 1) * p.round(0, 0, 5.72) * (1 - p.round(0, 0, 2.62))
    p.lay(low, CORAL)
    for q, w in ((5.80, .05), (2.62, .05)):
        p.lay(np.clip(p.round(0, 0, q) - p.round(0, 0, q - w - .02), 0, 1), NIGHT)
    p.line([(-5.55, -1.02), (-2.75, -1.02)], .06, NIGHT).line([(2.75, -1.02), (5.55, -1.02)], .06, NIGHT)
    p.text(-4.15, .40, 'STEREO', 'Galmuri9', 1, NIGHT)
    p.text(-4.15, -.40, '스테레오', 'Galmuri9', 1, NIGHT)
    p.text(4.15, .40, 'DIGITAL', 'Galmuri9', 1, NIGHT)
    p.text(4.15, -.40, '47:12', 'Galmuri9', 1, NIGHT)
    p.text(0, -3.30, 'FLIPTUNE', 'Galmuri11-Bold', 1, (246, 236, 216))
    p.text(0, -4.18, 'FT-1010', 'Galmuri9', 1, (246, 214, 196))
    p.text(0, -4.98, '복제 금지', 'Galmuri9', 1, (246, 214, 196))
    p.a = np.where((r < IN + .05)[..., None], np.array((138, 141, 149.)), p.a)
    return p.scratches(8, (206, 208, 212), (.4, 1.6), .5, p.round(0, 0, 5.8))


def data():
    p = Paint(12, 12, 13, (142, 146, 157), seed=30)
    r, a = polar(p)
    p.a *= (1 + .03 * np.interp(r, np.linspace(0, 6.2, 120), noise(120, 1, .8, 31)[0]))[..., None]
    p.a = np.where((r < DATA)[..., None], np.array((164, 167, 175.)), p.a)
    p.lay(np.exp(-((r - DATA) / .05) ** 2), (120, 124, 134), .8)
    p.a = np.where((r > END)[..., None], np.array((164, 167, 176.)), p.a)
    p.lay(np.exp(-((r - END) / .05) ** 2), (118, 122, 132), .6)
    for i in range(9):                                  # it has been wiped the wrong way: round, not outwards
        g = np.random.default_rng(300 + i)
        q, a0, wide = g.uniform(2.8, 5.5), g.uniform(0, 360), g.uniform(10, 38)
        on = np.clip(1 - np.abs((a - a0 + 180) % 360 - 180) / wide, 0, 1)
        p.lay(np.exp(-((r - q) / .035) ** 2) * on, (214, 217, 224), .6)
    x, y = (p.x - 3.5) * .8 + (p.y + 2.5) * .6, (p.y + 2.5) * .8 - (p.x - 3.5) * .6                # and taken by its face once
    thumb = np.hypot(x / .55, y / .78)
    p.lay(np.clip(1.15 - thumb, 0, 1) * (.5 + .5 * np.sin(thumb * 21)), (126, 131, 145), .5)
    return p


def blurred(p, half):
    """The same side when it turns too fast to be read: averages of light, with a little of the picture left in it, or it would seem to
    stand still"""
    a = (p.a / 255).clip(0, 1) ** 2.2
    turn = lambda span, n: np.mean([rotate(a, t, reshape=False, order=1, mode='nearest') for t in np.linspace(-span / 2, span / 2, n, endpoint=False)], 0)
    m = .5 * turn(360, 72) + .5 * turn(80, 20)
    k = m.shape[0] // 6 // 6
    q = Paint(12, 12, 6, SILVER)
    from PIL import Image
    im = np.stack([np.asarray(Image.fromarray(m[..., c].astype(np.float32)).resize((q.w, q.h), Image.BOX)) for c in range(3)], 2)
    q.a = im.clip(0, 1) ** (1 / 2.2) * 255
    return q


def page():
    """The last page of the booklet, which one sees in the open lid. x runs the other way: it is seen from behind"""
    w = BOOK[1] - BOOK[0]
    p = Paint(w, 2 * BOOK[2], 12, PAPER, seed=40)
    p.grain(.010, .018)
    p.box(-5.96, 4.72, 5.96, 5.98, CORAL).text(-5.2, 5.34, '노래를 만든 사람들', 'Galmuri11-Bold', 1, (246, 236, 216), 'lm')
    for i, (what, who) in enumerate((('노래', '이여름'), ('기타', '박정우'), ('건반', '최은하'), ('북', '김바다'), ('녹음', '남산 녹음실'))):
        y = 4.0 - i * .98
        p.text(-5.2, y, what, 'Galmuri9', 1, (150, 88, 72), 'lm').text(-3.0, y, who, 'Galmuri9', 1, (62, 60, 66), 'lm')
        p.line([(-5.2, y - .5), (1.4, y - .5)], .05, (206, 196, 172))
    p.box(2.4, .1, 5.2, 4.2, (92, 122, 140)).box(2.4, .1, 5.2, 1.5, (70, 88, 92)).disc(4.3, 3.2, .42, (238, 206, 142))    # sea at night
    p.text(-5.2, -5.35, '1997 FLIPTUNE  ·  FT-1010', 'Galmuri9', 1, (128, 122, 110), 'lm')
    p.text(-4.9, -2.1, '생일 축하해!', 'NanumPen', 2, (44, 62, 140), 'lm', turn=4)
    p.text(-.4, -3.75, '민지가', 'NanumPen', 2, (44, 62, 140), 'lm', turn=4)
    p.under(p.rim(.10), .10, .16)
    fold = np.clip(1 - np.abs(p.x - 5.62) / .10, 0, 1)
    return p.times(fold, .84)


def spine():
    p = Paint(2 * H, .44, 22, NIGHT, seed=50)
    p.text(-5.8, 0, 'FLIPTUNE', 'Galmuri9', 1, (240, 230, 208), 'lm').text(5.8, 0, 'FT-1010', 'Galmuri9', 1, (232, 178, 120), 'rm')
    return p.worn(p.rim(.05), (150, 156, 170), .5)


def under_():
    """The card behind the tray, seen from behind the case. The songs are written on the free paper by the player (`Album::back`)."""
    p = Paint(X1 - X0, 2 * H, 11, NIGHT, seed=51).grain(.02, .04)
    for x in (-6.72, 6.72):                             # both spines are the same card, folded up here
        p.times(np.clip(1 - np.abs(p.x - x) / .07, 0, 1), .62)
    p.box(-6.72, 5.06, 6.72, 6.23, CORAL).text(-6.3, 5.62, 'FLIPTUNE', 'Galmuri11-Bold', 1, (246, 236, 216), 'lm')
    p.text(6.3, 5.62, 'STEREO', 'Galmuri9', 1, (246, 214, 196), 'rm')
    p.box(-6.72, -6.23, 6.72, -4.0, PAPER)
    p.line([(-6.72, -3.92), (6.72, -3.92)], .10, CORAL)
    ink, soft = (40, 44, 58), (120, 112, 100)
    p.disc(-5.55, -5.1, .72, ink).disc(-5.55, -5.1, .64, PAPER).disc(-5.55, -5.1, .42, ink).disc(-5.55, -5.1, .14, PAPER)
    p.text(-4.5, -4.68, 'COMPACT', 'Galmuri9', 1, ink, 'lm').text(-4.5, -5.5, 'DIGITAL', 'Galmuri9', 1, ink, 'lm')
    p.line([(0.3, -4.5), (0.3, -5.7)], .06, soft).text(.75, -4.68, '12 cm', 'Galmuri9', 1, soft, 'lm').text(.75, -5.5, '1.6 um', 'Galmuri9', 1, soft, 'lm')
    p.box(3.0, -6.0, 6.4, -4.2, (246, 244, 236))
    x = 3.25                                            # bars of a real width: one to four points
    for i, w in enumerate((1, 1, 1, 2, 1, 3, 1, 1, 2, 1, 1, 2, 3, 1, 1, 1, 2, 2, 1, 1)):
        if i % 2 == 0:
            p.box(x, -5.45 if 1 < i < 18 else -5.75, x + w / 12, -4.35, (28, 28, 34))
        x += w / 12 + .015
    p.text(4.7, -5.72, '8 1010', 'Galmuri9', .8, (40, 40, 46))
    return p.under(p.rim(.12), .10, .16).scratches(14, (92, 104, 132), (.4, 2.4), .35)


def price():
    p = Paint(2.0, 1.25, CM, (243, 233, 205), seed=52).grain(.01, .015)
    p.box(-1, .16, 1, 1, (214, 74, 54)).text(0, .40, '새소리', 'Galmuri9', .9, (250, 240, 220))
    p.text(0, -.24, '9,500', 'Galmuri9', 1, (44, 44, 52))
    return p


def gummed():
    """The same from behind, through the clear strip: paper, and a little of the print"""
    p, q = Paint(2.0, 1.25, CM, (226, 216, 190), seed=56).grain(.01, .02), price()
    p.a = p.a * (1 - .16 * (1 - q.a.mean(2, keepdims=True) / 243))
    return p.lay(p.area(-1, .16, 1, 1), (214, 92, 70), .22)


def pencil():
    """Around it x, along it y: lacquer, ferrule under the cap, cut wood, lead"""
    p = Paint(2.4, 4.0, 14, (38, 66, 118), seed=53, at=(0, 2.0)).grain(.02, .04)
    cut = 1.02 + .10 * np.abs(np.sin(p.x / 2.4 * math.pi * 6))
    wood = np.clip((cut - p.y) * 14, 0, 1)
    p.lay(wood, (222, 180, 126)).lay(np.clip((.36 - p.y) * 14, 0, 1), (52, 52, 58))
    p.text(0, 2.05, 'HB', 'Galmuri9', 1, (226, 196, 120), turn=90)
    for y in (2.86, 2.98):
        p.box(-2, y, 2, y + .06, (212, 178, 96))
    return p.scratches(8, (92, 122, 170), (.2, .8), .5, 1 - wood)


FACE, BACK = label(), data()
cap = Paint(3.0, 2.2, 10, (226, 128, 128), seed=54, at=(0, 1.1)).grain(.03, .07)
cap.lay(np.clip((p_ := noise(cap.w, cap.h, 3, 55)) * 1.6 - .5, 0, 1) * np.clip((cap.y - 1.2) / .5, 0, 1), (112, 82, 92), .55)     # rubbed grey at its point
s = toy.skins((512, 512), TRAY=tray(), LABEL=FACE, DATA=BACK, PAGE=page(), SPINE=spine(), UNDER=under_(), PRICE=price(), GUMMED=gummed(), PENCIL=pencil(), CAP=cap,
              LABEL_FAST=blurred(FACE, 6), DATA_FAST=blurred(BACK, 6), SHELL=(60, 63, 71), PIT=(22, 22, 26), PETAL=(74, 77, 86), EDGE=(176, 192, 198),
              LEAF=(176, 167, 146), WHITE=(255, 255, 255))


# ---- the lower half: a body with the spines at its sides, the tray in it
def flat(skin):
    return lambda *a: skin.flat


def raised(p, z0, z1, uv, bevel=.05):
    """A piece of the tray that stands on its bed: wall, one bevel, face"""
    n = outward(p)
    q = pushed(p, n, bevel)
    m = wall(p, n, z0, z1 - bevel, lambda i, t: uv(*p[int(i) % len(p)]), n0=0, n1=.2, gloss=.35)
    m += wall(p, n, z1 - bevel, z1, lambda i, t: uv(*p[int(i) % len(p)]), n0=.5, n1=1.6, q=q, gloss=.45)
    return m + plate(q, z1, 1, uv, (), 9, gloss=.38)


def base():
    p, n = rounded(X1 - X0, 2 * H, .12, 2, MID, 0)
    long = lambda i, t: s.SHELL.flat
    m = wall(p, n, Z0 + .04, WELL, long, gloss=.7)
    m += wall(pushed(p, n, .04), n, Z0, Z0 + .04, long, n0=-1.4, n1=-.4, q=p, gloss=.7)
    m += plate(pushed(p, n, .04)[::-1] * (-1, 1), -Z0, 1, lambda x, y: s.UNDER(x + MID, y), (), 9, gloss=.5).at(R('y', 180))
    m += plate(p, WELL, 1, s.TRAY, [circle(1.75, 28)], 9, gloss=.34)
    for side in (-1, 1):                                # the folded edges of the card behind clear plastic
        x = X1 + .004 if side > 0 else X0 - .004
        c = [(x, -side * -y, z) for y, z in ((-H + .14, -.46), (H - .14, -.46), (H - .14, -.04), (-H + .14, -.04))]
        if side < 0:
            c = [(x, -q[1], q[2]) for q in [(0, -H + .14, -.46), (0, H - .14, -.46), (0, H - .14, -.04), (0, -H + .14, -.04)]]
        m.face(c, [s.SPINE.part(a, b) for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))], (side, 0, 0), gloss=.8)
    # the bed cuts through the rim above and below; at four corners there is room for a finger
    y0 = H - .16
    half = []
    a0 = math.degrees(math.asin(y0 / BED))
    for a in np.linspace(a0, -a0, 25):
        r = BED + .62 * max(0, 1 - ((abs(a) - 45) / 8.5) ** 2) ** .5
        half.append((r * math.cos(math.radians(a)), r * math.sin(math.radians(a))))
    right = np.array([(X1 - .05, -y0), (X1 - .05, y0)] + half)
    m += raised(right, WELL, RIM, s.TRAY)
    left = np.array([(X0 + .06, y0), (X0 + .06, -y0)] + [(-x, -y) for x, y in half])
    m += raised(left, WELL, RIM, s.TRAY)
    # what carries the disc, and the hole that the petals stand in
    c = circle(1.75, 28)
    m += wall(c, unit(c), WELL, PRESS - .02, lambda i, t: s.TRAY(1.8, 0), gloss=.4)
    m += turned([(1.75, PRESS - .02), (1.70, PRESS), (.80, PRESS), (.80, -.42), (0, -.42)], 28,
                lambda i, t, x, y: s.TRAY(x, y) if i < 2 else s.PIT.flat, hard=(1, 2, 3), gloss=.4)
    return m


def hub():
    """Twelve petals that give way, open in the middle: 8 mm, a pencil goes in"""
    m, k = Mesh(), 12
    at = lambda r, a, z: (r * math.cos(a), r * math.sin(a), z)
    for i in range(k):
        a = i * 2 * math.pi / k
        w = math.pi / k * .80
        ring = [(.40, .22), (.62, .27), (.745, .22), (.70, .12), (.70, -.40)]
        for (r0, z0), (r1, z1), n0, n1 in zip(ring, ring[1:], ((-.3, 1), (.2, 1), (1, .3), (1, 0)), ((.2, 1), (1, .5), (1, -.2), (1, 0))):
            c = [at(r0, a - w, z0), at(r1, a - w, z1), at(r1, a + w, z1), at(r0, a + w, z0)]
            nn = [(q[0] * math.cos(b), q[0] * math.sin(b), q[1]) for q, b in ((n0, a - w), (n1, a - w), (n1, a + w), (n0, a + w))]
            m.face(c, s.PETAL.flat, nn, gloss=.5)
        c = [at(.40, a + w, .22), at(.40, a + w, -.40), at(.40, a - w, -.40), at(.40, a - w, .22)]
        m.face(c, s.PIT.flat, gloss=.1)
        for q in (-1, 1):
            c = [at(r, a + q * w, z) for r, z in ((.40, -.40), (.70, -.40), (.70, .12), (.745, .22), (.62, .27), (.40, .22))]
            for f in ((0, 1, 2, 5), (2, 3, 4, 5)):
                f = [c[j] for j in f]
                m.face(f if q < 0 else f[::-1], s.PIT.flat, gloss=.1)
    return m


# ---- the lid, around its hinge: a pane with walls above and below, the booklet behind tongues
def lid():
    """Clear: outside of the pane with its walls, cut edges for themselves, and the inside of the pane. From outside nobody misses that,
    and it would be paid for like the cover below it."""
    m, o = Mesh(), .11                                  # the light in the upper edges is in the picture of the pane, or it is a row of dots
    clear, edge = (lambda x, y: ((x - X0) / (X1 - X0) * .75, (H - y) / (2 * H))), (.9, .25)
    zi, rim = Z1 - .10, (.88, .75)
    p, n = rounded(X1 - X0, 2 * H, .12, 2, MID, 0)
    q = pushed(p, n, .13)
    m += plate(q, Z1, 1, clear, (), 9, gloss=1)
    m += wall(p, n, Z1 - .06, Z1, lambda i, t: rim, n0=.3, n1=1.4, q=q, gloss=1)
    inside = plate(pushed(p, n, o)[::-1] * (-1, 1), -zi, 1, lambda x, y: clear(-x, y), (), 9, gloss=.8).at(R('y', 180))
    low = lambda x, y: RIM - .02 if x > X1 - .2 else WELL + .01
    for i in range(len(p)):
        j = (i + 1) % len(p)
        a, b = p[i], p[j]
        if max(a[0], b[0]) < X0 + .13:                  # no wall at the hinge
            continue
        za, zb = low(*a), low(*b)
        m.face([(*a, za), (*b, zb), (*b, Z1 - .06), (*a, Z1 - .06)], rim, [(*n[i], 0), (*n[j], 0), (*n[j], .2), (*n[i], .2)], gloss=1)
        c, d = a - n[i] * o, b - n[j] * o
        m.face([(*d, zb), (*c, za), (*c, zi), (*d, zi)], rim, [(*-n[j], 0), (*-n[i], 0), (*-n[i], 0), (*-n[j], 0)], gloss=.8)
        m.face([(*b, zb), (*a, za), (*c, za), (*d, zb)], edge, (0, 0, -1), gloss=1)
    for x in (-3.6, 3.9):                               # tongues
        for side in (-1, 1):
            t = np.linspace(0, math.pi, 7)
            y = lambda a: side * (H - o - .62 * math.sin(a))
            c = [(x - .95 * math.cos(a), y(a)) for a in t]
            for (ax, ay), (bx, by) in zip(c, c[1:]):
                f = [(x, side * (H - o), .235), (ax, ay, .235), (bx, by, .235)]
                m.face(f if side > 0 else f[::-1], (.88, .5), (0, 0, -1), gloss=1)
    return [m.at(T(-HINGE[0], 0, -HINGE[1])) for m in (m, inside)]


def book():
    l, r, h, z0, z1 = BOOK
    sq = np.array([(l, -h), (r, -h), (r, h), (l, h)])
    n = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)]) * .7071
    m = wall(sq, n, z0, z1, lambda i, t: s.LEAF.part(t, .5), gloss=.1)
    m += plate(sq[::-1] * (-1, 1), -z0, 1, lambda x, y: s.PAGE(x + (l + r) / 2, y), (), 20, gloss=.12).at(R('y', 180))
    return m.at(T(-HINGE[0], 0, -HINGE[1]))


def front(uv):
    """Its first page: a picture from outside. Darker where it is folded"""
    l, r, h, _, z = BOOK
    m, xs = Mesh(), [(l, .62), (l + .10, .80), (l + .26, .96), (l + .5, 1), (r, 1)]
    for (a, ka), (b, kb) in zip(xs, xs[1:]):
        m.face([(a, -h, z), (b, -h, z), (b, h, z), (a, h, z)], [uv(x, y) for x, y in ((a, -h), (b, -h), (b, h), (a, h))], (0, 0, 1), gloss=.2)
        m.t[-2:, :, 8:11] = np.where(np.abs(m.t[-2:, :, :1] - a) < 1e-6, ka, kb)
    return m.at(T(-HINGE[0], 0, -HINGE[1]))


# ---- the disc and the stub
def ring(r0, r1, k, uv, **q):
    return turned([(r1, 0), (r0, 0)], k, lambda i, t, x, y: uv(x, y), **q)


def disc(face, back, k=44, rim=True):
    m = ring(IN, 5.98, k, face, gloss=1).at(T(z=THICK))
    m += ring(IN, 5.98, k, lambda x, y: back(x, y), gloss=1).at(R('y', 180) @ T(z=THICK))
    if rim:
        m += turned([(5.98, -THICK), (6.0, -.03), (6.0, .03), (5.98, THICK)], k, lambda *a: s.EDGE.flat, gloss=.8)
    return m


def clear_middle():
    m = ring(.75, IN, 44, lambda x, y: (.875, .8), gloss=1).at(T(z=THICK))
    m += ring(.75, IN, 44, lambda x, y: (.875, .8), gloss=1).at(R('y', 180) @ T(z=THICK))
    c = circle(.75, 20)
    m += wall(c, unit(c), -THICK, THICK, lambda i, t: (.9, .25), inward=True, gloss=1)
    return m


def stub():
    k = 6
    m = turned([(0, 0), (.05, 0), (.36, 1.02), (.36, 3.42), (0, 3.42)], k, lambda *a: (0, 0), hard=(1, 2, 3), gloss=.7)
    # along the paint, not along the profile
    m.t[..., 6:8] = [[s.PENCIL((((math.degrees(math.atan2(v[1], v[0])) % 360) / 360) - .5) * 2.3, min(v[2], 3.9)) for v in q] for q in m.t]
    for q in m.t:                                       # the seam of the paint
        u = q[:, 6]
        if u.max() - u.min() > .5 * 2.3 * 14 / 512:
            q[:, 6] = np.where(u < u.mean(), s.PENCIL(1.15, 1)[0], u)
    h, pr = 3.02, [(.27, 0), (.46, .02), (.50, .10), (.52, .42), (.86, .50), (.87, .58), (.76, .84), (.42, 1.66), (.26, 1.96), (.12, 2.06), (0, 2.08)]
    rub = lambda i, t, x, y: s.CAP((t - .5) * 2.9, pr[i][1] + .05)
    return m + turned(pr, 14, rub, gloss=.12).at(T(z=h))


bottom, petals, booklet, cover, plastic = base(), hub(), book(), front(lambda x, y: ((x - BOOK[0]) / (BOOK[1] - BOOK[0]), (BOOK[2] - y) / (2 * BOOK[2]))), lid()
blank = front(flat(s.WHITE))
plate_ = disc(s.LABEL, s.DATA)
stub_ = stub()
swung = lambda a: T(*[HINGE[0], 0, HINGE[1]]) @ R('y', -a)
toy.whole(bottom + petals)
toy.whole(booklet + cover)
toy.whole(stub_)
closed = lambda m: m.at(swung(0))
toy.part('BASE', weld(bottom), [petals], only=lambda c: (c[:, 5] < .8) | (c[:, 2] < .19) & (np.hypot(c[:, 0], c[:, 1]) > 5.9), reach=.7, deep=.6)
toy.part('HUB', petals, painted=True)
toy.part('BOOK', booklet, painted=True)
toy.part('COVER', cover, painted=True)
toy.part('BLANK', blank, painted=True)
toy.part('DISC', plate_, painted=True)
toy.part('FAST', disc(s.LABEL_FAST, s.DATA_FAST, 28, False), painted=True)
tag = solid(*rounded(2.0, 1.25, .06, 1), 0, .02, .008, s.PRICE, s.GUMMED, flat(s.PRICE), 9, gloss=.15)
toy.part('PRICE', tag.at(T(-6.62 - HINGE[0], -4.55, Z1 - HINGE[1])), painted=True)
toy.part('STUB', stub_, [], reach=.9)
toy.glass('LID', plastic[0])
toy.glass('LID_IN', plastic[1])
toy.glass('MIDDLE', clear_middle())

# the pane has been dropped once: cracks run from its lower right corner. Two fields beside it are the cut edges and plain clear parts
pane = Paint(16, 16, 16, (0, 0, 0))
X = lambda x: (x - X0) / (X1 - X0) * 12 - 8
Y = lambda y: y / H * 8
o = np.zeros((256, 256)) + .035
crack = np.zeros((256, 256))
for path, k in (([(6.4, -3.7), (5.5, -4.15), (4.7, -4.2), (3.7, -5.0), (3.4, -6.2)], 1), ([(5.5, -4.15), (5.0, -5.0), (5.2, -6.2)], .8), ([(4.7, -4.2), (4.1, -3.5), (3.9, -2.9)], .55)):
    crack = np.maximum(crack, k * pane.mask(lambda d, p: d.line([p(X(x), Y(y)) for x, y in path], 255, max(1, round(.075 * d.k)))))
g = np.random.default_rng(9)
for i in range(16):
    x, y, a, l = g.uniform(-7, 6), g.uniform(-6, 6), g.uniform(-.5, .5), g.uniform(.4, 2)
    crack = np.maximum(crack, .20 * pane.mask(lambda d, p: d.line([p(X(x), Y(y)), p(X(x + l * math.cos(a)), Y(y + l * math.sin(a)))], 255, round(.05 * d.k))))
o = o + crack * .62
inside_ = np.abs(pane.x + 2) < 8
line = np.exp(-((pane.x - X(STRIP + .28)) / .05) ** 2)       # the pane steps down beside the strip
o = np.maximum(o, line * .24 * inside_)
cut = np.minimum((pane.x + 8) / 12 * (X1 - X0), (4 - pane.x) / 12 * (X1 - X0))       # so far from its edges, in cm
cut = np.minimum(cut, H - np.abs(pane.y) / 8 * H)
o = np.maximum(o, .46 * np.exp(-((cut - .20) / .075) ** 2) * inside_)
o[:, 194:] = .09                                        # right of the pane: plain clear plastic,
o[:, 194:][:128] = .26                                  # and its cut edges above
grey = np.zeros((256, 256)) + .93
toy.picture('PANE', np.dstack([grey] * 3 + [o]), 'la4')


def spectrum():
    """What a grating sends to the eye, by path difference (across, 0 to 2.56 micrometres) and by how far beside its plane (down).
    All orders lie over one another: first pure colours, then pastel, then white."""
    def rgb(nm):
        g = lambda m, a, b: math.exp(-.5 * ((nm - m) / (a if nm < m else b)) ** 2)
        x = 1.056 * g(599.8, 37.9, 31.0) + .362 * g(442.0, 16.0, 26.7) - .065 * g(501.1, 20.4, 26.2)
        y, z = .821 * g(568.8, 46.9, 40.5) + .286 * g(530.9, 16.3, 31.1), 1.217 * g(437.0, 11.8, 36.0) + .681 * g(459.0, 26.0, 13.8)
        return np.array((3.24 * x - 1.54 * y - .50 * z, -.97 * x + 1.88 * y + .04 * z, .06 * x - .20 * y + 1.06 * z))
    fine = np.array([sum(rgb((k + .5) * .005 / m * 1000) * m ** -.35 for m in range(1, 8)) for k in range(600)])
    at, out = (np.arange(600) + .5) * .005, np.zeros((16, 128, 4))
    for u in range(128):
        q = (u + .5) / 128 * 2.56
        w = np.exp(-.5 * ((at - q) / .035) ** 2)        # a lamp is no point
        c = (fine * w[:, None]).sum(0) / w.sum()
        c = np.maximum(c + .10 * c.max(), 0)
        top = c.max()
        near = math.exp(-(q / .11) ** 2)                # the lamp itself in the mirror
        hue = (.12 + .88 * (c / (top + 1e-6)) ** .75) * (1 - near) + near
        power = max(min(1, top * .9), near)
        t = (np.arange(16) + .5) / 16
        out[:, u, :3], out[:, u, 3] = hue, power * np.clip(1 - t ** 1.6, 0, 1)
    return out


toy.picture('SPECTRUM', spectrum(), 'rgba4')
toy.shadow('SHADE', rounded(X1 - X0, 2 * H, .12, 2)[0], .85, 4)
toy.glass('SOFT', plate(circle(1.02, 14), 0, 1, lambda x, y: (.5 + x * .49, .5 - y * .49), (), 9, gloss=1))
yy, xx = (np.mgrid[:32, :32] + .5) / 16 - 1
soft = np.zeros((32, 32, 4)) + .09
soft[..., 3] = np.clip((1 - np.hypot(xx, yy)) / .24, 0, 1) ** 1.3
toy.picture('SOFTLY', soft, 'la4')
toy.shadow('SHADE_STUB', np.array([(-.12, -1.9), (.12, -1.9), (.36, -.9), (.36, .9), (.85, 1.2), (.4, 2.6), (-.4, 2.6), (-.85, 1.2), (-.36, .9), (-.36, -.9)]), .8, 8, (.25, .08))
toy.save()
