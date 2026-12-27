# SPDX-License-Identifier: GPL-3.0-only
"""The mix tape: other prints for the label of the cassette, its case, a CD with its case, and backs for the pile. Makes assets/mix.ftg
and crates/table/src/art/mix.rs.
    python art/mix/make.py [look]        look: everything on the mat, in shots/mix/things.png"""
import sys
from pathlib import Path
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / d) for d in ('tools', 'tools/art', 'art/cassette')]
import form
import model
import pack
import paint
from brush import Canvas, image, noise, over, step

# the same four as in crates/table/src/mix/inlay.rs
STRIPES = ((0xC1392B, 0xE07B2E, 0xF0B43C), (0x1F4E79, 0x3E86B5, 0x9CCBDD), (0xD9607E, 0x6FA287, 0xE8C15A), (0x7C2440, 0xB5506B, 0xE2A79C))
CARD = 0xF1E7CD
BAND = (16, 113, 264, 17)                   # where the stripes lie on the face of the cassette, and its letter
LETTER = (17, 18, 24, 26)


def labels():
    """The face once in every colour, once with the other letter: only what differs is kept"""
    a, parts = np.zeros((64, 512, 3)), {}

    def keep(name, face, box, x, y):
        bx, by, w, h = box
        x, y = x + 1, y + 1
        a[y - 1:y + h + 1, x - 1:x + w + 1] = np.pad(face[by:by + h, bx:bx + w], ((1, 1), (1, 1), (0, 0)), 'edge')
        corners = [(bx, by + h), (bx + w, by + h), (bx + w, by), (bx, by)]
        at = [((px - 148) / paint.K, (94 - py) / paint.K, model.Z + .004) for px, py in corners]
        m = form.Mesh()
        m.face(at, [((px - bx + x) / 512, (py - by + y) / 64) for px, py in corners], gloss=.13)
        parts[name] = m
    old = paint.STRIPES
    for i, c in enumerate(STRIPES[1:]):
        paint.STRIPES = tuple(((v >> 16), (v >> 8) & 255, v & 255) for v in c)
        keep(f'BAND{i + 1}', paint.face(), BAND, 0, 21 * i)
    paint.STRIPES = old
    font = paint.ImageDraw.ImageDraw.text
    paint.ImageDraw.ImageDraw.text = lambda d, at, s, **k: font(d, at, {'A': 'B'}.get(s, s), **k)
    keep('LETTER_B', paint.face(), LETTER, 280, 0)
    paint.ImageDraw.ImageDraw.text = font
    return a / 255, parts


def plastic(c, d, w, h):
    """Clear plastic over what is painted already: its thick edge catches the light from above on the left"""
    c.rim(d, 2.2, .30, 0x20262C)
    c.rim(d + 2.2, .8, .35, 0xFFFFFF)
    c.rim(d, .8, .55, 0xFFFFFF)
    c.inner(d, 1.6, .5, 0x0C1216, -1, -1)
    # a window far away: two broad stripes across
    t = (c.x + c.y * .62) / (w + h * .62)
    m = step(.16, .18, t) * (1 - step(.30, .32, t)) + .6 * step(.335, .345, t) * (1 - step(.37, .38, t))
    c.light(0xFFFFFF, m * c.cover(d + 3), .13)


def case(colour):
    """The case of the cassette, shut, its card inside. The fold is at the left, there it is hinged."""
    w, h = 272, 176
    c = Canvas(w, h)
    d = c.box(0, 0, w, h, 4)
    c.paint(0x8FA0A2, d, .55)
    card = c.box(9, 6, w - 6, h - 6, 1)
    c.shadow(card, 2, .4, 0x0C1216, 1, 1)
    c.paint(CARD, card)
    c.paint(0x6B5C40, c.cover(card) * np.clip(noise(h * 4, w * 4, 12, 5), 0, 1), .05)
    for i, v in enumerate(STRIPES[colour]):
        c.paint(v, c.cover(np.maximum(card, c.box(0, 18 + 5 * i, w, 23 + 5 * i))))
    c.paint(0x3A2F20, np.exp(-np.abs(c.x - 24) / .8) * c.cover(card), .30)       # the fold
    c.paint(0x3A2F20, (1 - step(9, 24, c.x)) * c.cover(card), .12)
    for y in (13, h - 13):
        c.paint(0x20262C, c.ball(9, y, 4.6), .25)
        c.rim(c.ball(9, y, 4.6), .8, .6, 0xFFFFFF)
    plastic(c, d, w, h)
    return c.done()


