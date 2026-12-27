# SPDX-License-Identifier: GPL-3.0-only
"""The drawing tools as they stand in the tray, seen from above, light from the upper left. Turned things: half their width along
their length and a colour, worked out four times as large. What takes on the colour of the hand is white and lies in a picture of
its own."""
import numpy as np
from PIL import Image, ImageDraw
from pathlib import Path

S = 6
W, H = 26, 56
ROOT = Path(__file__).resolve().parents[2]


def rgb(h):
    return np.array([(h >> 16) & 255, (h >> 8) & 255, h & 255]) / 255.0


def noise(h, w, seed, sx=1, sy=1):
    r = np.random.default_rng(seed).random((max(2, int(h / sy) + 2), max(2, int(w / sx) + 2)))
    return np.asarray(Image.fromarray((r * 255).astype(np.uint8)).resize((w, h), 2)) / 255.0


def small(a):
    h, w = a.shape[0] // S, a.shape[1] // S
    a = a[:h * S, :w * S].reshape(h, S, w, S, -1)
    k = np.clip(a[..., 3:].mean((1, 3)), 0, 1)
    c = np.clip((a[..., :3] * a[..., 3:]).mean((1, 3)) / np.maximum(k, 1e-4), 0, 1)
    return np.concatenate([c, k], -1)


def turned(parts, w=W, h=H, facets=0):
    """parts: (y0, y1, r0, r1, colour, gloss[, bend]) from the tip down, in points. Colour None: takes the colour of the hand.
    Gives the picture and the mask for that colour (white, with its own light), or None."""
    ys, xs = np.mgrid[0:h * S, 0:w * S]
    y, x = (ys + .5) / S, (xs + .5) / S - w / 2
    out, mask = np.zeros((h * S, w * S, 4)), np.zeros((h * S, w * S, 4))
    for p in parts:
        y0, y1, r0, r1, c, gloss = p[:6]
        bend = p[6] if len(p) > 6 else 1.0
        t = np.clip((y - y0) / max(y1 - y0, 1e-3), 0, 1)
        r = r0 + (r1 - r0) * t ** bend
        on = (y >= y0) & (y < y1) & (np.abs(x) < r)
        u = np.clip(x / np.maximum(r, 1e-3), -1, 1)
        if facets:
            a = np.arcsin(u)
            step = np.pi / facets
            u = np.sin(np.round(a / step) * step)
        nz = np.sqrt(np.maximum(0, 1 - u * u))
        slope = (r1 - r0) / max(y1 - y0, 1e-3)
        ny = -slope * .8
        n = np.sqrt(u * u + nz * nz + ny * ny)
        light = np.clip((-.52 * u + -.34 * ny * 1 + .78 * nz) / n, 0, 1)
        shine = np.clip((-.33 * u + .94 * nz) / n, 0, 1) ** (14 + 60 * gloss) * gloss
        shade = .40 + .68 * light
        col = np.ones(3) if c is None else (rgb(c) if isinstance(c, int) else c)
        px = np.clip(col * shade[..., None] + shine[..., None] * .85, 0, 1)
        to = mask if c is None else out
        to[on] = np.concatenate([px, np.ones(px.shape[:2] + (1,))], -1)[on]
        (out if c is None else mask)[on] = 0
    return out, mask


def wrap(a, y0, y1, r, draw, c=0xFFFFFF, w=W):
    """Print round a turned thing: `draw(d, scale)` in points on a flat strip as wide as the thing."""
    im = Image.new('RGBA', (int(2 * r * S), int((y1 - y0) * S)), (0, 0, 0, 0))
    draw(ImageDraw.Draw(im), S)
    p = np.asarray(im).astype(float) / 255
    x0 = int((w / 2 - r) * S)
    part = a[int(y0 * S):int(y0 * S) + p.shape[0], x0:x0 + p.shape[1]]
    lum = part[..., :3].max(-1, keepdims=True)
    k = p[..., 3:] * (part[..., 3:] > 0)
    part[..., :3] = part[..., :3] * (1 - k) + p[..., :3] * np.clip(lum * 1.05, 0, 1) * k


def band(y0, y1, c):
    f = '#%06x' % c
    return lambda d, s: d.rectangle([0, y0 * s, 999, y1 * s], fill=f)


