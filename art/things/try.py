"""A look at some things, three times as large, on the paper of the drawer: python try.py out.png name..."""
import sys
import numpy as np
from PIL import Image
sys.path.insert(0, '.')
import importlib
mods = [importlib.import_module(m) for m in ('paperware', 'gear', 'toys', 'toys_b') if (__import__('pathlib').Path(__file__).parent / f'{m}.py').exists()]
out, names = sys.argv[1], sys.argv[2:]
en = 'en' in names
rows, x, tall = [], 0, 0
ims = []
for n in [n for n in names if n != 'en']:
    t = next(getattr(m, n.upper()) for m in mods if hasattr(m, n.upper()))
    im, shade, mid = t.shoot(not en, 160)
    a = np.zeros(im.shape[:2] + (3,)) + np.array((226, 216, 193)) / 255
    a *= (1 - .8 * shade * np.array((.8, .9, 1.))[:, None, None].T.reshape(1, 1, 3).repeat(1, 0) if False else (1 - .8 * shade[..., None]))
    a = a * (1 - im[..., 3:]) + im[..., :3] * im[..., 3:]
    ims.append((a * 255).clip(0, 255).astype(np.uint8))
W = max(sum(i.shape[1] for i in ims[k:k + 6]) for k in range(0, len(ims), 6))
strips = []
for k in range(0, len(ims), 6):
    H = max(i.shape[0] for i in ims[k:k + 6])
    s = np.zeros((H, W, 3), np.uint8) + np.array((226, 216, 193), np.uint8)
    x = 0
    for i in ims[k:k + 6]:
        s[:i.shape[0], x:x + i.shape[1]] = i
        x += i.shape[1]
    strips.append(s)
s = np.concatenate(strips)
Image.fromarray(s).resize((s.shape[1] * 3, s.shape[0] * 3), Image.NEAREST).save(out)
