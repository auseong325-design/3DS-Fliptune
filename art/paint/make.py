# SPDX-License-Identifier: GPL-3.0-only
"""The drawing pad: assets/paint.ftg and crates/table/src/art/paint.rs.
    python art/paint/make.py [look]      look: everything four times as large in shots/paint/"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'art' / 'paint')]
import pack
import tools

things = {}
for n, (im, mask) in tools.tools().items():
    things[n] = tools.small(im)
    if mask[..., 3].any():
        things[n + '_DYE'] = tools.small(mask)
things |= tools.bits()
things['FAT'] = tools.fat()
things['PANS'], things['PAN_DYE'] = tools.pans()

g = pack.Group('paint')
for n, a in things.items():
    g.sprite(n, a, fmt='rgba8' if n.startswith('DISH') or n in ('LENS', 'UNDO', 'NOTE', 'PANS') else 'rgba4')
g.sprite('SPOT', tools.disc(), fmt='a8')
g.sprite('BOX', tools.box(), fmt='rgb565')
g.texture('BOARD', tools.board(), 'rgb565', wrap='xy', smooth=True)
g.texture('WOOD', tools.wood(), 'rgb565', wrap='xy', smooth=True)
g.save()

if 'look' in sys.argv:
    out = ROOT / 'shots' / 'paint'
    out.mkdir(parents=True, exist_ok=True)
    sheet = np.ones((70, 28 * len(tools.ORDER) + 8, 3)) * np.array([.36, .30, .24])
    for i, n in enumerate(tools.ORDER):
        x = 6 + i * 28
        for part, tint in ((n, (1, 1, 1)), (n + '_DYE', (.86, .25, .2))):
            if part in things:
                a = things[part]
                h, w = a.shape[:2]
                k = a[..., 3:]
                at = sheet[8:8 + h, x:x + w]
                sheet[8:8 + h, x:x + w] = at * (1 - k) + a[..., :3] * np.array(tint) * k
    low = np.ones((240, sheet.shape[1], 3)) * np.array([.18, .42, .35])
    def put(n, x, y, tint=(1, 1, 1)):
        a = things[n]
        h, w = a.shape[:2]
        low[y:y + h, x:x + w] = low[y:y + h, x:x + w] * (1 - a[..., 3:]) + a[..., :3] * np.array(tint) * a[..., 3:]
    for i in range(12):
        put('FAT', 10 + i * 25, 6, (.3 + i * .05, .5, .9 - i * .07))
    low[66:128, 8:312] = tools.box()
    put('PANS', 12, 140)
    put('PAN_DYE', 22, 146, (.9, .4, .3))
    for i, n in enumerate(('DISH', 'UNDO', 'LENS', 'NOTE')):
        put(n, 330 + i * 40, 20)
    put('DISH_DYE', 330, 20, (.2, .4, .8))
    low[100:228, 330:458] = tools.board()
    sheet = np.concatenate([sheet, low])
    im = Image.fromarray((np.clip(sheet, 0, 1) * 255).astype(np.uint8))
    im = im.resize((im.width * 3, im.height * 3), Image.NEAREST)
    im.save(out / 'tools.png')
