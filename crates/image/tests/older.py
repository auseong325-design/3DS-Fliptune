#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""The older formats. PIL writes or at least reads most of them, so that two hands have to agree on what a file says."""
from math import gcd
from pathlib import Path
import io
import struct
from PIL import Image, ImageDraw

base = Path(__file__).parent / 'data'
cases = []


def art(w, h):
    im = Image.new('RGB', (w, h))
    im.putdata([(x * 225 // w + 15, y * 200 // h + 30, (x + y) * 220 // (w + h)) for y in range(h) for x in range(w)])
    draw = ImageDraw.Draw(im)
    draw.ellipse((w // 4, h // 4, 3 * w // 4, 3 * h // 4), fill='#1c3440')
    draw.rectangle((w // 2, 2, w - 3, h // 3), fill='#fcaf57')
    return im


def on_paper(im):
    rgba = im.convert('RGBA')
    white = Image.new('RGB', im.size, 'white')
    white.paste(rgba, mask=rgba.getchannel('A'))
    return white


def case(name, data, truth, read=True):
    """`truth`: what has to be seen. `read`: PIL can read it as well and has to see the same."""
    (base / name).write_bytes(data)
    if read:
        with Image.open(io.BytesIO(data)) as pic:
            pic.load()
            far = max(abs(a - b) for a, b in zip(on_paper(pic).tobytes(), truth.tobytes()))
            assert far <= (9 if name.startswith('bit') else 2), (name, far)
    w, h = truth.size
    x, y = [max(1, (d * 24 + max(w, h) // 2) // max(w, h)) for d in (w, h)]
    ref = truth.resize((w * (x // gcd(w, x)), h), Image.Resampling.NEAREST).resize((x, h), Image.Resampling.BOX)
    ref = ref.resize((x, h * (y // gcd(h, y))), Image.Resampling.NEAREST).resize((x, y), Image.Resampling.BOX)
    (base / (name + '.ref')).write_bytes(ref.tobytes())
    cases.append(f'{name} {w} {h} {x} {y}')


def saved(im, kind, **more):
    out = io.BytesIO()
    im.save(out, kind, **more)
    return out.getvalue()


def runs(row, most, one, many):
    """Splits a row into runs of the same value and pieces of single ones."""
    out, k = b'', 0
    while k < len(row):
        n = 1
        while k + n < len(row) and n < most and row[k + n] == row[k]:
            n += 1
        if n > 2:
            out += many(n, row[k])
            k += n
            continue
        n = 1
        while k + n < len(row) and n < most and not (k + n + 2 < len(row) and row[k + n] == row[k + n + 1] == row[k + n + 2]):
            n += 1
        out += one(row[k:k + n])
        k += n
    return out


def packbits(row):
    return runs(row, 128, lambda v: bytes([len(v) - 1]) + bytes(v), lambda n, v: bytes([257 - n, v]))


im = art(37, 29)
clear = im.convert('RGBA')
clear.putalpha(im.getchannel('R'))
grey = im.convert('L')
index = im.quantize(16, dither=Image.Dither.NONE)
bw = im.convert('1')
paper = on_paper(clear)


def qoi(im):
    im, out = im.convert('RGBA'), b''
    seen, last, run = [(0, 0, 0, 0)] * 64, (0, 0, 0, 255), 0
    points = list(im.get_flattened_data())
    for n, p in enumerate(points):
        if p == last:
            run += 1
            if run == 62 or n == len(points) - 1:
                out += bytes([0xBF + run])
                run = 0
            continue
        if run:
            out += bytes([0xBF + run])
            run = 0
        at = (p[0] * 3 + p[1] * 5 + p[2] * 7 + p[3] * 11) % 64
        r, g, b = [(p[k] - last[k] + 128) % 256 - 128 for k in range(3)]
        if seen[at] == p:
            out += bytes([at])
        elif p[3] != last[3]:
            out += bytes([255, *p])
        elif all(-2 <= d < 2 for d in (r, g, b)):
            out += bytes([64 | r + 2 << 4 | g + 2 << 2 | b + 2])
        elif -32 <= g < 32 and -8 <= r - g < 8 and -8 <= b - g < 8:
            out += bytes([128 | g + 32, r - g + 8 << 4 | b - g + 8])
        else:
            out += bytes([254, *p[:3]])
        seen[at] = last = p
    return b'qoif' + struct.pack('>IIBB', *im.size, 4, 0) + out + bytes(7) + b'\1'


case('plain.qoi', qoi(im), im)
case('clear.qoi', qoi(clear), paper)
case('plain.tga', saved(im, 'TGA'), im)
case('runs.tga', saved(clear, 'TGA', compression='tga_rle'), paper)
case('index.tga', saved(index, 'TGA', compression='tga_rle'), index.convert('RGB'))
case('grey.tga', saved(grey, 'TGA', orientation=1), grey.convert('RGB'))
five = im.point(lambda v: v >> 3 << 3 | v >> 5)
words = b''.join(struct.pack('<H', r >> 3 << 10 | g >> 3 << 5 | b >> 3) for r, g, b in five.get_flattened_data())
# from the right to the left and from the top
flipped = five.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
case('bits15.tga', struct.pack('<BBBHHBHHHHBB', 3, 0, 2, 0, 0, 0, 0, 0, 37, 29, 16, 0x30) + b'abc' + words, flipped, False)
case('plain.pcx', saved(im, 'PCX'), im)
case('index.pcx', saved(index, 'PCX'), index.convert('RGB'))
case('one.pcx', saved(bw, 'PCX'), bw.convert('RGB'))
# four planes of one bit, as painting programs wrote it
colours = bytes(index.getpalette()[:48]).ljust(48, b'\0')
rows = b''
for y in range(29):
    line = [index.getpixel((x, y)) for x in range(37)] + [0] * 11
    for plane in range(4):
        packed = bytes(sum((line[k + j] >> plane & 1) << (7 - j) for j in range(8)) for k in range(0, 48, 8))
        rows += runs(packed, 63, lambda v: b''.join(bytes([193, c]) if c > 191 else bytes([c]) for c in v), lambda n, c: bytes([192 + n, c]))
case('planes.pcx', struct.pack('<BBBBHHHHHH', 10, 5, 1, 1, 0, 0, 36, 28, 72, 72) + colours + struct.pack('<BBH', 0, 4, 6) + bytes(60) + rows,
     index.convert('RGB'), False)
case('plain.ppm', saved(im, 'PPM'), im)
case('grey.pgm', saved(grey, 'PPM'), grey.convert('RGB'))
case('one.pbm', saved(bw, 'PPM'), bw.convert('RGB'))
text = '\n'.join(' '.join(map(str, p)) for p in im.get_flattened_data())
case('text.ppm', f'P3\n# made by hand\n37 29\n255\n{text}\n'.encode(), im)
bits = ''.join('0' if v else '1' for v in bw.get_flattened_data())
case('text.pbm', f'P1 37 29\n{bits}\n'.encode(), bw.convert('RGB'))
wide = b''.join(struct.pack('>H', v * 40000 // 255) for v in grey.get_flattened_data())
case('wide.pgm', b'P5 37 29 40000\n' + wide, grey.convert('RGB'), False)
# a point that is set is ink, as X and all browsers have it; PIL writes and reads it as light
case('plain.xbm', saved(bw, 'XBM'), bw.convert('L').point(lambda v: 255 - v).convert('RGB'), False)
names = [chr(97 + k) + '.' for k in range(16)]
colour = [f'"{names[k]} s name{k} m white c #{bytes(index.getpalette()[3 * k:3 * k + 3]).hex()}",' for k in range(16)]
rows = [f'"{"".join(names[index.getpixel((x, y))] for x in range(37))}"' for y in range(29)]
case('plain.xpm', ('/* XPM */\nstatic char *a[] = {\n"37 29 16 2",\n' + '\n'.join(colour) + '\n/* points */\n' + ',\n'.join(rows) + '};\n').encode(),
     index.convert('RGB'))
case('plain.sgi', saved(im, 'SGI'), im)
case('grey.bw', saved(grey, 'SGI'), grey.convert('RGB'))


def sgi(im):
    planes, (w, h) = im.split(), im.size
    data, starts, sizes = b'', [], []
    for plane in planes:
        raw = plane.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes()
        for y in range(h):
            row = runs(raw[y * w:][:w], 127, lambda v: bytes([128 | len(v)]) + bytes(v), lambda n, v: bytes([n, v])) + b'\0'
            starts.append(512 + 8 * h * len(planes) + len(data))
            sizes.append(len(row))
            data += row
    head = struct.pack('>HBBHHHHII', 474, 1, 1, 3, w, h, len(planes), 0, 255).ljust(512, b'\0')
    return head + struct.pack(f'>{2 * len(starts)}I', *starts, *sizes) + data


case('runs.rgba', sgi(clear), paper)


def sun(w, bits, kind, rows, colours=b''):
    data = b''.join(r + bytes(len(r) % 2) for r in rows)
    if kind == 2:
        data = runs(data, 256, lambda v: b''.join(b'\x80\0' if c == 128 else bytes([c]) for c in v), lambda n, c: bytes([128, n - 1, c]))
    return struct.pack('>8I', 0x59A66A95, w, 29, bits, len(data), kind, len(colours) > 0, len(colours)) + colours + data


def rows_of(raw, stride):
    return [raw[k:k + stride] for k in range(0, len(raw), stride)]


back = Image.merge('RGB', im.split()[::-1])
case('plain.ras', sun(37, 24, 1, rows_of(back.tobytes(), 111)), im)
# PIL forgets the byte that fills an odd row when it is packed
even = art(38, 29).quantize(16, dither=Image.Dither.NONE)
colours = bytes(even.getpalette()[:48])
case('runs.sun', sun(38, 8, 2, rows_of(even.tobytes(), 38), colours[::3] + colours[1::3] + colours[2::3]), even.convert('RGB'))
case('plain.wbmp', b'\0\0' + bytes([37, 29]) + bw.tobytes(), bw.convert('RGB'), False)

four = art(40, 28)
for name, form in (('one.dds', 'DXT1'), ('three.dds', 'DXT3'), ('five.dds', 'DXT5')):
    data = saved(four.convert('RGBA'), 'DDS', pixel_format=form)
    case(name, data, on_paper(Image.open(io.BytesIO(data))))
case('plain.dds', saved(clear, 'DDS'), paper)


def psd(im, mode, packed, extra=b''):
    planes, (w, h) = im.split(), im.size
    if packed:
        rows = [packbits(r) for p in planes for r in rows_of(p.tobytes(), w)]
        body = b'\0\1' + struct.pack(f'>{len(rows)}H', *map(len, rows)) + b''.join(rows)
    else:
        body = b'\0\0' + b''.join(p.tobytes() for p in planes)
    head = b'8BPS' + struct.pack('>H6xHIIHH', 1, len(planes), h, w, 8, mode)
    return head + struct.pack('>I', len(extra)) + extra + struct.pack('>I', 16) + b'8BIM' + struct.pack('>HHI', 1005, 0, 4) + b'some' + bytes(4) + body


case('plain.psd', psd(im, 3, False), im)
case('runs.psd', psd(im, 3, True), im)
ink = Image.merge('CMYK', [c.point(lambda v: 255 - v) for c in im.split()] + [Image.new('L', im.size, 0)])
case('ink.psd', psd(Image.merge('CMYK', [c.point(lambda v: 255 - v) for c in ink.split()]), 4, True), im)
colours = bytes(index.getpalette()[:48]).ljust(768, b'\0')
case('index.psd', psd(index, 2, True, colours[::3] + colours[1::3] + colours[2::3]), index.convert('RGB'))

case('plain.tif', saved(im, 'TIFF'), im)
for name, form in (('lzw.tif', 'tiff_lzw'), ('deflate.tif', 'tiff_adobe_deflate'), ('rows.tif', 'packbits')):
    more = {} if form == 'packbits' else {317: 2}
    case(name, saved(im, 'TIFF', compression=form, tiffinfo={278: 7, 274: 6, **more}), im, False)
case('clear.tif', saved(clear, 'TIFF', compression='tiff_lzw'), paper)
case('index.tif', saved(index, 'TIFF', compression='tiff_lzw'), index.convert('RGB'))
case('one.tif', saved(bw, 'TIFF'), bw.convert('RGB'))
case('ink.tif', saved(ink, 'TIFF', compression='tiff_deflate'), im)
noise = Image.effect_noise((200, 150), 90)
case('long.tiff', saved(noise, 'TIFF', compression='tiff_lzw'), noise.convert('RGB'))
deep = Image.new('I;16', im.size)
deep.putdata([v * 257 for v in grey.get_flattened_data()])
case('deep.tif', saved(deep, 'TIFF'), grey.convert('RGB'), False)

case('both.ico', saved(im.resize((48, 48)).convert('RGBA'), 'ICO', sizes=[(16, 16), (32, 32), (48, 48)]), im.resize((48, 48)), False)
small = art(32, 32).quantize(16, dither=Image.Dither.NONE)
mask = Image.new('1', (32, 32), 0)
ImageDraw.Draw(mask).ellipse((2, 2, 29, 29), fill=1)
up = Image.Transpose.FLIP_TOP_BOTTOM
line = small.transpose(up).tobytes()
image = struct.pack('<IiiHHIIiiII', 40, 32, 64, 1, 4, 0, 0, 0, 0, 0, 0)
image += b''.join(bytes([*small.getpalette()[3 * k:3 * k + 3][::-1], 0]) for k in range(16))
image += bytes(line[k] << 4 | line[k + 1] for k in range(0, 1024, 2)) + bytes(255 - v for v in mask.transpose(up).tobytes())
seen = Image.composite(small.convert('RGB'), Image.new('RGB', (32, 32), 'white'), mask)
case('mask.ico', struct.pack('<HHHBBBBHHII', 0, 1, 1, 32, 32, 16, 0, 1, 4, len(image), 22) + image, seen)
# PIL does not look at the mask of a cursor
case('mask.cur', struct.pack('<HHHBBBBHHII', 0, 2, 1, 32, 32, 16, 0, 5, 6, len(image), 22) + image, seen, False)
case('bare.dib', saved(im, 'DIB'), im)


def runs8(im, four):
    w, h = im.size
    out = b''
    for y in range(h - 1, -1, -1):
        row = [im.getpixel((x, y)) for x in range(w)]
        if four:
            k = 0
            while k < w:
                n = 1
                while k + n < w and n < 255 and row[k + n] == row[k + n % 2]:
                    n += 1
                out += bytes([n, row[k] << 4 | row[k + 1] if n > 1 else row[k] << 4])
                k += n
        else:
            out += runs(bytes(row), 250, lambda v: b''.join(bytes([1, c]) for c in v) if len(v) < 3 else bytes([0, len(v)]) + v + bytes(len(v) % 2),
                        lambda n, c: bytes([n, c]))
        # the last rows in one leap
        out += b'\0\0'
    out += b'\0\1'
    colours = b''.join(bytes([*im.getpalette()[3 * k:3 * k + 3][::-1], 0]) for k in range(16))
    head = struct.pack('<IiiHHIIiiII', 40, w, h, 1, 4 if four else 8, 2 if four else 1, len(out), 0, 0, 16, 0)
    return b'BM' + struct.pack('<IHHI', 54 + 64 + len(out), 0, 0, 54 + 64) + head + colours + out


case('runs8.bmp', runs8(index, False), index.convert('RGB'))
case('runs4.bmp', runs8(index, True), index.convert('RGB'))
(base / 'older.txt').write_text('\n'.join(cases) + '\n', encoding='utf-8', newline='\n')
print(len(cases), 'cases')
