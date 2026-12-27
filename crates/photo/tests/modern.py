#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Synthetic conformance and damaged files. Build --release -p ft-photo --example points first."""
import os
import subprocess
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageCms
from io import BytesIO
import struct

output = Path("shots/photo").resolve()
pairs = []
target = Path(os.environ["CARGO_TARGET_DIR"])
root = target / "points"
root.mkdir(exist_ok=True)
os.chdir(root)
trials = int(sys.argv[1]) if len(sys.argv) > 1 else 1000


def run(*args):
    subprocess.run(args, stdout=subprocess.DEVNULL, check=True, timeout=120)


def verify(stem, ext, w, h, damaged=0):
    src = f"{stem}.{ext}"
    if ext == "avif":
        run("avifdec", "-c", "dav1d", src, "reference.png")
    else:
        run("djxl", src, "reference.png", "--num_threads=1", "--quiet")
    ref = Image.open("reference.png").convert("RGBA")
    flat = Image.new("RGB", ref.size, "white")
    flat.paste(ref, mask=ref.getchannel("A"))
    run(target / "release/examples/points", str(w), str(h), "46137344" if w > 96 else "3000000", str(damaged), src)
    got = Path(src + ".out").read_bytes()
    assert len(got) == w * h * 3 and ref.size == (w, h)
    if w == 96:
        pairs.append((src, flat, Image.frombytes("RGB", ref.size, got)))
    delta = [abs(a - b) for a, b in zip(got, flat.tobytes())]
    mean = sum(delta) / len(delta)
    print(src, "max", max(delta), "mean", round(mean, 5), "mutated", damaged, flush=True)
    if stem == "lossless":
        assert max(delta) == 0
    elif ext == "avif":
        assert max(delta) <= 1
    else:
        assert mean < 2


