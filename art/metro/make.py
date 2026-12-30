# SPDX-License-Identifier: MIT
"""Metro FM. Paint the stamped shell and print the backlit legends at screen resolution.
All surfaces are built in coordinates of the finished parts. No external pictures or type.
"""
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, points, starter, star, tint
from metal import GOLD, WHITE, cut, grain, print_on, recess, screw
from night import window

RIM = (1, 1, 1, 2)


def panel(kind):
    im = grain(320, 240, (40, 41, 55), 834)
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 319, 26), '#0c0d15')
    d.line((0, 27, 319, 27), '#7e7f89')
    for x, c in [(0, '#10121e'), (2, '#626674'), (3, '#353742'), (317, '#191a27'), (319, '#131520')]:
        d.line((x, 29, x, 239), c)
    if kind == 'PLAY':
        recess(d, (8, 31, 311, 77), 4)
        d.line((16, 34, 208, 34), '#433846')
        for x in (284, 291, 298):
            d.line((x, 33, x+4, 33), '#8a8379')
        # Perforated grille over the driver, with a raised lip along the bottom of each opening.
        for j in range(21):
            y = 85 + 5*j
            for x in range(9 + 2*(j % 2), 315, 5):
                if (x - 160)**2 + (y-134)**2 < 61**2:
                    continue
                if abs(abs(x - 160)-104) <= 41 and abs(y-134) < 34:
                    continue
                if abs(x-160) > 140 and abs(y-134) > 39:
                    continue
                d.line((x-1, y+1, x+1, y+1), '#464651')
                d.rectangle((x-1, y-1, x+1, y), '#161721')
        for x in [15, 305]:
            screw(d, x, 87)
        # Only the edges of the stepped tuning ring protrude around the spring keys.
        for side in [-1, 1]:
            for j in range(-9, 10):
                a = math.radians(j * 7)
                r = 59 if j % 3 == 0 else 55
                d.line((160+side*51*math.cos(a), 134+51*math.sin(a),
                        160+side*r*math.cos(a), 134+r*math.sin(a)),
                       '#d98140' if j % 3 == 0 else '#706e76')
        for i, c in enumerate(('#0b0c15', '#696976', '#24222f')):
            d.line((4, 192 + i, 315, 192 + i), c)
        for x in [12, 88, 163, 239]:
            recess(d, (x-2, 200, x+70, 230), 3)
        d.line((7, 236, 312, 236), '#11121b')
        d.line((7, 237, 312, 237), '#535462')
    elif kind == 'LIST':
        recess(d, (5, 28, 314, 200), 3, '#191924')
        recess(d, (5, 202, 314, 235), 3, '#191521')
        for x in range(302, 311, 3):
            d.line((x, 211, x, 227), '#070812')
            d.line((x + 1, 211, x + 1, 227), '#474556')
    else:
        recess(d, (5, 30, 314, 236), 3, '#11111b')
    return im


