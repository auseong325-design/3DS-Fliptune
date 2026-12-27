#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Synthetic files and reference RGB, written only to the given scratch directory."""
from pathlib import Path
import io
import struct
import sys
from PIL import Image, ImageDraw, ImageOps

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)


def saved(pic, fmt, **opts):
    f = io.BytesIO()
    pic.save(f, fmt, **opts)
    return f.getvalue()


def variable(n):
    return bytes([128 | (n >> 7), n & 127]) if n >= 128 else bytes([n])


def generate(size, name):
    w, h = size
    pic = Image.new('RGB', size, '#b3e3fa')
    d = ImageDraw.Draw(pic)
    d.ellipse((w//2, h//10, 4*w//5, h//2), fill='#fff593')
    d.polygon([(0, h), (w//4, h//5), (w*3//4, h)], fill='#206957')
    d.polygon([(w//3, h), (w*3//4, h//3), (w, h*2//3), (w, h)], fill='#418989')
    d.rectangle((0, h*4//5, w, h), fill='#14547e')
    grey = pic.convert('L')
    bw = grey.point(lambda x: 255 if x >= 160 else 0, '1')
    masked = pic.convert('RGBA')
    masked.putalpha(grey)

    def add(ext, data, truth=None):
        f = out / (name + '.' + ext)
        f.write_bytes(data)
        if truth is None:
            truth = Image.open(io.BytesIO(data))
        rgba = truth.convert('RGBA')
        white = Image.new('RGB', truth.size, 'white')
        white.paste(rgba, mask=rgba.getchannel('A'))
        x, y = white.size
        if name == 'large':
            x, y = x // 4, y // 4
        ref = white.resize((x, y), Image.Resampling.BOX)
        (out / (f.name + '.ref')).write_bytes(struct.pack('<HH', x, y) + ref.tobytes())

    jpg = saved(pic, 'JPEG', quality=92, subsampling=2)
    add('jpg', jpg)
    # A TIFF IFD with JPEGInterchangeFormat and JPEGInterchangeFormatLength
    header = b'II*\0' + struct.pack('<IHHHIIHHIII', 8, 2, 513, 4, 1, 38, 514, 4, 1, len(jpg), 0)
    add('dng', header + jpg, Image.open(io.BytesIO(jpg)))
    add('raf', b'FUJIFILMCCD-RAW '.ljust(84, b'\0') + struct.pack('>II', 92, len(jpg)) + jpg, Image.open(io.BytesIO(jpg)))
    add('png', saved(masked, 'PNG'))
    add('apng', saved(pic, 'PNG', save_all=True, append_images=[ImageOps.mirror(pic)], duration=250, loop=0))
    add('gif', saved(pic, 'GIF'))
    add('webp', saved(pic, 'WEBP', lossless=True))
    add('bmp', saved(pic, 'BMP'))
    add('dib', saved(pic, 'DIB'))
    # The RGB opcode is legal even when a shorter encoding exists.
    raw = bytearray(Image.merge('RGBA', (grey, *pic.split())).tobytes())
    raw[::4] = b'\xfe' * (w*h)
    add('qoi', b'qoif' + struct.pack('>IIBB', w, h, 3, 0) + raw + bytes(7) + b'\1', pic)
    add('wbmp', b'\0\0' + variable(w) + variable(h) + bw.tobytes(), bw)
    add('tga', saved(pic, 'TGA', compression='tga_rle'))
    add('pcx', saved(pic, 'PCX'))
    psd = b'8BPS' + struct.pack('>H6xHIIHH', 1, 3, h, w, 8, 3) + bytes(14)
    add('psd', psd + b''.join(p.tobytes() for p in pic.split()))
    add('dds', saved(pic, 'DDS'))
    for ext, im in [('ppm', pic), ('pgm', grey), ('pbm', bw)]:
        add(ext, saved(im, 'PPM'))
    add('xbm', saved(bw, 'XBM'), ImageOps.invert(bw.convert('L')))
    rows = bw.convert('L').tobytes().translate(bytes.maketrans(bytes([0,255]), b'AB'))
    body = b',\n'.join(b'"' + rows[y:y+w] + b'"' for y in range(0, len(rows), w))
    add('xpm', f'/* XPM */\nstatic char *x[] = {{\n"{w} {h} 2 1",\n"A c #000000",\n"B c #ffffff",\n'.encode() + body + b'};\n', bw)
    for ext, im in [('sgi', pic), ('rgba', masked), ('bw', grey)]:
        add(ext, saved(im, 'SGI'))
    bgr = pic.tobytes('raw', 'BGR')
    rows = b''.join(bgr[i:i+3*w] + bytes(w%2) for i in range(0, len(bgr), 3*w))
    add('sun', struct.pack('>8I', 0x59A66A95, w, h, 24, len(rows), 1, 0, 0) + rows)
    for ext, compression in [('tif', 'tiff_lzw'), ('tiff', 'tiff_adobe_deflate'), ('pack', 'packbits')]:
        add(ext, saved(pic, 'TIFF', compression=compression))
    icon = masked.resize((256, 256)) if name == 'large' else masked
    image = saved(icon, 'PNG')
    for ext, kind in [('ico', 1), ('cur', 2)]:
        add(ext, struct.pack('<HHHBBBBHHII', 0, kind, 1, icon.width % 256, icon.height % 256, 0, 0, 1, 32, len(image), 22) + image, icon)


for size, name in [((64, 48), 'small'), ((37, 1), 'odd'), ((2000, 1000), 'large')]:
    generate(size, name)


# The same names go through album discovery, cover lookup and a comic.
groups = ('jpg jpeg jpe jfif mpo', 'png','apng','gif','webp','bmp','dib','qoi','wbmp','ico','cur',
          'tif','tiff','tga icb vda vst','pcx','psd','dds','ppm pnm','pgm','pbm','xbm','xpm',
          'sgi rgb','rgba','bw','sun ras','dng arw sr2 cr2 nef nrw pef srw rw2 orf','raf')
album = out.parent / 'Pictures'
album.mkdir(exist_ok=True)
number = 0
for names in groups:
    sample = out / ('small.' + names.split()[0])
    for ext in names.split():
        number += 1
        data = sample.read_bytes()
        if ext == 'mpo':
            data = (Path(__file__).parent / 'data' / 'pair').read_bytes()
        (album / f'{number:02}.{ext}').write_bytes(data)


# Optional second argument: the scripts directory of the Windows media preparer.
if len(sys.argv) > 2:
    sys.dont_write_bytecode = True
    sys.path.insert(0, sys.argv[2])
    from prepare_media import write_dspg

    def page(size, n):
        im = Image.new('RGB', size, '#ffefe3' if not n else '#a7def9')
        d = ImageDraw.Draw(im)
        for x in range(0, im.width, 256):
            for y in range(0, im.height, 192):
                d.ellipse((x+5, y+5, x+251, y+187), fill=('#5b76ab' if n else '#bd4930'))
                d.line((x, y, x+256, y+192), fill='white', width=5)
                d.text((x+40, y+43), str(n+1), fill='white', font_size=84)
        return im

    for name, size in [('small', (100, 72)), ('odd', (37, 1)), ('large', (1024, 1536))]:
        file = out / f'{name}.dspg'
        file.unlink(missing_ok=True)
        write_dspg(file, 2, [page(size, 0), page(size, 1)], "test")
        b = file.read_bytes()
        # Compare against the exact stored layer the reader asks for.
        a, w, h = struct.unpack_from('<IHH', b, 24 if name == 'large' else 32)
        im = Image.new('RGB', (w, h))
        for y in range(0, h, 192):
            for x in range(0, w, 256):
                pos, length = struct.unpack_from('<II', b, a)
                a += 8
                im.paste(Image.open(io.BytesIO(b[pos:pos+length])), (x, y))
        Path(str(file)+'.ref').write_bytes(struct.pack('<HH', *im.size) + im.tobytes())
