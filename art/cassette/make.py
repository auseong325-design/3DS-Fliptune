# SPDX-License-Identifier: MIT
"""Makes assets/cassette.ftg:  python art/cassette/make.py [folder for a look at the textures]"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / 'tools'), str(HERE.parents[1] / 'tools/art')]
import drawer
import model
import pack
import paint

g = pack.Group('cassette')
pictures = dict(ATLAS=(paint.atlas(), 'rgb565', '', True), PANE=(paint.pane(), 'la4', '', False), ROOM=(paint.room(), 'rgb565', '', False),
                MAT=(paint.mat(), 'etc1', 'xy', True), WOOD=(drawer.colours(), 'etc1', '', False),
                LABEL_B=(paint.label_b(), 'rgb565', '', True))
for name, (im, fmt, wrap, mips) in pictures.items():
    g.texture(name, im, fmt, wrap, mips=mips, dither=False)      # grain hides the steps, a pattern would show
    if len(sys.argv) > 1:
        Image.fromarray((np.clip(im, 0, 1) * 255).astype(np.uint8)).save(Path(sys.argv[1]) / f'{name.lower()}.png')
for name, im in {**paint.shadows(), **paint.marks()}.items():
    g.sprite(name, im, 'a4')
for name, (im, edge) in paint.plates().items():
    g.nine(name, im, (edge,) * 4, fmt='a4')


def mesh(name, m, glass=False):
    t = np.arange(len(m.t) * 3).reshape(-1, 3)
    c = m.t.reshape(-1, 12)
    g.mesh(name, c, t[:0] if glass else t, t if glass else t[:0])


model.closed()
shell, inside, hub, wound = model.fixed()
back, back_label = model.other()
for name, m in dict(SHELL=shell, INSIDE=inside, BACK=back, BACK_LABEL=back_label, HUB=hub, PACK=wound, SCREW=model.screw(), STAR=model.star(), PENCIL=model.pencil(), FELT=model.felt(), TAB=model.tab(), GROUND=model.ground()).items():
    mesh(name, m)
for name, m in zip(('BOX', 'BITS', 'DESK'), drawer.all_()):
    mesh(name, m)
mesh('GLASS', model.pane(), True)
g.save()
