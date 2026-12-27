# SPDX-License-Identifier: GPL-3.0-only
"""The stationery of the desk: assets/table.ftg and crates/table/src/art/table.rs.
    python art/table/make.py [look]      (needs moderngl)      look: also everything three times as large in shots/table/"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'art' / 'table')]
import pack
import prints
import stuff

things = stuff.all_()
flat = {'LABEL': prints.label(), 'TAPE0': prints.tape(1), 'TAPE1': prints.tape(2), 'TAPE2': prints.tape(5), 'CORNER': prints.corner()}
papers = {'WHITE': prints.paper(0xF8F5EE, 3, .012, .010), 'CREAM': prints.paper(0xF2E8CF, 5, .018, .012, .010),
          'KRAFT': prints.paper(0xC6A273, 7, .035, .025, .018, 0x8A6540), 'BLACK': prints.paper(0x2D2B2E, 11, .06, .05, .06)}

g = pack.Group('table')
g.texture('MAT', prints.mat(), 'etc1', wrap='xy', smooth=True)
for n, a in papers.items():
    g.texture('PAPER_' + n, a, 'rgb565', wrap='xy', smooth=True)
g.texture('LEAD', prints.lead(), 'a4', wrap='x', smooth=True)
for n, a in (things | flat).items():
    if n.startswith('KEY'):
        g.nine(n, a, (11, 12, 11, 12), fmt='rgba8')
    elif n in ('LABEL', 'PLATE'):
        g.nine(n, a, (16, 16, 16, 16) if n == 'PLATE' else (9, 9, 9, 9), fmt='rgba8')
    else:
        g.sprite(n, a, fmt='rgba8')
g.nine('SHADOW', prints.shadow(), (18, 18, 18, 18), fmt='a8')
for v in range(2):
    for i, a in enumerate(prints.figures(v + 1)):
        g.sprite(f'STAMP{v}_{i}', a, fmt='a8')
for n, rows in prints.SIGNS.items():
    g.sprite(n, prints.sign(rows), fmt='a8')
g.sprite('TICK', prints.tick(), fmt='a8')
g.save()

if 'look' in sys.argv:
    out = ROOT / 'shots' / 'table'
    out.mkdir(parents=True, exist_ok=True)
    m = np.tile(prints.mat(), (2, 1, 1))[:256]
    sheet = m.copy()
    x = y = 6
    high = 0

    def put(a):
        global x, y, high
        h, w = a.shape[:2]
        if x + w > 506:
            x, y, high = 6, y + high + 6, 0
        k = a[..., 3:] if a.shape[2] == 4 else 1
        sheet[y:y + h, x:x + w] = sheet[y:y + h, x:x + w] * (1 - k) + a[..., :3] * k
        x, high = x + w + 6, max(high, h)
    for a in (things | flat).values():
        put(a)
    for a in papers.values():
        put(a[:48])
    im = Image.fromarray((np.clip(sheet, 0, 1) * 255).astype(np.uint8))
    im.resize((1536, 768), Image.NEAREST).save(out / 'things.png')
