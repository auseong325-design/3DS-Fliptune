# SPDX-License-Identifier: MIT
"""The hand for the scripts that Nanum Pen does not write: one quick round hand for each, brought to its height, weight and foot.
For tools/font.py; letters are as in fontsrc.py, their points 0..15.

Han and kana come from one font, so that a line of Japanese or Chinese is written by one person. No free hand is known for Georgian
and Armenian: there the thin strokes of Noto Sans are drawn with an unsteady pen."""
import unicodedata
from functools import cache
import cv2
import numpy as np
from PIL import Image, ImageDraw
import fontsrc, fontworld
from fontworld import ARABIC, ARMENIAN, GEORGIAN, HEBREW, chars

FINE = 8                                                    # drawn so many times larger first
CYRILLIC, GREEK = chars((0x400, 0x45F), (0x48A, 0x4FF)), chars((0x37E, 0x37E), (0x384, 0x3CE))
THAI = chars((0xE01, 0xE3A), (0xE3F, 0xE5B))
KANA = chars((0x3001, 0x3003), (0x3005, 0x3015), (0x301C, 0x301C), (0x3041, 0x3096), (0x3099, 0x30FF), (0x3105, 0x3129), (0xFF01, 0xFF0F), (0xFF1A, 0xFF20))
#         letters, size, weight of the font (0: it has only one), width, ink around it, how unsteady the hand is
HANDS = {'PlaypenSans': (CYRILLIC, 19, 400, .86, .16, 1), 'Mynerve-Regular': (GREEK, 19, 0, .95, .3, .3),
         'PlaypenSansThai': (THAI, 17, 400, .95, .12, .8), 'GveretLevin-Regular': (HEBREW, 21, 0, 1, 0, 0),
         'PlaypenSansArabic': (ARABIC, 18, 400, 1, .16, 0), 'NotoSansGeorgian': (GEORGIAN, 18, 500, .84, .55, 2),
         'NotoSansArmenian': (ARMENIAN, 17, 500, .86, .55, 2), 'Xiaolai-Regular': (KANA, 18, 0, 1, .1, 0)}


def shaken(a, seed, much, foot):
    """The picture as an unsteady hand draws it: a little askew, strokes that bend"""
    r = np.random.default_rng(seed)
    y, x = np.mgrid[:a.shape[0], :a.shape[1]].astype(np.float32)
    turn, tall = r.uniform(-.03, .03) * much, 1 + r.uniform(-.03, .03) * much
    middle = a.shape[1] / 2
    u, v = x + turn * (y - foot), foot + (y - foot) * tall - turn * (x - middle)
    for axis, along in ((u, y), (v, x)):
        axis += much * FINE * .3 * np.sin(along / FINE / r.uniform(2.2, 3.2) + r.uniform(0, 6.3))
    return cv2.remap(a, u.astype(np.float32), v.astype(np.float32), cv2.INTER_LINEAR)