def flat(poly, c, bevel=1.2, w=W, h=H, holes=()):
    """A cut-out plate with a soft edge towards the light."""
    im = Image.new('L', (w * S, h * S), 0)
    d = ImageDraw.Draw(im)
    for p in poly:
        d.polygon([(x * S, y * S) for x, y in p], fill=255)
    for p in holes:
        d.polygon([(x * S, y * S) for x, y in p], fill=0)
    m = np.asarray(im) / 255.0
    b = np.asarray(im.resize((w * S, h * S))).astype(float) / 255
    k = max(1, int(bevel * S))
    up = np.roll(np.roll(b, k, 0), k, 1)
    down = np.roll(np.roll(b, -k, 0), -k, 1)
    lit, dim = np.clip(b - up, 0, 1), np.clip(b - down, 0, 1)
    col = np.clip(rgb(c) * (.93 + .0 * m)[..., None] + lit[..., None] * .22 - dim[..., None] * .22, 0, 1)
    return np.concatenate([col, m[..., None]], -1)


def over(a, b):
    k = b[..., 3:]
    c = a.copy()
    ka = a[..., 3:] * (1 - k)
    all_ = k + ka
    c[..., :3] = (b[..., :3] * k + a[..., :3] * ka) / np.maximum(all_, 1e-4)
    c[..., 3:] = all_
    return c


def shoot(f):
    im, mask = f
    return small(im), (small(mask) if mask[..., 3].any() else None)


