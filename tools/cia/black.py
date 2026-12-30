#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Author both black launch planes. Output is the artwork archive, not an installable logo.

Tools: yellows8/ctr-logobuilder 3f69b644 and yellows8/darctool 724a985b on PATH.
Usage: python3 tools/cia/black.py <output directory>
"""
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def black_tile():
    # 16 x 16 solid black RGB565. One colour is invariant under the tile swizzle.
    texels = bytes(16 * 16 * 2)
    return texels + struct.pack("<4sHHIII4sIHHII", b"CLIM", 0xFEFF, 20, 0x02020000,
                                len(texels)+40, 1, b"imag", 16, 16, 16, 5, len(texels))


def layouts(path):
    for name in ("anim", "blyt", "timg"):
        (path/name).mkdir(parents=True, exist_ok=True)
    for side in ("top", "bottom"):
        (path/"timg"/f"black_{side}.bclim").write_bytes(black_tile())
    subprocess.run(["ctr-logobuilder", "--dirpath=planes", "--bottomtex=black_bottom.bclim",
                    "--toptex=black_top.bclim", "--bottomtexcoords=320,240,0,0,0",
                    "--toptexcoords=400,240,0,0,0"], check=True, cwd=path.parent)


def make(out):
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        root = Path(t)
        layouts(root/"planes")
        subprocess.run(["darctool", "--build", "black.darc", "planes"], check=True, cwd=root)
        data = (root/"black.darc").read_bytes()
        if data[:4] != b"darc" or struct.unpack_from("<I", data, 12)[0] != len(data):
            raise ValueError("DARC size")
        (root/"readback").mkdir()
        subprocess.run(["darctool", "--extract", "black.darc", "readback"], check=True, cwd=root)
        def files(path):
            return {p.relative_to(path).as_posix(): p.read_bytes() for p in path.rglob("*") if p.is_file()}
        pages = files(root/"planes")
        if len(pages) != 10 or pages != files(root/"readback"):
            raise ValueError("launch archive did not round-trip")
        for side, screen, width in (("bottom", "D", 320), ("top", "U", 400)):
            tile = pages[f"timg/black_{side}.bclim"]
            layout = pages[f"blyt/NintendoLogo_{screen}_00.bclyt"]
            if (tile != black_tile() or layout[:4] != b"CLYT" or f"black_{side}.bclim".encode() not in layout
                    or struct.pack("<ff", width, 240) not in layout):
                raise ValueError(side)
        (out/"black.darc").write_bytes(data)
        for name, value in pages.items():
            dest = out/name
            dest.parent.mkdir(exist_ok=True)
            dest.write_bytes(value)
        print(f"{len(data)} bytes. Black 400x240 and 320x240. Artwork only, requires HOME authentication.")


if __name__ == "__main__":
    make(Path(sys.argv[1]).resolve())
