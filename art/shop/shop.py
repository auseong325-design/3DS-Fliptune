# SPDX-License-Identifier: MIT
"""Draws the theme Record Shop and packs it:   python art/shop/shop.py [rays]

`clay.py` photographs small painted models, `stuff.py` says what they are made of. `player.py`: the play page above; `desk.py`: what lies
on the counter below; `boxes.py`: boxes and drawers; `prints.py`: everything that is only ink. Fewer rays are quicker and grainier; the
final images use 1500.
"""
import sys
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent / 'tools'))
import pack
import boxes, desk, player, prints

SCENE = dict(WALL='etc1', COUNTER='etc1', PLAYER='etc1a4', STAND='etc1a4', LIP='etc1a4', RECORD='etc1a4', MAT='etc1a4', GLINT='l8', PIN='rgba8', SLEEVE_SHADOW='a4', SLEEVE_LIGHT='l8', ARM='etc1a4', ARM_SHADOW='a4')
MASKS = ('FRAME', 'BATTERY', 'BOLT', 'PHONES', 'MOON', 'UP', 'BACK', 'DOT', 'DISC', 'PRINT', 'SHEEN')
RED = (206, 84, 62)
# Pages of paper and their colour, see `even`; the slip of the till is whiter than the others
PAPER = dict(G_PLAY=(1, 2), G_SLEEVE=(1, 2), G_BIN=(1, 2), G_FORM=(1, 2), G_LEAF=(1, 2), G_RECEIPT=(0, 1))
# Things of the play page and the keyboard get a texture of their own, so that lists, papers and settings find all of theirs in one
PLAY = ('BIG', 'BIG_DOWN', 'SIDE', 'SIDE_DOWN', 'IVORY', 'IVORY_DOWN', 'S_PLAY', 'S_PAUSE', 'S_NEXT', 'S_PREV', 'STAR', 'STAR_OFF', 'SLOT', 'KNOB', 'FLAG', 'LAMP', 'LAMP_ON', 'EMBOSS', 'CARET', 'FADER', 'FADER_ON')


def small(name):
    """Format of a small thing. rgba8 is not mixed, `dither` only keeps the two textures apart."""
    return dict(fmt='rgba8', dither=name in PLAY or name.startswith('KEY_'))


def layers(g, all_):
    for name, a in all_.items():
        f = SCENE[name]
        k = dict(scale=2) if name == 'ARM' else small(name) if name == 'PIN' else {}
        if f == 'l8':                                       # these have no opacity of their own: cut to what does something
            still = 0 if name == 'GLINT' else 1
            ys, xs = np.nonzero(np.abs(a - still) > .02)
            box = xs.min(), ys.min(), xs.max() + 1, ys.max() + 1
            g.sprite(name, a[box[1]:box[3], box[0]:box[2]], fmt=f, _more=dict(at=box[:2]))
        elif name == 'SLEEVE_SHADOW':                       # soft: half as many points do, the console draws it at double size
            a = np.pad(a, ((0, a.shape[0] % 2), (0, a.shape[1] % 2)))
            ys, xs = np.nonzero(a > .03)
            x, y = xs.min() // 2 * 2, ys.min() // 2 * 2
            a = a[y:ys.max() + 1 + (ys.max() + 1 - y) % 2, x:xs.max() + 1 + (xs.max() + 1 - x) % 2]
            a = a.reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2).mean((1, 3))
            g.sprite(name, np.where(a > .03, a, 0), fmt=f, _more=dict(at=(x, y)))
        elif f == 'a4':
            g.layer(name, np.concatenate([np.ones((*a.shape, 3)), np.where(a > .03, a, 0)[..., None]], 2), fmt=f)
        elif f == 'etc1':
            g.sprite(name, a, fmt=f)
        else:
            a = a.copy()
            a[..., 3][a[..., 3] < .03] = 0
            g.layer(name, a, **{'fmt': f, **k})