def tools():
    t = {}
    wood, steel, dark = 0xE3BE8A, 0xC9CDD2, 0x2B2B30
    # hexagonal pencil: lead, cut cone, green lacquer with a ring
    im, m = turned([(1, 5, .5, 1.6, 0x4A4A50, .5), (5, 17, 1.6, 6, wood, 0), (17, 56, 6, 6, 0x1F6E54, .55)], facets=6)
    ys, xs = np.mgrid[0:H * S, 0:W * S]
    x = (xs + .5) / S - W / 2
    y = (ys + .5) / S
    edge = 17 + 1.6 * np.abs(np.sin(np.arcsin(np.clip(x / 6, -1, 1)) * 3))
    green = turned([(14, 56, 6, 6, 0x1F6E54, .55)], facets=6)[0]
    cone = turned([(5, 21, 1.6, 6.9, wood, 0)], facets=0)[0]
    rows = (y >= 14) & (y < 21)
    im[rows & (y < edge)] = cone[rows & (y < edge)]
    im[rows & (y >= edge)] = green[rows & (y >= edge)]
    im[(np.abs(x) > 6)] = 0
    im[..., 3][(y < 17) & (np.abs(x) > 1.6 + (y - 5) * 4.4 / 12 + .02) & (y > 5)] = 0
    wrap(im, 40, 56, 6, lambda d, s: (d.rectangle([0, 0, 999, 1.2 * s], fill='#d9b45a'), d.rectangle([0, 3 * s, 999, 4 * s], fill='#d9b45a')))
    t['PENCIL'] = (im, m)
    # fineliner
    im, m = turned([(1, 4, .7, .8, None, 0), (4, 9, 1.5, 2.2, steel, .8), (9, 20, 2.6, 5.6, dark, .5), (20, 56, 5.8, 5.8, 0xE9E7E0, .35)])
    wrap(im, 24, 56, 5.8, lambda d, s: (d.rectangle([0, 0, 999, 2 * s], fill='#2b2b30'), d.rectangle([4.6 * s, 6 * s, 7 * s, 30 * s], fill='#8c8a84')))
    t['PEN'] = (im, m)
    # round brush: hair, ferrule, handle
    im, m = turned([(0.5, 9, .4, 4.6, None, .15, .62), (9, 15, 4.7, 4.0, None, .15), (15, 28, 4.3, 3.7, steel, .9), (28, 40, 3.7, 4.6, 0xB23A2C, .7), (40, 56, 4.6, 3.6, 0xB23A2C, .7)])
    hair = noise(H * S, W * S, 3, 2, 60)[..., None]
    m[..., :3] = np.clip(m[..., :3] * (.80 + .32 * hair), 0, 1)
    wrap(im, 15, 28, 4.3, lambda d, s: [d.rectangle([0, q * s, 999, (q + .7) * s], fill='#8d9298') for q in (3, 9, 11)])
    t['BRUSH'] = (im, m)
    # marker with a cut felt tip
    im, m = turned([(1, 8, 2.6, 2.9, None, 0), (8, 13, 4, 4.6, 0x3A3A40, .3), (13, 19, 6.6, 8.6, 0x3A3A40, .4), (19, 56, 9, 9, 0xF1EFE9, .3)])
    m[(y < 1 + (x + 3) * .75)] = 0
    im2, m2 = turned([(27, 50, 9.05, 9.05, None, .3)])
    m = over(m, m2)
    t['MARKER'] = (im, m)
    # highlighter: flat body, wide wedge
    im, m = turned([(1, 9, 4.0, 4.2, None, 0), (9, 14, 5.4, 6, 0x35353A, .3), (14, 56, 8.6, 8.6, None, .55)])
    m[(y < 1 + (x + 4.4) * .55)] = 0
    wrap(m, 24, 44, 8.6, band(0, 20, 0xFFFFFF))
    lab, _ = turned([(24, 42, 8.65, 8.65, 0x2C2C31, .2)])
    m[lab[..., 3] > .5] = 0
    im = over(im, lab)
    t['LIGHT'] = (im, m)
    # wax crayon in its paper sleeve
    im, m = turned([(1, 12, 2.6, 5.4, None, .25), (12, 15, 6.6, 6.6, None, .25), (15, 56, 7, 7, None, .05)])
    wax = noise(H * S, W * S, 8, 9, 7)[..., None]
    m[..., :3] = np.clip(m[..., :3] * (.9 + .16 * wax), 0, 1)
    wrap(m, 15, 56, 7, lambda d, s: [d.rectangle([0, q * s, 999, (q + w) * s], fill='#5a5a5a') for q, w in ((3, 1.3), (6, .7), (24, .7), (26, 1.3))])
    sleeve = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))
    ImageDraw.Draw(sleeve).ellipse([(W / 2 - 4.4) * S, 25 * S, (W / 2 + 4.4) * S, 36 * S], fill=(40, 40, 40, 200))
    im = over(im, np.asarray(sleeve) / 255.0)
    m[(im[..., 3] > .5)] = 0
    t['CRAYON'] = (im, m)
    # square stick of pastel with a worn corner
    m = flat([[(8, 7), (12, 3), (18, 5), (18, 60), (8, 60)]], 0xF4F4F4, 1.0)
    grain = noise(H * S, W * S, 5, 3, 3)[..., None]
    m[..., :3] = np.clip(m[..., :3] * (.84 + .2 * grain), 0, 1)
    m[..., :3][(x > 2.4)] *= .80
    m[..., :3][(y < 8.5 - (x + 5) * .1) & (y > 2)] *= 1.05
    im = np.zeros_like(m)
    band_ = flat([[(7.6, 27), (18.4, 27), (18.4, 60), (7.6, 60)]], 0xEFE6D2, .6)
    band_[..., :3][(x > 2.4)] *= .84
    m[band_[..., 3] > .5] = 0
    im = over(im, band_)
    t['PASTEL'] = (im, np.clip(m, 0, 1))
    # chalk
    im, m = turned([(2, 5, 4.2, 5.2, None, 0), (5, 56, 5.4, 5.8, None, 0)])
    m[..., :3] = np.clip(m[..., :3] * (.86 + .2 * noise(H * S, W * S, 15, 2.5, 2.5)[..., None]), 0, 1)
    t['CHALK'] = (im, m)
    # spray can: nozzle, cap ring, can
    im, m = turned([(1, 6, 2.6, 2.6, 0xF5F3EE, .4), (6, 9, 3.4, 3.4, 0xD8D5CE, .4), (9, 14, 5.5, 9.2, steel, .9, .5), (14, 16.5, 10, 10, steel, 1.), (16.5, 56, 9.6, 9.6, None, .75)])
    wrap(m, 24, 38, 9.6, band(0, 12, 0xF4F1E8))
    dot = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))
    ImageDraw.Draw(dot).ellipse([(W / 2 - 1) * S, 2.6 * S, (W / 2 + 1) * S, 4.6 * S], fill=(50, 50, 54, 255))
    im = over(im, np.asarray(dot) / 255.0)
    t['SPRAY'] = (im, m)
    # gel pen: clear barrel with the ink and flakes in it
    im, m = turned([(1, 4, .8, 1.0, 0xD8B65A, .9), (4, 14, 1.8, 5.0, 0xD8B65A, .9), (14, 56, 5.6, 5.6, None, .8)])
    rnd = np.random.default_rng(4)
    for _ in range(60):
        a, b = rnd.uniform(-4.6, 4.6), rnd.uniform(15, 55)
        s = (np.abs(x - a) + np.abs(y - b)) < .65
        m[..., :3][s & (m[..., 3] > 0)] = 1
    t['GEL'] = (im, m)
    # rainbow pencil: a wooden one with a lead of all colours
    im, m = turned([(1, 7, .8, 2.6, 0xFFFFFF, .2), (7, 17, 2.6, 6.4, wood, 0), (17, 56, 6.4, 6.4, 0x2B2B30, .6)])
    hues = [0xE23B2E, 0xF28C28, 0xF6CC32, 0x3FA34D, 0x2F6FC1, 0x7A4BA0]
    for i, c in enumerate(hues):
        s = (y < 7) & (im[..., 3] > 0) & ((x + 2.6) / 5.2 * 6 >= i) & ((x + 2.6) / 5.2 * 6 < i + 1)
        im[..., :3][s] *= rgb(c)
        wrap(im, 22 + i * 3, 24.6 + i * 3, 6.4, band(0, 2.6, c))
    t['RAINBOW'] = (im, m)
    # eraser in its sleeve, one corner rubbed round
    im = flat([[(4, 7), (6, 4), (9, 3), (22, 3), (22, 60), (4, 60)]], 0xF6F5F1, 1.2)
    im[..., :3][(y < 6)] *= .97
    im = over(im, flat([[(3.4, 21), (22.6, 21), (22.6, 60), (3.4, 60)]], 0x2F5FA8, .8))
    im = over(im, flat([[(3.4, 27), (22.6, 27), (22.6, 36), (3.4, 36)]], 0xF4F2EC, .1))
    im = over(im, flat([[(3.4, 36), (22.6, 36), (22.6, 45), (3.4, 45)]], 0x2B2B30, .1))
    t['ERASER'] = (im, np.zeros_like(im))
    # paint tin from above, full of paint
    im, m = np.zeros((H * S, W * S, 4)), np.zeros((H * S, W * S, 4))
    r = np.hypot(x, y - 15.5)
    ang = (-(x) * .6 - (y - 15.5) * .8) / np.maximum(r, .1)
    for a, b, f in ((11.6, 12.6, .78), (10.4, 11.6, .55), (9.8, 10.4, .72)):
        s = (r >= a) & (r < b)
        v = np.clip(f + .26 * ang * (1 if a > 11 else -1), 0, 1)
        im[s] = np.concatenate([v[..., None] * rgb(0xE2E4E6), np.ones(v.shape + (1,))], -1)[s]
    s = r < 9.8
    v = .92 - .10 * ang * (r / 9.8) ** 4 + .25 * np.clip(1 - np.hypot(x + 3.5, (y - 10.5) * 1.8) / 3, 0, 1)
    m[s] = np.concatenate([np.repeat(np.clip(v, 0, 1)[..., None], 3, -1), np.ones(v.shape + (1,))], -1)[s]
    drip = ((np.abs(x - 6) < 1.5) & (y > 22) & (y < 32)) | (np.hypot(x - 6, y - 32) < 1.9)
    drip &= r > 9.8
    m[drip] = [.9, .9, .9, 1]
    body = turned([(28, 56, 12.4, 12.4, steel, .8)])[0]
    body[(r < 12.6)] = 0
    im = over(body, im)
    im[drip] = 0
    t['BUCKET'] = (im, m)
    # ruler of yellow wood
    im = flat([[(4, 2), (22, 2), (22, 60), (4, 60)]], 0xE9C46A, 1.0)
    im[..., :3] = np.clip(im[..., :3] * (.93 + .12 * noise(H * S, W * S, 21, 3, 40)[..., None]), 0, 1)
    for i in range(20):
        yy = 5 + i * 2.6
        long = 8 if i % 5 == 0 else 4.5
        s = (np.abs(y - yy) < .32) & (x > -9) & (x < -9 + long)
        im[..., :3][s] *= .28
    t['RULER'] = (im, np.zeros_like(im))
    # stamp with its face up: the rubber star, the block, the wooden handle
    im, m = turned([(24, 32, 4.4, 3.2, 0xB5753C, .5), (32, 48, 3.2, 5.6, 0xB5753C, .5), (48, 56, 5.6, 5.6, 0xB5753C, .5)])
    im = over(im, flat([[(2.5, 3), (23.5, 3), (23.5, 24), (2.5, 24)]], 0xC98A4C, 1.2))
    im = over(im, flat([[(4, 4.4), (22, 4.4), (22, 22), (4, 22)]], 0xD9695A, .7))
    a = [(13 + r * np.sin(np.pi * k / 5), 13.4 - r * np.cos(np.pi * k / 5)) for k in range(10) for r in [7.6 if k % 2 == 0 else 3.4]]
    im = over(im, flat([a], 0x8E2A22, .5))
    t['STAMP'] = (im, m)
    # letters: a type block, one for Korean hands and one for the others
    im = flat([[(3.5, 3), (22.5, 3), (22.5, 30), (3.5, 30)]], 0xE8CFA2, 1.4)
    im = over(im, flat([[(3.5, 30), (22.5, 30), (22.5, 60), (3.5, 60)]], 0xC9A873, 1.0))
    ga = [[(7, 9), (14, 9), (14, 11.6), (11, 22), (8, 22), (11, 11.6), (7, 11.6)], [(16.6, 7), (19, 7), (19, 14), (21, 14), (21, 16.4), (19, 16.4), (19, 26), (16.6, 26)]]
    big_a = [[(11.6, 7.4), (14.4, 7.4), (9, 25.4), (6, 25.4)], [(11.6, 7.4), (14.4, 7.4), (20, 25.4), (17, 25.4)], [(9, 17.4), (17, 17.4), (17, 20.2), (9, 20.2)]]
    for name, letter in (('WORDS', ga), ('WORDS_A', big_a)):
        block = over(im, flat(letter, 0x4A3222, .35))
        t[name] = (block, np.zeros_like(block))
    # scissors, points up
    blade = [[(12.6, 1), (14.6, 14), (15.2, 25), (12.4, 25)], [(13.4, 1), (11.4, 14), (10.8, 25), (13.6, 25)]]
    im = over(flat(blade[:1], 0xAEB4BA, .5), flat(blade[1:], 0xD4D8DC, .5))
    for cx, sgn in ((7.4, -1), (18.6, 1)):
        ring = turned([(0, 1, 0, 0, 0xD0392B, 0)])[0]
        d = np.hypot((x + W / 2 - cx) / 1.0, (y - 37) / 1.35)
        s = (d < 6.2) & (d > 3.3)
        v = np.clip(.95 - .16 * np.sign(d - 4.75) * ((-(x + W / 2 - cx) * .6 - (y - 37) * .5) / 6), 0, 1.1)
        ring[s] = np.concatenate([np.clip(v[..., None] * rgb(0xD0392B), 0, 1), np.ones(v.shape + (1,))], -1)[s]
        arm = flat([[(13, 23), (13 + sgn * 2.4, 23), (cx + sgn * 1.5 + 1, 32), (cx - sgn * 1.2, 32)]], 0xD0392B, .5)
        im = over(im, over(arm, ring))
    s = np.hypot(x, y - 23) < 1.3
    im[s] = [.35, .36, .38, 1]
    t['SCISSORS'] = (im, np.zeros_like(im))
    return t