def wheel(radius, down=False):
    """Concentric lathe cuts, a split ring of orange enamel, and a knurled shoulder.
    Sample at four times the final pitch so the teeth on diagonals do not alias.
    """
    n = 2 * (radius + 5)
    y, x = (np.mgrid[:n*4, :n*4] + .5) / 4 - n/2
    r = np.hypot(x, y)
    ang = np.arctan2(y, x)
    edge = np.cos(ang + 2.22)
    col = np.zeros((*r.shape, 4))
    big = radius > 20

    def ring(test, c, light=0, alpha=255):
        for j, a in enumerate(c):
            col[..., j][test] = (a + light)[test] if isinstance(light, np.ndarray) else a+light
        col[..., 3][test] = alpha[test] if isinstance(alpha, np.ndarray) else alpha

    ring(r <= n/2, (4, 3, 9), 0, np.clip((n/2 - np.hypot(x-1, y-2)) * 65, 0, 135))
    ring(r <= radius + 3, (58, 57, 70), -46*edge)
    ring(r <= radius + 2, (8, 7, 15), -7*edge)
    # The edge of the seat stays put when the cap sinks.
    y = y - (1 if down else -1)
    r = np.hypot(x, y)
    ang = np.arctan2(y, x)
    edge = np.cos(ang + 2.22)
    if down:
        r += 1
    spec = np.abs(np.cos(ang + 2.24))**9
    if big:
        teeth = np.clip(.42 + np.sin(ang*84), 0, 1)
        ring(r <= radius, (46, 43, 54), 18*edge + teeth * (54+25*edge))
        ring(r <= radius-3.7, (53, 47, 55), 26*edge + 90*spec)
        ring(r <= radius-4.6, (16, 15, 24), 7*edge)
        ring(r <= radius-6, (233, 111, 30), (20*edge + 33*spec) - int(down)*40)
        ring(r <= radius-8.5, (95, 43, 14), 24*edge)
        ring(r <= radius-9.5, (8, 8, 16))
        ring(r <= radius-10.8, (88, 84, 88), 51*edge + 23*spec)
        ring(r <= radius-12.3, (53, 51, 64), 19*edge)
        face = radius-13.5
    else:
        ring(r <= radius, (217, 120, 37), 38*edge)
        ring(r <= radius-1.6, (13, 11, 21))
        ring(r <= radius-2.4, (97, 95, 104), 54*edge)
        face = radius-3.2
    brushed = 2*np.sin(r*4.5) + 2.5*np.cos(3*ang+.13)
    ring(r <= face, (37, 37, 50), brushed + 8*r/face*edge + 8*(y < -face*.5 + x*.17) - 11*down)
    return Image.fromarray(np.clip(col, 0, 255).astype('uint8')).resize((n, n), Image.Resampling.BOX)


def rocker(down):
    """Side key. The three tactile cuts belong to its south edge, clear of the symbol."""
    im = Image.new('RGBA', (80, 64))
    d = ImageDraw.Draw(im)
    cut(d, (2, 4, 78, 63), 7, (3, 3, 10, 85))
    cut(d, (2, 3, 77, 61), 7, '#676774')
    cut(d, (2, 2, 77, 60), 7, '#090810')
    y = 6 if down else 3
    cut(d, (5, y+2, 74, 58), 6, '#13141e')
    cut(d, (6, y+1, 73, 57), 5, '#454553' if down else '#777987')
    cut(d, (6, y+2, 73, 57), 5, '#1e1e2c')
    cut(d, (7, y+3, 72, 54+down), 4, '#595965' if down else '#898895')
    cut(d, (8, y+4, 71, 54+down), 4, '#282837')
    cut(d, (9, y+5, 70, 53+down), 3, '#292938' if down else '#3c3d4d')
    d.polygon([(9, y+8), (12, y+5), (67, y+5), (70, y+8), (70, y+13), (9, y+20)],
              '#333442' if down else '#494a5c')
    d.line((24, y+5, 55, y+5), '#d0712c' if down else GOLD)
    for x in [33, 39, 45]:
        d.line((x, y+41, x+2, y+41), '#141623')
        d.line((x, y+42, x+2, y+42), '#656773')
    return im


def button(style, w=30, h=20, rim=RIM):
    l, t, r, b = rim
    im = Image.new('RGBA', (w+l+r, h+t+b))
    d = ImageDraw.Draw(im)
    u, v = l+w-1, t+h-1
    if style in ('SLOT', 'PLATE'):
        if style == 'PLATE':
            cut(d, (l, t+2, u+1, v+2), 3, (0, 0, 6, 135))
            cut(d, (l, t, u, v), 3, '#77727b')
            cut(d, (l+1, t+1, u-1, v-1), 2, '#080913')
            cut(d, (l+2, t+2, u-2, v-2), 2, '#3f3842')
            d.line((l+4, t+1, u-4, t+1), '#b06d3a')
            d.line((l+4, v-1, u-4, v-1), '#7b4e36')
            cut(d, (l+3, t+3, u-3, v-3), 1, '#1f1d2a')
        else:
            recess(d, (l, t, u, v), 2)
    else:
        orange = style in ('DARK', 'TAB_ON')
        down = style in ('KEY_DOWN', 'TAB_DOWN')
        cut(d, (l, t, u, v+1), 3, '#090913')
        y = t + down
        cut(d, (l+1, y, u-1, v), 2, '#9c4a1c' if orange else '#15151f')
        cut(d, (l+1, y, u-1, v-2+down), 2, '#ffda82' if orange else '#555361' if down else '#858590')
        cut(d, (l+2, y+1, u-1, v-2+down), 2, '#d9792c' if orange else '#20212d' if down else '#363744')
        cut(d, (l+2, y+1, u-2, v-3+down), 1, '#ffab44' if orange else '#292934' if down else '#424351')
        d.line((l+3, y+1, u-3, y+1), '#ffbd5b' if orange else '#292934' if down else '#595968')
        if style.startswith('TAB'):
            d.line((l+3, v-3, u-3, v-3), '#f68f2f' if orange else '#272837')
            if orange:
                d.line((l+4, v-2, u-4, v-2), '#ffd26e')
    return im