def written(file, c, size, weight, width, ink, shake, step=None):
    """One letter; its advance is a whole number of points, for which it is made a little wider or narrower"""
    font = fontworld.face(file, size * FINE, weight)
    side, left, foot = 64 * FINE, 20 * FINE, 40 * FINE
    im = Image.new('L', (side, side))
    ImageDraw.Draw(im).text((left, foot), chr(c), font=font, fill=255, anchor='ls', stroke_width=ink * FINE)
    a = np.asarray(im)
    if shake:
        a = shaken(a, c, shake, foot)
    far = font.getlength(chr(c)) * width / FINE
    step = round(far) if step is None else step
    width *= step / far if far > 2 else 1
    a = np.pad(a, ((0, 0), (0, FINE * 8)))
    # `left` stays where it is, all else comes nearer
    move = np.float32([[width, 0, left * (1 - width)], [0, 1, 0]])
    a = cv2.warpAffine(a, move, (a.shape[1], side), flags=cv2.INTER_LINEAR)
    a = cv2.resize(a, (a.shape[1] // FINE, side // FINE), interpolation=cv2.INTER_AREA).astype(int)
    return fontsrc.cut((a * 15 + 127) // 255, -left // FINE, -foot // FINE, step)


def thai(out):
    """The marks of Thai at the heights at which crates/text/src/turn.rs asks for them, see fontworld.thai"""
    tall = 10
    put = lambda c, a, x, foot: out.__setitem__(c, (a, x, foot - a.shape[0], 0))
    for c, neck in {0xE31: 0xF710, **{0xE34 + i: 0xF701 + i for i in range(4)}, 0xE47: 0xF712, 0xE4D: 0xF711}.items():
        a, x, *_ = out[c]
        put(c, a, x, -tall - 1), put(neck, a, x - 3, -tall - 1)
    for i in range(5):
        a, x, *_ = out[0xE48 + i]
        put(0xF70A + i, a, x, -tall - 1), put(0xF705 + i, a, x - 3, -tall - 1)
        put(0xE48 + i, a, x, -tall - 5), put(0xF713 + i, a, x - 3, -tall - 5)
    for c in (0xE38, 0xE39, 0xE3A):
        a, x, y, _ = out[c]
        out[c] = a, x, max(y, 1), 0
    a, x, y, step = out[0xE33]                              # `ำ` in two parts: its ring, and `า`
    legs = out[0xE32]
    ring = fontsrc.cut(a[:-legs[0].shape[0]], x, y, 0)
    big = np.zeros((a.shape[0], a.shape[1] + 3), int)
    big[:, 3:] = a
    big[:-legs[0].shape[0]] = 0
    big[ring[2] - y:ring[2] - y + ring[0].shape[0], ring[1] - x:ring[1] - x + ring[0].shape[1]] = ring[0]
    out[0xF71B] = big, x - 3, y, step
    fontworld.feet(out)
    ring = fontworld.RING['title'] * 12
    out[0x25CC] = ring, 1, -ring.shape[0], ring.shape[1] + 2


def han():
    """The characters that are written by hand: the common ones of Japan, China and Taiwan. The others are Body's."""
    lists = fontsrc.han()
    return lists['JIS X 0208 1·2수준'] | lists['GB 2312 1급 3,755자'] | lists['GB 2312 2급 3,008자'] | lists['Big5 1수준']


@cache
def letters():
    out = {}
    for file, (codes, *how) in HANDS.items():
        has = fontworld.font_codes(file)
        for c in codes:
            alone = unicodedata.normalize('NFKC', chr(c))   # an Arabic letter that stands alone has no code of its own there
            like = c if c in has else ord(alone) if len(alone) == 1 and 'ISOLATED' in unicodedata.name(chr(c)) and ord(alone) in has else None
            if like is None or codes is ARABIC and unicodedata.category(chr(c)) == 'Mn':
                continue
            mark = unicodedata.category(chr(c)) == 'Mn'
            out[c] = written(file, like, *how, step=0 if mark else 17 if codes is KANA else None)
    thai(out)
    a = out[0x623][0]                                       # ۀ, which is on the keys of Persian: the small hamza of أ over ه
    sign = a[:a.shape[0] - out[0x627][0].shape[0]]
    for c, like in ((0x6C0, 0x647), (0xFBA4, 0xFEE9), (0xFBA5, 0xFEEA)):
        a, x, y, step = out[like]
        high = np.zeros((a.shape[0] + sign.shape[0] + 1, max(a.shape[1], sign.shape[1])), int)
        left = (high.shape[1] - sign.shape[1]) // 2
        high[-a.shape[0]:, :a.shape[1]], high[:sign.shape[0], left:left + sign.shape[1]] = a, sign
        out[c] = high, x, y - sign.shape[0] - 1, step
    has = fontworld.font_codes('Xiaolai-Regular')
    out |= {c: written('Xiaolai-Regular', c, 18, 0, 1, .1, 0, step=17) for c in han() if c in has}
    return out
