# SPDX-License-Identifier: GPL-3.0-only
"""Pictures that nobody has taken, for the example and the emulator: a card with folders in shots/photos/card/.
    python art/photos/samples.py"""
import shutil
from io import BytesIO
from pathlib import Path
from struct import pack
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
OUT = Path(__file__).resolve().parents[2] / 'shots/photos/card'


def ridge(w, seed, rough, high):
    g = np.random.default_rng(seed)
    x = np.arange(w) / 640
    y = sum(g.random() * high / k ** rough * np.sin(x * 6.283 * k * (.6 + g.random() * .5) + g.random() * 6.3) for k in range(1, 40))
    return y


def blend(a, b, t):
    return np.asarray(a, np.float32) * (1 - t) + np.asarray(b, np.float32) * t


def scene(n, w=640, h=480, shift=0.0):
    """Sky, sun, ridges behind each other, water or a field; `shift`: seen by the other eye"""
    g = np.random.default_rng(n)
    sky = [((70, 120, 190), (226, 214, 190)), ((38, 40, 84), (240, 140, 96)), ((120, 160, 200), (236, 238, 232)),
           ((20, 24, 52), (70, 72, 120)), ((250, 190, 120), (246, 226, 186)), ((90, 150, 200), (200, 226, 236))][n % 6]
    y, x = np.mgrid[:h, :w].astype(np.float32)
    s = 640 / max(w, h)
    x, y = x * s, y * s
    H = h * s
    t = np.clip(y / (H * .62), 0, 1)[..., None]
    im = blend(np.array(sky[0]), np.array(sky[1]), t)
    sx, sy = 120 + g.random() * 400, H * (.18 + g.random() * .25)
    d = np.hypot(x - sx, y - sy)
    im = blend(im, (255, 246, 214), (np.clip(26 - d, 0, 1) + .55 * np.exp(-d / 70))[..., None].clip(0, 1))
    cloud = np.asarray(Image.fromarray(g.random((9, 7), np.float32)).resize((w, h), Image.BICUBIC))
    im = blend(im, blend(sky[1], (255, 255, 255), .5), (np.clip(cloud - .55, 0, 1) * 1.1 * (1 - t[..., 0]))[..., None])
    ground = [(52, 78, 60), (40, 30, 52), (78, 92, 96), (16, 18, 36), (150, 96, 60), (70, 110, 70)][n % 6]
    for k in range(4):
        e = H * (.46 + .11 * k) + ridge(w, n * 7 + k, 1.25, 26 + 8 * k)[np.newaxis] + 0 * y
        if shift:
            e = np.roll(e, int(round(shift * (k + 1))), 1)
        c = blend(blend(sky[1], ground, .35 + .2 * k), (0, 0, 0), .05 * k)
        tex = 1 + (g.random((h, w), np.float32) - .5)[..., None] * .10 * (k + 1)
        im = blend(im, c * tex, np.clip(y - e, 0, 1)[..., None])
    if n % 3 == 1:                # the sea before it
        e = H * .74
        m = np.clip(y - e, 0, 1)[..., None]
        wave = np.sin(y * .9 + 3 * np.sin(x * .03 + y * .1)) * .5 + .5
        im = blend(im, blend(blend(sky[1], sky[0], .55), (255, 240, 210), (wave * np.exp(-((x - sx) / (30 + (y - e).clip(0) * .8)) ** 2) * .8)[..., None]), m)
    i = Image.fromarray(np.clip(im, 0, 255).astype(np.uint8))
    d, u = ImageDraw.Draw(i), 1 / s
    if n % 3 == 0:                # a pole with wires, a tree
        px = (90 + g.random() * 440 + 6 * shift) * u
        d.line((px, H * .2 * u, px, H * u), fill=(26, 24, 26), width=int(5 * u) or 1)
        for k in range(3):
            yy = (H * .24 + 12 * k) * u
            d.line((px - 26 * u, yy, px + 26 * u, yy), fill=(26, 24, 26), width=int(3 * u) or 1)
            d.arc((px - 900 * u, yy - 60 * u, px, yy + 40 * u), 0, 100, fill=(30, 28, 30), width=1)
            d.arc((px, yy - 60 * u, px + 900 * u, yy + 40 * u), 80, 180, fill=(30, 28, 30), width=1)
    if n % 3 == 2:                # windows of a town at the foot of the hills
        for _ in range(90):
            a, b = g.random() * 640 * u, (H * (.70 + .22 * g.random())) * u
            c = (255, 220, 140) if n % 6 in (2, 3) else (240, 236, 220)
            d.rectangle((a, b, a + 3 * u, b + 4 * u), fill=c)
        for k in range(5):
            a = (60 + k * 120 + g.random() * 40 + 4 * shift) * u
            d.polygon([(a, H * .8 * u), (a + 34 * u, H * .73 * u), (a + 68 * u, H * .8 * u)], fill=(150, 66, 52))
            d.rectangle((a + 5 * u, H * .8 * u, a + 63 * u, H * .9 * u), fill=(222, 212, 192))
            d.rectangle((a + 26 * u, H * .83 * u, a + 40 * u, H * .9 * u), fill=(90, 64, 48))
    return i.filter(ImageFilter.GaussianBlur(.5 * u))


