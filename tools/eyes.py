#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""How deep a toy is on the upper screen, from what each eye sees (`cargo run -p ft-view --example toy <id> eyes`):

    python tools/eyes.py <id> [id …]     numbers, and shots/eyes.png: red and cyan for each

Points between the eyes with the slider at the top and `depth` at 4 (the first setting is 2: half of it): behind the glass is more
than 0, in front of it less. Comfortable is up to 14 behind and 6 in front on this screen (0.19 mm a point); what is read stays
within 5. Two numbers for the picture (the nearest and the farthest twentieth) and two for the middle, where the thing lies."""
import sys
from pathlib import Path
import cv2
import numpy as np

ROOT = Path(__file__).resolve().parents[1]
rows = []
for name in sys.argv[1:]:
    both = cv2.imread(str(ROOT / 'shots' / name / 'eyes.png'))
    left, right = both[:240], both[240:480]
    grey = [cv2.cvtColor(e, cv2.COLOR_BGR2GRAY) for e in (left, right)]
    # where a place of the left eye lies for the right one: more to the right is farther away
    find = cv2.StereoSGBM_create(-24, 48, 7, P1=8 * 49, P2=32 * 49, uniquenessRatio=12, speckleWindowSize=60, speckleRange=1)
    d = -find.compute(*grey).astype(float) / 16
    d[d > 23.5] = np.nan
    good = d[8:232, 32:368]
    mid = d[70:170, 120:280]
    q = lambda a: [round(float(v), 1) for v in np.nanpercentile(a, [5, 95])]
    print(f'{name:10} all {q(good)}  middle {q(mid)}  mean {np.nanmean(mid):.1f}')
    red = np.dstack([right[..., 0], right[..., 1], left[..., 2]])
    rows.append(np.hstack([left, red]))
cv2.imwrite(str(ROOT / 'shots/eyes.png'), np.vstack(rows))
