# SPDX-License-Identifier: MIT
"""Small prints of the themes for the sheet where one is chosen: art/thumbs/<number>.png and assets/thumbs.ftg.

    cargo run -q --release -p ft-view --example tour <theme>[,<theme>] one play/u
    <python with numpy and Pillow> tools/thumbs.py <theme> ...          # takes shots/tour/<theme>-play-u.png
    <python> tools/thumbs.py                                            # only packs what is in art/thumbs again

A print is the upper screen of the play page, 51x32 points. All of them lie on one picture, four in a row, by the number of the theme.
"""
import re, sys
from pathlib import Path
import numpy as np
from PIL import Image
sys.path.insert(0, str(Path(__file__).resolve().parent))
import pack

ROOT = Path(__file__).resolve().parent.parent
W, H, CELL = 51, 32, (64, 32)


def number(theme):
    first = dict(shop=0, lagoon=1, book=2)
    if theme in first:
        return first[theme]
    source = (ROOT / 'crates/view/src/themes/mod.rs').read_text(encoding='utf-8')
    ids = re.findall(r'\bid: "(\w+)"', source)
    start = int(re.search(r'FIRST: i32 = (\d+)', source)[1])
    return start + ids.index(theme)


def linear(a):
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)


def screen(a):
    return np.where(a <= .0031308, a * 12.92, 1.055 * np.clip(a, 0, None) ** (1 / 2.4) - .055)


def small(im):
    """Mean of light, not of numbers, then a touch of sharpness: small things stay visible."""
    top = im.convert('RGB').crop((0, 0, 400, 240))
    x = (400 - 240 * W / H) / 2                                  # the same shape as the print
    a = linear(np.asarray(top.crop((round(x), 0, round(400 - x), 240)), np.float32) / 255)
    bands = [Image.fromarray(a[..., i]).resize((W, H), Image.BOX) for i in range(3)]
    a = screen(np.stack([np.asarray(b) for b in bands], 2))
    soft = np.stack([np.asarray(Image.fromarray(a[..., i]).resize((W // 2, H // 2), Image.BOX).resize((W, H), Image.BICUBIC)) for i in range(3)], 2)
    return Image.fromarray((np.clip(a + .22 * (a - soft), 0, 1) * 255 + .5).astype(np.uint8))


def main():
    folder = ROOT / 'art/thumbs'
    folder.mkdir(parents=True, exist_ok=True)
    for theme in sys.argv[1:]:
        small(Image.open(ROOT / f'shots/tour/{theme}-play-u.png')).save(folder / f'{number(theme):02}.png')
    sheet = np.full((256, 256, 3), .9, np.float32)
    for p in sorted(folder.glob('[0-9][0-9].png')):
        n = int(p.stem)
        assert n < 32, "thumbs sheet full"
        x, y = CELL[0] * (n % 4), CELL[1] * (n // 4)
        sheet[y:y + H, x:x + W] = np.asarray(Image.open(p).convert('RGB'), np.float32) / 255
    g = pack.Group('thumbs')
    g.texture('ALL', sheet, fmt='rgb565', smooth=False)
    g.save()


if __name__ == '__main__':
    main()
