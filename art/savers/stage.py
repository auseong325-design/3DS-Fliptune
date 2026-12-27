# SPDX-License-Identifier: MIT
"""What the savers share: the table in front of the theme's room, soft shadows, letters' ground."""
from paint import *


def table():
    """Boards seen from the front, grey: the theme gives the colour, the lamp is worked in by the app. Top edge is the far one."""
    w, h = 416, 54
    f = Field(w, h)
    t = f.y / h
    v = np.full(f.x.shape, .80, np.float32)
    # grain runs across and gets denser with the distance
    far = np.interp(t.ravel(), [0, 1], [0, 1]).reshape(t.shape) ** 1.6
    g = np.random.default_rng(5)
    rows = gaussian_filter(g.standard_normal((700, w * K // 8 + 1)), (1.6, 7))
    rows = rows / rows.std()
    fine = gaussian_filter(g.standard_normal((1400, w * K // 8 + 1)), (.8, 5))
    fine = fine / fine.std()
    ix = f.x * K / 8
    wave = 3.5 * np.sin(f.x / 61 + 1.3) + 2.2 * np.sin(f.x / 23)
    look = lambda a, y: a[np.clip(y, 0, a.shape[0] - 1).astype(int), np.clip(ix, 0, a.shape[1] - 1).astype(int)]
    v += .050 * look(rows, far * 620 + wave + 20) + .028 * look(fine, far * 1300 + wave * 2 + 20)
    for y, a in ((17.5, .30), (38, .38)):                    # seams between the boards
        v -= a * np.exp(-((f.y - y) / .55) ** 2)
        v += .10 * np.exp(-((f.y - y - 1.3) / .6) ** 2)
    v *= .70 + .34 * t
    v *= 1 - .75 * np.exp(-f.y / 1.6)                        # where it goes under the wall
    l = Layer(f)
    l.put(np.repeat(np.clip(v, 0, 1)[..., None], 3, 2), np.ones(v.shape))
    return l.done()


def spot():
    return soft(64, 64, lambda x, y: np.clip(1 - np.hypot(x, y), 0, 1) ** 1.35 * (1.6 - .6 * np.clip(1 - np.hypot(x, y), 0, 1)))


def add(g):
    g.sprite('TABLE', table(), fmt='l8')
    g.sprite('SPOT', spot(), fmt='a8')
