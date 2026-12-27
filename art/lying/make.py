# SPDX-License-Identifier: MIT
"""Makes assets/lying.ftg:   bash tools/newtoy.sh lying
A telephone of about 2004 whose screen turns on its side: 50 x 84 mm folded and 22 thick, because the screen has an arm of its own
behind it. The measures are those of the DSi edition (crates/toys/c/pocket/gen/dims.h) and of no maker's telephone. The origin lies in
the middle of the end of the lower half where the hinge is, y away from the hand. Arm and head are built as if the lid were opened
flat, their origin in the pin of the hinge; the head turns about the disc in front of the arm, there its x and y begin."""
import math
import re
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, map_coordinates
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, block, box, circle, outward, plate, pushed, rounded, solid, turned, wall, weld
from stuff import FONTS, Paint, noise
from toy import Toy

W, L, D, RIM = 5.0, 8.4, 1.1, .12                       # the lower half; so far its rim stands above the plate with the keys
PIN = (.16, .62)                                        # its axis: y, z
ARM = (5.9, 3.3, -1.05, -.63)                           # length, middle, its two faces from the pin
HEAD = (4.9, 6.7, 4.75, -.60, -.10)                     # wide, high, height of the disc, its two faces
GLASS, UPON = (3.98, 5.30), .12                         # the display, a little above the middle of the head
CM = 21                                                 # points to the centimetre of what lies before the hand
SILVER, BRIGHT, BARE = (188, 193, 205), (220, 225, 234), (122, 121, 124)   # lacquer, where it is thin, where it is gone
PLATE, GAP = (72, 78, 96), (30, 32, 42)
CORAL, CHROME, NAVY = (226, 88, 56), (176, 180, 188), (32, 40, 72)
UP = .15                                                # how far the keys stand out
toy = Toy('lying')

