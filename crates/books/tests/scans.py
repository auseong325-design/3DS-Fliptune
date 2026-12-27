# SPDX-License-Identifier: MIT
"""Make original scan fixtures. Run from the root with Pillow, numpy, jbig2,
jbig2dec, qpdf and Poppler installed. Output stays under shots/."""
from io import BytesIO
from pathlib import Path
import struct
import subprocess as sp
import zlib

import numpy as np
from PIL import Image, ImageCms, ImageDraw, ImageOps

OUT = Path("shots/scans")
OUT.mkdir(parents=True, exist_ok=True)
W, H = 129, 171


def stream(fields, data):
    return f"<< {fields} /Length {len(data)} >>\nstream\n".encode() + data + b"\nendstream"


def image(w, h, fields, data):
    return stream(f"/Type /XObject /Subtype /Image /Width {w} /Height {h} {fields}", data)


def pdf(name, images, draw=None, attrs="", size=(W, H)):
    w, h = size
    names = " ".join(f"/I{i} {i+5} 0 R" for i in range(len(images)))
    draw = draw or f"q {w} 0 0 {h} 0 0 cm /I0 Do Q"
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>",
               f"<< /Type /Pages /Count 1 /Kids [3 0 R] /MediaBox [0 0 {w} {h}] >>".encode(),
               f"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /XObject << {names} >> /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> {attrs} >>".encode(),
               stream("/Filter /FlateDecode", zlib.compress(draw.encode()))] + images
    b = bytearray(b"%PDF-1.7\n%\xff\xff\xff\xff\n")
    offsets = []
    for n, obj in enumerate(objects, 1):
        offsets.append(len(b))
        b.extend(f"{n} 0 obj\n".encode() + obj + b"\nendobj\n")
    start = len(b)
    b.extend(f"xref\n0 {len(objects)+1}\n0000000000 65535 f \n".encode())
    for pos in offsets:
        b.extend(f"{pos:010} 00000 n \n".encode())
    b.extend(f"trailer\n<< /Size {len(objects)+1} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode())
    (OUT / (name + ".pdf")).write_bytes(b)


def encode(im, fmt, **options):
    f = BytesIO()
    im.save(f, fmt, **options)
    return f.getvalue()


def fax(im, group=4, options=0):
    f = encode(im, "TIFF", compression=f"group{group}", tiffinfo={292: options, 278: im.height})
    tags = Image.open(BytesIO(f)).tag_v2
    assert len(tags[273]) == 1
    return f[tags[273][0]:][:tags[279][0]]


def sheet(w, h):
    # Original reading exercise, deliberately thin ledger and staff lines.
    im = Image.new("1", (w, h), 1)
    pen = ImageDraw.Draw(im)
    p = max(1, w // 86)
    for y in range(4*p, h-7*p, 12*p):
        for j in range(5):
            pen.line((3*p, y+j*p, w-3*p, y+j*p), 0, max(1, p//8))
        for i in range(16):
            x = (5+i*5)*p
            if i % 4 == 0:
                pen.line((x-p, y, x-p, y+4*p), 0, max(1, p//6))
            a = y + ((i*i+3*i+y//p) % 11-1)*p//2
            pen.ellipse((x, a-p//2, x+p, a+p//2), 0)
            pen.line((x+p, a, x+p, a-3*p), 0, max(1, p//6))
    return im


def segment(n, tag, data, refs=b""):
    return struct.pack(">IBB", n, tag, 32*len(refs)) + refs + struct.pack(">BI", 1, len(data)) + data


def bilevel(im, large=False):
    w, h = im.size
    prefix = f"a4-{w}-" if large else ""
    base = "/ColorSpace /DeviceGray /BitsPerComponent 1"
    def one(name, fields, data):
        pdf(prefix+name, [image(w, h, base+" "+fields, data)], size=im.size)
    mmr = fax(im)
    # TIFF's default photometry encodes 1 as the change to black.
    for name, k, opt, extra in [("g4", -1, 0, "/BlackIs1 true"), ("g3", 0, 0, "/Rows %d" % h),
                                ("g32", 2, 1, "/EndOfLine true"), ("align", 0, 4, "/EncodedByteAlign true")]:
        if large and k >= 0:
            continue
        data = mmr if k < 0 else fax(im, 3, opt)
        one(name, f"/Filter /CCITTFaxDecode /DecodeParms << /K {k} /Columns {w} {extra} >>", data)
    path = OUT / (prefix+"ink.png")
    im.save(path)
    jb = sp.check_output(["jbig2", "-p", "-d", path])
    def jbig(name, data, glob=b""):
        args = "/Filter /JBIG2Decode"
        images = []
        if glob:
            args += " /DecodeParms << /JBIG2Globals 6 0 R >>"
            images.append(stream("", glob))
        pdf(prefix+name, [image(w, h, base+" "+args, data)] + images, size=im.size)
        stem = OUT / (prefix+name)
        stem.with_suffix(".jb2").write_bytes(data)
        cmd = ["jbig2dec", "-e", "-o", stem.with_suffix(".pbm")]
        if glob:
            stem.with_suffix(".sym").write_bytes(glob)
            cmd.append(stem.with_suffix(".sym"))
        sp.run(cmd+[stem.with_suffix(".jb2")], check=True)
    jbig("generic", jb)
    if large:
        return
    info = segment(1, 48, struct.pack(">4IBH", w, h, 0, 0, 0, 0))
    region = struct.pack(">4IB", w, h, 0, 0, 0)
    jbig("mmr", info+segment(2, 38, region+b"\1"+mmr))
    jbig("refine", info+segment(2, 38, region+b"\1"+mmr)+segment(
        3, 42, region+b"\1"+(bytes(range(255))*9)[:2088]+b"\xff\xac"))
    pattern = b"\1\1\1\0\0\0\1"+fax(Image.frombytes("1", (2, 1), b"\x40"))
    grid = struct.pack(">B4IHH", 1, w, h, 0, 0, 256, 0)
    jbig("halftone", info+segment(2, 16, pattern)+segment(3, 22, region+grid+mmr, b"\2"))
    stem = OUT / "dict"
    sp.run(["jbig2", "-s", "-p", "-b", stem, path, path], check=True)
    jbig("symbols", stem.with_suffix(".0000").read_bytes(), stem.with_suffix(".sym").read_bytes())


def main():
    y, x = np.indices((H, W))
    rgb = Image.fromarray(np.stack([x*2, y*3, x+y], -1).astype("uint8"))
    g = "/ColorSpace /DeviceGray /BitsPerComponent"
    r = "/ColorSpace /DeviceRGB /BitsPerComponent 8"
    c = "/ColorSpace /DeviceCMYK /BitsPerComponent 8"
    for name, im, fields in [("grey", rgb.convert("L"), g+" 8"), ("rgb", rgb, r),
                              ("adobe", rgb.convert("CMYK"), c+" /Decode [1 0 1 0 1 0 1 0]"),
                              ("cmyk", rgb.convert("CMYK"), c)]:
        data = encode(im, "JPEG", quality=94, subsampling=0)
        if name == "cmyk":
            data = encode(Image.merge("CMYK", [ImageOps.invert(ch) for ch in im.split()]), "JPEG", quality=94)
            data = data[:2]+data[18:]
        pdf(name, [image(W, H, fields+" /Filter /DCTDecode", data)])
    pdf("chain", [image(W, H, c+" /Filter [/FlateDecode /DCTDecode]", zlib.compress(data))])
    pdf("jpx", [image(W, H, "/Filter /JPXDecode", encode(rgb, "JPEG2000"))])
    for bits in [1, 2, 4, 8]:
        mask = (1 << bits)-1
        a = ((x//7+y//5) & mask).astype("uint8")
        def pack(v):
            return np.packbits(((v[:, :, None] >> np.arange(bits-1, -1, -1)) & 1).reshape(H, -1), axis=1)
        before = np.roll(a, 1, axis=1)
        before[:, 0] = 0
        b = pack(a)
        up = np.roll(b, 1, axis=0)
        up[0] = 0
        for pred, raw in [(2, pack((a-before) & mask)), (12, np.c_[np.full(H, 2, dtype="uint8"), b-up])]:
            fields = f"{g} {bits} /Filter /FlateDecode /DecodeParms << /Predictor {pred} /Columns {W} /BitsPerComponent {bits} >>"
            pdf(f"p{pred}-{bits}", [image(W, H, fields, zlib.compress(raw.tobytes()))])
        if bits == 2:
            palette = "[/Indexed /DeviceRGB 3 <001122 334455 667788 99aabb>]"
            pdf("palette", [image(W, H, f"/ColorSpace {palette} /BitsPerComponent 2 /Filter /FlateDecode", zlib.compress(b))])
    def flate(im, fields=r):
        return image(*im.size, fields+" /Filter /FlateDecode", zlib.compress(im.tobytes()))
    # Exercise byte filters with non-unit pixel strides and all five row types.
    for image_in, fields in [(rgb, r), (rgb.convert("CMYK"), c)]:
        samples = np.array(image_in, dtype=np.int16)
        channels = samples.shape[-1]
        left = np.zeros_like(samples)
        up = np.zeros_like(samples)
        corner = np.zeros_like(samples)
        left[:, 1:] = samples[:, :-1]
        up[1:] = samples[:-1]
        corner[1:] = left[:-1]
        guess = left + up - corner
        distance = np.stack([abs(guess-v) for v in (left, up, corner)])
        paeth = np.choose(distance.argmin(axis=0), [left, up, corner])
        filters = [np.zeros_like(samples), left, up, (left+up)//2, paeth]
        raw = bytearray()
        for row in range(H):
            mode = row % 5
            raw.append(mode)
            raw.extend((samples[row]-filters[mode][row]).astype("uint8").tobytes())
        for pred, data in [(15, raw), (2, (samples-left).astype("uint8").tobytes())]:
            params = f" /Filter /FlateDecode /DecodeParms << /Predictor {pred} /Columns {W} /Colors {channels} /BitsPerComponent 8 >>"
            pdf(f"colour-{channels}-{pred}", [image(W, H, fields+params, zlib.compress(data))])
    base = flate(rgb)
    pdf("process", [flate(rgb.convert("CMYK"), c)])
    pdf("icc", [flate(rgb, "/ColorSpace [/ICCBased 6 0 R] /BitsPerComponent 8"), stream("/N 3 /Alternate /DeviceRGB", ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes())])
    pdf("soft", [flate(rgb, r+" /SMask 6 0 R"), flate(rgb.convert("L"), g+" 8")])
    pdf("stencil", [flate(sheet(W, H), "/ImageMask true /BitsPerComponent 1")])
    pdf("turn", [base], attrs="/CropBox [3 5 123 165] /Rotate 90 /UserUnit 2")
    pdf("ocr", [base], f"q {W} 0 0 {H} 0 0 cm /I0 Do Q BT /F 12 Tf 3 Tr (hidden) Tj ET")
    pdf("words", [base], "BT /F 12 Tf 5 60 Td (visible) Tj ET q 50 0 0 50 0 0 cm /I0 Do Q")
    for name, cols in [("strips", 1), ("tiles", 3)]:
        images, draw = [], []
        for j in range(3):
            for i in range(cols):
                w, h = W//cols, H//3
                images.append(flate(rgb.crop((i*w, j*h, (i+1)*w, (j+1)*h))))
                draw.append(f"q {w} 0 0 {h} {i*w} {(2-j)*h} cm /I{len(images)-1} Do Q")
        pdf(name, images, " ".join(draw))
    for name, args in [("packed", ["--object-streams=generate"]),
                       ("rc4", ["--allow-weak-crypto", "--encrypt", "", "fixture", "40", "--"]),
                       ("aes", ["--encrypt", "", "fixture", "256", "--"])]:
        sp.run(["qpdf", *args, OUT/"tiles.pdf", OUT/(name+".pdf")], check=True)
    bilevel(sheet(W, H))
    for scale in (1, 2):
        bilevel(sheet(2480*scale, 3508*scale), True)
    for path in sorted(OUT.glob("*.pdf")):
        print(path.stem, path.stat().st_size)
        if not path.stem.startswith("a4-"):
            sp.run(["pdftoppm", "-singlefile", "-cropbox", "-r", "72", path, path.with_suffix("")], check=True)


if __name__ == "__main__":
    main()
