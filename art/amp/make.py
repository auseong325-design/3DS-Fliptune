# SPDX-License-Identifier: MIT
"""Amp 98. Pixel art at screen resolution, all coordinates include both ends."""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import starter, tint, points

INK, BLUE, GLASS = '#080811', '#34354b', '#090f15'
BRASS, GOLD = '#926032', '#ffd270'
UP = ('#adb2ca', '#151522')
LIP = ('#696b89', '#232237')
CUT = ('#11121e', '#727591')


def canvas(w, h, c=BLUE):
    return Image.new('RGB', (w, h), c)


def fill(im, x, y, r, b, c):
    ImageDraw.Draw(im).rectangle((x, y, r, b), fill=c)


def bevel(im, x, y, r, b, colours, face=None):
    if face:
        fill(im, x, y, r, b, face)
    d = ImageDraw.Draw(im)
    d.line([(x, b), (x, y), (r, y)], colours[0])
    d.line([(r, y + 1), (r, b), (x + 1, b)], colours[1])


def shell(im, x, y, r, b):
    fill(im, x, y, r, b, INK)
    bevel(im, x+1, y+1, r-1, b-1, UP, BLUE)
    bevel(im, x+2, y+2, r-2, b-2, LIP)
    # Cold folded lip catching the window on its left.
    fill(im, x+3, y+3, x+3, b-3, '#444660')
    fill(im, x+4, y+3, r-3, y+3, '#484b64')


def glass(im, x, y, r, b, grid=False):
    bevel(im, x, y, r, b, CUT, '#202033')
    bevel(im, x+1, y+1, r-1, b-1, ('#040509', '#53566b'), GLASS)
    fill(im, x+2, y+2, r-2, y+3, '#06080d')
    if grid:
        a = np.asarray(im).copy()
        a[y+5:b-2:3, x+4:r-2:3] = (18, 31, 33)
        im.paste(Image.fromarray(a))


