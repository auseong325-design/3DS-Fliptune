# SPDX-License-Identifier: MIT
"""Makes assets/phone.ftg:   bash tools/newtoy.sh phone
A folding telephone of about 2004: 47 x 93 mm folded, the lower half 10.5 mm thick, the lid 8.6, measured on photographs of several
telephones of those years, none of them copied. The origin lies in the middle of the end of the lower half where the hinge is, y away
from the hand. The lid has its own origin in its pin and is built as if it were opened flat, its display towards the eye."""
import math
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'tools/art'))
from form import Mesh, R, T, ball, block, box, circle, outward, plate, pushed, rounded, solid, tube, turned, unit, wall, weld
from stuff import FONTS, Paint, noise
from toy import Toy

W, L, D = 4.7, 9.3, 1.05                                # the lower half
TALL, LD = 8.6, .86                                     # the lid
PIN = (.16, .62)                                        # its axis: y, z
FROM, IN, OUT = .25, -.10, -.96                         # where the lid begins, and its two faces, from the pin
CM = 22                                                 # points to the centimetre of what lies before the hand
PINK, ROSE = (206, 128, 150), (236, 186, 198)
WORN = (244, 222, 226)                                  # what comes to light where the paint is gone
PEARL, CHROME = (214, 212, 216), (176, 180, 188)
NAVY, GAP = (38, 46, 84), (58, 58, 68)
UP = .17                                                # how far the keys stand out
toy = Toy('phone')

