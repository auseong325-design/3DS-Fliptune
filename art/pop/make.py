# SPDX-License-Identifier: MIT
"""Pack Dot Pop. Geometry sampled at 4x, with a single light at top left."""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import starter, tint, Big, star
from rubber import tooling
from headphones import wall, ear, mat, waiting, badge, peel, crate


def draw():
    g = pack.Group('pop')
    tooling(g)
    g.sprite('WALL', wall(), fmt='etc1')
    g.sprite('ROOM', mat().finish(2), fmt='etc1')
    g.sprite('EMPTY', waiting(), fmt='etc1a4')
    for name, image in [('PEEL', peel()), ('LEFT', ear(False)), ('RIGHT', ear(True))]:
        g.sprite(name, image, fmt='rgba8', page='set')
    g.texture('BOX_SIDE', crate(), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh(gloss=.13))
    signs = starter()
    forward = Big(34, 28).poly([(2, 4), (14, 14), (2, 24)]).poly([(14, 4), (26, 14), (14, 24)]).box(27, 4, 32, 24).done()
    signs.update(S_PLAY=Big(36, 38).poly([(4, 3), (31, 19), (4, 35)]).done(),
                 S_PAUSE=Big(34, 36).box(6, 4, 14, 32).box(20, 4, 28, 32).done(),
                 S_NEXT=forward, S_PREV=forward[:, ::-1], STAR=star(8, 4.25, 18),
                 STAR_OFF=np.clip(star(8, 4.25, 18) - star(5.25, 2.65, 18), 0, 1))
    for name, mask in signs.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (14, 34, 49)), fmt='rgba8')
    g.sprite('SLEEVE', badge(), fmt='rgb565')
    g.sprite('BLANK', np.ones((4, 4, 4)), fmt='rgba8')
    g.save()


if __name__ == '__main__':
    draw()
