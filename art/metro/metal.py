# SPDX-License-Identifier: MIT
"""Shared finishes and five-dot printing for the receiver and its controls."""
import numpy as np
from PIL import Image

GOLD, WHITE = '#ffb24d', '#fff1cc'


def grain(w, h, base, seed, strength=2.1):
    """Powder coat. The press leaves short streaks along the long axis."""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[:h, :w]
    z = rng.normal(0, strength, (h, w)) + rng.normal(0, strength * .52, (h, 1))
    z += 4 - 5 * y / h - 3 * x / w + 5 * np.exp(-((x + .8 * y - 82) / 74) ** 2)
    return Image.fromarray(np.clip(np.array(base) + z[..., None], 0, 255).astype('uint8'))


def cut(d, box, k, c):
    x, y, u, v = box
    d.polygon([(x + k, y), (u - k, y), (u, y + k), (u, v - k),
               (u - k, v), (x + k, v), (x, v - k), (x, y + k)], c)


def recess(d, box, k=3, glass='#16141e'):
    x, y, u, v = box
    cut(d, (x, y, u, v + 1), k, '#666675')
    cut(d, box, k, '#080912')
    cut(d, (x + 1, y + 2, u - 1, v - 1), max(0, k - 1), '#33303c')
    cut(d, (x + 2, y + 3, u - 2, v - 2), max(0, k - 2), glass)


def screw(d, x, y):
    d.ellipse((x-3, y-3, x+3, y+4), '#61616a')
    d.ellipse((x-3, y-3, x+3, y+3), '#0c0c16')
    d.ellipse((x-2, y-2, x+2, y+2), '#6e7079')
    d.line((x-1, y-2, x+1, y-2), '#c2bfb8')
    d.line((x-1, y, x+1, y), '#171724')
    d.line((x, y-1, x, y+1), '#171724')


# Five high, the lettering on the mould and the scale.
PRINT = {
    '0': ('111','101','101','101','111'), '1': ('010','110','010','010','111'),
    '2': ('111','001','111','100','111'), '3': ('111','001','111','001','111'),
    '4': ('101','101','111','001','001'), '5': ('111','100','111','001','111'),
    '6': ('111','100','111','101','111'), '7': ('111','001','010','010','010'),
    '8': ('111','101','111','101','111'), '9': ('111','101','111','001','111'),
    'F': ('111','100','110','100','100'), 'M': ('10001','11011','10101','10001','10001')
}


def print_on(d, x, y, s, c, scale=1):
    for ch in s:
        for j, row in enumerate(PRINT[ch]):
            for i, value in enumerate(row):
                if value == '1':
                    a, b = x+i*scale, y+j*scale
                    d.rectangle((a, b, a+scale-1, b+scale-1), c)
        x += scale * (1 + len(PRINT[ch][0]))
