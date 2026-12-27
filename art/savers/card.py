# SPDX-License-Identifier: MIT
"""The song on an index card: the paper, corners that hold a photograph, the metal signal that rides on the upper edge,
the block of wood the card stands in, a paper sleeve for songs without a cover."""
from paint import *


def fibre(shape, seed):
    """Paper is not even: short fibres and small clouds. Repeats after its own size."""
    v = noise(shape, 7, seed) * .006 + noise(shape, 1.2, seed + 1) * .010
    g = np.random.default_rng(seed)
    h, w = shape[0] / K, shape[1] / K
    y, x = np.mgrid[0:shape[0], 0:shape[1]].astype(np.float32) / K
    for _ in range(int(w * h / 90)):
        a, cx, cy, n = g.uniform(0, np.pi), g.uniform(0, w), g.uniform(0, h), g.uniform(1.5, 5)
        dx, dy = (x - cx + w / 2) % w - w / 2, (y - cy + h / 2) % h - h / 2
        u, q = dx * np.cos(a) + dy * np.sin(a), -dx * np.sin(a) + dy * np.cos(a) + .03 * dx ** 2
        v += np.where((np.abs(u) < n) & (np.abs(q) < .28), g.choice([-.030, .022]), 0)
    return v.astype(np.float32)


def paper(w, h, r, seed, edge=1., repeat=9):
    """A piece of thick paper. White, takes a colour. Behind its rim of `repeat` points the fibres come again and again."""
    f = Field(w, h)
    tile = fibre(((h - 2 * repeat) * K, (w - 2 * repeat) * K), seed)
    tile = np.pad(tile, repeat * K, 'wrap')
    d = f.box(1, 1, w - 1, h - 1.6, r)
    l = Layer(f)
    l.put(hexa(0x5c5450), inside(d - .15) * np.clip((f.y - h + 4) / 2, 0, 1))      # thickness below
    e = f.box(1, 1, w - 1, h - 2.4, r)
    v = .955 + tile
    v += .045 * inside(np.abs(e + .7) - .5) * np.clip(2 - f.y / 3, 0, 1) * edge
    v -= .09 * inside(np.abs(e + .5) - .5) * np.clip((f.x - w + 4) / 3, 0, 1) * edge
    v -= .05 * np.clip((f.y - h + 7) / 7, 0, 1)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(e))
    return l


def corner():
    """Black paper folded over the corner of a photograph (upper left; the others are mirrored)."""
    w = 20
    f = Field(w, w)
    d = np.maximum(f.box(1, 1, w + 9, w + 9, 1.2), (f.x + f.y - 20.5) / np.sqrt(2))
    l = Layer(f)
    l.put((0, 0, 0), np.clip(gaussian_filter(inside(d), .9 * K), 0, 1) * .45)
    v = .20 + noise(f.x.shape, 2, 5) * .012
    l.put(np.repeat(v[..., None], 3, 2), inside(d))
    l.mul(1.9, inside(np.abs(d + .5) - .45) * inside(np.abs(f.x + f.y - 19.6) - 1.2))
    l.mul(1.5, inside(np.abs(f.y - 1.6) - .5) * inside(d))
    return l.done()


def signal():
    """A small painted steel clip, bent over the edge of the card. Takes a colour."""
    w, h = 15, 25
    f = Field(w, h)
    d = f.shape([(1.5, 2), (2.5, 1), (w - 2.5, 1), (w - 1.5, 2), (w - 1.5, 15), (w / 2, h - 2), (1.5, 15)])
    l = Layer(f)
    l.put((0, 0, 0), np.clip(np.roll(gaussian_filter(inside(d), .8 * K), (4, 5), (0, 1)), 0, 1) * .5)
    n = normals(d, 1.6)
    v = lit(n, .45, .6) * (1.02 - .012 * f.y)
    v += .75 * np.exp(-((f.y - 3.0) / .9) ** 2) * inside(d + 1.2)                  # the bend catches the lamp
    v -= .16 * np.exp(-((f.y - 5.4) / 1.0) ** 2)
    l.put(np.repeat(np.clip(v * .86, 0, 1)[..., None], 3, 2), inside(d))
    return l.done()