def fat():
    """A crayon as it stands in the box: all of it takes a colour, the print on its sleeve is dark."""
    w, h = 24, 76
    _, m = turned([(1, 3, 3.2, 3.8, None, .3), (3, 17, 3.8, 7.6, None, .3), (17, 21, 9.4, 9.4, None, .3), (21, 76, 10, 10, None, .06)], w, h)
    m[..., :3] = np.clip(m[..., :3] * (.92 + .13 * noise(h * S, w * S, 8, 9, 7)[..., None]), 0, 1)
    wrap(m, 21, 76, 10, lambda d, s: [d.rectangle([0, q * s, 999, (q + v) * s], fill='#6a6a6a') for q, v in ((3, 1.4), (6, .8))], w=w)
    return small(m)


def box():
    """The front of the open box, 304 x 62, with its print; names are written on it by the page."""
    w, h, k = 304, 62, 4
    im = Image.new('RGB', (w * k, h * k), '#f2b632')
    d = ImageDraw.Draw(im)
    p = lambda *v: [(x * k, y * k) for x, y in v]
    d.rectangle([0, 0, w * k, 5 * k], fill='#d9362e')
    hills = [(0, 62)] + [(x, 50 - 9 * np.sin(x / 47 + .6) - 4 * np.sin(x / 19)) for x in range(0, 305, 2)] + [(304, 62)]
    d.polygon(p(*hills), fill='#3e8e5a')
    hills = [(0, 62)] + [(x, 57 - 6 * np.sin(x / 38 + 2.4)) for x in range(0, 305, 2)] + [(304, 62)]
    d.polygon(p(*hills), fill='#2f7348')
    cx, cy = 258, 25
    for a in range(12):
        c, s = np.cos(a * np.pi / 6), np.sin(a * np.pi / 6)
        d.line(p((cx + 13 * c, cy + 13 * s), (cx + 17.5 * c, cy + 17.5 * s)), fill='#d9362e', width=int(2.2 * k))
    d.ellipse([(cx - 10) * k, (cy - 10) * k, (cx + 10) * k, (cy + 10) * k], fill='#d9362e')
    a = np.asarray(im.resize((w, h), 1)) / 255.0
    a = np.clip(a * (.965 + .07 * noise(h, w, 31, 1, 1)[..., None]) * (1 - .10 * np.linspace(0, 1, h)[:, None, None]), 0, 1)
    # board: the edge above is cut and catches the light, both ends are folded
    a[0] = rgb(0xF7E6BC)
    a[1] = a[1] * .9
    for i, f in enumerate((.80, .92)):
        a[:, i] *= f
        a[:, -1 - i] *= f - .06
    a[-1] *= .7
    return a


