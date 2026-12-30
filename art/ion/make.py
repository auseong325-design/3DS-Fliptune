# SPDX-License-Identifier: MIT
"""Ion Wave. Build from measured profiles, enamel, pressings and silk screen ink."""
import sys
from math import cos, sin, pi, exp
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot, even
from signs import Big, starter, star, tint

# The profiles are analytic. Supersample the edges instead of tracing rays.
S = 4 if len(sys.argv) == 1 or int(sys.argv[1]) >= 500 else 2
RIM = (3, 3, 4, 5)
rng = np.random.default_rng(351)


def scaled(p):
    return tuple(round(i*S) for i in p)


class Plate:
    def __init__(self, w, h, paint=None):
        self.im = Image.new('RGBA', (w*S, h*S))
        if paint:
            y, x = np.mgrid[:h, :w]
            # Dimples in the blue enamel catch the lamp along one edge.
            pits = rng.normal(size=(h//3+1, w//3+1)).astype('f')
            pits = np.asarray(Image.fromarray(pits).resize((w, h), Image.Resampling.BICUBIC))
            grain = np.roll(pits, 1, 0)-np.roll(pits, -1, 1)
            light = .49+.68*np.exp(-((x-50)**2+(y+40)**2)/75000)
            a = light[..., None]*paint+(grain*3+rng.normal(size=x.shape)*2)[..., None]
            self.im = Image.fromarray(np.clip(a, 0, 255).astype('uint8')).convert('RGBA').resize(self.im.size)
        self.d = ImageDraw.Draw(self.im)

    def box(self, p, c, r=0):
        self.d.rounded_rectangle(scaled(p), r*S, c)

    def disc(self, x, y, r, c, h=None):
        h = h or r
        self.d.ellipse(scaled((x-r, y-h, x+r, y+h)), c)

    def line(self, p, c, w=1):
        self.d.line([scaled(i) for i in p], c, max(1, round(w*S)), joint='curve')

    def shadow(self, p, r, blur, strength=190):
        m = Image.new('L', self.im.size)
        ImageDraw.Draw(m).rounded_rectangle(scaled(p), r*S, strength)
        self.im.paste((0, 3, 10), mask=m.filter(ImageFilter.GaussianBlur(blur*S)))

    def paste(self, obj, x, y):
        self.im.alpha_composite(obj.im, scaled((x, y)))

    def finish(self):
        return self.im.resize(tuple(i//S for i in self.im.size), Image.Resampling.LANCZOS)

    def window(self, x, y, w, h):
        for i, c in enumerate(('#526678', '#080c11', '#02050a', '#071523')):
            self.box((x+i, y+i, x+w-i, y+h+1-i), c, max(0, 3-i))

    def screw(self, x, y, a):
        self.disc(x, y+.7, 4.2, '#637281')
        self.disc(x, y, 4.1, '#071019')
        self.disc(x, y, 3, '#a8b4bd')
        self.disc(x+.45, y+.6, 2.6, '#536170')
        u, v = cos(a)*2.55, sin(a)*2.55
        self.line([(x-u, y-v), (x+u, y+v)], '#0b1623', 1.25)

    def arc(self, x, y, r, start, end, c, w):
        self.d.arc(scaled((x-r, y-r, x+r, y+r)), start, end, c, max(1, round(w*S)))

    def scale(self, x, y, a, b, start, end, n, major, c):
        for i in range(n+1):
            q = (start+(end-start)*i/n)*pi/180
            k = b if i % major == 0 else a+.47*(b-a)
            self.line([(x+cos(q)*d, y+sin(q)*d) for d in (a, k)], c, 1.4 if k == b else .7)


def lathe(p, x, y, radius, profile, flutes=0):
    # Concentric sections: distance in from the rim, shadow and key-light colours.
    r = int(radius*S)
    v, u = (np.mgrid[-r:r, -r:r]+.5)/S
    d = np.hypot(u, v)
    a = np.arctan2(v, u)
    light = .48-.46*np.cos(a-.91)
    if flutes:
        light += np.sin(flutes*a)*.28*np.minimum(1,d/radius*1.4)
    cols = np.array([[[int(c[j:j+2], 16) for j in (0, 2, 4)] for c in row[1:]] for row in profile])
    lut = [row[0] for row in profile]
    out = np.empty((*d.shape, 4), 'uint8')
    for j in range(3):
        dark, lit = (np.interp(radius-d, lut, c) for c in cols[:, :, j].T)
        out[..., j] = np.clip(dark+(lit-dark)*light, 0, 255)
    out[..., 3] = (d <= radius)*255
    p.im.alpha_composite(Image.fromarray(out), scaled((x-radius, y-radius)))


def push(r, down=False, main=False):
    c = r+5
    p = Plate(c*2, c*2)
    p.shadow((4, 4, c*2-1, c*2), r, 1.8)
    k = 1 if down else 3
    lathe(p, c, c, r, [(0, '03070b', '070809'), (1, '758697', '091321'), (2, '111c29', '03070c'),
                       (3, '030710', '010407'), (4, '030710', '010407')])
    if main:
        p.scale(c, c, r-3, r-7, 0, 360, 60, 5, '#56bed5')
    lip = r-(8 if main else 3)
    lathe(p, c, c+1, lip, [(0, '060d15', '254154'), (2, '0e2131', '566a79')], 72)
    y = c+1-k
    lathe(p, c, y, lip, [(0, '0a1721', '84ccdf'), (1, '19506b', 'c2faff'),
                        (2, '2c93b6', '6fd6e4'), (3, '0c2737', '183e53'),
                        (4, '102639', '486681'), (5, '091624', '254358'),
                        (lip-1, '08101a', '0e1a28')])
    p.arc(c, y, lip-5, 211, 278, '#6d8598', .5)
    if down:
        p.arc(c, y, lip-4, 0, 360, '#71eaff', 1.3)
    return p.finish()


def key(name, w=25, h=20):
    p = Plate(w+7, h+8)
    p.shadow((3, 4, w+5, h+6), 2, 1.1)
    edge, bevel, front, foot = {
        'KEY': ('#030811', '#668096', '#1b3246', '#0b1722'),
        'KEY_DOWN': ('#010409', '#10314b', '#0a1a2c', '#56e0fa'),
        'PLATE': ('#02080e', '#85919a', '#102236', '#071222'),
        'DARK': ('#0c273a', '#affaff', '#45dcff', '#1c7696'),
        'SLOT': ('#4d6978', '#02070e', '#020813', '#111e2b'),
        'PICK': ('#063849', '#60e3ff', '#075071', '#143854'),
    }[name]
    for i, c in enumerate((edge, foot, bevel, front)):
        a = [0, .75, 1, 2][i]
        y = [0, 1, .8, 2][i]
        b = [0, 1, 2.5, 2][i]
        p.box((3+a, 3+y, 3+w-a, 3+h-b), c, max(0, 2-i*.65))
    if name == 'PLATE':
        for x in (6, w):
            p.line([(x, 6), (x, h)], '#3d5360')
    return even(pack.rgba(p.finish()), RIM, 4)


def lower(play):
    p = Plate(320, 240, (43, 67, 91))
    p.box((0, 0, 320, 28), '#03090f')
    if play:
        p.window(7, 31, 306, 46)
        # A calibration curve printed across the plate disappears under the keys.
        p.window(-10, 91, 340, 86)
        for x in range(4, 320, 12):
            p.line([(x, 95), (x, 174)], '#10304a', .6)
        for y in range(98, 175, 12):
            p.line([(0, y), (320, y)], '#10304a', .6)
        for j, c in enumerate(('#1d5770', '#6ccad2')):
            p.line([(x, 134+(12+j*4)*sin(x*.048+j*.48-1.4)) for x in range(321)], c, .8)
        for x in (10, 310):
            for y in (85, 185):
                p.screw(x, y, x+y)
        for x in (56, 264):
            p.scale(x, 134, 36, 42, 212, 328, 20, 5, '#9fbfce')
            p.scale(x, 134, 36, 42, 32, 148, 20, 5, '#9fbfce')
        for x in (20, 198):
            for j in range(9):
                a = x+j*12
                p.box((a, 188, a+8, 191), '#4c6371', 1)
                p.box((a, 187, a+8, 190), '#060e17', 1)
        p.window(6, 198, 308, 35)
    else:
        p.window(4, 28, 312, 172)
        p.window(4, 202, 312, 34)
        p.line([(10, 53), (310, 53)], '#38617b')
        for i in range(60):
            x = 10+5*i
            p.line([(x, 53), (x, 50 if i%5 == 0 else 52)], '#598497', .6)
    return p.finish()


def tab(on, down):
    p = Plate(64, 28, (22, 37, 50))
    p.box((.5, 2, 63, 27), '#030910', 1.5)
    y = 4 if down else 2
    p.box((1, y, 62, 25), '#aeffff' if on else '#57718a', 1)
    p.box((2, y+1, 61, 24), '#43d6f8' if on else '#102232' if down else '#20384c')
    p.line([(3, 24), (61, 24)], '#1b90a4' if on else '#0a1423', 2)
    return p.finish()


def sleeve():
    p = Plate(128, 128, (6, 21, 33))
    for i in range(4, 128, 8):
        p.line([(i, 0), (i, 128)], '#173247', .6)
        p.line([(0, i), (128, i)], '#173247', .6)
    # A long-exposure vector plot from the same instrument in XY mode.
    p.disc(64,64,57,'#071721')
    p.scale(64,64,53,56,0,360,60,5,'#429aa4')
    for c,w in (('#0f3647',4),('#176771',2),('#90e7d9',.95)):
        for j in range(3):
            t=np.linspace(0,np.pi*2,340)
            path=[(64+45*np.sin(3*v+.27+j*.12),64+39*np.sin(2*v)) for v in t]
            p.line(path,c,w)
    for x in (10,118):
        p.line([(x,63),(x,66)],'#ffbf78',2)
    p.line([(61,64),(67,64)],'#62c9bb')
    p.line([(64,61),(64,67)],'#62c9bb')
    return p.finish()


def effects(g):
    masks = starter()
    step = Big(32, 26).poly([(2, 3), (14, 13), (2, 23)]).poly([(14, 3), (26, 13), (14, 23)]).box(26, 3, 30, 23).done()
    masks.update(S_PREV=step[:, ::-1], S_NEXT=step,
                 S_PLAY=Big(34, 40).poly([(5, 3), (31, 20), (5, 37)]).done(),
                 S_PAUSE=Big(34, 40).round(5, 5, 14, 35, 2).round(20, 5, 29, 35, 2).done(),
                 STAR=star(8, 4.25, 17), STAR_OFF=np.clip(star(8, 4.25, 17)-star(5.2, 2.55, 17), 0, 1),
                 DOT=Big(12, 13).oval(1, 7, 6, 12).oval(7, 6, 12, 11).box(4.5, 2, 6, 10)
                 .box(10.5, 1, 12, 9).poly([(5, 2), (12, 1), (12, 3), (5, 4)]).done(),
                 PLAYS=Big(13, 13).line([(0, 7), (3, 7), (5, 1), (8, 12), (10, 7), (13, 7)], 1.8).done(),
                 GRIP=Big(16, 12).box(1, 1, 3, 11).box(5, 1, 7, 11).box(9, 1, 11, 11).box(13, 1, 15, 11).done())
    for name, mask in masks.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='a4')


def buttons(g):
    for name in ('KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'SLOT', 'PICK'):
        g.nine(name, *key(name), fmt='rgba8')
    for name, r in [('BIG', 46), ('SIDE', 33), ('ROUND', 12)]:
        for down in [False, True]:
            g.sprite(name+'_DOWN'*down, push(r, down, name == 'BIG'), fmt='rgba8')
    for name in ['TAB', 'TAB_ON', 'TAB_DOWN']:
        g.sprite(name, tab(name == 'TAB_ON', name == 'TAB_DOWN'), fmt='rgba8')
    for name, w in [('FADER', 21), ('KNOB', 12)]:
        p = Plate(w+6, 19)
        p.shadow((4, 4, w+4, 18), 2, 1)
        p.box((3, 3, w+3, 16), '#03060b', 2)
        p.box((3.5, 3, w+2, 14), '#9fc7db', 1)
        p.box((4.5, 4, w+2, 14), '#295172')
        p.box((4.5, 7, w+2, 9), '#6dffff')
        g.sprite(name, p.finish(), fmt='rgba8')


def tube(p, x, y, r):
    p.shadow((x-r+2, y-r+7, x+r+4, y+r+8), r, 5, 225)
    lathe(p, x, y, r, [(0, '050a12', '0d1d28'), (2, '0e1720', '151d28'),
          (3, '101921', 'a0b3bb'), (5, '202a34', '5d7285'), (9, '0e1925', '536577'),
          (10, '02060c', '0a0e17'), (11, '536471', 'bbcbd0'), (12, '627986', '11141a'),
          (14, '202b30', '030709'), (17, '092f46', '05121a'), (18, '1b91ad', '277289')])
    size = r-18
    # Curved phosphor and the shadow of the mask. Axes have five minor divisions.
    v, u = (np.mgrid[-size*S:size*S, -size*S:size*S]+.5)/(S*size)
    d = np.hypot(u, v)
    t = np.clip(1-d, 0, 1)
    f = np.exp(-((u+.23)**2+(v+.17)**2)/.65)
    glass = np.empty((*u.shape, 4), 'uint8')
    glass[..., :3] = [4, 14, 19]+f[..., None]*[4, 37, 42]+np.exp(-t[..., None]*17)*[2, 12, 14]
    glass[..., 3] = (d < 1)*255
    p.im.alpha_composite(Image.fromarray(glass), scaled((x-size, y-size)))
    for i in range(-4, 5):
        a = size*i/5
        b = (size**2-a**2)**.5
        c = '#548e92' if i == 0 else '#245362'
        p.line([(x+a, y-b), (x+a, y+b)], c, .7)
        p.line([(x-b, y+a), (x+b, y+a)], c, .7)
    for i in range(-24, 25):
        a = size*i/25
        b = 3 if i%5 == 0 else 1.4
        p.line([(x+a, y-b), (x+a, y+b)], '#6eafba', .8)
        p.line([(x-b, y+a), (x+b, y+a)], '#6eafba', .8)
    p.scale(x, y, size+2, size+5, 0, 360, 120, 5, '#6e9ea6')
    for a in [222, 312, 43, 133]:
        p.screw(x+(r-6)*cos(a*pi/180), y+(r-6)*sin(a*pi/180), a)
    # A sliver of the overhead strip lamp reflected by the rounded glass.
    p.arc(x, y, size-5, 206, 261, '#36778b', 3.7)
    p.arc(x, y, size-5, 222, 243, '#7fbbca', 2.3)
    p.arc(x, y, size-10, 217, 240, '#478b9c', 1.1)
    p.arc(x, y, size-3, 23, 59, '#20637b', 1.4)
    p.arc(x, y, r-3, 186, 214, '#c4ccd0', .65)


def dial(p, x, y, r):
    p.scale(x, y, r+3, r+9, 140, 400, 30, 5, '#d3e3e1')
    p.shadow((x-r+1, y-r+6, x+r+4, y+r+8), r, 2.7, 230)
    lathe(p, x, y+2, r+1, [(0, '060809', '19232f'), (3, '161e27', '667381')], 36)
    lathe(p, x, y, r, [(0, '11151c', '8494a2'), (2, '04080a', '27323c'), (4, '071016', '4c6279')], 36)
    lathe(p, x, y, r-4, [(0, '142734', 'cedadd'), (1, '03050a', '10212d'), (3, '121722', '24384b'),
                          (r-4, '101927', '142234')])


def jack(p, x, y, hot):
    p.shadow((x-12, y-9, x+14, y+15), 12, 1.6)
    lathe(p, x, y, 12, [(0, '080a0b', '111b21'), (1, '3a3939', 'e9ede2'), (2, '161b24', '8898a6'),
                         (3, '631c12' if hot else '0a161f', 'ff875a' if hot else '314657'),
                         (6, '903512' if hot else '131821', 'bb4521' if hot else '172332'),
                         (7, 'ffd383', '88734d'), (8, '0c111a', '010304')])


def wire(p, path):
    for off, c, width in [(4, '#101b25', 9), (0, '#030910', 9), (0, '#0c283c', 7),
                          (-1, '#1c4b62', 5), (-2, '#508396', 1.5)]:
        p.line([(x, y+off) for x, y in path], c, width)


def wall():
    p = Plate(416, 240, (57, 82, 105))
    p.line([(0, 26), (416, 26)], '#030911', 2)
    p.line([(0, 27), (416, 27)], '#596d7d')
    for y in [34, 226]:
        for x in [17, 399]:
            p.screw(x, y, x*y)
    tube(p, 110, 130, 103)
    # The room behind the snapshot is visible when the player is empty.
    for i in range(11):
        y = 52+i*8
        p.box((237, y, 324, y+4), '#7c8a94', 2)
        p.box((237, y-1, 324, y+3), '#07111d', 2)
    dial(p, 376, 62, 21)
    # The owner's china-pencil mark, and the rubbed edge under the tuning hand.
    p.line([(347, 41), (350, 44), (350, 39)], '#eec580', 1.6)
    p.arc(376, 62, 26, 9, 37, '#929585', 1)
    p.arc(376, 62, 27, 16, 32, '#4f6672', 1.4)
    p.line([(18, 237), (48, 237), (53, 236)], '#7a8990', 1.2)
    p.line([(27, 237), (41, 237)], '#b4b5aa', .8)
    dial(p, 375, 116, 14)
    p.line([(375, 116), (367, 106)], '#fcf5e1', 2)
    for i, x in enumerate((212, 241, 270, 299)):
        jack(p, x, 219, i%2)
    wire(p, [(212, 220), (209, 230), (201, 236), (178, 241), (157, 245)])
    lathe(p, 212, 219, 10, [(0, '152336', '73aeca'), (2, '103958', '19c7eb'), (4, '0c171d', '386d7a')], 16)
    for j in range(3):
        p.line([(207-j, 220+j*3), (216-j, 222+j*3)], '#0e161a', 1.6)
        p.line([(207-j, 221+j*3),(216-j,223+j*3)], '#496b74', .8)
    return p.finish()


def snapshot():
    p = Plate(136, 148)
    p.shadow((10, 11, 132, 144), 2, 3, 224)
    p.shadow((7, 8, 130, 140), 1, 1.2, 206)
    p.box((6, 6, 128, 138), '#968b74')
    p.box((6, 6, 127, 136.5), '#fff6df')
    p.box((13, 13, 120, 120), '#202227')
    for i in range(3):
        p.line([(111+i*3, 127), (108+i*3, 131)], '#918b80', .8)
    return p.finish()


def tape():
    p = Plate(54, 15)
    p.d.polygon([scaled((x, y)) for x, y in [(2, 1), (52, 1), (50, 4), (53, 7), (51, 9),
                (52, 14), (1, 14), (3, 10), (1, 8), (3, 6)]], (232, 196, 123, 217))
    p.line([(4, 1), (50, 1)], '#fff1c5', .7)
    for i in range(28):
        x = rng.integers(5, 49)
        p.line([(x, 2), (x-.6, 13)], (201, 165, 95, 210), .4)
    return p.finish()


def rings(g):
    # The middle of the ring remains transparent. Only phosphor receives light.
    p = Plate(168, 168)
    p.arc(84, 84, 81, 0, 360, 'white', 2.7)
    p.arc(84, 84, 76, 0, 360, (255, 255, 255, 96), 1.1)
    g.sprite('RING', np.asarray(p.finish())[..., 3], fmt='a4', page='tube')
    # Photographed width across the beam. One quad per sample interval.
    response = np.array([0, 7, 15, 31, 58, 120, 224, 255, 255, 224, 120, 58, 31, 15, 7, 0], 'uint8')
    g.sprite('BEAM', np.tile(response[:, None], (1, 4)), fmt='a4')
    strip = Plate(214, 58)
    strip.shadow((6, 6, 211, 56), 1, 1.6, 230)
    strip.box((4, 3, 207, 52), '#030811')
    strip.box((4, 3, 207, 50), '#1b3849')
    strip.box((5, 5, 206, 50), '#071222')
    strip.line([(5, 3), (207, 3)], '#628198')
    strip.line([(6, 48), (206, 48)], '#223341')
    for x in (7, 204):
        strip.line([(x, 6), (x, 47)], '#173041', .8)
        for y in range(7, 48, 4):
            strip.line([(x-1, y), (x+1, y)], '#598494', 1)
    g.sprite('STRIP', strip.finish(), fmt='etc1a4')
    p = Plate(6, 40)
    p.line([(3, 3), (3, 17)], '#fff4d9', 2.6)
    g.sprite('HAND', p.finish(), fmt='rgba8')
    g.sprite('PHOTO', snapshot(), fmt='etc1a4')
    g.sprite('TAPE', tape(), fmt='rgba8')


def analyzer():
    p = Plate(416, 240, (49, 75, 95))
    for x in (107, 309):
        tube(p, x, 103, 77)
    for y in (42, 75, 108, 141):
        p.screw(208, y, .43*y)
    p.window(15, 181, 385, 54)
    for i in range(24):
        x = 35+15*i
        p.line([(x, 185), (x, 231)], '#153951')
        p.line([(x, 228), (x, 232)], '#6496a4')
    for y in range(190, 231, 10):
        p.line([(23, y), (394, y)], '#21415a', .6)
    return p.finish()


def board():
    p = Plate(416, 240, (49, 75, 95))
    p.window(16, 27, 383, 185)
    for i in range(20):
        x = 28+19*i
        p.line([(x, 31), (x, 209)], '#0c2333', .75)
        p.line([(x, 206), (x, 209)], '#4d7487')
    for i in range(10):
        y = 36+18*i
        p.line([(22, y), (395, y)], '#102433', .75)
        p.line([(21, y), (25, y)], '#4d7487')
    for x in (28, 388):
        p.screw(x, 226, x)
    return p.finish()


def unplugged():
    p = Plate(144, 82)
    wire(p, [(12, 62), (24, 63), (32, 66), (40, 69), (48, 69), (54, 65), (58, 55), (60, 36),
             (64, 25), (70, 19), (81, 15), (93, 17), (102, 24), (106, 32), (107, 40)])
    for i in range(5):
        p.line([(18+i*3, 58+i*.65), (16+i*3, 66+i*.65)], '#182536', 1.5)
    p.box((9, 54, 20, 70), '#213d51', 3)
    p.box((9, 57, 20, 59), '#62c9dd')
    jack(p, 27, 25, True)
    p.box((101, 33, 113, 53), '#2c455d', 2)
    p.box((102, 34, 104, 51), '#8cafbc', 1)
    p.box((97, 43, 117, 57), '#233749', 2)
    p.box((97, 48, 117, 52), '#5ad7fb')
    p.box((104, 57, 110, 74), '#bb9050', 2)
    p.line([(105, 58), (105, 72)], '#fff5b9', 1.3)
    for y in (63, 68):
        p.line([(104, y), (110, y)], '#261e13')
    return p.finish()


def workshop():
    p = Plate(416, 240, (52, 75, 93))
    for i in range(5):
        x = 12+92*i
        if i in (0, 3):
            p.line([(x-4, 30), (x-4, 109)], '#101820', 2)
            p.line([(x-2, 30), (x-2, 109)], '#6b7d86')
            if i == 0:
                dial(p, x+37, 65, 20)
                p.line([(x+37, 65), (x+46, 54)], '#f0e9d9', 2.8)
                jack(p, x+69, 93, True)
            else:
                jack(p, x+21, 53, False)
                jack(p, x+54, 53, True)
                wire(p, [(x+20, 53), (x+16, 66), (x+18, 80), (x+26, 89), (x+38, 91),
                         (x+48, 86), (x+54, 76), (x+54, 53)])
            continue
        p.window(x, 37, 80, 70)
        for j in range(6):
            p.box((x+6, 42+10*j, x+74, 48+10*j), '#405367', 1)
            p.line([(x+6, 42+10*j), (x+74, 42+10*j)], '#748591')
        p.screw(x-5, 46, x)
    p.box((0, 111, 416, 129), '#0e1c29')
    p.line([(0, 116), (416, 116)], '#5693af', 2)
    for x in (36, 82, 334, 380):
        p.line([(x, 129), (x, 240)], '#1a2938', 5)
        p.line([(x+3, 129), (x+3, 240)], '#566d7c', 1)
    return p.finish()


def drawer():
    p = Plate(256, 128, (155, 167, 175))
    for i in range(2):
        y = i*64
        p.box((0, y, 256, y+7), '#485f72')
        p.line([(0, y+2), (256, y+2)], '#dae3db', 2)
        p.line([(0, y+6), (256, y+6)], '#172431', 2)
        for x in (39, 61, 194, 216):
            p.box((x, y+9, x+9, y+50), '#50606b', 3)
            p.box((x+2, y+10, x+9, y+50), '#9aabb1', 2)
            p.line([(x+8, y+13), (x+8, y+48)], '#cbd3d8', 1.3)
        for k, c in enumerate(('#cdd4da', '#82949f', '#3b5162', '#102532')):
            p.line([(0, y+52+k*3), (256, y+52+k*3)], c, 3)
    p.window(76, 11, 104, 36)
    p.box((81, 16, 175, 43), '#182b3b')
    p.box((83, 16, 173, 24), '#647786')
    p.line([(83, 16), (173, 16)], '#eef3ed', 2)
    p.line([(84, 25), (172, 25)], '#060f19', 3)
    p.line([(84, 42), (172, 42)], '#596e7c', 2)
    for x in (72, 184):
        p.screw(x, 28, x)
    return p.finish()


def display():
    p = Plate(320, 240, (43, 67, 91))
    p.window(4, 28, 312, 172)
    p.window(4, 202, 312, 34)
    for i in range(31):
        y = 38+5*i
        p.line([(8, y), (13 if i%5 == 0 else 10, y)], '#41677f')
    return p.finish()


def rail():
    p = Plate(400, 24, (38, 65, 84))
    p.box((0, 1, 399, 21), '#061423')
    p.line([(0, 22), (399, 22)], '#547281')
    p.line([(0, 23), (399, 23)], '#04090e')
    for x in (3, 396):
        p.line([(x, 5), (x, 17)], '#40617a')
    return p.finish()


def draw():
    g = pack.Group('ion')
    g.sprite('G_PLAY', lower(True), fmt='etc1')
    g.sprite('G_LIST', lower(False), fmt='etc1')
    g.sprite('G_KEYS', display(), fmt='etc1')
    g.sprite('RAIL', rail(), fmt='etc1')
    buttons(g)
    effects(g)
    g.sprite('SLEEVE', sleeve(), fmt='rgb565')
    rings(g)
    g.sprite('WALL', wall(), fmt='etc1')
    g.sprite('ANALYZER', analyzer(), fmt='etc1')
    g.sprite('BOARD', board(), fmt='etc1')
    g.sprite('ROOM', workshop(), fmt='etc1')
    g.sprite('EMPTY', unplugged(), fmt='etc1a4')
    g.texture('BOX_SIDE', drawer(), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())
    g.sprite('SPOT', tint(spot(), (4, 8, 12)), fmt='rgba8')
    g.save()


if __name__ == '__main__':
    draw()
