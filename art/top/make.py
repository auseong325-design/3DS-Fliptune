# SPDX-License-Identifier: GPL-3.0-only
"""What stands on the long desk: assets/top.ftg and crates/table/src/art/top.rs.
    python art/top/make.py [fast] [look]    (needs moderngl)    fast: rough light; look: also as a sheet in shots/top/things.png"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / p) for p in ('art/top', 'art/table', 'tools', 'tools/art', 'art/things')]
import pack
import models
import prints_top as prints

RAYS = 48 if 'fast' in sys.argv else 384
things = models.all_(RAYS)
flat = prints.all_()

g = pack.Group('top')
for n, (a, fmt) in things.items():
    g.sprite(n, a, fmt=fmt)
for n, (a, fmt) in flat.items():
    # a whole month in one order
    g.sprite(n, a, fmt=fmt, page='names' if n.startswith('DATE_M') else 'month' if n.startswith('DATE') else '')
g.save()

if 'look' in sys.argv:
    out = ROOT / 'shots' / 'top'
    out.mkdir(parents=True, exist_ok=True)
    sheet = np.zeros((1100, 1240, 3)) + np.array([.16, .43, .36])
    x = y = 6
    high = 0
    skip = lambda n: n[-1].isdigit() and n[:4] in ('GRIP', 'WING') and int(n[4:]) % 5
    for n, (a, _) in list(things.items()) + list(flat.items()):
        if skip(n):
            continue
        a = np.asarray(a, float)
        a = a / 255 if a.max() > 1.01 else a
        a = np.dstack([a, a, a, np.ones_like(a)]) if a.ndim == 2 and n in things else np.dstack([a * 0, a * 0, a * 0, a]) if a.ndim == 2 else a
        h, w = a.shape[:2]
        if x + w > 1234:
            x, y, high = 6, y + high + 6, 0
        if y + h > 1100:
            break
        sheet[y:y + h, x:x + w] = sheet[y:y + h, x:x + w] * (1 - a[..., 3:]) + a[..., :3] * a[..., 3:]
        x, high = x + w + 6, max(high, h)
    Image.fromarray((np.clip(sheet, 0, 1) * 255).astype(np.uint8)).save(out / 'things.png')
