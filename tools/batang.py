# SPDX-License-Identifier: MIT
"""Build the on-demand reading face from the OFL outlines in docs/FONTS.md. Run from the project root."""
from collections import Counter
from pathlib import Path
import hashlib
import struct
import subprocess
import sys

import numpy as np
from PIL import ImageFont, Image
from lettercode import steps, squeeze, tables

HEAD = 18432
FACES = [
    ('gowunbatang-GowunBatang-Regular.ttf', '466c593e7147412e748af4856d5ad14709b5a860bdf62b9c2546f2c5874e9849'),
    ('Serif.ttf', 'c8f669ceb2c9c60ccf55198b305e08a997ffca79a38cc7eeb551e643cbe66505'),
    ('Serif.otf', '77b4b741f864d27f15e90f275b17106dde90b2ad28f82bab72dc95805db5fb42'),
]


def present(path):
    chars = set()
    for span in subprocess.check_output(['fc-query', '--format=%{charset}', str(path)]).decode().split():
        ends = [int(i, 16) for i in span.split('-')]
        chars.update(range(ends[0], ends[-1] + 1))
    return chars


def codes():
    """Read the actual repertoires of FTF1 and FTM1, including the second file's supplementary characters."""
    chars = set()

    def page(high, mask):
        chars.update(high * 256 + n for n in range(256) if mask[n // 8] >> (n % 8) & 1)

    body = Path('assets/fonts/body.ftf').read_bytes()
    for high, number in enumerate(body[20:276]):
        if number:
            at = 276 + 44 * (number - 1) + 12
            page(high, body[at:at + 32])
    more = Path('assets/fonts/more-body.ftf').read_bytes()
    count, _, far = struct.unpack_from('<3H', more, 8)
    for i in range(count):
        at = 20 + i * 40
        page(struct.unpack_from('<H', more, at)[0], more[at + 8:at + 40])
    for i, c in enumerate(struct.unpack_from(f'<{far}I', more, 20 + count * 40)):
        chars.discard(0xe100 + i)
        chars.add(c)
    return {c for c in chars if 32 <= c < 0x530 or 0x1e00 <= c < 0x2070 or 0x3000 <= c < 0x3100
            or 0x3130 <= c < 0x3190 or 0x3400 <= c <= 0x9fff or 0xac00 <= c <= 0xd7a3
            or 0xf900 <= c < 0xfb00 or 0xff00 <= c < 0xfff0 or c >= 0x20000}


def outlines(folder):
    wanted = codes() - set(range(127, 160)) - set(range(0x3e2, 0x3f0)) - {0x2065}
    assert set(range(0xac00, 0xd7a4)) <= wanted
    letters = {}
    for i, (name, digest) in enumerate(FACES):
        path = folder / name
        assert hashlib.sha256(path.read_bytes()).hexdigest() == digest
        font = ImageFont.truetype(path, 48, layout_engine=ImageFont.Layout.BASIC)
        for c in sorted(wanted & present(path)):
            wanted.remove(c)
            mask, (x, y) = font.getmask2(chr(c), mode='L', anchor='ls')
            if not mask.getbbox():
                continue
            ink = Image.frombytes('L', mask.size, bytes(mask))
            if c >= 0x3000:
                # The drawing itself, including the bearings of small kana and punctuation.
                box = Image.new('L', (48, 52))
                box.paste(ink, (x, 41 + y))
                size = (22, 11)
            else:
                box = Image.new('L', (min(60, max(8, round(font.getlength(chr(c))))), 56))
                box.paste(ink, (x, 43 + y))
                size = (min(24, 2*round(box.width/4)), 12)
            a = np.asarray(box.resize(size, Image.Resampling.LANCZOS), dtype=float)
            # Open pale hairlines on the small panel, leave the paper white.
            a = np.clip(np.round((a-5)*(18 if i != 2 else 16)/250), 0, 15).astype('uint8')
            if a.any():
                letters[c] = a
        print(name, len(letters), 'so far', flush=True)
    assert not wanted, wanted
    assert set(range(0xac00,0xd7a4)) <= letters.keys()
    assert {c for c in codes() if 0x3400 <= c <= 0x9fff or 0xf900 <= c < 0xfb00 or c>=0x20000} <= letters.keys()
    return letters


def write(letters):
    # Learn the same 4-bit contexts as the smooth decoder from a spread of the glyphs.
    odds = Counter()
    for a in list(letters.values())[::7]:
        odds.update(steps(a, True))
    odds = [max(1, min(255, round((odds[i,0]+.4)*256/(odds[i,0]+odds[i,1]+.8)))) for i in range(4096)]
    # Put the common syllables close together. The bit masks keep the lookup independent of order.
    text = Path('tools/desk/books/ko/text.txt').read_text('cp949')
    common = set(c for c in map(ord, text) if 0xac00 <= c <= 0xd7a3)
    far = sorted(c for c in letters if c > 0xffff)
    codes = {c for c in letters if c <= 0xffff} | set(range(0xe100,0xe100+len(far)))
    order, pages = [], []
    for group in [common, codes-common]:
        for high, bits, _ in tables(sorted(group)):
            pages.append(struct.pack('<HHHH8I', high, len(order), 0, 0, *bits))
            order.extend(sorted(c for c in group if c >> 8 == high))
    assert len(order)==len(letters)
    offsets, data = [], bytearray()
    for base in range(0, len(order), 128):
        offsets.append(HEAD + len(data))
        glyphs = [letters[far[c-0xe100] if 0xe100 <= c < 0xe100+len(far) else c] for c in order[base:base+128]]
        shapes = sorted(set(a.shape for a in glyphs))
        data += bytes([len(shapes),len(glyphs)])
        for h,w in shapes:
            data += bytes((w,h,0,0))
        packed = [squeeze(steps(a,True),odds) for a in glyphs]
        for a,d in zip(glyphs,packed):
            data += bytes([shapes.index(a.shape),len(d)])
        data += b''.join(packed)
    head = struct.pack('<4sIHHHHI',b'FTM1',HEAD,len(pages),4096,len(far),len(offsets),len(order))
    head += b''.join(pages) + np.array(far,'<u4').tobytes()
    head += np.array(offsets+[HEAD+len(data)],'<u4').tobytes() + bytes(odds)
    print(len(order), 'glyphs,',len(head),'header bytes,',len(data)+HEAD,'total')
    assert len(head)<=HEAD and len(data)+HEAD<=3000000
    Path('assets/fonts/batang.ftf').write_bytes(head.ljust(HEAD,b'\0')+data)


if __name__ == '__main__':
    write(outlines(Path(sys.argv[1])))