def gold(im, x, r, y, count=3):
    for j in range(count):
        v = y + 3*j
        fill(im, x, v, r, v+2, '#171322')
        fill(im, x+1, v+1, r-1, v+1, GOLD if j == 0 else '#f6ae43')
        fill(im, x+1, v+2, r-1, v+2, BRASS)
        n = (r-x)//5
        fill(im, x+1+n, v+1, x+1+n+n//2, v+1, '#fff2bc')
        if n > 10:
            fill(im, r-n-j, v+1, r-n+4, v+1, '#bb8546')


def screw(im, x, y, reverse=False):
    d = ImageDraw.Draw(im)
    d.ellipse((x-4, y-4, x+4, y+4), '#696a82')
    d.ellipse((x-4, y-4, x+3, y+3), INK)
    d.ellipse((x-3, y-3, x+2, y+2), '#828596')
    d.arc((x-3, y-3, x+2, y+2), 145, 300, '#e3e6ea')
    s = -1 if reverse else 1
    d.line((x-2, y+s*2, x+2, y-s*2), '#292839')


def grips(im, x, y, n, h):
    for i in range(n):
        bevel(im, x+4*i, y, x+4*i+2, y+h, CUT, '#191825')


def lower(play):
    a = canvas(320, 240, INK)
    shell(a, -1, 26, 320, 240)
    if not play:
        glass(a, 6, 53, 313, 201)
        glass(a, 6, 203, 313, 235, True)
        grips(a, 302, 210, 2, 17)
        return a
    glass(a, 8, 32, 311, 76, True)
    gold(a, 8, 311, 79, 2)
    gold(a, 8, 311, 184)
    glass(a, -6, 87, 325, 181)
    # Banks of narrow lamps left visible either side of the three transport keys.
    for i in range(46):
        x = 7*i
        n = (8, 10, 14, 12, 7, 10, 5, 6, 8, 5, 8, 9, 6, 5, 9, 11, 6)[i % 17]
        if i in (0, 1, 2, 13, 14, 15, 30, 31, 32, 43, 44, 45):
            n = -2  # between the keys, where `BANK` in amp.rs lives
        for j in range(16):
            y = 175 - j*5
            c = ['#37ee53', '#87fb3f', '#e6ef41', '#ffad26'][j//4]
            fill(a, x, y, x+4, y+2, c if j < n else '#1a2826')
            if j == n+1:
                fill(a, x, y+1, x+4, y+1, '#ffc148')
    for x, w, h in [(56, 72, 76), (160, 92, 96), (264, 72, 76)]:
        shell(a, x-w//2-3, 134-h//2-3, x+w//2+2, 134+h//2+2)
        glass(a, x-w//2, 134-h//2, x+w//2-1, 134+h//2-1)
    for x in (5, 314):
        screw(a, x, 217, x == 5)
    return a


def silver(w, h, down):
    a = canvas(w, h, INK)
    t, b = (5, h-2) if down else (1, h-7)
    bevel(a, 1, t, w-2, h-2, ('#d0d6de', '#474b60'), '#6c7183')
    bevel(a, 2, t+1, w-3, b, ('#f5fcff', '#878fa3'), '#bdc7d2')
    bevel(a, 3, t+2, w-4, b-1, ('#e2edf3', '#a7b3bf'))
    # Silk-screened aluminium, shoulder, thumb notches and return.
    for j in range(t+3, b-1):
        k = (j-t)/(b-t)
        grey = 221 if k < .12 else 204 if k < .40 else 187 if k < .81 else 170
        fill(a, 4, j, w-5, j, (grey-17, grey, grey+17))
        # A short dither at the break of the brushed face.
        if h >= 50 and .37 < k < .44:
            for x in range(5+j % 3, w-5, 3):
                a.putpixel((x, j), (170, 187, 204) if k < .4 else (187, 204, 221))
    if h >= 50:
        grips(a, w//2-9, b-12, 5, 6)
        for i in range(5):
            x = w//2-9+i*4
            fill(a, x, b-11, x+1, b-7, '#777f92')
        fill(a, 6, t+1, w//3, t+1, '#ffffff')
        fill(a, w//2-13, b-2, w//2+4, b-2, '#cdddee')
        fill(a, w//2-9, b-3, w//2+1, b-3, '#bbccdd')
        if not down:
            fill(a, 3, b+1, w-4, b+1, '#535a71')
            fill(a, 3, b+2, w-4, b+2, '#8a91a6')
    return a


def button(kind, w=24, h=20):
    a = canvas(w, h, INK)
    if kind == 'PLATE':
        shell(a, 0, 0, w-1, h-1)
        glass(a, 4, 4, w-5, h-5)
    elif kind == 'SLOT':
        glass(a, 0, 0, w-1, h-1)
    elif kind == 'DARK':
        bevel(a, 1, 1, w-2, h-2, ('#d7ffc5', '#61ab46'), '#99fa68')
    elif kind.endswith('DOWN'):
        bevel(a, 1, 1, w-2, h-2, CUT, '#222338')
    else:
        bevel(a, 1, 1, w-2, h-2, UP, '#383a55')
        bevel(a, 2, 2, w-3, h-3, LIP)
    return a


def idle():
    a = canvas(126, 58, GLASS)
    shell(a, 0, 0, 125, 57)
    gold(a, 5, 120, 4, 2)
    glass(a, 5, 12, 120, 52, True)
    for x in (17, 39, 71, 93):
        for y in (19, 31, 43):
            fill(a, x, y, x+14, y+2, '#234337' if y != 31 else '#94fa64')
        for y in (23, 35):
            for u in (x, x+12):
                fill(a, u, y, u+2, y+6, '#234337')
    for y in (25, 37):
        fill(a, 61, y, 63, y+2, '#b0ff7d')
    return a


def meter():
    a = canvas(64, 64, GLASS)
    gold(a, 0, 63, 3, 2)
    for i, n in enumerate((4, 10, 8, 5, 3, 6, 9, 7, 4, 3, 5, 4)):
        for j in range(11):
            x, y = 2+i*5, 55-4*j
            c = ['#45f757', '#a2ff32', '#fff33d', '#ffa024'][j//3]
            fill(a, x, y, x+3, y+2, c if j < n else '#1c3026')
            if j == n:
                fill(a, x, y-1, x+3, y-1, '#ffb731')
    return a


def upper():
    a = canvas(400, 240, '#18192a')
    # One offset window under the player, one on top of the joint.
    for y in range(0, 240, 5):
        fill(a, 0, y, 399, y+1, '#27283a')
    shell(a, -3, -4, 403, 24)
    shell(a, 136, 25, 397, 156)
    glass(a, 151, 31, 390, 99, True)
    glass(a, 151, 102, 264, 149, True)
    glass(a, 267, 102, 390, 149, True)
    for x in range(275, 387, 8):
        for y in range(111, 145, 7):
            fill(a, x, y, x, y, '#32403b')
    for y in (108, 125, 142):
        for x in (270, 384):
            fill(a, x, y, x+3, y, '#67726c')
    shell(a, -3, 157, 397, 242)
    glass(a, 9, 168, 380, 230)
    for j in range(2):
        for i in range(14):
            x = 343+16*j
            y = 220-i*3
            fill(a, x, y, x+12, y+1, '#1a2a2b')
    for x in (335, 376):
        for j in range(5):
            y = 221-j*10
            fill(a, x, y, x+2, y, '#596065')
    gold(a, 151, 333, 159, 2)
    screw(a, 389, 163)
    # The heavy left frame shadows both title bars.
    for i, c in enumerate(('#10101b', '#181827', '#272739')):
        fill(a, 145+i, 32, 145+i, 165, c)
        fill(a, 11, 166+i, 145+i, 166+i, c)
    shell(a, 3, 25, 144, 165)
    glass(a, 10, 32, 137, 158, True)
    for y in (29, 161):
        gold(a, 16, 129, y, 1)
    # A spring-loaded drive shutter with its empty slot and tiny eject moulding.
    shell(a, 20, 48, 127, 142)
    bevel(a, 24, 52, 123, 138, CUT, '#242537')
    for i in range(6):
        y = 58+i*4
        bevel(a, 31, y, 116, y+2, CUT)
    glass(a, 30, 88, 117, 103)
    fill(a, 36, 94, 111, 97, '#030309')
    bevel(a, 33, 115, 48, 120, CUT, '#406337')
    bevel(a, 92, 111, 116, 127, UP, BLUE)
    ImageDraw.Draw(a).polygon([(99, 120), (103, 115), (108, 120)], fill='#ced6da')
    fill(a, 99, 122, 108, 122, '#ced6da')
    for x in (8, 139):
        screw(a, x, 30, x == 8)
        screw(a, x, 160, x == 139)
    grips(a, 3, 176, 1, 44)
    grips(a, 384, 176, 3, 44)
    # The paint has gone where a hand takes hold: at the grips, at the drive and along the title bar.
    for x, y, n in ((397, 200, 13), (397, 187, 5), (3, 150, 9), (3, 139, 3)):
        fill(a, x-1, y, x-1, y+n, '#b9bccb')
        fill(a, x-2, y+1, x-2, y+n-1, '#8f92ab')
    for x, y, n in ((210, 26, 22), (238, 26, 7), (301, 26, 11), (246, 158, 16), (270, 158, 5), (40, 26, 14)):
        fill(a, x, y, x+n, y, '#d6d9e4')
        fill(a, x+1, y+1, x+n-3, y+1, '#9b9eb6')
    # Tiny signs of a window: roll up, and close.
    for x in (377, 386):
        bevel(a, x, 27, x+6, 29, UP, '#50536d')
    for i in range(81):
        x = 13+i*4
        fill(a, x, 221, x, 226 if i % 10 == 0 else 223, '#788691')
    for i in range(24):
        for j in range(15):
            x, y = 15+13*i, 215-j*3
            fill(a, x, y, x+10, y+1, '#182829')
    b = canvas(416, 240)
    b.paste(a, (8, 0))
    return b


def rack():
    a = canvas(416, 240, '#292a41')
    shell(a, 2, -4, 412, 121)

    glass(a, 10, 25, 405, 110)
    for x in range(14, 404, 6):
        bevel(a, x, 30, x+3, 109, CUT, '#171a26')
    for x in (16, 385):
        screw(a, x, 115)
    gold(a, 28, 376, 112, 2)
    for y in range(128, 240, 17):
        bevel(a, 0, y, 415, y+16, ('#42445b', '#171722'))
    return a


def bin_side():
    a = canvas(256, 128, BLUE)
    shell(a, 0, 0, 255, 63)
    glass(a, 12, 12, 243, 47)
    for x in range(18, 242, 8):
        bevel(a, x, 16, x+4, 43, LIP, '#353650')
    for x in (14, 227):
        bevel(a, x, 2, x+14, 57, UP, '#626279')
        for y in (10, 48):
            screw(a, x+7, y)
    gold(a, 31, 225, 4, 2)
    gold(a, 2, 253, 52)
    for x in range(0, 252, 12):
        bevel(a, x, 64, x+11, 127, LIP, '#212337')
    fill(a, 0, 65, 255, 68, '#b98f56')
    return a


def column():
    a = canvas(12, 60, GLASS)
    for i in range(20):
        y = 57-3*i
        c = ('#28df56', '#63fb43', '#b5fa2b', '#ffdc34', '#ff8b30')[i//4]
        fill(a, 0, y, 11, y+1, c)
        fill(a, 0, y, 1, y, '#cdffb0' if i < 12 else '#fff4c2')
    return a



def draw():
    g = pack.Group('amp')

    def sprite(n, a, fmt='rgba4'):
        g.sprite(n, np.asarray(a), fmt=fmt, smooth=False, dither=False,
                 page='detail' if n in ('SLEEVE', 'RAIL', 'EMPTY') else '')

    sprite('G_PLAY', lower(True), 'rgb565')
    sprite('G_LIST', lower(False), 'etc1')
    sprite('ROOM', rack(), 'etc1')
    sprite('WALL', upper(), 'rgb565')
    sprite('COLUMN', column())
    clip = canvas(8, 24, INK)
    bevel(clip, 1, 1, 6, 21, UP, '#6e7286')
    bevel(clip, 2, 3, 5, 18, CUT, '#21243a')
    gold(clip, 1, 6, 8, 2)
    sprite('CLIP', clip)
    rider = canvas(12, 10, INK)
    bevel(rider, 1, 1, 10, 8, ('#fff0bb', BRASS), '#f5a631')
    for x in (3, 5, 7):
        fill(rider, x, 4, x, 7, '#845426')
    fill(rider, 5, 0, 6, 3, '#fffae1')
    sprite('RIDER', rider)
    rail = canvas(140, 10)
    gold(rail, 13, 126, 0)
    grips(rail, 0, 0, 3, 8)
    grips(rail, 129, 0, 3, 8)
    sprite('RAIL', rail)
    for k in ('KEY', 'KEY_DOWN', 'DARK', 'SLOT', 'PLATE'):
        edge = 8 if k == 'PLATE' else 4
        g.nine(k, np.asarray(button(k)), (edge,)*4, fmt='rgba4', smooth=False, dither=False)
    for k, w, h in [('BIG', 88, 92), ('SIDE', 68, 72), ('ROUND', 28, 26)]:
        for down in [False, True]:
            sprite(k+('_DOWN' if down else ''), silver(w, h, down))
    for k in ('TAB', 'TAB_DOWN', 'TAB_ON'):
        a = silver(64, 31, False).crop((0, 0, 64, 28)) if k == 'TAB_ON' else button(k, 64, 28)
        if k == 'TAB_ON':
            gold(a, 2, 61, 24, 1)
        sprite(k, a)
    for k, w, h in [('FADER', 22, 16), ('KNOB', 14, 15)]:
        a = silver(w, h, False)
        if k == 'KNOB':
            fill(a, 6, 3, 7, 8, INK)
        else:
            bevel(a, 1, 1, w-2, h-2, UP, '#7c8595')
            bevel(a, 2, 2, w-3, h-4, ('#f3faff', '#51586a'), '#c0cad6')
            for y in (4, 10):
                fill(a, 4, y, w-5, y, '#758293')
            fill(a, 3, 6, w-4, 9, INK)
        sprite(k, a)
    sprite('EMPTY', idle())
    sprite('SLEEVE', meter())
    sprite('BLANK', canvas(4, 4, 'white'))
    g.sprite('SPOT', tint(spot(), (5, 4, 12)), fmt='rgba4', smooth=False, dither=False)
    g.texture('BOX_SIDE', np.asarray(bin_side()), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())
    symbols = starter()
    # A recessed double chevron and stop fence.
    y, x = np.mgrid[:26, :34]
    d = abs(y-12.5)
    f = ((x >= 2) & (x < 26) & ((x-2) % 12 < 12-d)) | ((x >= 28) & (x < 32) & (d < 11))
    symbols['S_NEXT'] = f.astype(float)
    symbols['S_PREV'] = f[:, ::-1].astype(float)
    y, x = np.mgrid[:38, :36]
    symbols['S_PLAY'] = ((x >= 5) & (x < 32-1.55*abs(y-18.5))).astype(float)
    symbols['S_PAUSE'] = ((abs(x-17.5) < 12) & (abs(x-17.5) > 4) & (abs(y-18.5) < 15)).astype(float)
    symbols['STAR'] = points(['       #       ', '      ###      ', '      ###      ', '     #####     ', '###############', '  ###########  ', '   #########   ', '    #######    ', '   #########   ', '   ###   ###   ', '  ##       ##  '])
    symbols['STAR_OFF'] = symbols['STAR'].copy()
    symbols['STAR_OFF'][4:8, 5:10] = 0
    symbols['PLAYS'] = points(['    ##    ', '    ##    ', '##  ##    ', '##  ##  ##', '##  ##  ##', '##  ##  ##', '##  ##  ##', '##  ##  ##'])
    symbols['DOT'] = points(['    ######', '    #    #', '    #    #', '    #    #', ' #### ####', '#### #### ', '###  ###  '])
    for k, mask in symbols.items():
        g.sprite(k, tint(mask, (255, 255, 255)), fmt='rgba4', smooth=False, dither=False)
    g.save()


if __name__ == '__main__':
    draw()
