# SPDX-License-Identifier: GPL-3.0-only
"""Books: assets/reader.ftg and crates/table/src/art/reader.rs.
    python art/reader/make.py [look]      (needs moderngl)      look: also everything three times as large in shots/reader/"""
import sys
from pathlib import Path
import cv2
import numpy as np
from PIL import Image
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools' / 'art'), str(ROOT / 'art' / 'reader')]
import clay
import pack
import bindery

s = clay.Scene(bindery.BACK_MAP, clay.SKINS + bindery.BACK_SKIN, step=.6, room=bindery.ROOM)
backs = {f'CLOTH{w}': bindery.back(s, w, 154, 0, i) for i, w in enumerate((24, 30, 36, 44))}
backs |= {f'PAPER{w}': bindery.back(s, w, 144, 1, 5 + i) for i, w in enumerate((18, 24, 30))}
backs |= {'COMIC': bindery.back(s, 16, 150, 2, 9)}
boards, pages = bindery.book()
crate = np.zeros((256, 256, 3), np.float32)
crate[:200] = bindery.crate()
crate[200:] = crate[199]

g = pack.Group('reader')
g.texture('CRATE', crate, 'rgb565', wrap='x', smooth=True)
g.texture('EDGES', bindery.edges(), 'rgb565', wrap='y')
for n, a in backs.items():
    g.sprite(n, a, fmt='la8')
g.sprite('BOARDS', boards, fmt='la8')
g.sprite('GILT', bindery.gilt(), fmt='la8')
g.sprite('PAGES', pages[190:], fmt='rgba8')       # the 22 lowest rows of a book
g.nine('RIBBON', bindery.ribbon(), (3, 2, 3, 8), fmt='rgba8')
g.sprite('EAR', bindery.ear(), fmt='la8')
g.save()

if 'look' in sys.argv:
    out = ROOT / 'shots' / 'reader'
    out.mkdir(parents=True, exist_ok=True)
    sheet = np.zeros((420, 520, 3), np.float32) + (.17, .42, .36)
    sheet[:200, :256] = crate[:200]
    tints = [(.62, .16, .15), (.16, .30, .42), (.22, .38, .26), (.75, .60, .30), (.30, .22, .34), (.80, .78, .70), (.62, .30, .18), (.2, .22, .25)]

    def put(a, x, y, tint=(1, 1, 1)):
        h, w = a.shape[:2]
        k = a[..., 3:]
        sheet[y:y + h, x:x + w] = sheet[y:y + h, x:x + w] * (1 - k) + np.clip(a[..., :3] * tint, 0, 1) * k
    x = 6
    for a, t in zip(backs.values(), tints):
        put(a, x, 178 - a.shape[0], np.array(t) * 1.35)
        x += a.shape[1] + 1
    put(pages, 290, 10)
    put(boards, 290, 10, np.array(tints[0]) * 1.35)
    put(bindery.gilt(), 294, 13, (.93, .76, .42))
    put(bindery.ribbon(), 460, 10)
    put(bindery.ear(), 480, 10, (.95, .91, .81))
    im = Image.fromarray((np.clip(sheet[:240], 0, 1) * 255).astype(np.uint8))
    im.resize((im.width * 3, im.height * 3), Image.NEAREST).save(out / 'things.png')
