# SPDX-License-Identifier: MIT
"""Tabular numerals for the clock drums, date cards and the dial.

Each entry starts at the first point on the outline. Pairs are straight runs,
six coordinates a cubic Bezier. The remaining closed contours are counters.
One coherent silhouette survives the dark hinge across the centre of each leaf.
"""
from functools import lru_cache

import numpy as np
from PIL import Image, ImageDraw


# A 50 x 84 drawing grid. Round letters overshoot the flat tops and bottoms.
# Horizontal strokes are lighter. The numeral 1 has a rising flag and a low foot;
# the insides of 3 and 8 are drawn separately from the outsides of the bowls.
ZERO = (
    ((25, 0), (42, 0, 49.5, 12.2, 49.5, 33), (49.5, 51),
     (49.5, 72.1, 41.8, 84, 25, 84), (8.2, 84, .5, 72.1, .5, 51), (.5, 33),
     (.5, 12.2, 8, 0, 25, 0)),
    ((25, 10.2), (15.4, 10.2, 12.5, 18.1, 12.5, 33.8), (12.5, 50.2),
     (12.5, 65.9, 15.4, 73.8, 25, 73.8), (34.6, 73.8, 37.5, 65.9, 37.5, 50.2),
     (37.5, 33.8), (37.5, 18.1, 34.6, 10.2, 25, 10.2)),
)

ONE = (
    ((5.5, 15.2), (13.7, 11.1, 19.8, 6.9, 24.7, 1), (34.2, 1), (34.2, 73.1),
     (45.5, 73.1), (45.5, 83), (8.3, 83), (8.3, 73.1), (22.1, 73.1), (22.1, 17.4),
     (18.6, 20.7, 13.4, 23.7, 9.1, 25.6)),
)

TWO = (
    ((.6, 23.5), (2.1, 8.7, 11.4, 0, 25.4, 0), (40.2, 0, 48.7, 8.8, 48.7, 22.5),
     (48.7, 34.9, 42.9, 42.5, 30.1, 54.8), (18, 66.5),
     (15.9, 68.6, 14.2, 70.7, 13.6, 72.5), (49.6, 72.5), (49.6, 83), (.55, 83),
     (.55, 78.8), (.55, 68.6, 5.4, 62.2, 13.7, 54), (23.9, 43.9),
     (32.8, 35.1, 36.8, 30.1, 36.8, 22.2), (36.8, 14.7, 32.8, 10.1, 25.3, 10.1),
     (17.3, 10.1, 13.5, 15.2, 12.1, 25.2)),
)

THREE = (
    ((1.7, 19.8), (4.6, 6.8, 13.3, 0, 25.6, 0), (39.7, 0, 48.1, 8.2, 48.1, 21.6),
     (48.1, 30.2, 44, 36.5, 36.6, 39.8), (45.2, 42.7, 49.8, 49.3, 49.8, 59.9),
     (49.8, 74.5, 40.2, 84, 24.9, 84), (11.3, 84, 2.3, 76.7, .2, 62.8),
     (11.5, 60.2), (13.2, 69.2, 17.6, 73.8, 25.1, 73.8),
     (33, 73.8, 37.7, 68.6, 37.7, 59.6), (37.7, 50.1, 32.6, 45.5, 22.4, 45.5),
     (16.1, 45.5), (16.1, 35.6), (22.4, 35.6),
     (31.7, 35.6, 36.3, 30.8, 36.3, 22.1), (36.3, 14.6, 32.2, 10, 25.3, 10),
     (18.8, 10, 14.5, 14.8, 12.7, 22.5)),
)

FOUR = (
    ((0, 54.2), (27.9, 1), (41, 1), (41, 54.3), (49.8, 54.3), (49.8, 64.2),
     (41, 64.2), (41, 83), (29.7, 83), (29.7, 64.2), (0, 64.2)),
    ((10.7, 54.3), (29.7, 54.3), (29.7, 17.2), (29.45, 17.2)),
)

FIVE = (
    ((5.4, 1), (46.4, 1), (46.4, 11.4), (15.5, 11.4), (13.8, 33.2),
     (17.1, 30.1, 21.5, 28.3, 27.2, 28.3), (41.6, 28.3, 49.7, 38.6, 49.7, 54.8),
     (49.7, 72.9, 40.1, 84, 24.6, 84), (11.4, 84, 2.1, 76.6, .3, 63.2),
     (11.7, 60.8), (13.2, 69.1, 17.3, 73.9, 24.6, 73.9),
     (33.1, 73.9, 37.7, 67.3, 37.7, 55.6), (37.7, 43.7, 33.1, 38, 24.5, 38),
     (18.8, 38, 15.2, 40.5, 12.3, 45.7), (2, 44.2)),
)