def pans():
    """White enamel with eight hollows, 296 x 38, and the paint in one of them."""
    w, h, k = 296, 38, 5
    ys, xs = np.mgrid[0:h * k, 0:w * k]
    x, y = (xs + .5) / k, (ys + .5) / k
    def body(r):
        qx, qy = np.abs(x - w / 2) - (w / 2 - 1 - r), np.abs(y - h / 2) - (h / 2 - 1 - r)
        return np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r
    d = body(7)
    v = np.full(d.shape, .955)
    rim = np.clip(1 - np.abs(d + 1.4) / 1.4, 0, 1)
    v = v + rim * np.where((x / w * .3 + y / h) < .55, .05, -.16)
    for i in range(8):
        e = np.hypot((x - 24 - i * 35.4) / 14.4, (y - 19) / 13.2)
        inside = np.clip((1 - e) * 9, 0, 1)
        dy, dx = (y - 19) / 13.2, (x - 24 - i * 35.4) / 14.4
        v = v * (1 - inside * .10) + inside * np.clip((dy * .75 + dx * .4) * e ** 3, -1, 1) * .16
        v += np.clip(1 - np.abs(e - 1.03) * 16, 0, 1) * np.where(dy + dx * .4 < 0, -.10, .06)
    c = np.clip(v[..., None] * np.array([.985, .98, .95]), 0, 1)
    a = np.concatenate([c, (d < 0)[..., None].astype(float)], -1)
    im = a.reshape(h, k, w, k, 4)
    al = im[..., 3:].mean((1, 3))
    base = np.concatenate([(im[..., :3] * im[..., 3:]).mean((1, 3)) / np.maximum(al, 1e-4), al], -1)
    ys, xs = np.mgrid[0:26 * 6, 0:28 * 6]
    x, y = (xs + .5) / 6 - 14, (ys + .5) / 6 - 13
    a = np.arctan2(y, x)
    e = np.hypot(x / 12, y / 10.6) + .05 * np.sin(a * 3 + 1) + .03 * np.sin(a * 5)
    v = .90 + np.clip((e - .75) * 4, 0, 1) * np.where(x * .5 + y > 0, .10, -.14) + np.clip(1 - np.hypot(x + 4, (y + 4.4) * 1.7) / 3.4, 0, 1) * .35
    m = np.concatenate([np.repeat(np.clip(v, 0, 1)[..., None], 3, -1), (e < 1)[..., None].astype(float)], -1)
    return base, small(m)