def jpeg(im, **kw):
    f = BytesIO()
    im.save(f, 'JPEG', quality=kw.pop('quality', 88), **kw)
    return f.getvalue()


def exif(im, date, turn=1):
    t = im.copy()
    t.thumbnail((160, 120))
    bars = Image.new('RGB', (160, 120))
    bars.paste(t, ((160 - t.width) // 2, (120 - t.height) // 2))
    small = jpeg(bars, quality=80)
    entry = lambda tag, typ, n, v: pack('<HHII', tag, typ, n, v)
    b = b'II*\0\x08\0\0\0' + pack('<H', 2) + entry(274, 3, 1, turn) + entry(306, 2, 20, 68) + pack('<IH', 38, 2)
    b += entry(513, 4, 1, 88) + entry(514, 4, 1, len(small)) + bytes(4) + date.encode() + b'\0' + small
    return b'Exif\0\0' + b


def app(n, b):
    return bytes((255, n)) + pack('>H', len(b) + 2) + b


def photo(im, date, turn=1, **kw):
    b = jpeg(im, **kw)
    return b[:2] + app(225, exif(im, date, turn)) + b[2:]


def pair(n, date):
    a, b = scene(n), jpeg(scene(n, shift=-7))
    first, left = jpeg(a), None
    left = first[:2] + app(225, exif(a, date))
    entry = lambda tag, typ, c, v: pack('<HHII', tag, typ, c, v)
    mp = b'II*\0\x08\0\0\0' + pack('<H', 2) + entry(0xb001, 4, 1, 2) + entry(0xb002, 7, 32, 38) + bytes(4)
    offset = len(first) - 2 + 70
    mp += pack('<IIIIIIII', 0x20002, len(left) + 8 + offset, 0, 0, 0x20002, len(b), offset, 0)
    return left + app(226, b'MPF\0' + mp) + first[2:] + b


def put(name, data):
    f = OUT / name
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(data)


shutil.rmtree(OUT, ignore_errors=True)
for k in range(9):
    date = f'2026:08:{12 + k:02} 1{k}:2{k}:09'
    put(f'DCIM/100NIN03/HNI_{k + 1:04}.{"MPO" if k % 3 == 0 else "JPG"}', pair(k, date) if k % 3 == 0 else photo(scene(k), date))
for k in range(26):
    w, h = (1200, 800) if k % 5 else (800, 1200)
    put(f'Pictures/통영 여행/{k + 1}.jpg', photo(scene(k + 10, w, h), f'2025:05:0{1 + k // 9} 0{k // 3}:1{k % 6}:00'))
side = scene(41, 900, 1200).transpose(Image.ROTATE_90)
put('Pictures/통영 여행/27.jpg', photo(side, '2025:05:03 18:02:11', 6))
for k in range(5):
    put(f'Pictures/Harbour, winter 2024/IMG_20241{k}03_18{k}.jpg', photo(scene(k + 50), f'2024:12:0{k + 1} 18:0{k}:00'))
b = BytesIO()
scene(60, 480, 300).save(b, 'PNG')
put('Pictures/그림/옥상에서 본 저녁.png', b.getvalue())
frames = []
base = scene(61, 240, 180)
for k in range(12):
    f = base.copy()
    d = ImageDraw.Draw(f)
    d.ellipse((20 + 16 * k, 60 - 12 * np.sin(k / 11 * 3.14), 34 + 16 * k, 74 - 12 * np.sin(k / 11 * 3.14)), fill=(250, 250, 244))
    frames.append(f)
b = BytesIO()
frames[0].save(b, 'GIF', save_all=True, append_images=frames[1:], duration=100, loop=0)
put('Pictures/그림/공.gif', b.getvalue())
put('Pictures/그림/깨진 파일.jpg', b'\xff\xd8\xff' + bytes(400))
b = BytesIO()
scene(62, 400, 240).save(b, 'BMP')
put('luma/screenshots/2026-10-02_21-14-03.123_top.bmp', b.getvalue())
long = '할머니 댁 마당에서 찍은 아주 오래된 필름 사진들을 다시 찍은 것 (scan 600dpi, second roll)'
for k in range(2):
    put(f'{long}/{long} {k + 1}.jpg', photo(scene(70 + k), '1998:10:04 12:00:00'))
put('Music/오후네시/cover.jpg', photo(scene(80, 300, 300), '2020:01:01 00:00:00'))
put('Music/오후네시/01.mp3', bytes(100))
print(sum(1 for _ in OUT.rglob('*.*')), 'files', sum(f.stat().st_size for f in OUT.rglob('*') if f.is_file()) >> 20, 'MB')