for w, h in [(96, 64), (640, 480), (1000, 1000), (2000, 1500)]:
    im = Image.new("RGB", (w, h))
    im.putdata([((x * 255 // w + y // 24 * 16) % 256, y * 255 // h, (x // 20 * 17 + y // 18 * 17) % 256)
                for y in range(h) for x in range(w)])
    im.save(f"{w}.png")
    if w == 96:
        im.save("source.jpg", subsampling=0)
        im.putalpha(Image.linear_gradient("L").resize(im.size))
        im.save("alpha.png")
av = ["avifenc", "-s", "9", "-j", "1"]
xl = ["cjxl", "-j", "1"]
for stem in ["96", "alpha", "640", "1000", "2000"]:
    run(*av, "-y", "444", stem + ".png", stem + ".avif")
    run(*xl, "-e", "3", stem + ".png", stem + ".jxl")
run(*av, "--lossless", "96.png", "lossless.avif")
run(*av, "-g", "2x2", "640.png", "grid.avif")
run(*xl, "-e", "3", "source.jpg", "jpeg.jxl")
run(*xl, "-d", "0", "96.png", "lossless.jxl")
for ext in ["avif", "jxl"]:
    for stem in ["96", "alpha", "lossless"]:
        verify(stem, ext, 96, 64, trials)
    verify("640", ext, 640, 480)
    verify("1000", ext, 1000, 1000)
verify("grid", "avif", 640, 480)
verify("jpeg", "jxl", 96, 64, trials)

# Independent full canvases for modern_frames, including unequal durations.
a = Image.new("RGB", (96, 64), "red")
b = Image.new("RGB", (96, 64), "blue")
a.save("red.png")
b.save("blue.png")
a.save("sequence.png", save_all=True, append_images=[b], duration=[120, 180], loop=0)
run(*av, "-k", "1", "--timescale", "1000", "--duration", "120", "red.png", "--duration", "180", "blue.png", "seq.avif")
run(*xl, "-d", "0", "sequence.png", "seq.jxl")

# Change only the three primaries and tone curves, then compare with LittleCMS.
def colors():
    for kind, mat in [
        ("p3", ((.515102,.291965,.157153),(.241182,.692236,.066581),(-.001049,.041881,.784378))),
        ("adobe", ((.609756,.205240,.149224),(.311124,.625656,.063220),(.019481,.060890,.744839)))
    ]:
        srgb = ImageCms.createProfile("sRGB")
        icc = bytearray(ImageCms.ImageCmsProfile(srgb).tobytes())
        for i in range(int.from_bytes(icc[128:132], "big")):
            off = 132 + 12 * i
            tag, start, length = struct.unpack_from(">4sII", icc, off)
            if tag in (b"rXYZ", b"gXYZ", b"bXYZ"):
                c = b"rgb".index(tag[0])
                struct.pack_into(">iii", icc, start + 8, *(round(r[c]*65536) for r in mat))
            if tag.endswith(b"TRC") and kind == "adobe":
                struct.pack_into(">4sIII", icc, start, b"para", 0, 0, 144128)
        profile = ImageCms.ImageCmsProfile(BytesIO(icc))
        im = Image.new("RGB", (96,64), (180,100,50))
        for ext in ("png","jpg","webp"):
            im.save(kind+"."+ext, icc_profile=bytes(icc), lossless=True, quality=98, subsampling=0)
        run(*av, "--lossless", kind+".png", kind+".avif")
        run(*xl, "-d", "0", kind+".png", kind+".jxl")
        for ext in ("png","jpg","webp","avif","jxl"):
            path = kind+"."+ext
            ref = ImageCms.profileToProfile(Image.open(path) if ext=="jpg" else im,profile,srgb)
            run(target / "release/examples/points", "96", "64", "3000000", "0", path)
            result = Path(path+".out").read_bytes()
            err = max(abs(a-b) for a,b in zip(result,ref.tobytes()))
            print(path, "LittleCMS max", err, flush=True)
            if ext == "webp":
                pairs.append((path, ref, Image.frombytes("RGB", ref.size, result)))
            assert len(result) == 96 * 64 * 3 and err <= 1

colors()

# Native resolution, left reference, right Fliptune. No player UI is simulated.
output.mkdir(exist_ok=True, parents=True)
for lang, title in (("en", "Reference       Fliptune"), ("ko", "기준 그림        플립튠")):
    font = Path(os.environ.get("FT_KOREAN_FONT", "NanumGothic.ttf"))
    if lang == "ko" and not font.exists():
        continue
    face = ImageFont.truetype(str(font), 12) if font.exists() else ImageFont.load_default()
    sheet = Image.new("RGB", (660, 338), "#fbf9f3")
    draw = ImageDraw.Draw(sheet)
    for i, (label, ref, got) in enumerate(pairs):
        x, y = 8 + 220 * (i % 3), 10 + 109 * (i // 3)
        draw.text((x, y), label, font=face, fill="#282018")
        left, right = title.split("    ", 1)
        draw.text((x, y + 16), left, font=face, fill="#514535")
        draw.text((x + 99, y + 16), right.strip(), font=face, fill="#514535")
        sheet.paste(ref, (x, y + 36))
        sheet.paste(got, (x + 99, y + 36))
    sheet.save(output / f"pictures2-{lang}.png")

# Check the display transform independently of avifdec's optional auto-rotation.
run(*av, "--lossless", "--crop", "8,6,80,48", "--irot", "1", "--imir", "1", "96.png", "turn.avif")
run(target / "release/examples/points", "80", "80", "3000000", "0", "turn.avif")
rotated = Image.open("96.png").crop((8, 6, 88, 54)).transpose(Image.Transpose.ROTATE_90)
assert Path("turn.avif.out").read_bytes() == rotated.transpose(Image.Transpose.FLIP_LEFT_RIGHT).tobytes()

# Enable with cargo build -p ft-photo --features ft-image/avif-high --release --example points.
if os.environ.get("FT_HIGH"):
    for depth in (10, 12):
        name = f"wide{depth}.avif"
        run(*av, "-y", "444", "-d", str(depth), "96.png", name)
        run("avifdec", "-c", "dav1d", "-d", "8", name, "wide.png")
        run(target / "release/examples/points", "96", "64", "3000000", "0", name)
        ref = Image.open("wide.png").convert("RGB").tobytes()
        got = Path(name + ".out").read_bytes()
        assert len(ref) == len(got) and max(abs(a - b) for a, b in zip(ref, got)) <= 3

run(*av, "-y", "420", "96.png", "sub.avif")
run("avifdec", "-c", "dav1d", "sub.avif", "sub.png")
run(target / "release/examples/points", "96", "64", "3000000", "0", "sub.avif")
got = Path("sub.avif.out").read_bytes()
ref = Image.open("sub.png").convert("RGB").tobytes()
diff = [abs(a - b) for a, b in zip(ref, got)]
print("4:2:0", max(diff), sum(diff)/len(diff))
assert len(ref) == len(got) and sum(diff)/len(diff) < 1

exif = Image.Exif()
exif[274] = 6
Image.open("96.png").save("rotation.jpg", subsampling=0, quality=96, exif=exif)
run(*xl, "-e", "3", "rotation.jpg", "rotation.jxl")
verify("rotation", "jxl", 64, 96)