def bits():
    """What lies at the right end of the tray: the dish with the colour, a stub of eraser with an arrow, a lens."""
    out = {}
    def disc(w, h):
        ys, xs = np.mgrid[0:h * S, 0:w * S]
        return (xs + .5) / S, (ys + .5) / S
    x, y = disc(32, 32)
    r = np.hypot(x - 16, y - 16)
    lean = (-(x - 16) * .6 - (y - 16) * .8) / np.maximum(r, .1)
    v = np.where(r > 12.4, .93 + .07 * lean, np.where(r > 10.8, .84 - .14 * lean, .93))
    a = np.concatenate([np.clip(v[..., None] * np.array([1, .995, .97]), 0, 1), (r < 14.6)[..., None].astype(float)], -1)
    out['DISH'] = small(a)
    e = r / 11 + .02 * np.sin(np.arctan2(y - 16, x - 16) * 4)
    v = .92 - .12 * lean * np.clip(e, 0, 1) ** 6 + .3 * np.clip(1 - np.hypot(x - 11.6, (y - 10.6) * 1.6) / 3, 0, 1)
    out['DISH_DYE'] = small(np.concatenate([np.repeat(np.clip(v, 0, 1)[..., None], 3, -1), (e < 1)[..., None].astype(float)], -1))
    # the stub
    for name, sgn in (('UNDO', 1),):
        im = flat([[(2, 5), (5, 3), (27, 3), (30, 5), (30, 23), (28, 25), (4, 25), (2, 23)]], 0xF4F2EC, 1.4, 32, 28)
        pic = Image.new('L', (32 * S, 28 * S), 0)
        d = ImageDraw.Draw(pic)
        d.arc([10 * S, 8.4 * S, 23.4 * S, 20.4 * S], 200, 90, fill=255, width=int(2.4 * S))
        d.line([(12 * S, 19.2 * S), (17 * S, 19.2 * S)], fill=255, width=int(2.4 * S))
        d.polygon([(7.2 * S, 12.8 * S), (15.6 * S, 12.6 * S), (10.4 * S, 6.2 * S)], fill=255)
        k = (np.asarray(pic) / 255.0)[..., None]
        im[..., :3] = im[..., :3] * (1 - k) + rgb(0x3B4A6B) * k
        out[name] = small(im)
    # the lens
    x, y = disc(34, 40)
    r = np.hypot(x - 15, y - 15)
    lean = (-(x - 15) * .6 - (y - 15) * .8) / np.maximum(r, .1)
    im = np.zeros(x.shape + (4,))
    # its handle to the lower right
    u, w = ((x - 15) + (y - 15)) / 1.4142, ((x - 15) - (y - 15)) / 1.4142
    s = (u > 12) & (u < 25) & (np.abs(w) < 2.9)
    v = np.clip(.78 + .3 * w / 2.9, 0, 1)
    im[s] = np.concatenate([v[..., None] * rgb(0x4A2F22), np.ones(v.shape + (1,))], -1)[s]
    s = (r > 11.2) & (r < 13.6)
    v = np.clip(.72 + .30 * lean * np.sign(r - 12.4) + .1, 0, 1)
    im[s] = np.concatenate([v[..., None] * rgb(0xD9DCE0), np.ones(v.shape + (1,))], -1)[s]
    s = r <= 11.2
    v = .5 + .5 * lean
    glass = np.clip(.10 + .55 * np.clip(1 - np.abs(r - 9) / 1.6, 0, 1) * np.clip(lean - .55, 0, 1) * 2, 0, .8)
    im[s] = np.concatenate([np.ones(x.shape + (3,)) * np.array([.93, .97, .98]), (glass + .55)[..., None]], -1)[s]
    out['LENS'] = small(im)
    # the pad of notes that belongs to the drawing: three sheets, the last one not quite straight, under a binder clip
    w, h = 30, 36
    im = np.zeros((h * S, w * S, 4))
    for poly, c in (([(5.6, 8), (27.4, 6.6), (28.8, 33.4), (7, 34.8)], 0xDCCBA4), ([(3.6, 7), (26, 7.6), (25.4, 34.4), (3, 33.8)], 0xEADCB8),
                    ([(4, 6.4), (26.4, 6.4), (26.4, 33), (4, 33)], 0xF6ECCF)):
        im = over(im, flat([[(x + .7, y + .9) for x, y in poly]], 0x3A2C14, .1, w, h) * np.array([1, 1, 1, .30]))
        im = over(im, flat([poly], c, .5, w, h))
    pic = Image.new('L', (w * S, h * S), 0)
    d = ImageDraw.Draw(pic)
    for i, r in enumerate((22.6, 19, 21.4, 14.2)):
        y = 17.2 + 4.2 * i
        d.line([(7.4 * S, y * S), (r * S, y * S)], fill=190, width=int(1.5 * S))
    k = (np.asarray(pic) / 255.0)[..., None]
    im[..., :3] = im[..., :3] * (1 - k) + rgb(0x55503F) * k
    pic = Image.new('L', (w * S, h * S), 0)
    d = ImageDraw.Draw(pic)
    d.arc([10.6 * S, 1.2 * S, 19.8 * S, 11 * S], 170, 370, fill=255, width=int(1.3 * S))
    k = (np.asarray(pic) / 255.0)[..., None]
    im = over(im, np.concatenate([np.ones((h * S, w * S, 3)) * rgb(0xB9BDC0), k], -1))
    im = over(im, flat([[(7, 12.6), (24.4, 12.6), (22.8, 5.8), (8.4, 5.8)]], 0x3A2C14, .1, w, h) * np.array([1, 1, 1, .35]))
    im = over(im, flat([[(6.4, 11.8), (23.8, 11.8), (22.2, 5.2), (8, 5.2)]], 0x2C2E33, 1., w, h))
    out['NOTE'] = small(im)
    return out


