# SPDX-License-Identifier: MIT
"""What lists, answers and sheets are made of: jewel cases, their paper, trays, drops of water."""
import numpy as np
from brush import Canvas, rgb, step, noise
from gel import SEA, BLUE, GREEN, WHITE, gel

LIME = dict(top=0xF0FCCB, mid=0xB4E66A, low=0xD3F48C, glow=0xFBFFDC, edge=0x5C9A1C)


def tab(on):
    """A tab 64 wide on the blue bar; the chosen one is white and grows out of what lies below"""
    c = Canvas(64, 30)
    d = c.box(2, 3, 62, 40, 6)
    m = step(30, 28.4, c.y)
    c.shadow(d, 3, .45, 0x053A56, 0, 0, ends=False)
    c.paint(c.ramp([(0, 0xFFFFFF), (.45, 0xF0FBFE), (.5, 0xDDF4FB), (1, 0xD6F4FC)], (c.y - 3) / 26), d)
    c.rim(d, 1.2, 1, 0xFFFFFF)
    c.paint(0x1F7FA4, np.exp(-np.square((d - .2) / .5)), .5)
    return c.cut(m if on else 0 * m).done()


def tab_line():
    """Between two tabs that are not chosen"""
    c = Canvas(4, 18)
    a = step(0, 5, c.y) * step(18, 13, c.y)
    c.paint(0x075072, np.exp(-np.square((c.x - 1.5) / .5)) * a, .75)
    c.paint(0x7FD6EE, np.exp(-np.square((c.x - 2.5) / .5)) * a, .6)
    return c.done()


SPINE_L, SPINE_R, HEAD = 18, 22, 25                                 # widths of the folded edges, height of the band on top


def inlay():
    """The back of a jewel case: clear plastic round a sheet of paper, folded up at both ends into the spines.
    For `Nine` with corners (SPINE_L + 10, HEAD + 5, SPINE_R + 10, 10)."""
    w, h = SPINE_L + SPINE_R + 28, 60
    c = Canvas(w, h)
    out = c.box(1, 1, w - 1, h - 3, 3)
    c.shadow(out, 4, .42, SEA, 0, 1.6)
    c.cut(1 - c.cover(out))
    c.paint(c.fade(0xE9F9FD, 0xA9D8E8, 1, h - 3), out, .93)                             # plastic
    x0, x1, y0, y1 = 3 + SPINE_L, w - 3 - SPINE_R, 3, h - 6
    paper = c.box(x0, y0, x1, y1)
    c.paint(c.fade(0xFFFFFF, 0xF3FAFC, y0, y1), paper)
    # spines: printed blue, bent away from the light at the outside
    for a, b, s in ((3, x0 - 1, 1), (x1 + 1, w - 3, -1)):
        d = c.box(a, y0, b, y1)
        t = (c.x - a) / (b - a) if s > 0 else (b - c.x) / (b - a)
        c.paint(c.ramp([(0, 0x0E6E96), (.12, 0x1787B2), (.45, 0x2FA9CF), (.85, 0x2199C2), (1, 0x137EA8)], t), d)
        c.paint(0xFFFFFF, c.cover(d) * step(24, 3, c.y), .16)
        fold = x0 - .6 if s > 0 else x1 + .6
        c.paint(0x0A4E6E, np.exp(-np.square((c.x - fold) / .55)) * c.cover(np.maximum(y0 - c.y, c.y - y1)), .55)
        c.paint(0x1C7FA6, step(4.5, 0, np.abs(c.x - fold - s * 2)) * c.cover(paper), .14)
    # the plastic on top of the paper: an edge that catches the light, the hinge at the left, a foot
    c.rim(out, 1.1, .95, 0xFFFFFF)
    c.paint(0x4C9DBB, np.exp(-np.square((out + 1.7) / .45)), .60)
    c.paint(0x2B7E9F, np.exp(-np.square((out - .15) / .45)), .60)
    c.paint(0xFFFFFF, c.box(3.2, 3, w - 3.2, 4.1), .75)
    c.paint(0xFFFFFF, c.box(3.2, h - 7.2, w - 3.2, h - 6.2), .55)
    return c.done()


