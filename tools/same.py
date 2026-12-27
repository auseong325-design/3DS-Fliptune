# SPDX-License-Identifier: MIT
"""Are the pictures of two folders the same?   python tools/same.py shots/before shots/cassette"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image
a, b = map(Path, sys.argv[1:3])
other = 0
for p in sorted(a.glob('*.png')):
    x, y = (np.asarray(Image.open(d / p.name).convert('RGB')).astype(int) for d in (a, b))
    n = -1 if x.shape != y.shape else int((x != y).any(2).sum())
    if n:
        other += 1
        print(f'{p.name}: ' + ('another size' if n < 0 else f'{n} points, by at most {abs(x - y).max()}'))
print(f'{other} pictures differ')
