# SPDX-License-Identifier: MIT
"""Run scans.py, then cargo run -p ft-books --example scan -- shots/scans/*.pdf.
Check against Pillow and jbig2dec. Poppler's page edges can be resampled even at 72 dpi."""
from io import BytesIO
import zlib

import numpy as np
from PIL import Image, ImageOps

from scans import OUT, W, H, sheet


def reference(name):
    y, x = np.indices((H, W))
    rgb = Image.fromarray(np.stack([x*2, y*3, x+y], -1).astype("uint8"))
    if name in ("generic", "mmr", "refine", "halftone", "symbols"):
        return Image.open(OUT / (name+".pbm")).convert("RGB"), 0
    if name in ("g3", "g32", "align", "g4", "stencil"):
        mono = sheet(W, H).convert("RGB")
        return (mono if name in ("g4", "stencil") else ImageOps.invert(mono)), 0
    if name.startswith(("p2-", "p12-")):
        bits = int(name[-1])
        mask = (1 << bits)-1
        return Image.fromarray((((x//7+y//5) & mask)*(255//mask)).astype("uint8")).convert("RGB"), 0
    if name == "palette":
        i = (x//7+y//5) & 3
        return Image.fromarray((i[:, :, None]*51+[0, 17, 34]).astype("uint8")), 0
    if name == "turn":
        return rgb.crop((3, 6, 123, 166)).transpose(Image.Transpose.ROTATE_270).resize((320, 240), Image.Resampling.NEAREST), 0
    if name == "soft":
        return Image.composite(rgb, Image.new("RGB", rgb.size, "white"), rgb.convert("L")), 0
    if name in ("adobe", "cmyk", "rgb", "grey", "chain"):
        b = (OUT / (name+".pdf")).read_bytes().split(b"5 0 obj\n")[1].split(b"stream\n", 1)[1]
        im = Image.open(BytesIO(zlib.decompress(b) if name == "chain" else b))
        if name in ("chain", "cmyk"):
            im = Image.merge("CMYK", [ImageOps.invert(c) for c in im.split()])
        return im.convert("RGB"), 3
    return rgb, 0


def check_large(path):
    width = int(path.stem.split("-")[1])
    height = width * 3508 // 2480
    # Use a full reference bitmap only on the PC.
    mono = np.array(sheet(width, height), dtype=np.uint8)
    w, h = 603, 853
    x = (np.arange(w+1) * width + w-1) // w
    y = np.arange(h+1) * height // h
    total = np.add.reduceat(mono, x[:-1], axis=1, dtype=np.int32)
    total = np.add.reduceat(total, y[:-1], axis=0)
    count = np.diff(y)[:, None] * np.diff(x)
    ref = (total*255 + count//2) // count
    if path.stem.endswith("generic"):
        ref = 255 - ((count-total)*255 + count//2) // count
        pbm = np.array(Image.open(path.with_suffix(".pbm")), dtype=np.uint8)
        assert np.array_equal(pbm, mono)
    actual = np.fromfile(path.with_suffix(".rgb"), dtype=np.uint8).reshape(h, w, 3)
    changed = np.any(actual != ref[:, :, None], axis=-1).sum()
    print(path.stem, "changed", changed)
    assert changed == 0



if __name__ == "__main__":
    bad = []
    for path in sorted(OUT.glob("*.pdf")):
        name = path.stem
        if name.startswith("a4-"):
            check_large(path)
            continue
        if name in ("aes", "rc4"):
            continue
        ref, limit = reference(name)
        actual = np.fromfile(path.with_suffix(".rgb"), dtype=np.uint8).reshape(ref.height, ref.width, 3)
        delta = np.abs(np.asarray(ref).astype(int) - actual)
        print(name, "changed", np.any(delta, axis=-1).sum(), "max", delta.max(), "mean", round(delta.mean(), 4))
        if delta.max() > limit:
            bad.append(name)
    assert not bad, bad