def band(w):
    """Printed across the top of the paper: shallow water that ends in a wave"""
    c = Canvas(w, HEAD)
    foot = HEAD - 4.0 + 1.7 * np.sin(c.x * .034 + .4) + .8 * np.sin(c.x * .083)
    d = c.y - foot
    c.paint(0xFFFFFF, np.ones_like(c.x))
    c.paint(c.ramp([(0, 0xBDEBF7), (.6, 0xCFF2FA), (1, 0xDFF8FC)], c.y / HEAD), d)
    second = np.maximum(d, -(c.y - foot + 4.2 + 1.6 * np.sin(c.x * .05 + 2)))
    c.paint(0xA5E2F3, second, .75)
    c.paint(0x46B4D6, np.exp(-np.square((d + .5) / .5)), .85)
    r = np.random.default_rng(6)
    for _ in range(16):
        x, y, s = r.uniform(w * .55, w), r.uniform(2, 16), r.uniform(.8, 2.6)
        b = c.ball(x, y, s)
        c.paint(0xFFFFFF, np.exp(-np.square((b + .3) / .35)), .55)
    return c.done()


def code():
    """What is printed in the corner of every such paper: lines for the till, and their number in dots. Numbers that begin
    with 2 belong to no product."""
    rows = ('111101101101111', '010110010010111', '111001111100111', '111001111001111', '101101111001001',
            '111100111001111', '111100111101111', '111001001001001', '111101111101111', '111101111001111')
    w, h = 58, 26
    c = Canvas(w, h, 4)
    ink = np.zeros((h, w), np.float32)
    r = np.random.default_rng(41)
    x = 6
    while x < w - 5:
        wide = int(r.choice([1, 1, 1, 2, 2, 3]))
        ink[1:19, x:min(x + wide, w - 5)] = 1
        x += wide + int(r.choice([1, 1, 2, 2, 3]))
    for at, d in zip([0, *(7 + 4 * i for i in range(6)), *(33 + 4 * i for i in range(6))], '2012072001059'):
        for i, on in enumerate(rows[int(d)]):
            if on == '1':
                ink[20 + i // 3, at + i % 3] = 1
    m = np.repeat(np.repeat(ink, 4, 0), 4, 1)
    c.paint(0x2B7E9F, m, .62)
    return c.done()


def drop(h=24):
    """A flat drop of water lying on the paper, one row high. It is dark where the light comes from and bright where the light
    leaves it. For `Nine` with corners (18, 10, 18, 12)."""
    w = 44
    c = Canvas(w, h, 6)
    y0, y1 = .5, h - 2.
    # not a pill: the ends bulge a little to one side, as water does
    lean = (c.y - (y0 + y1) / 2) / h
    keep = c.x
    c.x = c.x + np.where(c.x < w / 2, .9 * lean, 1.2 * lean)
    d = c.box(3, y0, w - 3, y1, (10.6, 9.4, 8.6, 10.6))
    c.x = keep
    m = c.cover(d)
    c.shadow(d, 3, .50, 0x0B5F88, .5, 1.4)
    c.cut(1 - m * .9)
    t = (c.y - y0) / (y1 - y0)
    c.paint(c.ramp([(0, 0x5CC4E4), (.24, 0x9ADFF1), (.62, 0xD5F4FB), (1, 0xF6FFFF)], t), m, .96)
    c.inner(d, 3, .60, 0x1C8FBA, .5, 1.4)
    c.paint(0xFFFFFF, m * np.exp(-np.square((d + 2.3) / 1.1)) * step(.55, .95, t), .95)
    c.paint(0x0E7CA8, np.exp(-np.square((d + .1) / .45)) * step(1.15, .1, t), .85)
    c.paint(0x4FB2D0, np.exp(-np.square((d + .1) / .45)) * step(.5, 1, t), .75)
    # the window: a streak along the top, broken near the left end
    s = np.exp(-np.square((c.y - y0 - 2.9 - 5.0 * np.square(np.clip((13 - c.x) / 10, 0, 1)) - 4.0 * np.square(np.clip((c.x - w + 12) / 10, 0, 1))) / .95))
    c.paint(0xFFFFFF, s * m * step(5, 8, c.x) * step(w - 5, w - 9, c.x) * (1 - .9 * np.exp(-np.square((c.x - 11.5) / 1.1))), .95)
    return c.done()


def wash():
    """Thin water on paper: under a finger, behind the line that is sung. For `Nine` with corners (12, 8, 12, 8)"""
    c = Canvas(32, 20)
    d = c.box(3, 2.5, 29, 17.5, 6)
    d = d + .7 * np.sin(c.x * .55 + 1) * np.sin(c.y * .4)
    c.paint(0x86DBF1, step(2.8, -3.0, d), .52)
    c.paint(0x4FC0E2, np.exp(-np.square((d + .6) / 1.2)), .22)                           # colour gathers at the edge
    return c.done()


def spot(s=64):
    """Shadow of something that is not near: a soft round spot"""
    c = Canvas(s, s, 2)
    q = np.hypot(c.x - s / 2, c.y - s / 2) / (s / 2)
    c.paint(0x06385C, step(1, .1, q))
    return c.done()


def slit(size=20):
    """A case seen from its spine: clear edges, a hinge at each end, the paper between. Two parts: what is tinted, what is not.
    For `Nine` with corners (12, 6, 12, 8); the middle of the second is empty."""
    w, h = 40, 26
    out = []
    p = Canvas(w, h)
    d = p.box(8, 4, w - 8, h - 5, .6)
    t = (p.y - 4) / (h - 9)
    # the light in the lid is in the paper: its tint may be as bright as it is there
    p.paint(p.ramp([(0, (.94, .95, .96)), (.08, (1, 1, 1)), (.40, (1, 1, 1)), (.46, (.945, .95, .955)), (.8, (.92, .93, .94)), (1, (.80, .83, .86))], t), d)
    out.append(p.done())
    c = Canvas(w, h)
    d = c.box(1, 1, w - 1, h - 2, 2)
    c.shadow(d, 3, .55, SEA, 0, 1.6)
    c.cut(1 - c.cover(d))
    inside = c.box(8, 4, w - 8, h - 5, .6)
    c.paint(c.ramp([(0, 0xF4FCFE), (.14, 0xBFE4F0), (.5, 0xD7F1F8), (.86, 0x9CCFE0), (1, 0x6FB0C8)], (c.y - 1) / (h - 3)), c.cover(d) * (1 - c.cover(inside)), .96)
    c.paint(0x3888A6, np.exp(-np.square((inside - .3) / .45)), .50)
    # ridges where a finger opens it
    for x in (3.4, 5.4, w - 5.4, w - 3.4):
        c.paint(0x5EA6BF, c.box(x - .5, 6, x + .5, h - 7), .75)
        c.paint(0xFFFFFF, c.box(x + .5, 6, x + 1.2, h - 7), .75)
    c.paint(0xFFFFFF, c.box(2, 1.4, w - 2, 2.6), .95)
    c.paint(0xFFFFFF, c.box(8, h - 5.3, w - 8, h - 4.4), .60)
    c.paint(0x26718F, np.exp(-np.square((d - .1) / .45)), .75)
    out.append(c.done())
    return out


def lid(w=60, h=60):
    """The front of a case from inside, with the booklet under its clips: the settings, song details, words.
    For `Nine` with corners (14, 12, 14, 14)."""
    c = Canvas(w, h)
    out = c.box(1, 1, w - 1, h - 3, 3)
    c.shadow(out, 4, .42, SEA, 0, 1.6)
    c.cut(1 - c.cover(out))
    c.paint(c.fade(0xE9F9FD, 0xA4D5E6, 1, h - 3), out, .93)
    paper = c.box(5, 5, w - 5, h - 7, .8)
    c.shadow(paper, 1.6, .35, SEA, 0, .8)
    c.paint(c.fade(0xFFFFFF, 0xF1F9FC, 5, h - 7), paper)
    c.paint(0x9FD3E4, np.exp(-np.square((c.x - w + 6.9) / .4)) * c.cover(paper), .55)     # the other pages
    c.paint(0x9FD3E4, np.exp(-np.square((c.y - h + 8.8) / .4)) * c.cover(paper), .55)
    c.rim(out, 1.1, .95, 0xFFFFFF)
    c.paint(0x4C9DBB, np.exp(-np.square((out + 1.8) / .45)), .55)
    c.paint(0x2B7E9F, np.exp(-np.square((out - .15) / .45)), .60)
    return c.done()


def clip():
    """Half-moon that holds the booklet, 26 x 6, for the upper edge"""
    c = Canvas(30, 9, 6)
    d = np.maximum(c.ball(15, -6.2, 14, 12.5), 1.2 - c.y)
    c.shadow(d, 2, .45, SEA, 0, 1)
    c.paint(c.fade(0xF7FDFE, 0xBFE5F0, 1, 7), d, .92)
    c.paint(0xFFFFFF, np.exp(-np.square((d + 1.5) / .6)), .95)
    c.paint(0x3C90AF, np.exp(-np.square((d + .1) / .45)), .75)
    return c.done()


TOP = 27                                                            # height of the plate above the bed of the tray


def tray():
    """The magazine of a disc changer: grey plastic, at the left a hollow to pull it out by, then the groove in which the discs
    stand. For `Nine` with corners (50, TOP + 8, 14, 14)."""
    w, h = 82, 84
    c = Canvas(w, h)
    out = c.box(1, 1, w - 1, h - 3, 5)
    c.shadow(out, 4, .45, SEA, 0, 1.6)
    c.paint(c.ramp([(0, 0xF8FBFC), (TOP / h, 0xDCE8ED), (1, 0xC6D6DE)], (c.y - 1) / (h - 4)), out)
    c.rim(out, 1.2, 1, 0xFFFFFF)
    c.paint(0x5F8597, np.exp(-np.square((out - .1) / .5)), .65)
    grip = c.box(5.5, TOP + 3, 12.5, h - 11, 3.5)
    c.paint(c.ramp([(0, 0x8FAAB7), (.5, 0xB9CBD4), (1, 0xDDE7EC)], (c.x - 5.5) / 7), grip)
    c.inner(grip, 1.8, .55, 0x3E6274, .6, .8)
    c.paint(0xFFFFFF, np.exp(-np.square((grip - .5) / .5)) * step(8, 12, c.x), .9)
    bed = c.box(17, TOP, w - 5, h - 6, 3)
    c.paint(c.fade(0xF1F6F9, 0xFBFDFE, TOP, h - 6), bed)
    c.inner(bed, 2.4, .5, 0x4F7486, .2, 1.1)
    c.paint(0xFFFFFF, np.exp(-np.square((bed - .5) / .5)) * step(h * .5, h, c.y), .9)
    groove = np.maximum(c.box(17, TOP, 45, h - 6, 3), bed)
    c.paint(c.ramp([(0, 0x7F9FAF), (.14, 0xB4C9D3), (.5, 0xD3E0E6), (.86, 0xE4EDF1), (1, 0xF4F8FA)], (c.x - 17) / 28), groove)
    c.inner(groove, 2.0, .5, 0x3E6274, .3, 1)
    c.paint(0xFFFFFF, np.exp(-np.square((c.x - 45.4) / .5)) * c.cover(bed + 1), .95)
    return c.done()


def small_disc(size=22):
    """A disc as it lies in the tray"""
    c = Canvas(size + 4, size + 4, 8)
    m = size / 2 + 2
    d = c.ball(m, m - .5, size / 2)
    q, a = np.hypot(c.x - m, c.y - m + .5) / (size / 2), np.arctan2(c.y - m + .5, c.x - m)
    c.shadow(d, 2.2, .55, SEA, .4, 1.4)
    sheen = .5 + .5 * np.cos(2 * (a - np.radians(-118)))
    c.paint(rgb(0xA9B4C2) * (1 - sheen[..., None]) + rgb(0xF6F9FC) * sheen[..., None], d)
    hue = [(0, 0xB49CF4), (.25, 0x7CC4F6), (.5, 0x7DECA8), (.72, 0xF2F080), (1, 0xF9A0B4)]
    for at in (-38, 142):
        t = np.angle(np.exp(1j * (a - np.radians(at)))) / .62
        c.paint(c.ramp(hue, t * .5 + .5), c.cover(d) * np.exp(-np.abs(t) ** 2.4 * 1.6) * step(.36, .55, q), .85)
    c.paint(0xEAF6FA, c.cover((q - .38) * size / 2), .92)
    c.paint(0x6B8EA0, np.exp(-np.square((q - .38) * size / 2 / .45)), .7)
    c.paint(0x55798B, c.cover((q - .15) * size / 2), .95)
    c.rim(d, .7, .9, 0xFFFFFF)
    c.paint(0x4F6E80, np.exp(-np.square((d - .1) / .4)), .65)
    return c.done()


def empty(w=132, h=122):
    """A case without its disc: the round bed and in its middle the rosette that would hold it"""
    c = Canvas(w, h)
    out = c.box(3, 2, w - 3, h - 5, 4)
    c.shadow(out, 5, .42, SEA, 0, 2)
    c.paint(c.fade(0xF1FBFD, 0xB9DFEB, 2, h - 5), out, .95)
    c.rim(out, 1.3, 1, 0xFFFFFF)
    c.paint(0x4C9DBB, np.exp(-np.square((out + 2) / .5)), .5)
    c.paint(0x2B7E9F, np.exp(-np.square((out - .15) / .5)), .65)
    for y in np.arange(9, h - 11, 2.6):                                                  # the ribbed strip at the hinge
        c.paint(0x5FA9C2, c.box(7, y, 12.5, y + 1), .55)
        c.paint(0xFFFFFF, c.box(7, y + 1, 12.5, y + 1.7), .8)
    c.paint(0x4C9DBB, np.exp(-np.square((c.x - 15) / .5)) * c.cover(out + 2.4), .5)
    mx, my, r = (15 + w - 3) / 2 + .5, (h - 3) / 2, 49.5
    q, a = np.hypot(c.x - mx, c.y - my), np.arctan2(c.y - my, c.x - mx)
    lit = .5 + .5 * np.cos(a - np.radians(-120))
    bed = q - r
    c.paint(c.fade(0xCBE9F2, 0xE6F7FB, my - r, my + r), c.cover(bed) * c.cover(out + 3.2))
    c.inner(bed, 5, .50, 0x2C87A8, .6, 1.8)
    c.paint(0xFFFFFF, np.exp(-np.square((bed - .4) / .7)) * step(.5, 0, lit) * c.cover(out + 3), .95)
    for s in (r - 9, r - 27):
        c.paint(0x4FA3BF, np.exp(-np.square((q - s) / .5)), .42)
        c.paint(0xFFFFFF, np.exp(-np.square((q - s - 1) / .5)), .75)
    for t in (-90, 0, 90, 180):                                                          # places for the fingers
        x, y = mx + np.cos(np.radians(t + 45)) * (r + 1), my + np.sin(np.radians(t + 45)) * (r + 1)
        n = np.maximum(c.ball(x, y, 10.5), out + 3.4)
        c.paint(c.fade(0xBFE2ED, 0xDDF3F9, y - 10, y + 10), n)
        c.inner(n, 3, .5, 0x2C87A8, .3, 1.1)
    hubs = q - 14.5
    c.shadow(hubs, 4, .55, SEA, .4, 2)
    c.paint(c.fade(0xFFFFFF, 0xBCDDE8, my - 14, my + 14), hubs)
    c.rim(hubs, 1.2, .95, 0xFFFFFF)
    c.paint(0x3F8FAE, np.exp(-np.square((hubs - .1) / .5)), .7)
    teeth = np.abs(((a / (2 * np.pi) * 10) % 1) - .5) * 2 * np.pi * q / 10
    leaf = np.maximum(np.maximum(q - 11.2, 4.6 - q), 1.0 - (np.pi * q / 10 - teeth))
    c.shadow(leaf, 1.4, .5, SEA, 0, .8)
    c.paint(c.ramp([(0, 0x8CC6DA), (.6, 0xE9F8FC), (1, 0xFFFFFF)], lit), leaf)
    c.paint(0x2F7F9E, np.exp(-np.square((leaf - .1) / .4)), .55)
    c.paint(c.fade(0x2F7F9E, 0x6FB6CE, my - 4, my + 4), q - 4.0)
    c.inner(q - 4.0, 1.6, .6, 0x0B4A66, 0, .8)
    c.paint(0xFFFFFF, np.exp(-np.square((q - 4.6) / .5)) * step(.6, 0, lit), .9)
    return c.done()