def slider():
    im = Image.new('RGBA', (25, 19))
    d = ImageDraw.Draw(im)
    d.ellipse((2, 3, 24, 18), (4, 4, 10, 132))
    cut(d, (1, 1, 23, 16), 4, '#090a12')
    cut(d, (2, 2, 22, 14), 3, '#aaa39d')
    cut(d, (2, 3, 22, 15), 3, '#414250')
    for x in range(4, 22, 3):
        d.line((x, 4, x, 13), '#777783')
        d.line((x+1, 4, x+1, 13), '#1b1c27')
    d.rectangle((2, 7, 22, 10), '#1c1a20')
    d.rectangle((2, 8, 22, 9), GOLD)
    return im


def pointer():
    im = Image.new('RGBA', (13, 19))
    d = ImageDraw.Draw(im)
    d.polygon([(2, 2), (12, 2), (9, 7), (9, 18), (6, 18), (6, 7)], (0, 0, 8, 154))
    d.polygon([(0, 1), (12, 1), (8, 6), (8, 16), (6, 18), (4, 16), (4, 6)], '#7b361a')
    d.polygon([(1, 1), (11, 1), (7, 6), (7, 16), (5, 16), (5, 6)], '#ff8229')
    d.line((1, 1, 11, 1), '#fff1af')
    d.line((5, 5, 5, 15), '#ffca62')
    return im


def legends():
    signs = starter()
    skip = (Big(36, 24).poly([(2, 3), (15.5, 12), (2, 21)])
            .poly([(15, 3), (28.5, 12), (15, 21)]).box(30, 3, 34, 21).done())
    signs.update(S_NEXT=skip, S_PREV=skip[:, ::-1],
                 S_PLAY=Big(32, 32).poly([(4, 1.5), (29, 16), (4, 30.5)]).done(),
                 S_PAUSE=Big(28, 32).round(3, 3, 11, 29, 1).round(17, 3, 25, 29, 1).done(),
                 M_PLAY=Big(9, 11).poly([(1, .5), (8.5, 5.5), (1, 10.5)]).done(),
                 M_PAUSE=Big(9, 11).box(0, 1, 3, 10).box(6, 1, 9, 10).done(),
                 STAR=star(7.7, 3.7, 17), STAR_OFF=np.clip(star(7.7, 3.7, 17)-star(5.2, 2.4, 17), 0, 1),
                 STAR_ROW=star(5.2, 2.5, 11),
                 DOT=points(['      ##', '   #####', '   ##   ', '   ##   ', '   ##   ', ' ####   ', '#####   ', '####    ']),
                 PLAYS=points(['#           ', '##+        #', '####.    # #', '###### # # #', '####.  # # #', '##+    # # #', '#      # # #']),
                 GRIP=points(['## ## ## ##', '## ## ## ##', '           ', '## ## ## ##', '## ## ## ##']),
                 TICK=Big(12, 12).line([(1, 6), (4.5, 9), (11, 2)], 2).done(),
                 TUNE=points(['########       ', '############   ', '###############', '############   ', '########       ']),
                 LENS=Big(15, 15).oval(1, 1, 11, 11).oval(3, 3, 9, 9, 0).line([(9, 9), (14, 14)], 2.7).done())
    return signs