def even(a, red=1, blue=2):
    """Etc1 knows 32 steps of a colour. Paper whose red and blue lie whole steps from its green keeps one tone under light and shade,
    any other comes out in pink and green spots."""
    c, y = a[..., :3], a[..., :3] @ np.array([.3, .59, .11])
    want = np.array([red, 0, -blue]) / 31
    want = want - want @ np.array([.3, .59, .11])
    here = (y > np.percentile(y[a[..., 3] > .9] if a.shape[2] > 3 else y, 90) - .06)
    far = np.abs(c - y[..., None] - np.median((c - y[..., None])[here], 0)).max(2) * 255
    k = np.clip((12 - far) / 6, 0, 1) * np.clip((y - .6) / .15, 0, 1)
    return np.concatenate([np.clip(c + (y[..., None] + want - c) * k[..., None], 0, 1), a[..., 3:]], 2)


def inked(a, x0, y0, x1, y1, c, k=.85):
    """Prints a rectangle on a picture"""
    a[y0:y1, x0:x1, :3] = a[y0:y1, x0:x1, :3] * (1 - k) + np.array(c) / 255 * k


def pieces(g, all_):
    for name, a in all_.items():
        a, edge = a if isinstance(a, tuple) else (a, None)
        if name == 'STRIPE':                                # a printed frame, one point inside
            for box in ((4, 4, -6, 5), (4, -7, -6, -6), (4, 5, 5, -7), (-7, 5, -6, -7)):
                h, w = a.shape[:2]
                inked(a, *(v % n if v < 0 else v for v, n in zip(box, (w, h, w, h))), RED)
        if name in ('BOARD', 'INDEX'):                      # what stands behind it lies in its shade, its own edge catches the light
            x0, x1 = 4, a.shape[1] - 6
            a[1, x0:x1], a[2, x0:x1] = (.12, .06, .03, .22), (.12, .06, .03, .55)
            inked(a, x0, 3, x1, 4, (255, 246, 226), .55)
        if name == 'CARD':
            a = even(a)
        k = dict(fmt='etc1a4') if name in ('MINI', 'CARD') else small(name)
        if edge:
            g.nine(name, a, edge, repeat=name in ('FACE', 'CARD'), **k)
        else:
            g.sprite(name, a, **k)


def flat(g):
    for name, a in {**prints.signs(), **prints.small(), **prints.record()}.items():
        g.sprite(name, a, **(dict(fmt='a4') if name in MASKS else dict(fmt='etc1a4') if name == 'KRAFT' else small(name)))
    a = prints.wear()
    g.layer('SLEEVE_WEAR', np.pad(a, ((49, 0), (268, 0), (0, 0))), fmt='a4')
    for name, (a, edge) in prints.boxes().items():
        g.nine(name, a, edge, repeat=name == 'DASHES', **(dict(fmt='a4') if name in MASKS else small(name)))
    g.sprite('SCALE', prints.scale(), **small('SCALE'))


if __name__ == '__main__':
    rays = int(sys.argv[1]) if len(sys.argv) > 1 else 1500
    g = pack.Group('shop')
    layers(g, player.scene(rays))
    d = desk.Desk(rays)
    for name, a in d.grounds().items():
        if name in PAPER:
            a = even(a, *PAPER[name])
        g.sprite(name, a, fmt='etc1')
    pieces(g, d.pieces())
    b = boxes.boxes(rays)
    for name in ('ROOM', 'DRAWER'):
        g.sprite(name, b[name], fmt='etc1')
    g.sprite('DRAWER_FRONT', b['DRAWER_FRONT'], fmt='etc1a4')
    g.sprite('EMPTY', b['EMPTY'], fmt='etc1a4')
    g.sprite('EMPTY_SHADOW', b['EMPTY_SHADOW'], fmt='a8')
    g.sprite('STAMP_TOOL', b['STAMP_TOOL'], **small('STAMP_TOOL'))
    g.texture('BOX_WOOD', b['BOX_WOOD'], fmt='etc1', mips=True)
    g.mesh('BOX', *boxes.mesh())
    flat(g)
    g.save()
