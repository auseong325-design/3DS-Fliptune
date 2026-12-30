# SPDX-License-Identifier: MIT
"""Matrix MD. Orthographic metalwork and a pixel LCD. python art/matrix/make.py"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import Big, points, starter, star, tint

INK, RUBBER, LCD, LIT, RED = '#132f26', '#253337', '#c4d993', '#d6efa1', '#ff6926'
rng = np.random.default_rng(64)


def blank(w, h):
    return Image.new('RGBA', (w, h))


def rgb(a):
    return Image.fromarray(np.uint8(np.clip(a, 0, 255))).convert('RGBA')


def steel(w, h, base=(209, 214, 219), grain=1):
    y, x = np.mgrid[:h, :w]
    # Long draw marks, with a different start for each fibre.
    coarse = rng.normal(0, 1, (h, w // 18 + 2))
    z = x / 18
    brush = coarse[y, x // 18] * (1 - z % 1) + coarse[y, x // 18 + 1] * (z % 1)
    sheen = 13 * np.cos(4 * x / w + .7 * y / h - 1) + 6 * np.cos(10 * x / w) - 12 * y / h
    return rgb(base + (sheen + grain * (brush * 4.6 + rng.normal(0, 1.5, x.shape)))[..., None])


def panel(im, box, radius, colour, rim=None, width=1):
    ImageDraw.Draw(im).rounded_rectangle(box, radius, colour, rim, width)


def line(im, pts, colour, w=1):
    ImageDraw.Draw(im).line(pts, colour, w, joint='curve')


def cut(im, box, radius, fill):
    x, y, r, b = box
    panel(im, (x-2, y-1, r+3, b+3), radius+2, '#fafcfa')
    panel(im, (x-2, y-2, r+2, b+2), radius+1, '#66777b')
    panel(im, (x-1, y-1, r+1, b+1), radius, '#152729')
    panel(im, box, radius, fill)


def display(im, box):
    x, y, r, b = box
    cut(im, box, 3, '#637346')
    panel(im, (x+1, y+1, r, b), 2, '#a6bf77')
    panel(im, (x+2, y+2, r, b), 1, LCD)
    # The inactive electrodes are only just visible.
    a = np.array(im)
    if r-x > 28:
        # Front polariser and a fine shadow beneath the bevel.
        a[y+3:b:3, x+3:r:3, :3] -= 5
        for i in range(min(4,(b-y)//3)):
            a[y+2+i,x+3:r-1,:3] -= (12-i*3)
            a[y+3:b-1,x+2+i,:3] -= (8-i*2)
    im.paste(Image.fromarray(a))


def screw(im, x, y):
    d = ImageDraw.Draw(im)
    for dx, dy, r, c in [(0, 1, 4, '#faffff'), (0, 0, 4, '#586069'), (0, 0, 3, '#172228'),
                         (0, 0, 2, '#abb7bd'), (0, -1, 1, '#edf2f2')]:
        d.ellipse((x+dx-r, y+dy-r, x+dx+r, y+dy+r), c)
    d.line((x-2, y-1, x+2, y+1), '#374042')
    d.line((x+1, y-2, x-1, y+2), '#374042')


def dial(n, down=False, ticks=True):
    # Turned aluminium with a knurled outer ring and black elastomer button.
    y, x = (np.mgrid[:n, :n] + .5 - n / 2) / (n / 2)
    r, a = np.hypot(x, y), np.arctan2(y, x)
    sun = -np.cos(a - .95)
    light = 46 * sun + 22 * np.sin(a * 4) + 12 * np.cos(a * 8)
    base = np.zeros((*x.shape, 3))
    def ring(rad, c, reflection):
        val = c + np.broadcast_to(reflection, r.shape)[..., None]
        base[r < rad] = val[r < rad]
    ring(1, [115, 122, 130], -sun * 112)
    ring(.972, [20, 31, 36], -sun * 16)
    ring(.91, [184, 194, 200], light)
    if ticks:
        ring(.868, [146, 157, 161], light + 56 * np.sin(52 * a))
        ring(.762, [226, 230, 231], light)
    ring(.735, [24, 30, 33], -19 * sun)
    ring(.694, [68, 77, 78], sun * (-66 if down else 43))
    ring(.59 if down else .64, [32, 45, 47], sun * 8 + (1-r) * 8 + np.sin(235*r) * 4 - down*14)
    im = rgb(base)
    im.putalpha(Image.fromarray(np.uint8(255*np.clip((1-r)*n/2+.5, 0, 1))))
    if ticks:
        panel(im, (n//2-5, int(.235*n), n//2+5, int(.235*n)+2), 1, LIT if down else RED)
    return im


def plate(kind):
    im = steel(320, 240)
    panel(im, (0, 0, 319, 26), 0, RUBBER)
    if kind == 'G_PLAY':
        display(im, (9, 32, 310, 75))
        for x in (56, 264):
            cut(im, (x-35, 104, x+34, 163), 7, '#152326')
            panel(im, (x-33, 107, x+32, 162), 5, '#4e595b')
            panel(im, (x-33, 107, x+31, 160), 5, '#071215')
        for x in (9, 310):
            for y in (87, 185):
                screw(im, x, y)
        for x in (56, 264):
            for j in range(3):
                for i in range(-5+j, 6-j):
                    a, b = x + 4*i, 173 + 4*j
                    panel(im, (a, b+1, a+1, b+2), 0, '#f8ffff')
                    panel(im, (a, b, a+1, b+1), 0, '#43565a')
        line(im, [(0, 195), (320, 195)], '#5b656c')
        line(im, [(0, 196), (320, 196)], '#f7ffff')
        for x in (12, 88, 163, 239):
            cut(im, (x, 202, x+68, 230), 2, RUBBER)
    elif kind == 'G_LIST':
        display(im, (6, 29, 313, 199))
        display(im, (7, 205, 267, 233))
        for j in range(5):
            line(im, [(305, 210+4*j), (316, 210+4*j)], '#5c656a', 2)
            line(im, [(305, 212+4*j), (316, 212+4*j)], '#f6fafb')
    else:
        display(im, (7, 32, 312, 56))
        cut(im, (6, 60, 313, 235), 4, RUBBER)
    return im


def skip(down):
    # The cap descends into its seat. At the bottom only the face is visible.
    im = blank(66, 54)
    y = 5 if down else 0
    panel(im, (0, y, 65, 53), 6, '#111f25')
    if not down:
        for dy, c in enumerate(('#263740', '#475762', '#687986', '#8698a1', '#b8c7cd')):
            panel(im, (1, 1, 64, 52-dy), 5, c)
    panel(im, (1, y, 64, 47+y), 5, '#67777c' if down else '#faffff')
    panel(im, (3, y+2, 64, 47+y), 4, '#505e62' if down else '#92a3ad')
    panel(im, (3, y+2, 62, 46+y), 4, '#d3dbe1' if down else '#f4fafc')
    mask = Image.new('L', im.size)
    panel(mask, (4, y+3, 61, y+44), 3, 255)
    im.paste(steel(66, 54, (177, 188, 191) if down else (219, 226, 229), .75), mask=mask)
    for j in range(3):
        b = 34+y+3*j
        line(im, [(22, b), (43, b)], '#677883')
        line(im, [(22, b+1), (43, b+1)], '#f5ffff')
    return im


def cap(w, h, down=False, lcd=False, special=False):
    im = blank(w, h)
    k = 2
    y = 2 if down else 1
    panel(im, (0, 0, w-1, h-1), k, '#18262a')
    panel(im, (1, 1, w-2, h-2), k, '#535f66' if down else '#838f97')
    panel(im, (1, y, w-3, h-3), k, '#a2b1b7' if down else '#f9ffff')
    top = (2, y+1, w-4, h-3 if down else h-5)
    if lcd:
        panel(im, top, 1, '#92ac68' if down else LCD)
    else:
        panel(im, top, k, '#b2bec8' if down else '#e2e7eb')
    if special:
        panel(im, top, 1, '#234339')
        line(im, [(3, h-4), (w-4, h-4)], RED, 2)
    return im


def icons():
    masks = starter()
    side = Big(36, 26).poly([(2, 3), (15, 13), (2, 23)]).poly([(15, 3), (28, 13), (15, 23)]).box(30, 3, 34, 23)
    masks.update(
        S_NEXT=side.done(), S_PREV=side.done()[:, ::-1],
        S_PLAY=Big(28, 30).poly([(3, 1), (25, 15), (3, 29)]).done(),
        S_PAUSE=Big(22, 28).round(1, 1, 8, 27, 1).round(14, 1, 21, 27, 1).done(),
        PLAYS=points(['     ##', '     ##', '##   ##', '##   ##', '## # ##', '## # ##', '## # ##', '## # ##']),
        DOT=points(['    ####', '    ####', '    #', '    #', '    #', ' ####', '#####', '#### ']),
        GRIP=points(['###########', '', '###########', '', '###########']),
        STAR=star(8, 4, 17), STAR_OFF=np.clip(star(8, 4, 17) - star(5, 2.3, 17), 0, 1),
        STAR_ROW=star(5, 2.5, 11))
    masks.update(
        RESERVE=points(['#######', '#######', '##   ##', '#######', '#######', '#######', '### ###', '##   ##', '#     #']),
        LIST=points(['## #######', '## #######', '', '## #######', '## #######', '', '## #######', '## #######']),
        GENRE=points(['######', '#    ##', '# ##  ##', '# ##   ##', '#       ##', '##       ##',
                      ' ##     ##', '  ##   ##', '   ## ##', '    ###']),
        RECENT=points(['   #####', ' ##     ##', ' #   #   #', '#    #    #', '#    #    #', '#    ###  #',
                       '#         #', ' #       #', ' ##     ##', '   #####']))
    return masks


def phones():
    # Inactive and active LCD electrodes, drawn from a 32 by 32 stencil.
    a = Big(32, 32).oval(2, 2, 30, 30).oval(5, 5, 27, 27, 0).box(0, 19, 32, 32, 0)
    for x in (1, 23):
        a.round(x, 14, x+8, 26, 3)
    a.box(7, 13, 10, 27).box(22, 13, 25, 27)
    a.box(16, 18, 18, 26).box(17, 18, 21, 20).oval(12, 24, 18, 28)
    m = (a.done() > .44).repeat(3, 0).repeat(3, 1)
    y, x = np.mgrid[:96, :96]
    level = np.where((x%3 == 0) | (y%3 == 0), .47*m, .055+.945*m)
    return rgb([197, 217, 148] - level[..., None] * [166, 167, 110])


def controls(g):
    for name in ('G_PLAY', 'G_LIST', 'G_KEYS'):
        g.sprite(name, plate(name), fmt='etc1')
    for name in ('KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'LETTER'):
        im = blank(31, 28)
        if name == 'PLATE':
            display(im, (3, 3, 26, 22))
        else:
            im.alpha_composite(cap(24, 20, name == 'KEY_DOWN', lcd=name == 'LETTER', special=name == 'DARK'), (3, 3))
        g.nine(name, im, (7, 7, 8, 9), fmt='rgba8')
    for d in (False, True):
        suffix = '_DOWN' if d else ''
        g.sprite('BIG'+suffix, dial(100, d), fmt='rgba8')
        g.sprite('SIDE'+suffix, skip(d), fmt='rgba8')
        g.sprite('ROUND'+suffix, dial(28, d, False), fmt='rgba8')
    for key in ('TAB', 'TAB_ON', 'TAB_DOWN'):
        im = cap(64, 28, key == 'TAB_DOWN', special=key == 'TAB_ON')
        if key != 'TAB_ON':
            line(im, [(6, 23), (56, 23)], '#b3bdc6')
        g.sprite(key, im, fmt='rgba8')
    for key, w, h in [('KNOB', 12, 16), ('FADER', 21, 12)]:
        im = cap(w, h)
        if key == 'KNOB':
            line(im, [(5, 3), (5, h-5)], RED, 2)
        else:
            line(im, [(2, 5), (w-4, 5)], INK, 2)
        g.sprite(key, im, fmt='rgba8')
    # Only the digits of the counter are doubled. A long time uses the shared font.
    for i, rows in enumerate(('7555557','2622227','7117447','7117117','5557111','7447117','7447557','7111222','7557557','7557117','0200020')):
        mask = np.array([[bool(int(v) & k) for k in (4,2,1)] for v in rows], float)
        g.sprite('D'+str(i), mask.repeat(2,0).repeat(2,1), fmt='a4')
    for name, mask in icons().items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (20, 26, 26)), fmt='rgba8')
    g.sprite('SLEEVE', phones(), fmt='rgba8')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')


def glass(g):
    # Fixed shoulders and a repeating forty-pixel piece of LCD between them.
    im = steel(88, 240)
    cut(im, (10, 26, 77, 233), 7, '#233437')
    panel(im, (12, 28, 75, 231), 6, '#4e6260', '#122326')
    display(im, (16, 31, 71, 228))
    # A single satin sill. Repeat the horizontal grain, never the highlights.
    panel(im, (0, 0, 87, 21), 0, '#d9e0dc')
    for y, c in ((1, '#f6fcfb'), (21, '#8b9999'), (22, '#fbfffc'), (238, '#adbcbf')):
        line(im, [(0, y), (87, y)], c)
    for x in (8, 79):
        for y in (33, 226):
            d = ImageDraw.Draw(im)
            d.ellipse((x-3, y-2, x+3, y+4), '#eaf1ec')
            d.ellipse((x-3, y-3, x+3, y+3), '#8e9b9c', '#233435')
            d.line((x-1, y+1, x+1, y-1), '#152628')
    line(im, [(17, 29), (68, 29)], '#95a9a5')
    line(im, [(20, 230), (69, 230)], '#aabbb4')
    y, x = np.mgrid[:196, :54]
    # Recess shadow and the unpowered electrodes. The cell pitch
    # divides the repeat, so the rows meet across every joint.
    shade = np.maximum(0, 5-y) * -5 - np.maximum(0, 3-x)*6
    shade -= 17 * ((x%4 == 1) & (y%4 == 1))
    shade += 7 * ((x%4 == 1) & (y%4 == 2))
    shade += 11 * ((x < 4) & (y < 147) & (y+4*x > 95))
    im.paste(rgb([201, 224, 146] + shade[..., None]), (17, 32))
    g.sprite('GLASS', im, fmt='etc1')

    # A strip of electrodes is sampled at integer pixels. Splitting the strip
    # at the last active row costs two quads even at full display height.
    for name, width, pitch, rows in [('COLUMN', 12, 6, 19), ('BAND', 5, 4, 5)]:
        m = blank(width, pitch*rows)
        for y in range(0, pitch*rows, pitch):
            panel(m, (0, y, width-1, y+pitch-2), 0, '#ffffff')
            if pitch == 6:
                for x in (3, 7):
                    line(m, [(x, y), (x, y+4)], (255, 255, 255, 163))
        g.sprite(name, m, fmt='rgba4', dither=False)


def rack(g):
    # A clamshell carrier on the same desk. The lid has two sprung retainers
    # for spare index slips and the shallow circular mouldings of the blanks.
    room = desk()
    panel(room, (0, 26, 415, 121), 0, '#103337')
    panel(room, (0, 28, 415, 114), 0, '#7bb3a1')
    panel(room, (0, 31, 415, 112), 0, '#27645e')
    panel(room, (0, 34, 415, 110), 0, '#40877b')
    for x in (20, 163, 306):
        panel(room, (x, 40, x+89, 100), 6, '#256058', '#8ec1a9', 2)
        panel(room, (x+3, 42, x+87, 98), 5, '#377970', '#174d4d')
        d = ImageDraw.Draw(room)
        for v, c in [(1, '#559e89'), (0, '#245d59')]:
            d.ellipse((x+18, 44+v, x+71, 96+v), outline=c, width=2)
            d.ellipse((x+37, 63+v, x+52, 78+v), outline=c, width=2)
        for u in (x+8, x+78):
            panel(room, (u, 57, u+4, 85), 2, '#194347', '#549787')
    # A couple of the unused adhesive index slips under the left spring clip.
    panel(room, (28, 51, 104, 96), 1, '#214944')
    panel(room, (27, 48, 103, 93), 1, '#d6b992')
    panel(room, (25, 45, 100, 91), 1, '#fff4d4', '#795f4e')
    for y in (52, 61, 70, 79):
        line(room, [(31, y), (95, y)], '#d2c595')
    line(room, [(28, 84), (97, 84)], '#e96a34', 3)
    line(room, [(28, 87), (97, 87)], '#f2b953', 2)
    for x in (24, 96):
        panel(room, (x, 56, x+6, 79), 2, '#215d56', '#153c3c')
        line(room, [(x+1, 58), (x+1, 76)], '#78ad9a')
    for x in (125, 268):
        cut(room, (x, 48, x+21, 92), 3, '#172e30')
        panel(room, (x+3, 49, x+18, 83), 2, '#e0e4d9', '#7d8a87')
        panel(room, (x+5, 65, x+16, 84), 1, '#dc5c21', '#973818')
        for y in (68, 72, 76):
            line(room, [(x+6, y), (x+15, y)], '#ffc27b')
    for x in (15, 400):
        screw(room, x, 38)
    panel(room, (0, 108, 415, 120), 0, '#14383c')
    for x in range(0, 416, 52):
        panel(room, (x+2, 108, x+49, 117), 2, '#408478', '#142e36')
        line(room, [(x+4, 110), (x+47, 110)], '#a2cbbb', 2)
    g.sprite('ROOM', room, fmt='etc1')

    # Outside, the orange shutter catch lives between the moulded ribs.
    # The rim samples y=52..62. The liner and bottom sample the lower half.
    side = blank(256, 128)
    panel(side, (0, 0, 255, 63), 0, '#358779')
    panel(side, (0, 3, 255, 48), 0, '#226662', '#0c343e', 2)
    for x in range(8, 249, 11):
        panel(side, (x, 8, x+6, 46), 2, '#173837')
        panel(side, (x, 8, x+4, 44), 1, '#489389', '#74b3a0')
    panel(side, (94, 3, 161, 43), 4, '#162e35', '#79b8a3', 2)
    panel(side, (101, 4, 154, 37), 3, '#b3361c', '#471e19')
    panel(side, (101, 3, 153, 32), 2, '#ff6927', '#ffb55c', 2)
    for y in (13, 19, 25):
        line(side, [(109, y), (145, y)], '#a13c1d', 2)
        line(side, [(109, y+2), (145, y+2)], '#ffb964')
    for y, c in [(51, '#143439'), (53, '#afdfc8'), (56, '#589a88'), (59, '#2f766c'), (62, '#123e41')]:
        line(side, [(0, y), (255, y)], c, 3)
    panel(side, (0, 64, 255, 127), 0, '#409687')
    for x in range(6, 252, 16):
        panel(side, (x, 66, x+8, 123), 2, '#144647', '#8ec9b5', 2)
        line(side, [(x+6, 70), (x+6, 119)], '#26645d', 2)
    g.texture('BOX_SIDE', side, fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())

    holder = blank(36, 24)
    panel(holder, (1, 2, 35, 23), 2, '#12262a')
    panel(holder, (0, 0, 34, 21), 2, '#3e887c', '#132c31')
    panel(holder, (2, 2, 32, 19), 1, '#fff3d2', '#164244')
    for x in (1, 29):
        for y in (1, 14):
            panel(holder, (x, y, x+4, y+6), 1, '#c1ced1', '#516261')
            line(holder, [(x+1, y+1), (x+3, y+1)], '#ffffff')
    line(holder, [(7, 18), (27, 18)], RED)
    g.nine('HOLDER', holder, (8, 9, 9, 11), fmt='rgba8')


def empty():
    # The unlabelled shell is transparent. Its shutter runs down the right side.
    im = blank(88, 74)
    panel(im, (5, 3, 82, 72), 6, '#10292c')
    panel(im, (5, 1, 82, 68), 6, '#84d5be', '#123834', 2)
    panel(im, (8, 4, 79, 66), 4, '#1d6864', '#24514e')
    d = ImageDraw.Draw(im)
    d.ellipse((11, 5, 73, 66), '#132f34', '#bce6d8')
    d.ellipse((13, 7, 71, 64), '#327e79')
    # Polished disc seen through smoked aquamarine plastic.
    for a, b, colour in [(20, 48, '#5da9a1'), (51, 54, '#aadfc5'), (114, 144, '#569697'),
                         (147, 154, '#8cd6c6'), (194, 224, '#67b5b3'), (226, 231, '#d6f6ce'),
                         (280, 315, '#50938d')]:
        d.pieslice((14, 8, 70, 63), a, b, colour)
    for r, c in [(25, '#a0d7c4'), (14, '#21535a'), (12, '#92c7ad'), (10, '#173b42'),
                 (8, '#afc9cc'), (6, '#586d74'), (3, '#1e3235')]:
        d.ellipse((42-r, 35-r, 42+r, 35+r), fill=c if r < 11 else None, outline=c)
    d.arc((35, 28, 49, 42), 150, 301, '#f8ffff', 2)
    panel(im, (58, 3, 77, 66), 2, '#1a3f42')
    panel(im, (60, 4, 75, 65), 1, '#bbc8ca', '#f0f3e9')
    for x in (62, 65):
        line(im, [(x, 7), (x, 61)], '#657781')
        line(im, [(x+1, 7), (x+1, 61)], '#f3faff')
    panel(im, (69, 18, 74, 48), 1, '#27363b', '#85979a')
    for y in (9, 59):
        d.ellipse((9, y, 12, y+3), '#c3dfd4', '#123633')
    d.polygon([(8, 32), (12, 35), (8, 38)], '#dcf2cc')
    return im


def disc():
    # Concentric tracks, a pressed hub and four diffraction fans of unequal width.
    y, x = np.mgrid[:128, :128] - 63.5
    r, a = np.hypot(x, y), np.arctan2(y, x)
    stripe = np.sin(3*a + .17 + r*.002) ** 16
    light = 35 * np.cos(2*a) + 4 * np.sin(5*r) + 9 * np.cos(8*a)
    colour = np.stack([np.sin(11*a + k) for k in (0, 2, 4)], 2)
    im = rgb([161, 184, 196] + light[..., None] + stripe[..., None]*(38 + 48*colour))
    d = ImageDraw.Draw(im)
    for radius, c, width in [(63, '#263e48', 2), (60, '#edf8f5', 1), (55, '#7b9297', 1),
                             (28, '#6a798b', 1), (26, '#f9fafa', 1), (23, '#31464d', 5),
                             (18, '#acb8c1', 8), (14, '#e0eced', 1), (10, '#536065', 10)]:
        d.ellipse((64-radius, 64-radius, 63+radius, 63+radius), outline=c, width=width)
    for radius, start, end in [(32, 20, 113), (53, 130, 210), (51, 130, 160), (51, 165, 178)]:
        d.arc((64-radius, 64-radius, 63+radius, 63+radius), start, end, '#e2f4f8', 1)
    im.putalpha(Image.fromarray(np.uint8(255*np.clip(63.5-r, 0, 1))))
    return im


def desk():
    y, x = np.mgrid[:240, :416]
    grain = np.sin(y*2.5 + 2*np.sin(.03*x+y*.49)) + .6*np.cos(y*2+x*.1)
    im = rgb([166, 100, 57] + (grain*8 + rng.normal(0, 3, grain.shape) - x*.075)[..., None])
    # The blond edge of the desk catches the light behind the status print.
    im.paste(rgb([237, 215, 177] + (grain[:22] * 3)[..., None]), (0, 0))
    for y in (22, 190):
        line(im, [(0, y), (415, y)], '#492f23', 2)
        line(im, [(0, y+2), (415, y+2)], '#d69664')
    return im


def shadow(im, layer, xy, offset=(3, 6), blur=3, opacity=.55):
    sh = blank(*im.size)
    sh.paste((20, 14, 11, round(opacity*255)), (xy[0]+offset[0], xy[1]+offset[1],
             xy[0]+offset[0]+layer.width, xy[1]+offset[1]+layer.height), layer.getchannel('A'))
    im.alpha_composite(sh.filter(ImageFilter.GaussianBlur(blur)))


def print5(im, x, y, word, c):
    glyphs = dict(A='25755', C='34443', D='65556', E='74647', F='74644', G='34553', H='55755',
                  I='72227', J='71152', L='44447', M='57755', O='25552', P='65564', R='65655',
                  S='34216', T='72222', U='55557', V='55552', **{' ':'00000','8':'75757','0':'75557'})
    for i, ch in enumerate(word):
        for j, row in enumerate(glyphs[ch]):
            for k in range(3):
                if int(row) & (4 >> k):
                    im.putpixel((x+i*4+k, y+j), c)


def cartridge():
    im = blank(192, 178)
    panel(im, (0, 0, 191, 177), 10, '#14272c')
    panel(im, (1, 1, 189, 171), 9, '#317b75', '#91d5b0', 2)
    panel(im, (4, 5, 186, 168), 7, '#255456', '#143939')
    panel(im, (6, 7, 184, 166), 6, '#2e7169', '#80bda0')
    # The shutter is slid back under the recorder lip.
    cut(im, (110, 12, 181, 156), 9, '#11242a')
    panel(im, (118, 18, 174, 149), 10, (0, 0, 0, 0))
    im.paste(steel(16, 158), (172, 6))
    for x in (174, 178, 182):
        line(im, [(x, 10), (x, 160)], '#707d81')
    # Film rail, moulded catches and writing tab below the sleeve.
    for x in (12, 105):
        screw(im, x, 158)
    for x in (24, 92):
        panel(im, (x, 156, x+5, 162), 2, '#154041', '#62918b')
    line(im, [(34,157),(83,157)], '#386b66')
    line(im, [(34,158),(83,158)], '#477e72')
    panel(im, (10, 12, 115, 147), 3, '#1a3a3b')
    panel(im, (12, 14, 113, 145), 2, '#f9f3d9')
    line(im, [(15, 118), (109, 118)], '#403d3a')
    line(im, [(15, 123), (109, 123)], '#ef5e30', 5)
    line(im, [(15, 128), (109, 128)], '#ebad35', 3)
    print5(im, 18, 134, 'STEREO', (62, 53, 43))
    print5(im, 91, 134, '80', (62, 53, 43))
    line(im, [(47, 140), (84, 140)], '#cbbf97')
    ImageDraw.Draw(im).polygon([(101, 145), (113, 134), (113, 145)], '#cfb995')
    return im


def recorder():
    im = blank(248, 205)
    panel(im, (0, 1, 247, 204), 20, '#1c252a')
    panel(im, (1, 3, 245, 201), 18, '#728087')
    panel(im, (2, 6, 245, 198), 19, '#293036')
    panel(im, (2, 2, 245, 194), 16, '#727d82')
    panel(im, (1, 0, 244, 191), 16, '#f6f8f7')
    mask = Image.new('L', im.size)
    panel(mask, (3, 2, 242, 189), 14, 255)
    im.paste(steel(248, 205, grain=1.3), mask=mask)
    for y in (12, 178):
        screw(im, 13, y)
        screw(im, 231, y)
    # A short polished patch where the thumb lifts the latch.
    line(im, [(16, 187), (58, 187)], '#f7f8f4')
    line(im, [(27, 186), (49, 186)], '#afbbbf')
    for x in (5, 7, 10):
        line(im, [(x, 22), (x, 169)], '#758183')
        line(im, [(x+1, 22), (x+1, 169)], '#edf0f1')
    cut(im, (21, 11, 226, 139), 7, '#293435')
    panel(im, (23, 13, 224, 137), 5, '#475453', '#141f1e')
    display(im, (28, 18, 219, 132))
    line(im, [(29, 135), (218, 135)], '#839298')
    for j in range(7):
        x = 36 + 5*j
        line(im, [(x, 5), (x-2, 8)], '#525d64', 2)
    print5(im, 77, 4, 'DIGITAL', (57, 63, 70))
    cut(im, (26, 154, 67, 165), 3, '#182427')
    panel(im, (28, 156, 49, 163), 2, RED)
    im.alpha_composite(cap(23, 14), (45, 153))
    for x in range(50, 63, 3):
        line(im, [(x, 156), (x, 162)], '#4d5a60')
    print5(im, 31, 145, 'HOLD', (44, 55, 59))
    line(im, [(50, 147), (61, 147)], RUBBER)
    ImageDraw.Draw(im).polygon([(61, 145), (64, 147), (61, 149)], RUBBER)
    cut(im, (80, 152, 113, 169), 5, RUBBER)
    panel(im, (81, 153, 111, 167), 4, '#b03924', '#742c22')
    panel(im, (82, 153, 111, 165), 4, '#ef6135', '#ffa272')
    ImageDraw.Draw(im).ellipse((93, 156, 99, 162), '#fff5d9')
    print5(im, 91, 174, 'REC', (56, 55, 56))
    for i in range(5):
        for j in range(7):
            x, y = 125+5*i, 150+4*j
            line(im, [(x, y+1), (x+2, y+1)], '#f2f4f4', 2)
            line(im, [(x, y), (x+2, y)], RUBBER, 2)
    im.alpha_composite(dial(60), (157, 139))
    ImageDraw.Draw(im).polygon([(182, 162), (182, 176), (194, 169)], LIT)
    for x in range(26, 135, 9):
        line(im, [(x, 193), (x+5, 193)], '#cbd1d5')
    return im


def remote():
    # A clip remote crosses the cartridge edge at an angle.
    im = blank(140, 38)
    panel(im, (0, 12, 139, 24), 2, RUBBER)
    for x in [3, 6, 9, 129, 132, 135]:
        line(im, [(x, 13), (x, 23)], '#536066')
    panel(im, (12, 2, 127, 36), 11, '#101c26')
    panel(im, (13, 2, 126, 33), 10, '#71818a')
    panel(im, (13, 1, 126, 31), 10, '#e3e7e8', '#fafafa')
    panel(im, (16, 4, 122, 28), 9, RUBBER)
    # Volume rocker and its scale. The live cells are added after the rotation.
    im.alpha_composite(cap(36, 18), (21, 8))
    line(im, [(38, 9), (38, 22)], '#859196')
    line(im, [(26, 16), (32, 16)], INK, 2)
    line(im, [(44, 16), (50, 16)], INK, 2)
    line(im, [(47, 13), (47, 19)], INK, 2)
    display(im, (61, 10, 97, 22))
    panel(im, (103, 12, 114, 21), 2, RED)
    return im.rotate(9, Image.Resampling.BICUBIC, expand=True)


def upper(g):
    wall, md, body = desk(), cartridge(), recorder()
    shadow(wall, body, (165, 26), (6, 8), 4)
    shadow(wall, md, (2, 36), (4, 7), 3)
    panel(wall, (6, 38, 186, 207), 10, '#122228')
    g.sprite('WALL', wall, fmt='etc1')
    g.texture('DISC', disc(), fmt='rgba4')
    g.sprite('CARTRIDGE', md, fmt='etc1a4')
    shutter = steel(56, 136, (165, 178, 184), 1.4)
    for x in range(6, 21, 4):
        line(shutter, [(x, 6), (x, 128)], '#6e7c80')
        line(shutter, [(x+1, 6), (x+1, 128)], '#ecf2f4')
    panel(shutter, (26, 30, 44, 103), 3, RUBBER, '#e3eded')
    g.sprite('SHUTTER', shutter, fmt='etc1a4')
    # The cover and LCD stay in registration with their recesses at full stereo.
    case = blank(264, 216)
    shadow(case, body, (7, 0), (-4, 5), 3)
    case.alpha_composite(body, (7, 0))
    g.sprite('CASE', case.crop((0, 0, 256, 214)), fmt='etc1a4')
    lead = blank(252, 70)
    plug = remote()
    shadow(lead, plug, (14, 9))
    for a, b, c in [((-20, 34), (0, 34), (30, 51)), ((149, 24), (183, 18), (215, 40)),
                    ((215, 40), (224, 64), (237, 72))]:
        path = [tuple(round(u*(1-t)**2+2*t*(1-t)*v+t*t*w) for u, v, w in zip(a,b,c)) for t in np.linspace(0,1,50)]
        for dy, width, color in [(4, 7, (20, 12, 10, 95)), (0, 6, '#11191c'), (-1, 2, '#536265')]:
            line(lead, [(x,y+dy) for x,y in path], color, width)
    lead.alpha_composite(plug, (14, 9))
    # A repair wrap over the strain relief.
    for x in range(166, 177, 3):
        line(lead, [(x, 19), (x-3, 26)], '#cd9f64', 3)
        line(lead, [(x, 19), (x-2, 25)], '#f1d698')
    g.sprite('REMOTE', lead, fmt='etc1a4')

    # Two quick strokes in blue ink on the ruled part of a used disc.
    mark = blank(36, 10)
    for path in [[(1, 8), (5, 2), (4, 6), (8, 2), (6, 8), (11, 3), (10, 7), (15, 4)],
                 [(15, 4), (14, 7), (19, 5), (21, 2), (22, 6), (26, 5)], [(18, 7), (25, 1)],
                 [(28, 7), (34, 3)], [(29, 3), (32, 7)]]:
        line(mark, path, '#ffffff')
    line(mark, [(16, 1), (16, 2)], '#ffffff')
    g.sprite('PEN', mark, fmt='rgba8')

    # A full-size match has a larger shutter than the transparent blank.
    # Keep the folded ends and the tips of the slide slot in the fixed corners.
    frame = blank(51, 46)
    panel(frame, (0, 0, 50, 45), 7, '#112222')
    panel(frame, (1, 1, 49, 40), 6, '#337766', '#99ccaa')
    panel(frame, (3, 3, 47, 38), 5, '#225555', '#112233')
    panel(frame, (5, 5, 45, 36), 4, '#337766', '#66aa99')
    panel(frame, (11, 2, 43, 40), 2, '#112222')
    panel(frame, (13, 3, 41, 39), 2, '#bbcccc', '#eeeeee')
    for x in (16, 20, 24):
        line(frame, [(x, 6), (x, 36)], '#667788')
        line(frame, [(x+1, 6), (x+1, 36)], '#ffffff')
    panel(frame, (28, 17, 39, 28), 2, '#223333', '#eeffff')
    g.nine('MATCH', frame, (7, 22, 42, 22), fmt='rgba4', dither=False)

    pickup = blank(46, 15)
    panel(pickup, (7, 3, 45, 12), 1, RUBBER)
    for y in (4, 9):
        line(pickup, [(8, y), (45, y)], '#d5d6c8', 2)
    panel(pickup, (0, 0, 17, 14), 3, '#31363c', '#828889')
    ImageDraw.Draw(pickup).ellipse((4, 2, 13, 11), '#942b34', '#c1c6c7')
    ImageDraw.Draw(pickup).ellipse((6, 4, 9, 7), '#ffab70')
    g.sprite('PICKUP', pickup, fmt='rgba8')



if __name__ == '__main__':
    g = pack.Group('matrix')
    controls(g)
    rack(g)
    upper(g)
    glass(g)
    g.sprite('EMPTY', empty(), fmt='rgba4', dither=False)
    g.save()
