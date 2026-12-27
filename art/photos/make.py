# SPDX-License-Identifier: GPL-3.0-only
"""The envelope of the photo shop and the back of its prints: assets/photos.ftg and crates/table/src/art/photos.rs.
    python art/photos/make.py [look]      look: also everything three times as large in shots/photos/"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools'))
import pack

K = 6                           # drawn so many times larger
YELLOW, RED, CREAM, DEEP = (238, 184, 74), (198, 62, 46), (250, 242, 222), (196, 138, 44)


def soft(a, r):
    return np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r)), np.float32) / 255


def noise(w, h, seed):
    g = np.random.default_rng(seed)
    fine = g.random((h, w), np.float32) - .5
    slow = np.asarray(Image.fromarray(g.random((h // 14 + 2, w // 14 + 2), np.float32)).resize((w, h), Image.BICUBIC)) - .5
    return fine * .035 + slow * .05


def finish(im, mask, seed, lit=.16):
    """Down to its own size: tooth of the paper, light on the edges that look to the lamp, dark on the others"""
    c = np.asarray(im, np.float32) / 255
    m = np.asarray(mask, np.float32) / 255
    h, w = m.shape
    wide = soft(m, K * .7)
    edge = np.zeros_like(m)
    edge[1:, 1:] = wide[1:, 1:] - wide[:-1, :-1]
    c = c + np.clip(edge * K * 1.4, -1, 1)[..., None] * lit
    small = lambda a: a.reshape(h // K, K, w // K, K, -1).mean((1, 3))
    a = small(m[..., None])
    c = small(c * m[..., None]) / np.maximum(a, 1e-3)
    c = c * (1 + noise(w // K, h // K, seed)[..., None])
    return np.clip(np.concatenate([c, a], 2), 0, 1)


def shade(im, f):
    """`f(x, y)`: light on it, 0 to 1 across"""
    a = np.asarray(im, np.float32)
    h, w = a.shape[:2]
    y, x = np.mgrid[:h, :w].astype(np.float32)
    return Image.fromarray(np.clip(a * f(x / w, y / h)[..., None], 0, 255).astype(np.uint8))


def front(w, h, seed):
    """The pocket: a thumb hole in its upper edge, the red band of the shop, its mark"""
    W, H = w * K, h * K
    s = W / 270
    im, mask = Image.new('RGB', (W, H), YELLOW), Image.new('L', (W, H), 0)
    d, m = ImageDraw.Draw(im), ImageDraw.Draw(mask)
    m.rounded_rectangle((K, K, W - K - 1, H - K - 1), 3 * s, fill=255)
    m.ellipse((W / 2 - 20 * s, K - 17 * s, W / 2 + 20 * s, K + 13 * s), fill=0)
    # the band is printed a hair beside the white it lies in
    y = H * .765
    d.rectangle((0, y, W, y + 21 * s), fill=CREAM)
    d.rectangle((0, y + 4.6 * s, W, y + 17.2 * s), fill=RED)
    for r, c in ((22, CREAM), (17, RED), (9, CREAM)):
        cx, cy = W - 36 * s, 38 * s
        d.ellipse((cx - r * s, cy - r * s, cx + r * s, cy + r * s), fill=c)
    # the glued flaps under the paper at both sides and below
    seam = lambda v, at: np.exp(-((v - at) * W / (1.1 * s)) ** 2)
    im = shade(im, lambda x, y: 1.02 - .10 * y - .05 * seam(x, .045) - .05 * seam(x, .955) - .05 * np.exp(-((y - .93) * H / (1.1 * s)) ** 2)
               + .03 * seam(x, .052) + .03 * seam(x, .962))
    return finish(im, mask, seed)


def back(w, h, seed):
    """What of its other half looks out above the pocket, seen from inside: the lining, darker towards the pocket"""
    W, H = w * K, h * K
    s = W / 270
    im, mask = Image.new('RGB', (W, H), (236, 214, 168)), Image.new('L', (W, H), 0)
    m = ImageDraw.Draw(mask)
    m.polygon([(K, H), (K, 9 * s + K), (9 * s + K, K), (W - 9 * s - K, K), (W - K - 1, 9 * s + K), (W - K - 1, H)], fill=255)
    im = shade(im, lambda x, y: 1.0 - .42 * np.clip(y - .15, 0, 1) - .10 * np.exp(-((y - .16) * H / (1.5 * s)) ** 2))
    return finish(im, mask, seed)


def reverse():
    """The back of photo paper: the maker's small signs in pale grey, over and over, at a slant"""
    im = Image.new('RGB', (128 * K, 128 * K), (244, 243, 239))
    d = ImageDraw.Draw(im)
    for r in range(8):
        for c in range(-1, 5):
            x, y = (c * 32 + (r % 2) * 16) * K, (r * 16 + 8 + c * 2) * K
            for dy in (0, -128 * K):
                a = 3.1 * K
                box = (x - a, y - a + dy, x + a, y + a + dy)
                d.arc(box, 0, 360, fill=(221, 222, 224), width=int(K * .9))
                d.line((x + 6 * K, y + 2.4 * K + dy, x + 15 * K, y - 2.4 * K + dy), fill=(224, 225, 227), width=int(K * .9))
    a = np.asarray(im, np.float32).reshape(128, K, 128, K, 3).mean((1, 3)) / 255
    return np.clip(a * (1 + noise(128, 128, 9)[..., None] * .3), 0, 1)


things = dict(POCKET=front(92, 56, 3), INSIDE=back(92, 34, 4), POCKET_LARGE=front(252, 146, 5), INSIDE_LARGE=back(252, 66, 6))
g = pack.Group('photos')
for n, a in things.items():
    g.sprite(n, a, fmt='rgba8' if a.shape[1] < 100 else 'rgba4')
g.texture('REVERSE', reverse(), 'rgb565', wrap='xy', smooth=True)
g.save()

if 'look' in sys.argv:
    out = ROOT / 'shots' / 'photos'
    out.mkdir(parents=True, exist_ok=True)
    sheet = np.ones((230, 400, 3), np.float32) * np.array((60, 120, 100)) / 255

    def put(a, x, y):
        h, w = a.shape[:2]
        k = a[..., 3:] if a.shape[2] == 4 else 1
        sheet[y:y + h, x:x + w] = sheet[y:y + h, x:x + w] * (1 - k) + a[..., :3] * k
    put(things['INSIDE_LARGE'], 4, 4)
    put(things['POCKET_LARGE'], 4, 60)
    put(things['INSIDE'], 290, 10)
    put(things['POCKET'], 290, 34)
    put(reverse()[:110, :110], 285, 110)
    Image.fromarray((sheet * 255).astype(np.uint8)).resize((1200, 690), Image.NEAREST).save(out / 'things.png')
