# SPDX-License-Identifier: MIT
"""Where everything lies in the drawer, as one person has put it there: the middle of the picture in points from the upper left corner
of the first compartment, on boards and all. Later ones lie over earlier ones.

    python art/things/layout.py out.png [en]     the whole drawer as a picture, without its walls"""
STATIONERY = dict(photos=(136, 39), reader=(203, 51), film=(273, 32), mix=(52, 34), calendar=(381, 40), words=(252, 101), memo=(41, 108),
                  paint=(320, 117), voice=(437, 46), booth=(383, 111), pc=(425, 119), diary=(163, 116), sticky=(102, 104), flip=(212, 128), qr=(326, 36))
MADE = dict(box=(523, 36), chart=(757, 54), tin=(511, 118), lens=(771, 113))
TOYS = dict(globe=(860, 46), cassette=(872, 119), phone=(940, 48), camera=(1032, 34), capsule=(985, 104), musicbox=(1068, 88), keys=(1055, 130), floppy=(1139, 46),
            pinwheel=(1168, 104), cd=(1231, 114), lying=(1222, 46), viewer=(1293, 41), rings=(1306, 112), kaleido=(1384, 115), tilt=(1370, 42), spring=(1411, 65))
PLACES = {**STATIONERY, **MADE, **TOYS}
# points to the centimetre of toys that were photographed themselves, 11 for all others: the large ones are smaller here, or nothing
# else would have room
CM = dict(keys=8.6, musicbox=7.8, camera=7.8, capsule=8.1, cassette=9.4, floppy=8.6, phone=8.7, lying=8.7, viewer=7.4, kaleido=8.2, rings=7.8, pinwheel=7.4, cd=6.7)

if __name__ == '__main__':
    import sys
    import numpy as np
    from PIL import Image
    import make
    import wood
    a = np.zeros((wood.HIGH, round(wood.W * wood.CM), 3)) + np.array((150, 104, 62))
    for s, f in zip(wood.STARTS, wood.linings()):
        a[:, s:s + f.shape[1]] = f
    en = len(sys.argv) > 2
    big = np.pad(a, ((20, 20), (20, 20), (0, 0)), 'edge')
    def put(im, x, y, tint=None):
        h, w = im.shape[:2]
        x0, y0 = round(x - w / 2) + 20, round(y - h / 2) + 20
        y1, x1 = max(0, y0), max(0, x0)
        r = big[y1:y0 + h, x1:x0 + w]
        im = im[y1 - y0:y1 - y0 + r.shape[0], x1 - x0:x1 - x0 + r.shape[1]]
        k = im[..., 3:] / 255
        r[:] = r * (1 - k) + im[..., :3] * k
    for n, (x, y) in PLACES.items():
        f = make.PIC / f'{n}.shade.png'
        g = make.PIC / f'{n}.en.png'
        im = np.asarray(Image.open(g if en and g.exists() else make.PIC / f'{n}.png')).astype(float)
        s = np.asarray(Image.open(f)).astype(float) if f.exists() else make.cast(im[..., 3] / 255) * 255
        put(np.dstack([np.zeros_like(s) + 36, np.zeros_like(s) + 20, np.zeros_like(s) + 12, s * .62]), x, y)
        put(im, x, y)
    im = Image.fromarray(np.clip(big, 0, 255).astype(np.uint8))
    w = im.width
    out = Image.new('RGB', (760, 3 * im.height + 8))
    for i, x in enumerate((0, 440, w - 760)):
        out.paste(im.crop((x, 0, x + 760, im.height)), (0, i * (im.height + 4)))
    out.resize((out.width * 2, out.height * 2), Image.NEAREST).save(sys.argv[1])