def block():
    """The block of wood with a slot. Takes the colour of the table's wood."""
    w, h = 190, 30
    f = Field(w, h)
    top, front = f.box(4, 1, w - 4, 10, 2), f.box(3, 4, w - 3, h - 2, 2.5)
    l = Layer(f)
    grain = noise(f.x.shape, 1.1, 9, (26, 1)) * .035 + noise(f.x.shape, 3.4, 10, (20, 1)) * .03
    l.put(np.repeat((.95 + grain)[..., None], 3, 2), inside(top))
    v = lit(normals(front, 2.2), .40, .62) * (.86 + grain) * (1.0 - .010 * (f.y - 4))
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), inside(front))
    l.mul(1.35, inside(np.abs(f.y - 5.0) - .5) * inside(front) * .8)               # rounded upper edge, worn
    return l.done()


def stamp():
    """The frame of a rubber stamp, unevenly inked."""
    w, h = 48, 30
    f = Field(w, h)
    d = f.box(1.5, 1.5, w - 1.5, h - 1.5, 3)
    m = np.maximum(inside(np.abs(d + .8) - .75), inside(np.abs(d + 3.6) - .3) * .8)
    m = m * np.clip(.86 + .16 * noise(f.x.shape, 3, 71) + .10 * noise(f.x.shape, .8, 72), 0, 1)
    return m.reshape(h, K, w, K).mean((1, 3))


def sleeve():
    """The plain paper sleeve of a single, with its hole. Takes a colour; the record in it stays black."""
    w = 128
    f = Field(w, w)
    l = Layer(f)
    v = .86 + fibre(f.x.shape, 31)
    v += .10 * np.exp(-((f.y - 1.2) / .8) ** 2) - .10 * np.exp(-((f.y - 126.8) / .9) ** 2)
    for x in (4.5, 123.5):                                   # folded seams at the sides
        v -= .13 * np.exp(-((f.x - x) / .5) ** 2)
        v += .05 * np.exp(-((f.x - x - 1.1) / .6) ** 2)
    ring = np.hypot(f.x - 64, f.y - 64)
    v += .022 * np.exp(-((ring - 57) / 1.6) ** 2) - .03 * np.exp(-((ring - 59.5) / 1.4) ** 2)      # the record pressed through
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), np.ones(v.shape))
    hole = ring - 27
    g = .10 + .018 * np.sin(ring * 5.2) + .05 * np.clip(np.cos(2 * (np.arctan2(f.y - 64, f.x - 64) + .8)), 0, 1) ** 6
    l.put(np.repeat(np.clip(g, 0, 1)[..., None], 3, 2), inside(hole))
    l.mul(1 - .75 * np.clip(gaussian_filter(inside(-f.disc(65.5, 66.5, 27)), 1.6 * K), 0, 1), inside(hole))
    lab = ring - 22.5
    l.put(np.repeat((.80 + .06 * np.clip(-(f.y - 64) / 22, -1, 1))[..., None], 3, 2), inside(lab))
    l.mul(.72, inside(np.abs(ring - 19) - .4) * .8)
    l.mul(.80, inside(np.abs(ring - 9) - .35) * .7)
    for y, a in ((51, 9), (54, 6), (74, 10), (77, 7)):       # printing too small to read
        l.mul(.55, inside(f.box(64 - a, y, 64 + a, y + 1.1)) * .8)
    l.put(hexa(0x141212), inside(ring - 2.6))
    l.mul(1.08, inside(np.abs(hole) - .5) * .8)
    return l.done()


def add(g):
    g.nine('CARD', paper(64, 64, 2.2, 41).done(), (9, 9, 9, 9), repeat=True, fmt='la8')
    g.sprite('CORNER', corner(), fmt='la8')
    g.nine('STAMP', stamp(), (7, 7, 7, 7), repeat=True, fmt='a4')
    g.sprite('SIGNAL', signal(), fmt='la8')
    g.sprite('BLOCK', block(), fmt='la8')
    g.sprite('SLEEVE', sleeve(), fmt='l8')
