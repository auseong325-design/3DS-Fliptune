# SPDX-License-Identifier: MIT
from pathlib import Path
from io import BytesIO
from struct import pack
from PIL import Image

here = Path(__file__).parent / "data"
here.mkdir(exist_ok=True)
def save(im, fmt="JPEG", **kw):
    f = BytesIO()
    im.save(f, format=fmt, **kw)
    return f.getvalue()

im = Image.new("RGB", (64, 48))
im.putdata([(x*3, y*5, x+y) for y in range(48) for x in range(64)])
for name, fmt in [("p", "PNG"), ("b", "BMP"), ("j", "JPEG"), ("g", "GIF"), ("progress", "JPEG")]:
    b = save(im, fmt, progressive=name == "progress")
    (here / name).write_bytes(b)
    (here / (name+".rgb")).write_bytes(Image.open(BytesIO(b)).convert("RGB").crop((7, 13, 31, 33)).tobytes())

thumb = save(im.resize((16, 12)))
def entry(tag, typ, count, offset):
    return pack("<HHII", tag, typ, count, offset)
def app(n, b):
    return bytes((255,n)) + pack(">H", len(b)+2) + b
head = b"II*\0\x08\0\0\0"
exif = head + pack("<H", 2) + entry(274, 3, 1, 6) + entry(306, 2, 20, 68) + pack("<IH", 38, 2)
exif += entry(513, 4, 1, 88) + entry(514, 4, 1, len(thumb)) + bytes(4) + b"2026:12:25 11:23:45\0" + thumb
first = save(im)
second = save(Image.new("RGB",im.size,"red"))
left = first[:2]+app(225,b"Exif\0\0"+exif)
mp = head + pack("<H", 2) + entry(0xb001,4,1,2) + entry(0xb002,7,32,38) + bytes(4)
offset = len(first)-2+70
mp += pack("<IIIIIIII",0x20002,len(left)+8+offset,0,0,0x20002,len(second),offset,0)
(here / "pair").write_bytes(left+app(226,b"MPF\0"+mp)+first[2:]+second)
(here / "side").write_bytes(save(im))
# The large cases stay outside git.
large = Path("shots/photo")
large.mkdir(exist_ok=True, parents=True)
for p in (False, True):
    im.resize((4000,3000)).save(large / f"{int(p)}.jpg", progressive=p)

from PIL import ImageDraw, ImageSequence
seq = []
for k in range(4):
    img = Image.new("RGBA", (32,24))
    draw = ImageDraw.Draw(img)
    draw.rectangle((k*4, k*2, 12+k*4, 13+k*2), fill=(230,50+k*35,90,255))
    seq.append(img)
for name, fmt, opts in [
        ("agif","GIF",dict(disposal=[1,3,2,1], transparency=0)),
        ("apng","PNG",dict(disposal=[0,2,1,0], blend=[0,1,0,1])),
        ("aweb","WEBP",dict(lossless=True)), ("awebq","WEBP",dict(lossless=False, quality=98)),
        ("lossy","WEBP",dict(lossless=False, quality=98)), ("lossless","WEBP",dict(lossless=True))]:
    if name.startswith("a"):
        opts.update(save_all=True,append_images=seq[1:],loop=2,duration=[70,80,90,100])
    data = save(seq[0],fmt,**opts)
    (here / name).write_bytes(data)
    (here / (name+".rgba")).write_bytes(b"".join(f.convert("RGBA").tobytes() for f in ImageSequence.Iterator(Image.open(BytesIO(data)))))

import zlib
def chunk(tag, data):
    return pack(">I", len(data))+tag+data+pack(">I", zlib.crc32(tag+data))
def adam(im):
    w,h = im.size
    rows = bytearray()
    for x,y,dx,dy in [(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)]:
        for j in range(y,h,dy):
            rows.append(0)
            for i in range(x,w,dx):
                rows.extend(im.getpixel((i,j)))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR",pack(">IIBBBBB", w,h,8,2,0,0,1)) +
            chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
inter = adam(im)
(here / "inter").write_bytes(inter)
(here / "inter.rgb").write_bytes(Image.open(BytesIO(inter)).crop((7,13,31,33)).tobytes())
(here / "tiny").write_bytes(save(im,"TIFF"))
(here / "tiny.rgb").write_bytes(im.tobytes())

rows = bytearray()
for x,y,dx,dy in [(0,0,8,8),(4,0,8,8),(0,4,4,8),(2,0,4,4),(0,2,2,4),(1,0,2,2),(0,1,1,2)]:
    row = b"\0" + bytes([64,128,192])*len(range(x,4000,dx))
    rows.extend(row * len(range(y,3000,dy)))
big = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR",pack(">IIBBBBB", 4000,3000,8,2,0,0,1)) +
       chunk(b"IDAT",zlib.compress(rows,1))+chunk(b"IEND",b""))
(large / "adam.png").write_bytes(big)
assert Image.open(BytesIO(big)).getpixel((2000,1500)) == (64,128,192)
