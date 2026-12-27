# SPDX-License-Identifier: GPL-3.0-only
"""Run with python3 art/pc/test_pocket.py. Collect the sprites before atlas packing."""
from pathlib import Path
import runpy
import sys
from unittest.mock import patch

from PIL import Image

here = Path(__file__).resolve().parent
sys.path[:0] = [str(here), str(here.parents[1] / 'tools')]
import measure
import pack
import pocket


def check():
    sizes = []
    pictures = []
    resize = Image.Image.resize

    def record(im, size, *args, **kwargs):
        # Pillow may call itself with premultiplied channels.
        if im.mode == 'RGBA':
            sizes.append(tuple(size))
        return resize(im, size, *args, **kwargs)

    def sprite(group, name, im, **kwargs):
        if name == 'POCKET':
            pictures.append(im)

    with patch.object(pack.Group, 'save'), patch.object(pack.Group, 'sprite', sprite), \
            patch.object(Image.Image, 'resize', record):
        runpy.run_path(str(here / 'make.py'))
    consoles = measure.consoles()
    assert len(pictures) == len(consoles) == 6
    # No second pass through the filter after the holes and camera are drawn.
    assert sizes[-6:] == [tuple(pocket.Drawing(c).size) for c in consoles], sizes
    c = consoles[0]
    drawing = pocket.Drawing(c)
    assert len(c['speakers']) == 2 and len(pocket.holes(c)) == 5
    for centre in c['speakers']:
        x, y = drawing.at(*centre)
        for dx, dy in pocket.holes(c):
            at = (round(x - .5) + dx, round(y - .5) + dy)
            assert max(pictures[0].getpixel(at)[:3]) < 32, at


if __name__ == '__main__':
    check()