SIX = (
    ((48.7, 18.1), (46.1, 6.3, 38.8, 0, 26.5, 0), (8.6, 0, .3, 14.3, .3, 43.4),
     (.3, 71.7, 7.5, 84, 25.7, 84), (40.4, 84, 49.8, 73, 49.8, 56.5),
     (49.8, 40.7, 41.6, 30.4, 28.3, 30.4), (21.1, 30.4, 15.9, 33.5, 12.1, 38.4),
     (12.6, 18.5, 17, 10, 26.2, 10), (32.2, 10, 35.6, 12.8, 37.5, 20.4)),
    ((25.3, 40.4), (17.4, 40.4, 12.8, 46.8, 12.8, 56.4),
     (12.8, 67.3, 17.7, 74, 25.6, 74), (33.3, 74, 38, 67.3, 38, 56.8),
     (38, 46.7, 33.6, 40.4, 25.3, 40.4)),
)

SEVEN = (
    ((.5, 1), (49.5, 1), (49.5, 10.5), (31.3, 40, 25.6, 58, 24, 83), (11.2, 83),
     (12.8, 57.5, 20.8, 34.9, 36.8, 11.8), (.5, 11.8)),
)

EIGHT = (
    ((25, 0), (38.9, 0, 47.7, 8.4, 47.7, 21.2), (47.7, 29.6, 44.1, 35.7, 36.9, 39.9),
     (45.6, 44.4, 50, 51, 50, 60.8), (50, 75, 40.4, 84, 25, 84),
     (9.6, 84, 0, 75, 0, 60.8), (0, 51, 4.4, 44.4, 13.1, 39.9),
     (5.9, 35.7, 2.3, 29.6, 2.3, 21.2), (2.3, 8.4, 11.1, 0, 25, 0)),
    ((25, 9.7), (17.9, 9.7, 13.8, 14.3, 13.8, 21.6), (13.8, 28.4, 17.1, 32.3, 25, 35.7),
     (32.9, 32.3, 36.2, 28.4, 36.2, 21.6), (36.2, 14.3, 32.1, 9.7, 25, 9.7)),
    ((25, 44.7), (15.8, 48.4, 11.8, 53, 11.8, 60.7), (11.8, 69.2, 16.8, 74.2, 25, 74.2),
     (33.2, 74.2, 38.2, 69.2, 38.2, 60.7), (38.2, 53, 34.2, 48.4, 25, 44.7)),
)


def path(outline):
    points = [outline[0]]
    for command in outline[1:]:
        if len(command) == 2:
            points.append(command)
            continue
        x0, y0 = points[-1]
        x1, y1, x2, y2, x3, y3 = command
        for i in range(1, 49):
            v = i / 48
            u = 1 - v
            points.append((u**3*x0 + 3*u*u*v*x1 + 3*u*v*v*x2 + v**3*x3,
                           u**3*y0 + 3*u*u*v*y1 + 3*u*v*v*y2 + v**3*y3))
    return np.array(points, dtype=np.float64)


@lru_cache(maxsize=32)
def figure(ch, w, h):
    """An opacity mask referenced to pixel centres. 9 shares the terminal and counter of 6."""
    if ch == '9':
        return figure('6', w, h)[::-1, ::-1].copy()
    contours = [ZERO, ONE, TWO, THREE, FOUR, FIVE, SIX, SEVEN, EIGHT][int(ch)]
    k = 16
    mask = Image.new('L', (w*k, h*k))
    pen = ImageDraw.Draw(mask)
    for n, contour in enumerate(contours):
        p = path(contour) * (w*k / 50, h*k / 84)
        pen.polygon([tuple(q) for q in np.floor(p).astype(int)], fill=0 if n else 255)
    return np.asarray(mask.resize((w, h), Image.Resampling.BOX), np.float32) / 255


def number(text, w, h, gap):
    """A centred dial inscription with matching side bearings."""
    parts = [figure(c, w, h) for c in text]
    return np.concatenate([np.pad(a, ((0, 0), (0, gap if i+1 < len(parts) else 0)))
                           for i, a in enumerate(parts)], 1)


if __name__ == '__main__':
    import sys
    rows = [np.concatenate([np.pad(figure(c, w, h), 4) for c in '0123456789'], 1)
            for w, h in ((50, 84), (34, 50), (11, 17))]
    im = np.concatenate([np.pad(r, ((0, 0), (0, rows[0].shape[1] - r.shape[1]))) for r in rows])
    im = Image.fromarray((im * 220 + 16).clip(0, 255).astype(np.uint8))
    im.resize((im.width * 2, im.height * 2), Image.Resampling.NEAREST).save(sys.argv[1])