# ---- the keys: middle and size, as KEYS in crates/toys/src/lie.rs
KEYS = {c: ((i % 3 - 1) * 1.50, -3.98 - i // 3 * .96, 1.36, .80) for i, c in enumerate('123456789*0#')}
KEYS |= dict(SEND=(-1.78, -2.56, .92, .56), CLEAR=(0, -3.18, 1.36, .40), END=(1.78, -2.56, .92, .56), LIST=(-1.78, -1.06, .92, .46), NOTE=(1.78, -1.06, .92, .46))
RING, OK, NAV = 1.02, .52, -1.78
ROWS = dict(ROW1='123', ROW2='456', ROW3='789', ROW4='*0#', CALLS=('SEND', 'CLEAR', 'END'), SOFT=('LIST', 'NOTE'))

# the consonants and strokes of the letters, 8 x 9 points, two hexadecimal digits a row
JAMO = dict(zip('ㄱㅋㄴㄹㄷㅌㅂㅍㅅㅎㅈㅊㅇㅁㅣㆍㅡ', (
    'fe0202020202040408 fe0202027e02040408 8080808080808080fe fe020202fe808080fe fe80808080808080fe fe808080fc808080fe '
    '828282fe82828282fe fe44444444444444fe 101010102828444482 1000fe003844444438 fe1010102828444482 1000fe101028284482 '
    '384482828282824438 fe82828282828282fe 101010101010101010 000000383838000000 00000000fe00000000').split()))
KOREAN = dict(zip('1234567890', ('ㅣ', 'ㆍ', 'ㅡ', 'ㄱㅋ', 'ㄴㄹ', 'ㄷㅌ', 'ㅂㅍ', 'ㅅㅎ', 'ㅈㅊ', 'ㅇㅁ')))
SIGNS = dict(LIST=('111111111', '000000000', '000000000', '111111111', '000000000', '000000000', '111111111'),
             NOTE=('11111111111', '11000000011', '10100000101', '10011011001', '10000100001', '10000000001', '11111111111'),
             CLEAR=('000100000', '001000000', '011111111', '001000000', '000100000'),
             SEND=('0000000001100', '0110000011110', '1111000111110', '1111111111100', '0111111111000', '0001111100000'),
             END=('0001111111000', '0111111111110', '1111111111111', '1111000001111', '1110000000111'),
             # the A of the service behind the key in the middle: a mast with waves from its tip
             OK=('0100000000010', '1001000001001', '1010011100101', '1010011100101', '1001011101001', '0100110110010', '0000110110000', '0001100011000',
                 '0001111111000', '0011111111100', '0011000001100', '0110000000110', '0110000000110'))


def rows(sign):
    return np.array([[int(b) for b in r] for r in SIGNS[sign]])


def jamo(word):
    return np.concatenate([[[int(JAMO[c][2 * j:2 * j + 2], 16) >> 7 - a & 1 for a in range(8)] for j in range(9)] for c in word], 1)[:, :-1]


def letters(word, font='Galmuri11-Bold', size=12):
    im = Image.new('1', (110, 20))
    ImageDraw.Draw(im).text((2, 2), word, 1, ImageFont.truetype(str(FONTS / f'{font}.ttf'), size))
    a = np.asarray(im).astype(int)
    ys, xs = np.nonzero(a)
    return a[ys.min():ys.max() + 1, xs.min():xs.max() + 1]


def stamp(p, x, y, bits, colour, k=1.):
    """Points of a letter on whole points of the paint. x, y: its middle"""
    h, w = bits.shape
    left = round((x - p.at[0]) * p.cm + p.w / 2 - w / 2)
    top = round(p.h / 2 - (y - p.at[1]) * p.cm - h / 2)
    m = np.zeros((p.h, p.w))
    m[top:top + h, left:left + w] = bits
    return p.lay(m, colour, k)


def pad(lit):
    """All caps at their places, by day and with the lamps behind them"""
    cap, ink, soft = ((196, 201, 212), NAVY, (176, 74, 48)) if not lit else ((208, 228, 246), (24, 34, 78), (186, 66, 40))
    p = Paint(4.7, 7.0, CM, cap, seed=3, at=(0, -4.0))
    green, red = ((30, 122, 74), (184, 44, 48)) if not lit else ((0, 130, 72), (208, 32, 40))
    p.lay(p.round(0, NAV, RING + .1), (182, 188, 200) if not lit else (176, 206, 236))
    p.lay(p.round(0, NAV, OK + .06), CORAL if not lit else (246, 104, 62))
    if lit:                                             # one lamp below the middle of each cap
        for x, y, w, h in KEYS.values():
            near = np.exp(-((p.x - x) / (w * .5)) ** 2 - ((p.y - y) / (h * .6)) ** 2) * p.area(x - w / 2, y - h / 2, x + w / 2, y + h / 2)
            p.a *= (1 + .16 * near)[..., None]
    p.grain(.010, .02)
    for c, (x, y, w, h) in KEYS.items():
        k = 1 / CM
        if c in SIGNS:
            stamp(p, x, y, rows(c), dict(SEND=green, END=red).get(c, ink))
        elif c in '*#':
            stamp(p, x, y, letters(c), ink)
        else:
            two = len(KOREAN[c]) == 2
            stamp(p, x - (8.5 if two else 8) * k, y, letters(c), ink)
            stamp(p, x + (4.5 if two else 5) * k, y, jamo(KOREAN[c]), soft)
    stamp(p, 0, NAV, rows('OK'), (255, 244, 236))
    for a in range(4):                                  # four ways on the ring
        s = [(.10, -.06), (-.10, -.06), (0, .08)]
        t = a * math.pi / 2
        q = [(sx * math.cos(t) - (sy + .77) * math.sin(t), NAV + sx * math.sin(t) + (sy + .77) * math.cos(t)) for sx, sy in s]
        p.lay(p.mask(lambda d, f: d.polygon([f(*v) for v in q], 255)), ink, .85)
    return p


def low_front():
    p = Paint(W, L, CM, SILVER, seed=10, at=(0, -L / 2)).grain(.016, .02)
    face = p.area(-W / 2 + .18, -L + .18, W / 2 - .18, -.24, .54)
    p.lay(face, PLATE).under(face, .06, .35, outside=False)
    field = np.zeros((p.h, p.w))
    for x, y, w, h in KEYS.values():
        field = np.maximum(field, p.area(x - w / 2 - .04, y - h / 2 - .04, x + w / 2 + .04, y + h / 2 + .04, .20))
    field = np.maximum(field, p.round(0, NAV, RING + .045))
    p.under(field, .06, .30).lay(field, GAP)
    mic = p.area(-.17, -7.66, .17, -7.59, .03)
    p.under(mic, .05, .3).lay(mic, (16, 16, 22))
    rub = np.exp(-((p.x - 1.7) / .7) ** 2 - ((p.y + 7.8) / .45) ** 2)       # where the thumb rests
    p.lay(np.clip(rub * (.7 + noise(p.w, p.h, 4, 14)), 0, 1) * face, (104, 108, 122), .5)
    return p.worn(p.rim(.10), BRIGHT, .5).scratches(8, (116, 120, 134), (.2, .7), .5, face * (1 - field))


def low_back():
    """What nobody sees while it lies there: the battery with its latch and its paper"""
    p = Paint(W, L, 13, SILVER, seed=20, at=(0, -L / 2)).grain(.02, .03)
    door = p.area(-2.0, -7.9, 2.0, -2.5, .3)
    p.under(door, .06, .45).under(door, .04, .3, outside=False)
    p.box(-.55, -2.24, .55, -1.96, (116, 120, 132), r=.1).relief(p.area(-.55, -2.24, .55, -1.96, .1), .3)
    for x in (-1.8, 1.8):
        for y in (-.9, -8.0):
            p.disc(x, y, .20, (92, 96, 106)).disc(x, y, .15, (136, 140, 150))
    paper = p.area(-1.6, -7.3, 1.6, -4.7, .06)
    p.under(paper, .06, .3).lay(paper, (234, 232, 224))
    p.box(-1.6, -5.45, 1.6, -4.7, (188, 84, 58))
    p.text(0, -5.07, 'Li-ion', 'Galmuri9', 1, (244, 240, 234))
    p.text(0, -5.85, '3.7V 850mAh', 'Galmuri9', .5, (70, 74, 90))
    g, x = np.random.default_rng(23), -1.35
    while x < 1.25:
        w = g.choice((1, 1, 2)) / 13
        p.box(x, -6.55, x + w, -6.12, (58, 60, 70))
        x += w + g.choice((1, 1, 2)) / 13
    p.text(0, -6.92, 'KOREA', 'Galmuri9', 1, (110, 112, 122))
    return p.scratches(16, BRIGHT, (.3, 1.4), .5).worn(p.rim(.14), BARE, .5)


def arm_in():
    """Behind the head: seen while it turns, and below it when it lies. Its corners have run round here for years."""
    long, y, *_ = ARM
    p = Paint(W, long, 18, (160, 166, 180), seed=30, at=(0, y)).grain(.014, .02)
    far = np.hypot(p.x, p.y - HEAD[2])
    for r, k in ((3.62, .5), (3.70, .8), (3.77, .4), (3.42, .25)):
        p.lay(np.exp(-((far - r) / .035) ** 2) * np.clip(.6 + noise(p.w, p.h, 5, 31), 0, 1), (196, 200, 208), k)
    p.under(p.round(0, HEAD[2], 1.46), .16, .45)
    return p.worn(p.rim(.10), BRIGHT, .5)


NAME = (1.86, 2.72, .44)                                # where the arm says where it was made: the head hides it until it lies


def made():
    """A piece of the paint of the arm with finer points, for its small letters"""
    y, w, h = NAME
    p, arm = Paint(w, h, 30, SILVER, at=(0, y)), arm_in()
    p.a = np.stack([map_coordinates(arm.a[..., i], [arm.h / 2 - (p.y - arm.at[1]) * arm.cm - .5, arm.w / 2 + p.x * arm.cm - .5], order=1) for i in range(3)], -1)
    return p.pressed(0, y, 'MADE IN KOREA', 'Galmuri9', 1, k=.34, raised=False)


def face(p, x, y, hair, skin, shirt, girl):
    """A child of twelve in a booth, eleven points wide"""
    f = lambda dx, dy: (x + dx * .1, y + dy * .1)
    p.box(*f(-3.2, -4.4), *f(3.2, -1.7), shirt, r=.10)
    if girl:
        p.box(*f(-3.0, -2.6), *f(3.0, 2.6), hair, r=.24)
    p.disc(*f(0, .5), .27, hair)
    p.disc(*f(0, -.1), .22, skin)
    p.box(*f(-2.2, .9), *f(2.2, 2.3), hair, r=.07)
    for a in (-.9, .9):
        p.box(*f(a - .28, -.3), *f(a + .28, .45), (40, 32, 36))
    p.box(*f(-.8, -1.35), *f(.8, -.95), (196, 70, 70))


def booth():
    """Two in a booth for sticker pictures, their heads together. It is painted alone, and stuck on afterwards"""
    p = Paint(1.62, 1.22, CM, (250, 246, 240), seed=70)
    p.box(-.73, -.53, .73, .53, (150, 206, 226), r=.05)
    for x, y in ((-.6, .38), (.1, .44), (.62, .32), (-.02, .16), (.62, -.05), (-.64, 0)):
        p.disc(x, y, .05, (250, 246, 236))
    clip = p.a.copy()
    face(p, -.30, -.12, (58, 42, 40), (244, 206, 176), (240, 196, 70), False)
    face(p, .30, -.16, (78, 48, 38), (248, 214, 188), (232, 108, 128), True)
    frame = 1 - p.area(-.73, -.53, .73, .53, .05)
    p.a = p.a * (1 - frame[..., None]) + clip * frame[..., None]
    return p.lay(p.rim(.03), (214, 208, 200), .6)


SPOT_PIC, TILT = (1.28, 4.98), 9.                       # where it sticks on the lid, and how crooked
PILL = (1.92, 3.5, 1.30)                                # the dark window around camera, mirror and lamp: its height, its size


def lid_out():
    """Seen from behind: x to the right there, y still away from the hinge. So writing stands on its head here"""
    long, y, *_ = ARM
    p = Paint(W, long, CM, SILVER, seed=40, at=(0, y)).grain(.014, .022)
    pill = p.area(-PILL[1] / 2 - .1, PILL[0] - PILL[2] / 2 - .1, PILL[1] / 2 + .1, PILL[0] + PILL[2] / 2 + .1, .75)
    p.under(pill, .10, .4)
    stamp(p, 0, 3.02, letters('1.3 MEGA PIXEL', 'Galmuri9', 10)[::-1, ::-1], (70, 76, 94))
    for j in range(4):                                  # the loudspeaker for the bell
        for i in range(4 + j % 2):
            x, yy = -1.30 + (i - 1.5 - j % 2 / 2) * .29, 4.42 + j * .26
            hole = p.round(x, yy, .078)
            p.under(hole, .04, .25).lay(hole, (26, 28, 36))
    pic, (cx, cy) = booth(), SPOT_PIC                   # turned round and laid down crooked
    a = math.radians(TILT)
    dx, dy = -(p.x - cx), -(p.y - cy)
    u, v = dx * math.cos(a) + dy * math.sin(a), -dx * math.sin(a) + dy * math.cos(a)
    q = Paint(1, 1, 1, SILVER)
    on = np.clip(.5 - (np.maximum(np.abs(u) - .77, np.abs(v) - .57) - .04) * p.cm, 0, 1)
    on = np.minimum(on, np.clip(.5 + (1.13 - u + v) * p.cm / 1.4, 0, 1))     # the corner that has come off, the flap goes there
    p.under(on, .05, .35)
    ix = np.clip(((u + .81) * CM).astype(int), 0, pic.w - 1), np.clip(((.61 - v) * CM).astype(int), 0, pic.h - 1)
    p.a = p.a * (1 - on[..., None]) + pic.done()[ix[1], ix[0]] * on[..., None]
    far = distance_transform_edt(p.area(-W / 2, y - long / 2, W / 2, y + long / 2, .70) > .5) / p.cm
    near = np.exp(-(np.hypot(np.abs(p.x) - W / 2 + .3, p.y - y - long / 2 + .3) / .6) ** 2)
    p.worn(np.clip(1 - (far - .13) / (.08 + .15 * near), 0, 1) * (.35 + .65 * near), BARE, .9)
    return p.scratches(24, BRIGHT, (.2, 1.2), .6, 1 - np.maximum(pill, on))


def head_out():
    """The end of the head that looks out below the arm while it is folded, seen from behind as well"""
    y = 2.35
    p = Paint(4.9, 2.0, CM, (128, 134, 150), seed=80, at=(0, y)).grain(.014, .022)
    p.under(p.area(-3, 0, 3, 1.52), .16, .45)
    stamp(p, 0, 2.58, letters('fliptune')[::-1, ::-1], (222, 226, 236))
    p.worn(np.clip(1 - (3.35 - p.y - .10) / .10, 0, 1) * np.clip(np.abs(p.x) - 1.2, 0, 1), BARE, .8)
    return p.scratches(9, (164, 170, 184), (.2, .9), .6)


def around(high, seed, seam=True):
    p = Paint(27 if high > .6 else 21, high, 12, SILVER, seed=seed).grain(.02, .03)
    if seam:
        p.box(-20, -.045, 20, .045, (88, 92, 104))      # where the halves of the shell meet
    corner = np.exp(-(((p.x * p.cm / p.w + .5) * 4 % 1 - .4) / .22) ** 2)
    return p.worn(p.rim(.12), BRIGHT, .6).worn(p.rim(.16) * corner, BARE, .7)


def bezel():
    """Below the glass of the head: a slot to hear through, and the name"""
    p = Paint(4.5, 6.3, 26, (28, 30, 38), seed=50).grain(.02, .02)
    p.lay(p.rim(.07), (54, 58, 70), .6)
    p.text(0, -2.82, 'fliptune', 'Galmuri11-Bold', 1, (156, 162, 182))
    slot = p.area(-.55, 2.90, .55, 3.02, .06)
    p.under(slot, .05, .3).lay(slot, (92, 96, 108))
    for i in range(7):
        p.disc(-.42 + i * .14, 2.96, .035, (12, 12, 16))
    return p


s = toy.skins((512, 256), FRONT=low_front(), REAR=head_out(), COVER=lid_out(), ARM=arm_in(), MADE=made(), BEZEL=bezel(), BACK=low_back(), AROUND=around(D, 60), THIN=around(.42, 61, False),
              SILVER=SILVER, BRIGHT=BRIGHT, CHROME=CHROME, DARK=(24, 26, 32), EDGE=(112, 116, 128), PILL=(34, 36, 48), LENS=(26, 30, 56), CORAL=CORAL, MIRROR=(196, 202, 212),
              FLASH=(236, 230, 196), PAPER=(240, 236, 228), GLUE=(250, 248, 242), LAMP=(255, 255, 255))
k = toy.skins((128, 256), 'DAY', PAD=pad(False)).PAD
toy.skins((128, 256), 'LIT', PAD=pad(True))
flat = lambda c: (lambda *_: c.flat)


# ---- shapes
def half(w, h, r, z0, z1, y, front, back, side, bevel=.14, gloss=.62, dull=0):
    """A half of the shell, its middle at height y, between z0 and z1. dull: 1 or -1, the edge that never sees the room; seen along
    its face it would sparkle in single points"""
    p, n = rounded(w, h, r, 4, 0, y)
    m = len(p)
    s = solid(p, n, z0, z1, bevel, front, lambda a, b: back(-a, b), lambda i, t: side.part(i / m, t), 9, .10, gloss=gloss)
    s.t[..., 11] *= np.where(s.t[..., 5] * dull > .3, .15, 1)
    return s


def foot(w, h, d, r, e=.05):
    """A piece of the hinge across it: its long edges round, its ends chamfered. The middle in the origin"""
    p, n = rounded(d, h, r, 2)
    q, f, x = pushed(p, n, e), flat(s.SILVER), w / 2
    m = wall(q, n, -x, e - x, f, q=p, n0=-1, n1=-.4, gloss=.62) + wall(p, n, e - x, x - e, f, gloss=.62) + wall(p, n, x - e, x, f, q=q, n0=.4, n1=1, gloss=.62)
    m += plate(q, x, 1, f, (), 9, gloss=.62) + plate(q[::-1], -x, -1, f, (), 9, gloss=.62)
    return m.at(R('y', 90))


def key(c):
    x, y, w, h = KEYS[c]
    p, n = rounded(w, h, .19, 2)
    e = .055
    q = pushed(p, n, e)
    at = lambda i, t: k(*(p[i % len(p)] * (1 - t) + q[i % len(p)] * t + (x, y)))
    m = wall(p, n, -.12, UP - e, lambda i, t: k(*(p[i % len(p)] + (x, y))), n1=.3, gloss=.5, rgb=(.80, .81, .85))
    m += wall(p, n, UP - e, UP, at, q=q, n0=.4, n1=1.6, gloss=.6)
    return m + plate(q, UP, 1, lambda a, b: k(a + x, b + y), (), 9, .35, gloss=.55)


def ring():
    at = lambda i, t, x, y: k(x, y + NAV)
    return turned([(RING, -.12), (RING, .08), (RING - .07, UP - .01), (OK + .10, UP - .05), (OK + .04, -.12)], 22, at, (1, 3), gloss=.6)


def middle():
    at = lambda i, t, x, y: k(x, y + NAV)
    return turned([(OK, -.12), (OK, .08), (OK - .10, UP - .01), (0, UP + .01)], 16, at, (1,), gloss=.8)


def knuckle(x0, x1, r, k=14):
    """A round end of the hinge along x, the axis in the origin"""
    e = .05
    return turned([(0, x0), (r - e, x0), (r, x0 + e), (r, x1 - e), (r - e, x1), (0, x1)], k, flat(s.SILVER), (1, 4), gloss=.62).at(R('y', 90))


def lower():
    top = D / 2 + RIM
    m = half(W, L, .70, -D / 2, top, -L / 2, s.FRONT, s.BACK, s.AROUND, dull=-1)
    m = Mesh(m.t[(np.abs(m.t[:, :, 2] - top) > 1e-6).any(1)])
    bed, n = rounded(W - .36, L - .42, .54, 4, 0, -L / 2 - .03)
    m += plate(pushed(*rounded(W, L, .70, 4, 0, -L / 2), .14), top, 1, s.FRONT, [bed], 9, .10, gloss=.62)
    m += wall(bed, n, D / 2, top, flat(s.SILVER), inward=True, n1=.4, gloss=.5, rgb=(.72, .72, .74)) + plate(bed, D / 2, 1, s.FRONT, (), 9, gloss=.4)
    pin = T(0, *PIN)
    for x in (-1, 1):
        m += knuckle(*sorted((x * 1.54, x * 2.44)), .40).at(pin)
        m += foot(.86, .60, .82, .10).at(T(x * 1.99, .08, .16))      # what carries it
    # a chrome cap on each end of the pin
    for x in (-1, 1):
        m += turned([(.24, 0), (.24, .03), (.18, .06), (0, .06)], 10, flat(s.CHROME), (1,), gloss=1).at(pin @ T(x * 2.44) @ R('y', 90 * x))
    return m


def side():
    """The light, on the left edge"""
    return block(.24, 1.3, .36, .08, flat(s.CHROME), .04, 1, 9, gloss=.8).at(T(-W / 2 + .01, -3.4, 0))


def arm():
    long, y, z0, z1 = ARM
    hy = HEAD[2]
    m = half(W, long, .70, z0, z1, y, s.ARM, s.COVER, s.THIN, dull=1)
    m = Mesh(m.t[(np.abs(m.t[:, :, 2] - z1) > 1e-6).any(1)])        # its letters have a finer paint of their own
    q = np.array([(-NAME[1], -NAME[2]), (NAME[1], -NAME[2]), (NAME[1], NAME[2]), (-NAME[1], NAME[2])]) / 2 + (0, NAME[0])
    m += plate(pushed(*rounded(W, long, .70, 4, 0, y), .14), z1, 1, s.ARM, [q], 9, .10, gloss=.62) + Mesh().face([(*v, z1) for v in q], [s.MADE(*v) for v in q], gloss=.62)
    # the step before the hinge, as thick as arm and head together, with a lamp in its middle
    m += block(W - .1, .46, .60, .20, flat(s.SILVER), .08, 3, 9, gloss=.62).at(T(0, .59, -.44))
    m += knuckle(-1.50, 1.50, .42)
    m += foot(2.92, .70, .44, .10).at(T(0, .25, -.50))
    # what carries the head
    return m + turned([(0, z1 - .02), (1.44, z1 - .02), (1.44, HEAD[3] + .02), (0, HEAD[3] + .02)], 18, flat(s.CHROME), (1, 2), gloss=1).at(T(0, hy))


def window():
    """Outside on the lid, seen from behind: camera, mirror and lamp"""
    py, pw, ph = PILL
    p, n = rounded(pw, ph, .64, 5, 0, py)
    g = wall(pushed(p, n, -.07), n, -.01, .06, flat(s.CHROME), q=pushed(p, n, .02), n0=.4, n1=2, gloss=1)
    q = pushed(p, n, .02)
    g += wall(pushed(p, n, .06), n, .035, .06, flat(s.CHROME), inward=True, n0=1, n1=2, q=q, gloss=1)
    g += plate(pushed(p, n, .06), .035, 1, flat(s.PILL), (), 9, .30, gloss=.9)
    lens = turned([(.50, 0), (.50, .11), (.44, .16), (.37, .15), (.34, .09), (.22, .04), (0, .085)], 18,
                  lambda i, t, a, b: (s.CHROME, s.CHROME, s.CORAL, s.DARK, s.DARK, s.LENS)[i].flat, (1, 3, 5), gloss=1)
    g += lens.at(T(-.84, py, .03))
    g += turned([(.34, 0), (.34, .05), (.29, .07), (0, .13)], 14, lambda i, t, a, b: (s.CHROME if i < 2 else s.MIRROR).flat, (2,), gloss=1).at(T(.28, py, .03))
    g += block(.40, .26, .06, .08, flat(s.FLASH), .02, 1, 9, gloss=.9).at(T(1.14, py, .05))
    return g.at(T(0, 0, ARM[2]) @ R('y', 180))


def flap():
    """The corner of the sticker that has come off, curled up: seen from behind like `lid_out`, and paper has two sides"""
    a, (cx, cy), way, m = math.radians(TILT), SPOT_PIC, np.array((-.7071, .7071)), Mesh()
    a0, a1 = np.array((.80, -.315)), np.array((.515, -.60))

    def put(q, d, h):
        u, v = q + way * d + ((a0 + a1) / 2 - q) * d * 3
        return cx - (u * math.cos(a) - v * math.sin(a)), cy - (u * math.sin(a) + v * math.cos(a)), h
    for (d0, h0), (d1, h1) in (((0, .004), (.08, .025)), ((.08, .025), (.15, .08)), ((.15, .08), (.19, .16))):
        c = [put(a0, d0, h0), put(a1, d0, h0), put(a1, d1, h1), put(a0, d1, h1)]
        for f in (c, c[::-1]):
            m.face(f, s.GLUE.flat, (0, 0, 1), gloss=.1)            # thin paper: as bright as the light on the lid
    return m.at(T(0, 0, ARM[2]) @ R('y', 180))


def head():
    w, h, _, z0, z1 = HEAD
    hole, hn = rounded(4.46, 6.26, .36, 3)
    m = half(w, h, .55, z0, z1, 0, flat(s.BRIGHT), s.REAR, s.THIN, .12)
    m = Mesh(m.t[(np.abs(m.t[:, :, 2] - z1) > 1e-6).any(1)])        # its face is open where the glass lies
    m += plate(pushed(*rounded(w, h, .55, 4), .12), z1, 1, flat(s.BRIGHT), [hole], 9, gloss=.62)
    gw, gh = GLASS[0] / 2, GLASS[1] / 2
    sq = np.array([(-gw, -gh), (gw, -gh), (gw, gh), (-gw, gh)]) + (0, UPON)
    # less than a point high: nearly as bright as what lies beside them, or they are broken black lines
    m += wall(hole, hn, z1 - .05, z1, flat(s.BRIGHT), inward=True, gloss=.3)
    m += plate(hole, z1 - .05, 1, s.BEZEL, [sq], 9, gloss=.7)
    return m + wall(sq, outward(sq), z1 - .09, z1 - .05, flat(s.EDGE), inward=True, gloss=.2)


def screen(lying):
    """Its picture is painted while the toy runs, 110 x 146 points upright and 195 x 146 lying, in the corner of 256 x 256"""
    w, h, z = GLASS[0] / 2, GLASS[1] / 2, HEAD[4] - .085
    u, v = (195 if lying else 110) / 256, 146 / 256
    c = [(x, y + UPON, z) for x, y in ((-w, -h), (w, -h), (w, h), (-w, h))]
    # turned to the left it lies: its right edge is up then
    return Mesh().face(c, [(u, v), (u, 0), (0, 0), (0, v)] if lying else [(0, v), (u, v), (u, 0), (0, 0)], gloss=.5)


low, hold, up, out = weld(lower()), weld(arm()), weld(head()), weld(window())
lid = lambda a: T(0, *PIN) @ R('x', 180 - a)
disc = T(0, HEAD[2])
keys = {n: sum((key(c).at(T(*KEYS[c][:2], 0)) for c in r), Mesh()) for n, r in ROWS.items()}
field = sum(keys.values(), Mesh()) + (ring() + middle()).at(T(0, NAV, 0))
for name, m in dict(low=low, arm=hold + out, head=up + screen(False)).items():
    print(' ', name, end=': ')
    toy.whole(m)
    print('closed')
for a, roll in ((0, 0), (155, 0), (155, 45), (155, 90)):
    toy.whole(low, side(), field.at(T(0, 0, D / 2)), (hold + out + (up + screen(False)).at(disc @ R('z', roll))).at(lid(a)))

toy.part('LOW', low, [], lambda c: c[:, 2] < D / 2 - .004)
toy.part('SIDE', side(), painted=True)
toy.part('BACK', out + flap(), painted=True)
toy.part('ARM', hold, [], lambda c: (np.abs(c[:, 2] - ARM[2]) > .004) & (np.abs(c[:, 2] - ARM[3]) > .004))
toy.part('HEAD', up, painted=True)
for n, m in keys.items():
    toy.part(n, m, painted=True)
for i, c in enumerate(KEYS):
    toy.part(f'KEY{i}', key(c), painted=True)
toy.part('RING', ring(), painted=True)
toy.part('OK', middle(), painted=True)
toy.part('LCD', screen(False), painted=True)
toy.part('LCD_LIES', screen(True), painted=True)
p, n = rounded(.52, .17, .084, 2)                       # a lamp behind a milky window, on the step before the hinge
lamp = wall(p, n, -.03, .01, flat(s.LAMP), q=pushed(p, n, .02), n0=.3, n1=1, gloss=.6) + plate(pushed(p, n, .02), .01, 1, flat(s.LAMP), (), 9, .3, gloss=.6)
toy.part('LAMP', lamp.at(T(0, .59, -.12)), painted=True)
toy.picture('BLANK', np.ones((8, 8, 3)) * .5, 'rgb565')
toy.picture('PANE', np.zeros((8, 8, 4)) + (.55, .57, .62, .12), 'la4')
toy.glass('GLASS', plate(rounded(4.54, 6.34, .40, 3)[0], HEAD[4] - .012, 1, lambda *_: (.5, .5), (), 9, .25, gloss=1))
toy.shadow('SHADE', rounded(W, L, .7)[0])
toy.shadow('SHADE_LID', rounded(W, HEAD[1], .6)[0])


def town():
    """The moving pieces of the LCD, from the same indexed dots the telephone paints when it stands still."""
    gen = Path(__file__).resolve().parents[2] / 'crates/toys/c/pocket/gen'
    header = (gen / 'art.h').read_text(encoding='utf-8')
    indexed = np.frombuffer((gen / 'art.bin').read_bytes(), dtype=np.uint8)
    palette = indexed[:512].view('<u2')[:, None]
    colours = ((palette >> [0, 5, 10]) & 31) / 31.
    colours = np.column_stack([colours, np.arange(256) != 0])
    for name, rect in zip(re.findall(r'    ART_(\w+),', header), re.findall(r'{(\d+), (\d+), (\d+)}', header), strict=True):
        if not name.startswith(('CLOUD', 'FAR', 'ROOF', 'WASH', 'PLANE')):
            continue
        w, h, at = map(int, rect)
        toy.g.sprite(name, colours[indexed[at:at + w * h].reshape(h, w)], fmt='rgba5551', dither=False)
    toy.g.sprite('WHITE', np.ones((2, 2, 4)), fmt='rgba5551', dither=False)


town()
# Through a narrow opening only the painted tops are needed. Keep the camera
# and sticker on the back in the same picture without drawing all the bevels.
tops = Mesh(field.t[(field.t[:, :, 2] >= .09).all(axis=1)])
toy.part('TOPS', tops, painted=True)
toy.save()
