# SPDX-License-Identifier: MIT
"""Writes assets/demo.ftg: made-up covers (textures 0 to 23) and a plain box and room, for pictures and tests on the PC. Not part
of the app."""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / 'tools')]
import covers
import pack
import stand

g = pack.Group('demo')
for name, _, im in covers.all_covers():
    g.texture(name, im, fmt='rgb565')
stand.add(g)
g.save()
