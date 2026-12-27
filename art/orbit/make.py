# SPDX-License-Identifier: MIT
"""Build Orbit Black, a supersampled drawing at four samples on each axis."""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT/'tools'), str(ROOT/'tools/art')]
import pack
import sky
from parts import crate_mesh, spot
from signs import Big, starter, star, tint
from glass import Plate, dial, side, lower, key, tab


def marks():
    s = starter()
    skip = Big(32, 26).poly([(2, 5), (13, 13), (2, 21)]).poly([(14, 5), (25, 13), (14, 21)]).box(27, 5, 29, 21).done()
    s.update(BIN=Big(16,16).box(2,3,14,4.5).box(6,1,10,3).box(3,6,13,15)
             .box(5,7,6.5,13,0).box(9,7,10.5,13,0).done(),
             LENS=Big(15,15).oval(1,1,11,11).oval(3,3,9,9,0).line([(9,9),(14,14)],2.2).done(),
             S_NEXT=skip, S_PREV=skip[:, ::-1],
             S_PLAY=Big(32, 36).poly([(5, 2), (29, 18), (5, 34)]).done(),
             S_PAUSE=Big(32, 36).box(6, 4, 12, 32).box(20, 4, 26, 32).done(),
             STAR=star(7.6, 3.9, 17), STAR_OFF=np.clip(star(7.6, 3.9, 17)-star(5.3, 2.5, 17), 0, 1),
             STAR_ROW=star(5.1, 2.6, 11),
             DOT=Big(12, 13).line([(4, 10), (4, 3), (10, 1), (10, 8)], 1.4).line([(4, 5), (10, 3)], 1.4)
                .oval(0, 8, 5, 12).oval(6, 6, 11, 10).done(),
             PLAYS=Big(11, 12).box(1, 4, 3, 11).box(5, 1, 7, 11).box(9, 5, 11, 11).done(),
             ORBIT=Big(10, 10).oval(.5, .5, 9.5, 9.5).oval(2, 2, 8, 8, 0).done())
    return s


def draw():
    g = pack.Group('orbit')
    for page in ['PLAY', 'LIST', 'KEYS']:
        g.sprite('G_'+page, lower(page), fmt='etc1')
    for name in ['KEY', 'KEY_DOWN', 'PLATE', 'DARK', 'SLOT']:
        g.nine(name, *key(22, 14, name), fmt='rgba8')
    for pushed in [False, True]:
        z = '_DOWN' if pushed else ''
        g.sprite('BIG'+z, dial(46, pushed), fmt='rgba8')
        g.sprite('SIDE'+z, side(pushed), fmt='rgba8')
        g.sprite('ROUND'+z, dial(13, pushed), fmt='rgba8')
    for name in ['TAB', 'TAB_ON', 'TAB_DOWN']:
        g.sprite(name, tab(name == 'TAB_ON', name == 'TAB_DOWN'), fmt='rgba8')
    knob = Plate(14, 14)
    for r, c in [(6.8, '#08050a'), (5.9, '#e3aaa1'), (5, '#9f0b21'), (4.3, '#ff3457')]:
        knob.oval(7, 7, r, r, c)
    knob.oval(5.5, 5, 2, 1.3, '#ffe8d0')
    g.sprite('KNOB', knob.finish(), fmt='rgba8')
    fader = Plate(20, 20)
    fader.paste(dial(8, False).resize(fader.im.size), 0, 0)
    fader.box(4, 9, 12, 2, '#ffb399')
    fader.box(5, 10, 10, 1, '#ff3958')
    g.sprite('FADER', fader.finish(), fmt='rgba8')
    line = np.ones((4, 4, 4))
    line[:, (0, 3), 3] = 0
    g.sprite('WIRE', line, fmt='rgba8')
    for name, mask in marks().items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (15, 8, 14)), fmt='rgba8')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')
    sky.add(g)
    g.mesh('BOX', *crate_mesh(gloss=.16))
    g.save()


if __name__ == '__main__':
    draw()