def parked():
    """The pocket set folded up, its aerial down, three slots in its top."""
    im = Image.new('RGBA', (150, 82))
    d = ImageDraw.Draw(im)
    d.ellipse((7, 62, 147, 81), (0, 0, 8, 128))
    d.line((19, 11, 122, 11), '#838596', 4)
    d.line((19, 10, 122, 10), '#dad8d7')
    for x in [18, 51, 85, 120]:
        d.rectangle((x-1, 9, x+1, 13), '#464755')
    cut(d, (13, 10, 24, 18), 2, '#373844')
    cut(d, (105, 11, 125, 18), 2, '#1e1e2b')
    for x in range(108, 124, 3):
        d.line((x, 11, x, 15), '#858594')
    cut(d, (9, 15, 141, 74), 6, '#080913')
    cut(d, (9, 14, 139, 70), 5, '#797884')
    cut(d, (10, 15, 138, 69), 5, '#383949')
    cut(d, (10, 19, 138, 70), 4, '#131520')
    cut(d, (11, 20, 137, 68), 4, '#2a2c3e')
    for x in [23, 32, 41]:
        d.line((x, 16, x+5, 16), '#10101e', 2)
    for i in range(-8, 9):
        for j in range(-6, 7):
            if (i*3)**2+(j*3)**2 < 21**2:
                x = 37 + 3*i + j%2
                y = 44 + 3*j
                d.line((x, y+1, x+1, y+1), '#5a5c66')
                d.line((x, y, x+1, y), '#0e0e18')
    recess(d, (62, 24, 132, 46), 2, '#2a1b22')
    print_on(d, 67, 29, 'FM', GOLD)
    for i in range(21):
        x = 67 + 3*i
        d.line((x, 41, x, 35 if i % 5 == 0 else 39), '#d07e3e')
    d.line((80, 29, 80, 43), GOLD, 2)
    for x in [64, 80, 96]:
        cut(d, (x, 52, x+12, 61), 1, '#0a0a10')
        cut(d, (x+1, 52, x+11, 59), 1, '#676571')
        cut(d, (x+1, 53, x+11, 59), 1, '#434454')
    d.ellipse((114, 47, 132, 65), '#0b0b16')
    d.ellipse((116, 48, 130, 62), GOLD)
    d.ellipse((117, 49, 129, 61), '#1f202b')
    d.line((123, 50, 123, 53), WHITE)
    return im


def sleeve():
    """Sunset on the printed sleeve. No music: the sign itself is taken down."""
    im = Image.new('RGB', (112, 112))
    d = ImageDraw.Draw(im)
    rng = np.random.default_rng(33)
    for i in range(112):
        k = min(i/76, 1.)
        shade = tuple(int(a + (b-a)*k*k) for a, b in zip((23, 18, 44), (230, 90, 55)))
        d.line((0, i, 111, i), shade)
    for _ in range(39):
        d.point((rng.integers(112), rng.integers(50)), '#d0af99')
    for r, c in [(28, '#a75850'), (25, '#ec8243'), (23, '#ffb650')]:
        d.ellipse((74-r, 45-r, 74+r, 45+r), c)
    for y in range(25, 64):
        span = int(math.sqrt(23**2-(y-45)**2))
        if y < 50 or y%3:
            d.line((74-span, y, 74+span, y), (255, 233-(y-25)*2, 150-(y-25)*3))
    for row, c in enumerate(('#9b4851', '#4c2541', '#191831', '#101125')):
        x = -4
        while x < 112:
            w, y = int(rng.integers(7, 17)), int(rng.integers(33, 65)) + 9*row
            if 40 < x < 87 and row == 0:
                y += 18
            d.rectangle((x, y, x+w, 111), c)
            if rng.random() < .45:
                d.line((x+2, y-7, x+2, y), c)
            for j in range(y+3, 112, 4):
                for k in range(x+2, x+w-1, 4):
                    if rng.random() < .52:
                        d.line((k, j, k+1, j), rng.choice([GOLD, '#bd5c40', '#806274', '#fcbf7f']))
            x += w+1
    # The relay mast cuts across the sun, the old cover's three brightly lit floors below it.
    d.rectangle((69,49,83,81), '#251730')
    d.line((76,35,76,50), '#341931')
    d.line((73,42,79,42), '#341931')
    d.ellipse((75,34,77,36), '#ff642e')
    d.rectangle((72,46,80,49),'#43203a')
    for j in range(53,78,5):
        for i in (71,75,79):
            d.line((i,j,i+2,j), '#ffb74e' if (i+j)%3 else '#ab6040',2)
    for x, y in [(16, 33), (47, 13), (35, 92)]:
        d.line((x-2, y, x+2, y), '#e69a61')
        d.line((x, y-3, x, y+3), WHITE)
    return im