def cd_case(colour):
    """The flat case of a CD, a paper in it, black behind the hinge"""
    w, h = 214, 190
    c = Canvas(w, h)
    d = c.box(0, 0, w, h, 3)
    c.paint(0x8FA0A2, d, .55)
    c.paint(0x26282C, c.box(2, 2, 24, h - 2, 1))
    for y in np.arange(8, h - 6, 5.):
        c.paint(0x3A3D42, c.box(6, y, 20, y + 2, .8))
    card = c.box(26, 4, w - 4, h - 4)
    c.paint(CARD, card)
    c.paint(0x6B5C40, c.cover(card) * np.clip(noise(h * 4, w * 4, 12, 6), 0, 1), .05)
    for i, v in enumerate(STRIPES[colour]):
        c.paint(v, c.cover(np.maximum(card, c.box(0, 18 + 5 * i, w, 23 + 5 * i))))
    plastic(c, d, w, h)
    return c.done()


def cd():
    """One for burning, seen from the side that is written on: matt white, two lines, the clear ring in the middle; and its shadow"""
    w, x0, y0 = 196, 100, 99
    c = Canvas(206, 208)
    x, y = c.x - x0, c.y - y0
    r = np.hypot(x, y)
    turn = np.arctan2(y, x)
    disc = np.maximum(r - w / 2 + 1, 12 - r)
    c.shadow(disc, 4, .55, 0x04181A, 2, 3)
    c.paint(0xC3CDD0, disc, .80)                                                  # clear plastic, with a rim that shines
    printed = np.maximum(r - w / 2 + 3.5, 32 - r)
    shine = .5 + .5 * np.cos(2 * (turn + 2.2))
    c.paint(c.ramp([(0, 0xDCDCD8), (1, 0xF7F6F1)], shine), printed)
    c.paint(0x7D8A90, np.maximum(r - 32, 27 - r), .55)
    # what lies under the print shows at its inner and outer edge in all colours
    for a, b in ((27.4, 28.6), (w / 2 - 3.4, w / 2 - 2.3)):
        hue = np.stack([.62 + .30 * np.cos(2 * turn + p) for p in (0, 2.1, 4.2)], -1).astype(np.float32)
        c.paint(hue, c.cover(np.maximum(a - r, r - b)), .8)
    c.rim(disc, .8, .7, 0xFFFFFF)
    c.paint(0x5D666C, np.exp(-np.abs(r - 18) / .7), .45)
    c.paint(0xFFFFFF, np.exp(-np.abs(r - 19.2) / .7), .5)
    for at in (-40, 60):
        half = np.sqrt((w / 2 - 16) ** 2 - at ** 2)
        c.paint(0xB9B6AC, c.box(x0 - half, y0 + at, x0 + half, y0 + at + 1), .8)
    return c.done()


def back(colour):
    """The back of a case in the pile: clear plastic, the paper's narrow side in it"""
    w, h = 292, 26
    c = Canvas(w, h)
    d = c.box(0, 0, w, h, 2.5)
    c.paint(c.fade(0xB4C2C4, 0x59686C, 0, h), d, .86)
    card = c.box(5, 3, w - 5, h - 3)
    c.shadow(card, 1.4, .5, 0x0C1216, 0, 1)
    c.paint(CARD, card)
    c.paint(0x6B5C40, c.cover(card) * np.clip(noise(h * 4, w * 4, 14, 9 + colour), 0, 1), .05)
    for i, v in enumerate(STRIPES[colour]):
        c.paint(v, c.cover(np.maximum(card, c.box(9 + 6 * i, 0, 15 + 6 * i, h))))
    c.rim(d, .8, .5, 0xFFFFFF)
    c.paint(0xFFFFFF, c.box(3, 1.2, w - 3, 2.2, .5), .55)
    c.paint(0x0C1216, c.box(3, h - 1.6, w - 3, h - .4, .5), .45)
    c.light(0xFFFFFF, step(2, 4, c.y) * (1 - step(8, 9, c.y)) * c.cover(d + 2), .22)
    return c.done()


print_, parts = labels()
cases = [case(i) for i in range(4)]
flat = [cd_case(i) for i in range(4)]
g = pack.Group('mix')
g.texture('LABELS', print_, 'rgb565', '', dither=False)
for n, m in parts.items():
    form.into(g, n, m)
g.sprite('CASE', cases[0], fmt='rgba8')
for i in range(1, 4):
    g.sprite(f'CASE_BAND{i}', cases[i][17:35], fmt='rgba8')
g.sprite('CD_CASE', flat[0], fmt='rgba8')
for i in range(1, 4):
    g.sprite(f'CD_BAND{i}', flat[i][17:35], fmt='rgba8')
g.sprite('CD', cd(), fmt='rgba8')
for i in range(4):
    g.sprite(f'BACK{i}', back(i), fmt='rgba8')
g.save()

if 'look' in sys.argv:
    under = np.zeros((420, 640, 3), np.float32) + np.array((.12, .42, .37), np.float32)
    for a, x, y in ((cases[1], 8, 8), (flat[1], 300, 8), (cd(), 400, 14), (back(0), 8, 200), (back(3), 8, 230)):
        over(under, a, x, y)
    under[270:334, 8:520] = print_
    out = ROOT / 'shots' / 'mix'
    out.mkdir(parents=True, exist_ok=True)
    image(under).resize((1280, 840), 0).save(out / 'things.png')