def disc():
    """A round spot of any colour, 64 points wide"""
    ys, xs = np.mgrid[0:64 * S, 0:64 * S]
    r = np.hypot((xs + .5) / S - 32, (ys + .5) / S - 32)
    return (r < 31).astype(float).reshape(64, S, 64, S).mean((1, 3))


def board():
    """A chalkboard that has been wiped, 128 x 128 points that repeat"""
    n = 128
    f = np.fft.fft2(np.random.default_rng(9).random((n, n)) - .5)
    ky, kx = np.meshgrid(np.fft.fftfreq(n), np.fft.fftfreq(n), indexing='ij')
    soft = np.real(np.fft.ifft2(f * np.exp(-((kx * 9) ** 2 + (ky * 60) ** 2))))
    cloud = np.real(np.fft.ifft2(f * np.exp(-((kx * 40) ** 2 + (ky * 40) ** 2))))
    v = 1 + .06 * soft / np.abs(soft).max() + .05 * cloud / np.abs(cloud).max()
    return np.clip(v[..., None] * rgb(0x204E3E), 0, 1)


def wood():
    """The drawing board under the sheet, 256 x 256 points that repeat: planed limewood, the grain along x, a little grey with use"""
    n = 256
    ky, kx = np.meshgrid(np.fft.fftfreq(n), np.fft.fftfreq(n), indexing='ij')
    def cloud(seed, sx, sy):
        f = np.fft.fft2(np.random.default_rng(seed).random((n, n)) - .5)
        v = np.real(np.fft.ifft2(f * np.exp(-((kx * sx) ** 2 + (ky * sy) ** 2))))
        return v / np.abs(v).max()
    y = np.mgrid[:n, :n][0].astype(float)
    # 26 years of growth, bent, darker towards the end of each summer
    a = (y / n * 26 + 1.9 * cloud(3, 260, 90) + .5 * cloud(4, 120, 40)) % 1.0
    years = np.where(a < .82, a / .82, (1 - a) / .18) ** 2.2
    v = .97 - .105 * years + .05 * cloud(5, 60, 1.5) + .035 * cloud(6, 14, .8) + .05 * cloud(7, 200, 160)
    pores = cloud(8, 9, .6)
    v = v - .06 * (pores > 2.4 * pores.std())
    return np.clip(v[..., None] * rgb(0xB48A5C) * (1 - .05 * years[..., None] * np.array([0, .5, 1])), 0, 1)


ORDER = ['PENCIL', 'PEN', 'BRUSH', 'MARKER', 'LIGHT', 'CRAYON', 'PASTEL', 'CHALK', 'SPRAY', 'GEL', 'RAINBOW', 'ERASER', 'BUCKET', 'RULER',
         'STAMP', 'WORDS', 'WORDS_A', 'SCISSORS']
