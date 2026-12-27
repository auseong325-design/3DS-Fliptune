# SPDX-License-Identifier: GPL-3.0-only
"""Sticky notes: one leaf as it is written on, its shadow, and the pads it comes from. All in white; the page gives them their
colour. Makes assets/sticky.ftg and crates/table/src/art/sticky.rs.
    python art/sticky/make.py [look]        look: shots/sticky/things.png"""
import sys
from pathlib import Path
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / d) for d in ('tools', 'tools/art')]
import pack
from brush import noise

FINE = 4


def small(a):
    h, w = a.shape[0] // FINE, a.shape[1] // FINE
    return a.reshape(h, FINE, w, FINE, *a.shape[2:]).mean((1, 3))


def grid(w, h):
    y, x = np.mgrid[:h * FINE, :w * FINE].astype(np.float32)
    return (x + .5) / FINE, (y + .5) / FINE


def step(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def picture(light, cover):
    """Grey and opacity as one picture; the grey goes on under the clear rim"""
    a = small(cover)
    grey = small(light * cover) / np.maximum(a, 1e-3)
    grey = np.where(a > .01, grey, 1)
    return np.dstack([np.clip(grey, 0, 1)] * 3 + [a]).astype(np.float32)


def leaf(w=192, h=144, rim=4):
    """Flat under its glue; below that it stands off a little, the free corner most"""
    x, y = grid(w + 2 * rim, h + 2 * rim)
    x, y = x - rim, y - rim
    u, v = x / w, y / h
    # the free edge: the corners come forward, so it is seen a little shorter between them
    low = h - .9 * np.sin(np.pi * np.clip(u, 0, 1)) ** 2
    cover = ((x > 0) & (x < w) & (y > 0) & (y < low)).astype(np.float32)
    light = np.full_like(x, .985)
    light += .014 * noise(*x.shape, FINE * 26, 3) + .010 * noise(*x.shape, FINE * 7, 4)
    # where the glue ends the leaf bends
    light -= .030 * np.exp(-((y - 19) / 5) ** 2) - .012 * np.exp(-((y - 10) / 7) ** 2)
    # it bows away from the lamp and comes back towards it at the lip, more so at the right
    bow = step(.45, .90, v) * (.45 + .55 * u)
    lip = step(.88, 1.0, v) * (.35 + .65 * u)
    light -= .085 * bow
    light += .115 * lip
    light = np.minimum(light, 1.0)
    # cut edges
    edge = lambda d, much: much * np.clip(1.2 - d, 0, 1)
    light += edge(y, .03) + edge(x, .03)
    light -= edge(w - x, .11) + edge(low - y, .13)
    return picture(light, cover)


def shade(w=192, h=144, half=2, rim=16):
    """What it keeps from the mat, half as fine: close under the glue, wide and soft under the free corners"""
    W, H = (w + 2 * rim) // half, (h + 2 * rim) // half
    y, x = np.mgrid[:H, :W].astype(np.float32)
    x, y = (x + .5) * half - rim, (y + .5) * half - rim
    v = np.clip(y / h, 0, 1)
    u = np.clip(x / w, 0, 1)
    lift = 1.6 + 6.5 * step(.35, 1, v) * (.55 + .45 * np.abs(2 * u - 1) ** 1.5 + .25 * u)
    x, y = x - .55 * lift, y - .9 * lift
    soft = 1.2 + 1.05 * lift
    d = np.minimum(np.minimum(x, w - x), np.minimum(y, h - y))
    a = step(-soft, soft, d) * (.62 - .016 * lift)
    return np.dstack([np.ones_like(a)] * 3 + [a]).astype(np.float32)


def pad(open_, w=46, h=33):
    """Seen from above and a little from the front: the top leaf, and the cut edges of the others below it"""
    x, y = grid(w + 4, h + 4)
    x, y = x - 2, y - 2
    top = 23.5
    # the back is a little further away
    slant = 2.2 * (1 - np.clip(y / top, 0, 1))
    left, right = slant, w - slant
    up = (y > 0) & (y < top) & (x > left) & (x < right)
    front = (y >= top) & (y < h) & (x > .3) & (x < w - .3)
    light = np.where(up, .985 + .012 * noise(*x.shape, FINE * 9, 5), 0)
    light -= np.where(up, .05 * np.exp(-((y - 5) / 2) ** 2), 0)
    leaves = .80 + .075 * np.sin(y * 2 * np.pi / 1.6 + .7 * noise(*x.shape, FINE * 22, 8)) - .012 * (y - top)
    light = np.where(front, leaves, light)
    light += np.where(up, .05 * np.clip(1.0 - (x - left), 0, 1) + .05 * np.clip(1.0 - y, 0, 1), 0)
    light -= np.where(up, .10 * np.clip(1.0 - (right - x), 0, 1), 0)
    if open_:
        # the first leaf comes up at its front corner
        far = (x - 20) * .75 + (y - 8)
        curl = up | ((y >= top) & (y < top + 1.5) & (x > 14) & (x < w - .3))
        t = np.clip((far - 14) / 16, 0, 1)
        light = np.where(curl, light - .13 * np.sin(np.pi * t) + .05 * step(.75, 1, t), light)
        under = (y >= top + 1.0) & (y < top + 4.5) & (x > 12) & (x < w - .3)
        light = np.where(under, light - .34 * step(10, 40, x) * (1 - (y - top - 1) / 3.5), light)
    else:
        light = np.where(front & (y < top + 1), light - .10, light)
    return picture(light, (up | front).astype(np.float32))


g = pack.Group('sticky')
things = dict(LEAF=leaf(), PAD=pad(False), PAD_OPEN=pad(True))
g.sprite('LEAF', things['LEAF'], fmt='la8')
g.sprite('PAD', things['PAD'], fmt='la8')
g.sprite('PAD_OPEN', things['PAD_OPEN'], fmt='la8')
g.sprite('SHADE', shade(), fmt='a8')
g.save()
if 'look' in sys.argv:
    from PIL import Image
    under = np.ones((190, 420, 3), np.float32) * np.array([24, 92, 78]) / 255
    c = lambda v: np.array([v >> 16 & 255, v >> 8 & 255, v & 255]) / 255

    def lay(a, x, y, tint, size=1):
        a = np.repeat(np.repeat(a, size, 0), size, 1)
        h, w = a.shape[:2]
        part = under[y:y + h, x:x + w]
        part[:] = part * (1 - a[..., 3:]) + a[..., :3] * c(tint) * a[..., 3:]
    lay(shade()[8:, 8:], 8, 8, 0x04181A, 2)
    lay(things['LEAF'], 4 + 4, 4 + 4, 0xFFE680)
    for i, t in enumerate((0xFFE680, 0xF9BCC8, 0xAEDCF0, 0xC4E5A6, 0xFFCB94)):
        lay(things['PAD_OPEN' if i == 1 else 'PAD'], 250, 4 + i * 36, t)
    out = ROOT / 'shots' / 'sticky'
    out.mkdir(parents=True, exist_ok=True)
    im = Image.fromarray((under * 255).clip(0, 255).astype(np.uint8))
    im.resize((im.width * 3, im.height * 3), Image.NEAREST).save(out / 'things.png')