# ---- the keys: middle and size, as KEYS in crates/toys/src/phone.rs
KEYS = {c: ((i % 3 - 1) * 1.38, -4.62 - i // 3 * 1.04, 1.24, .86) for i, c in enumerate('123456789*0#')}
KEYS |= {c: ((i - 1) * 1.38, -3.72, 1.24, .56) for i, c in enumerate(('SEND', 'CLEAR', 'END'))}
KEYS |= {c: ((-1.62, 1.62)[i % 2], (-1.32, -2.32)[i // 2], .96, .56) for i, c in enumerate(('LIST', 'MEMO', 'SONG', 'BELL'))}
RING, OK, NAV = .98, .43, -2.10
ROWS = dict(ROW1='123', ROW2='456', ROW3='789', ROW4='*0#', CALLS=('SEND', 'CLEAR', 'END'), SOFT=('LIST', 'MEMO', 'SONG', 'BELL'))

# the consonants and strokes of the letters, 8 x 9 points, two hexadecimal digits a row
JAMO = dict(zip('ㄱㅋㄴㄹㄷㅌㅂㅍㅅㅎㅈㅊㅇㅁㅣㆍㅡ', (
    'fe0202020202040408 fe0202027e02040408 8080808080808080fe fe020202fe808080fe fe80808080808080fe fe808080fc808080fe '
    '828282fe82828282fe fe44444444444444fe 101010102828444482 1000fe003844444438 fe1010102828444482 1000fe101028284482 '
    '384482828282824438 fe82828282828282fe 101010101010101010 000000383838000000 00000000fe00000000').split()))
KOREAN = dict(zip('1234567890', ('ㅣ', 'ㆍ', 'ㅡ', 'ㄱㅋ', 'ㄴㄹ', 'ㄷㅌ', 'ㅂㅍ', 'ㅅㅎ', 'ㅈㅊ', 'ㅇㅁ')))
LATIN = dict(zip('23456789', ('ABC', 'DEF', 'GHI', 'JKL', 'MNO', 'PQRS', 'TUV', 'WXYZ')))
TINY = dict(A='25755', B='65656', C='34443', D='65556', E='74647', F='74644', G='34553', H='55755', I='72227', J='11152', K='55655', L='44447',
            M='57755', N='65555', O='25552', P='65644', Q='25573', R='65655', S='34216', T='72222', U='55557', V='55552', W='55775', X='55255', Y='55222', Z='71247')
SIGNS = dict(LIST=('1000111111', '0000000000', '0000000000', '1000111111', '0000000000', '0000000000', '1000111111'),
             MEMO=('11111111111', '11000000011', '10100000101', '10011011001', '10000100001', '10000000001', '11111111111'),
             SONG=('00011111', '00011111', '00010001', '00010001', '01110111', '11111111', '01100110'),
             BELL=('0001000', '0011100', '0111110', '0111110', '0111110', '1111111', '0001000'),
             SEND=('0000000001100', '0110000011110', '1111000111110', '1111111111100', '0111111111000', '0001111100000'),
             END=('0001111111000', '0111111111110', '1111111111111', '1111000001111', '1110000000111'))


def tiny(word):
    rows = [' '.join(f'{int(TINY[c][i]):03b}' for c in word).replace(' ', '0') for i in range(5)]
    return np.array([[int(b) for b in r] for r in rows])


def jamo(word):
    return np.concatenate([[[int(JAMO[c][2 * j:2 * j + 2], 16) >> 7 - a & 1 for a in range(8)] for j in range(9)] for c in word], 1)[:, :-1]


def letters(word, font='Galmuri11-Bold', size=12):
    im = Image.new('1', (80, 20))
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
    """All caps at their places, by day and with the lamps behind them. Letters are holes in the paint: the light comes through."""
    cap, ink, soft = ((226, 228, 234), NAVY, (150, 66, 104)) if not lit else ((84, 128, 222), (236, 248, 255), (255, 214, 232))
    p = Paint(4.4, 7.6, CM, cap, seed=3, at=(0, -4.55))
    tint = dict(SEND=((196, 224, 200), (34, 128, 76)), END=((236, 204, 202), (190, 48, 54)), OK=((238, 232, 234), NAVY)) if not lit else \
        dict(SEND=((58, 176, 124), (236, 255, 244)), END=((214, 84, 104), (255, 240, 240)), OK=((120, 168, 250), (250, 253, 255)))
    ring = p.round(0, NAV, RING + .1)
    p.lay(ring, (206, 208, 216) if not lit else (70, 110, 206))
    p.lay(p.round(0, NAV, OK + .02), tint['OK'][0])
    for c, (x, y, w, h) in KEYS.items():
        if c in tint:
            p.box(x - w / 2 - .05, y - h / 2 - .05, x + w / 2 + .05, y + h / 2 + .05, tint[c][0])
        if lit:                                         # one lamp below the middle of each cap
            near = np.exp(-((p.x - x) / (w * .55)) ** 2 - ((p.y - y) / (h * .7)) ** 2) * p.area(x - w / 2, y - h / 2, x + w / 2, y + h / 2)
            p.a *= (1 + .24 * near)[..., None]
    p.grain(.012, .02)
    for c, (x, y, w, h) in KEYS.items():
        k = 1 / CM
        if c in SIGNS:
            stamp(p, x, y, np.array([[int(b) for b in r] for r in SIGNS[c]]), tint.get(c, (0, ink))[1])
        elif c == 'CLEAR':
            stamp(p, x, y, letters('취소', 'Galmuri9', 10), ink)
        elif c in '*#':
            stamp(p, x, y, letters(c), ink)
        else:
            stamp(p, x - 8 * k, y, letters(c), ink)
            two = len(KOREAN[c]) == 2
            stamp(p, x + 4 * k, y + (3 if c in LATIN else 0) * k, jamo(KOREAN[c]), soft)
            if c in LATIN:
                stamp(p, x + (5 if len(LATIN[c]) < 4 else 4.5) * k, y - 5.5 * k, tiny(LATIN[c]), ink, .85)
    stamp(p, 0, NAV, letters('OK', 'Galmuri9', 10), tint['OK'][1])
    for a in range(4):                                  # four ways on the ring
        s = [(.10, -.07), (-.10, -.07), (0, .08)]
        t = a * math.pi / 2
        q = [(sx * math.cos(t) - (sy + .71) * math.sin(t), NAV + sx * math.sin(t) + (sy + .71) * math.cos(t)) for sx, sy in s]
        p.lay(p.mask(lambda d, f: d.polygon([f(*v) for v in q], 255)), ink, .9)
    return p


def low_front():
    p = Paint(W, L, CM, PEARL, seed=10, at=(0, -L / 2)).grain(.014, .022)
    field = np.zeros((p.h, p.w))
    for x, y, w, h in KEYS.values():
        field = np.maximum(field, p.area(x - w / 2 - .035, y - h / 2 - .035, x + w / 2 + .035, y + h / 2 + .035, .18))
    field = np.maximum(field, p.round(0, NAV, RING + .04))
    p.under(field, .07, .30).lay(field, GAP)
    # the seam between the pearl plate and the pink shell
    p.under(p.area(-W / 2 + .13, -L + .13, W / 2 - .13, -.13, .70), .035, .30)
    mic = p.area(-.16, -8.72, .16, -8.655, .03)
    p.under(mic, .05, .3).lay(mic, (40, 40, 48))
    p.worn(p.rim(.10), (236, 234, 232), .5)
    rub = np.exp(-((p.x + 1.6) / .8) ** 2 - ((p.y + 8.7) / .5) ** 2)
    return p.lay(np.clip(rub * (.7 + noise(p.w, p.h, 4, 14)), 0, 1), (188, 180, 176), .35).scratches(7, (190, 188, 194), (.2, .7), .5, 1 - field)


def low_back():
    """What nobody sees while it lies there: the battery with its latch and its paper"""
    p = Paint(W, L, 14, PINK, seed=20, at=(0, -L / 2)).grain(.03, .05)
    door = p.area(-1.98, -8.9, 1.98, -2.9, .3)
    p.under(door, .06, .45).under(door, .04, .3, outside=False)
    p.box(-.55, -2.62, .55, -2.34, (150, 92, 110), r=.1).relief(p.area(-.55, -2.62, .55, -2.34, .1), .3)
    for x in (-1.72, 1.72):
        for y in (-1.0, -9.0):
            p.disc(x, y, .20, (120, 74, 90)).disc(x, y, .15, (170, 104, 124))
    paper = p.area(-1.6, -8.3, 1.6, -5.6, .06)
    p.under(paper, .06, .3).lay(paper, (234, 232, 224))
    p.box(-1.6, -6.35, 1.6, -5.6, (92, 98, 116))
    p.text(0, -5.97, 'Li-ion', 'Galmuri9', 1, (240, 240, 236))
    p.text(0, -6.75, '900mAh', 'Galmuri9', 1, (70, 74, 90))
    g, x = np.random.default_rng(22), -1.35
    while x < 1.25:
        w = g.choice((1, 1, 2)) / 14
        p.box(x, -7.55, x + w, -7.12, (58, 60, 70))
        x += w + g.choice((1, 1, 2)) / 14
    p.text(0, -7.92, 'KOREA', 'Galmuri9', 1, (110, 112, 122))
    return p.scratches(14, (226, 166, 182), (.3, 1.4), .5).worn(p.rim(.14), ROSE, .7)


def lid_in():
    p = Paint(W, TALL, 28, PEARL, seed=30, at=(0, FROM + TALL / 2)).grain(.014, .022)
    p.under(p.area(-W / 2 + .13, FROM + .13, W / 2 - .13, FROM + TALL - .13, .70), .035, .30)
    frame = p.area(-1.98, 2.78, 1.98, 7.32, .24)
    p.under(frame, .06, .4)
    ear = p.area(-.62, 7.90, .62, 8.06, .08)
    p.relief(p.area(-.80, 7.78, .80, 8.18, .2), .22, raised=False).under(ear, .05, .35).lay(ear, (74, 76, 86))
    for i in range(5):
        p.disc(-.44 + i * .22, 7.98, .05, (22, 22, 28))
    for x in (-1.80, 1.80):                             # soft stops, so that the halves do not knock
        p.under(p.round(x, 8.32, .15), .05, .35).disc(x, 8.32, .15, (150, 150, 158)).disc(x - .02, 8.34, .10, (168, 168, 176))
    p.text(-1.85, 1.42, '64화음', 'Galmuri11-Bold', 1, (150, 72, 100), 'lm')
    p.text(-1.85, .96, '65,536 COLOR', 'Galmuri9', 1, (112, 114, 128), 'lm')
    p.worn(p.rim(.10), (236, 234, 232), .5)
    return p.scratches(6, (192, 190, 196), (.2, .8), .4)


def lid_out():
    """Seen from behind: x to the right there, y still away from the hinge"""
    p = Paint(W, TALL, CM, PINK, seed=40, at=(0, FROM + TALL / 2)).grain(.012, .035)
    p.under(p.area(-1.86, 3.84, 1.86, 6.56, .63), .06, .45)
    p.under(p.round(0, 7.45, .48), .10, .45)
    stamp(p, 0, 8.20, letters('1.3M PIXEL', 'Galmuri9', 10)[::-1, ::-1], (252, 238, 242))
    for i in range(5):                                  # the loudspeaker for the bell
        h = .50 - abs(i - 2) * .12
        slot = p.area((i - 2) * .27 - .055, 2.15 - h / 2, (i - 2) * .27 + .055, 2.15 + h / 2, .05)
        p.under(slot, .05, .3).lay(slot, (44, 32, 40))
    # The paint is gone where it knocks against things: along the edge of the flat face, .15 inside of the outline, most at the free corners
    far = distance_transform_edt(p.area(-W / 2, FROM, W / 2, FROM + TALL, .85) > .5) / p.cm
    near = np.exp(-(np.hypot(np.abs(p.x) - W / 2 + .3, p.y - FROM - TALL + .3) / .7) ** 2)
    p.worn(np.clip(1 - (far - .13) / (.10 + .12 * near), 0, 1) * (.45 + .55 * near), WORN, .9)
    return p.scratches(22, (234, 184, 198), (.2, 1.1), .5)


def around(high, seed):
    p = Paint(27, high, 13, PINK, seed=seed).grain(.02, .04)
    p.box(-20, -.035, 20, .035, (128, 74, 92))          # where the halves of the shell meet
    # each corner takes a fifth of the way round, and has knocked against most
    corner = np.exp(-(((p.x / 27 + .5) * 4 % 1 - .4) / .26) ** 2)
    return p.worn(p.rim(.12), ROSE, .6).worn(p.rim(.20) * corner, WORN, .85)


# only its lower rim has a picture, the rest repeats the last row
bezel = Paint(3.96, .84, 28, (30, 31, 38), seed=50, at=(0, 3.20)).grain(.02, .02)
bezel.text(0, 3.20, 'fliptune', 'Galmuri11-Bold', 1, (156, 160, 176))
s = toy.skins((512, 256), FRONT=low_front(), BACK=low_back(), LID=lid_in(), COVER=lid_out(), AROUND=around(D, 60), BEZEL=bezel, PINK=PINK, ROSE=ROSE,
              PEARL=PEARL, CHROME=CHROME, DARK=(26, 26, 32), RIM=(84, 82, 92), LENS=(24, 28, 52), STEEL=(168, 172, 180), RUBBER=(120, 120, 130), CORD=(214, 208, 200),
              CAP=(196, 200, 210), YELLOW=(236, 186, 60), BLUE=(92, 160, 204), WHITE=(232, 230, 226), RED=(214, 92, 128), GREEN=(120, 176, 108))
k = toy.skins((128, 256), 'DAY', PAD=pad(False)).PAD
toy.skins((128, 256), 'LIT', PAD=pad(True))
flat = lambda c: (lambda *_: c.flat)


# ---- shapes
def half(w, h, d, y, front, back, holes=(), bevel=.15):
    """One half of the shell, from y on away from the hinge, its middle at z 0"""
    p, n = rounded(w, h, .85, 4, 0, y)
    m = len(p)
    return solid(p, n, -d / 2, d / 2, bevel, front, lambda x, y: back(-x, y), lambda i, t: s.AROUND.part(i / m, t), 9, .10, holes, gloss=.62)


def key(c):
    x, y, w, h = KEYS[c]
    p, n = rounded(w, h, .17, 1)
    m, e = Mesh(), .06
    q = pushed(p, n, e)
    at = lambda i, t: k(*(p[i % len(p)] * (1 - t) + q[i % len(p)] * t + (x, y)))
    m += wall(p, n, -.12, UP - e, lambda i, t: k(*(p[i % len(p)] + (x, y))), n1=.3, gloss=.5, rgb=(.80, .81, .85))
    m += wall(p, n, UP - e, UP, at, q=q, n0=.4, n1=1.6, gloss=.6)
    return m + plate(q, UP, 1, lambda a, b: k(a + x, b + y), (), 9, .35, gloss=.55)


def ring():
    at = lambda i, t, x, y: k(x, y + NAV)
    m = turned([(RING, -.12), (RING, .10), (RING - .07, UP), (OK + .08, UP - .03), (OK + .04, -.12)], 22, at, (1, 3), gloss=.6)
    return m


def middle():
    at = lambda i, t, x, y: k(x, y + NAV)
    return turned([(OK, -.12), (OK, .13), (OK - .06, UP + .03), (0, UP + .03)], 14, at, (1,), gloss=.6)


def knuckle(x0, x1, r=.43, k=12):
    """A round end of the hinge along x, the axis in the origin"""
    e = .05
    return turned([(0, x0), (r - e, x0), (r, x0 + e), (r, x1 - e), (r - e, x1), (0, x1)], k, flat(s.PINK), (1, 4), gloss=.62).at(R('y', 90))


def lower():
    m = half(W, L, D, -L / 2, s.FRONT, s.BACK)
    pin = T(0, *PIN)
    for x in (-1, 1):
        m += knuckle(*sorted((x * 1.62, x * 2.32))).at(pin)
        # the foot that carries it
        m += box(.70, .86, .80, s.PINK.flat, gloss=.62).at(T(x * 1.97, .02, .20))
    # the tube of the aerial, moulded onto the right edge: as long as the rod that goes into it
    t = [(0, -3.72), (.14, -3.62), (.25, -3.3), (.27, -2.95), (.27, -.03), (.23, .02), (0, .02)]
    m += turned(t, 12, flat(s.PINK), (5,), gloss=.62).at(T(2.47, 0, .02) @ R('x', -90))
    # the eye for the strap
    a = np.linspace(-1.75, 1.75, 6)
    m += tube(np.stack([-W / 2 + .02 - .26 * np.cos(a), -.62 + .22 * np.sin(a), a * 0], 1), .055, 5, flat(s.CHROME), gloss=1)
    return m


def side():
    """Louder and softer, on the left edge"""
    return block(.24, 1.5, .34, .08, flat(s.CHROME), .04, 1, 9, gloss=.8).at(T(-W / 2 + .01, -3.4, 0))


def lid():
    y, z = FROM + TALL / 2, (IN + OUT) / 2
    hole, hn = rounded(3.92, 4.5, .22, 3, 0, 5.05)
    back = np.array(rounded(3.46, 2.46, .5, 4, 0, 5.2)[0])
    m = half(W, TALL, LD, 0, lambda a, b: s.LID(a, b + y), lambda a, b: s.COVER(a, b + y), ()).at(T(0, y, z))
    # both displays lie in a bed: cut the faces open there
    keep = lambda t, zz, o: ~((np.abs(t[:, :, 2] - zz) < 1e-6).all(1) & o)
    m = Mesh(m.t[keep(m.t, IN, True) & keep(m.t, OUT, True)])
    p, n = rounded(W, TALL, .85, 4, 0, y)
    q = pushed(p, n, .15)
    m += plate(q, IN, 1, s.LID, [hole], 9, .10, gloss=.5)
    b2 = back[::-1] * (-1, 1)
    bn = outward(b2)
    crest = pushed(b2, bn, -.06)                        # of the ring of metal around the outer display
    m += plate(q[::-1] * (-1, 1), -OUT, 1, s.COVER, [crest], 9, .10, gloss=.72).at(R('y', 180))
    sq = np.array([(-1.68, 3.62), (1.68, 3.62), (1.68, 6.98), (-1.68, 6.98)])
    m += wall(hole, hn, IN - .05, IN, flat(s.RIM), inward=True, gloss=.3)
    m += plate(hole, IN - .05, 1, s.BEZEL, [sq], 9, gloss=.7)
    m += wall(sq, outward(sq), IN - .10, IN - .05, flat(s.DARK), inward=True, gloss=.2)
    # the outer one
    o2 = np.array([(-1.45, 4.36), (1.45, 4.36), (1.45, 6.04), (-1.45, 6.04)])
    g = wall(pushed(b2, bn, -.13), bn, -OUT, -OUT + .05, flat(s.CHROME), n0=.3, n1=2, q=crest, gloss=1)
    g += wall(b2, bn, -OUT - .05, -OUT + .05, flat(s.CHROME), inward=True, n0=0, n1=2, q=crest, gloss=1)
    g += plate(b2, -OUT - .05, 1, flat(s.DARK), [o2], 9, gloss=.7)
    g += wall(o2, outward(o2), -OUT - .09, -OUT - .05, flat(s.DARK), inward=True, gloss=.2)
    # the eye of the camera: a ring of metal, a slope, glass deep inside
    lens = turned([(.46, 0), (.46, .06), (.40, .11), (.31, .10), (.25, .02), (0, .06)], 16,
                  lambda i, t, a, b: (s.CHROME if i < 3 else s.DARK if i == 3 else s.LENS).flat, (3, 4), gloss=1)
    g += lens.at(T(0, 7.45, -OUT))
    m += g.at(R('y', 180))
    m += knuckle(-1.59, 1.59)
    m += box(3.16, .56, .56, s.PINK.flat, gloss=.62).at(T(0, .22, -.42))
    return m


def screen(x0, y0, x1, y1, z, u, v, turn=False):
    """A display: its picture is painted while the toy runs, `u`, `v`: how much of the texture it fills"""
    z = -z if turn else z
    m = Mesh().face([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(0, v), (u, v), (u, 0), (0, 0)], gloss=.5)
    return m.at(T(0, y0 + y1, 0) @ R('z', 180) @ R('y', 180)) if turn else m


def star(r0, r1, thick):
    a = np.arange(10) * math.pi / 5 + math.pi / 2
    p = np.stack([np.cos(a) * np.where(np.arange(10) % 2, r1, r0), np.sin(a) * np.where(np.arange(10) % 2, r1, r0)], 1)
    m = Mesh()
    for i in range(10):
        a_, b_ = p[i], p[(i + 1) % 10]
        m.face([(0, 0, thick), (*a_, .05), (*b_, .05)], s.YELLOW.flat, gloss=.7)
        m.face([(0, 0, -thick), (*b_, -.05), (*a_, -.05)], s.YELLOW.flat, gloss=.7)
        m.face([(*a_, -.05), (*b_, -.05), (*b_, .05), (*a_, .05)], s.YELLOW.flat, gloss=.7)
    return m


def heart(size, thick):
    """The other pendant, as high as the star: round to both sides, its tip away from the strap"""
    a = np.linspace(0, 2 * math.pi, 18, endpoint=False) + math.pi / 18
    x, y = 16 * np.sin(a) ** 3, 13 * np.cos(a) - 5 * np.cos(2 * a) - 2 * np.cos(3 * a) - np.cos(4 * a) + 2
    outer = np.stack([x, y], 1) * size / 17
    m, rings = Mesh(), [(1, .05), (.72, thick * .8), (0, thick)]
    for side in (1, -1):
        for (k0, z0), (k1, z1) in zip(rings, rings[1:]):
            for i in range(18):
                p, q = outer[i], outer[(i + 1) % 18]
                f = [(*p * k0, z0 * side), (*p * k1, z1 * side), (*q * k1, z1 * side), (*q * k0, z0 * side)]
                f = f[:1] + f[2:] if k1 == 0 else f
                m.face(f if side > 0 else f[::-1], s.RED.flat, gloss=.8)
    for i in range(18):
        p, q = outer[i], outer[(i + 1) % 18]
        m.face([(*p, -.05), (*p, .05), (*q, .05), (*q, -.05)], s.RED.flat, gloss=.8)
    return m


low, up = weld(lower()), weld(lid())
shut, open_ = T(0, *PIN) @ R('x', 180), T(0, *PIN) @ R('x', 25)
lcd = screen(-1.68, 3.62, 1.68, 6.98, IN - .09, 1, 1)
out = screen(-1.45, 4.36, 1.45, 6.04, OUT + .08, 48 / 64, 27 / 32, True)
knob = turned([(0, -.1), (.07, -.1), (.07, .02), (.17, .02), (.21, .10), (.21, .62), (.15, .82), (0, .86)], 12, flat(s.PINK), (2, 3), gloss=.62) \
    + turned([(0, -3.5), (.075, -3.5), (.075, 0)], 8, flat(s.STEEL), gloss=1)
knob = knob.at(R('x', -90))
tail = T(2.47, .03, .02)
keys = {n: sum((key(c).at(T(*KEYS[c][:2], 0)) for c in r), Mesh()) for n, r in ROWS.items()}
field = sum(keys.values(), Mesh()) + (ring() + middle()).at(T(0, NAV, 0))
for name, m in dict(low=low + knob.at(tail), up=up + lcd + out, star=star(.62, .30, .2), heart=heart(.56, .22)).items():
    print(' ', name, end=': ')
    toy.whole(m)
    print('closed')
for at in (shut, open_):
    toy.whole(low, side(), (up + lcd + out).at(at), knob.at(tail), field.at(T(0, 0, D / 2)))

face = lambda z: lambda c: np.abs(c[:, 2] - z) > .004
toy.part('LOW', low, [], face(D / 2))
toy.part('SIDE', side(), painted=True)
toy.part('LID', up, [], lambda c: (np.abs(c[:, 2] - IN) > .004) & (np.abs(c[:, 2] - OUT) > .004))
for n, m in keys.items():
    toy.part(n, m, painted=True)
for i, c in enumerate(KEYS):
    toy.part(f'KEY{i}', key(c), painted=True)
toy.part('RING', ring(), painted=True)
toy.part('OK', middle(), painted=True)
toy.part('LCD', lcd, painted=True)
toy.part('LCD_OUT', out, painted=True)
toy.part('ART', screen(-1.68 + 6 / 128 * 3.36, 6.98 - 68 / 128 * 3.36, -1.68 + 54 / 128 * 3.36, 6.98 - 20 / 128 * 3.36, IN - .085, 1, 1), painted=True)
toy.part('AERIAL', knob, painted=True)
for n, c in dict(BEAD0=s.YELLOW, BEAD1=s.BLUE, BEAD2=s.WHITE, BEAD3=s.RED, BEAD4=s.GREEN).items():
    toy.part(n, ball(.235, 7, 4, flat(c), gloss=.8), painted=True)
toy.part('CORD', tube([(0, 0, 0), (0, 1, 0)], .045, 5, flat(s.CORD), gloss=.1), painted=True)
toy.part('STAR', star(.62, .30, .2), painted=True)
toy.part('HEART', heart(.56, .22), painted=True)
toy.picture('BLANK', np.ones((8, 8, 3)) * .5, 'rgb565')
toy.picture('PANE', np.zeros((8, 8, 4)) + (.55, .57, .62, .12), 'la4')
toy.glass('GLASS', plate(rounded(3.90, 4.48, .2, 3, 0, 5.05)[0], IN - .012, 1, lambda *_: (.5, .5), (), 9, .25, gloss=1)
          + plate(rounded(3.44, 2.44, .48, 3, 0, 5.2)[0], -OUT - .012, 1, lambda *_: (.5, .5), (), 9, .45, gloss=1).at(R('y', 180)))
toy.shadow('SHADE', rounded(W, L, .8)[0])
toy.shadow('SPOT', circle(.24, 12), .5, 12, (.12, .05))
toy.save()