def metal_box():
    im = grain(256, 128, (43, 45, 59), 5, 3.5)
    d = ImageDraw.Draw(im)
    for y in (1, 8, 49, 53, 61, 66, 73):
        d.line((0, y, 255, y), '#0e101c', 2)
        d.line((0, y+2, 255, y+2), '#747682')
    for x in (14, 53, 202, 240):
        for dx in range(3):
            c = ['#161620', '#50515f', '#676876'][dx]
            d.line((x+dx, 10, x+dx, 46), c)
            d.line((x+dx, 76, x+dx, 127), c)
        for y in [15, 42]:
            screw(d, x+6 if x<128 else x-5, y)
    for j in range(6):
        x = 72 + j*6
        d.polygon([(x, 37), (x+5, 21), (x+8, 21), (x+3, 37)], '#f68635')
    print_on(d, 119, 21, 'FM', '#ff973a', 3)
    d.line((75, 29, 146, 29), '#262636')
    for x in (160, 170, 180):
        d.rectangle((x, 21, x+4, 36), '#0e101c')
        d.line((x+1, 37, x+4, 37), '#555666')
    return im


def scale(rows):
    im = Image.new('RGBA', (19, rows), '#12111e')
    d = ImageDraw.Draw(im)
    d.line((1, 0, 1, rows-1), '#04050a')
    d.line((18, 0, 18, rows-1), '#393445')
    for i in range(-2, 3):
        y = rows//2 + i * 5
        d.line((4, y, 14 if i == 0 else 8, y), '#eea55d' if i == 0 else '#9b725a')
    d.line((10, 0, 10, rows-1), '#614233')
    return im


def draw():
    g = pack.Group('metro')
    for page in ('PLAY', 'LIST', 'KEYS'):
        g.sprite('G_'+page, panel(page), fmt='etc1')
    window(g)
    g.sprite('SLEEVE', sleeve(), fmt='rgb565')
    g.sprite('EMPTY', parked(), fmt='rgba4')
    for name in ('KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'SLOT'):
        g.nine(name, button(name), (5, 5, 5, 6), fmt='rgba8')
    for name in ('TAB', 'TAB_ON', 'TAB_DOWN'):
        g.sprite(name, button(name, 62, 25, (1, 1, 1, 2)), fmt='rgba8')
    for down in (False, True):
        suffix = '_DOWN' if down else ''
        g.sprite('BIG'+suffix, wheel(45, down), fmt='rgba8')
        g.sprite('SIDE'+suffix, rocker(down), fmt='rgba8')
        g.sprite('ROUND'+suffix, wheel(11, down), fmt='rgba8')
    g.sprite('FADER', slider(), fmt='rgba8')
    g.sprite('KNOB', pointer(), fmt='rgba8')
    g.sprite('TICKS', scale(24), fmt='rgba8')
    g.sprite('TALL', scale(29), fmt='rgba8')
    g.sprite('SPOT', tint(spot(), (5, 5, 11)), fmt='rgba8')
    for name, mask in legends().items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('BLANK', np.ones((4, 4)), fmt='a4')
    g.texture('BOX_SIDE', metal_box(), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh(gloss=.14))
    g.save()


if __name__ == '__main__':
    draw()
