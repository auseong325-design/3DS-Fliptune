# SPDX-License-Identifier: MIT
"""Cut paper: outlines as scissors leave them, sheets with a pale cut edge, printed inks that do not quite fit, folds, shadows.

Everything is drawn at four times its size and brought down at the end. A `Pic` holds colours multiplied by opacity.
"""
import cv2
import numpy as np

K = 4
CORE = (253, 249, 240)      # the inside of the paper, seen where it is cut
DARK = (62, 38, 40)         # shadows on paper


def noise(w, h, size, seed):
    """Soft bumps `size` points wide, -1 to 1"""
    g = np.random.default_rng(seed)
    n = g.random((max(2, round(h / size)) + 1, max(2, round(w / size)) + 1), np.float32) * 2 - 1
    return cv2.resize(n, (w, h), interpolation=cv2.INTER_CUBIC)


def scissors(pts, seed=1, wander=.3, snip=8.0):
    """A closed outline cut by hand: short straight snips that wander a little. Corners stay where they are."""
    g, out = np.random.default_rng(seed), []
    pts = np.asarray(pts, float)
    for a, b in zip(pts, np.roll(pts, -1, 0)):
        d = b - a
        n = max(1, round(np.hypot(*d) / snip))
        side = np.array([-d[1], d[0]]) / max(np.hypot(*d), 1e-6)
        ts = [0] + [(i + g.uniform(-.25, .25)) / n for i in range(1, n)]
        out += [a + d * t + side * (g.uniform(-wander, wander) if n > 1 and t else 0) for t in ts]
    return np.array(out)


def ring(cx, cy, rx, ry=None, n=None):
    ry = rx if ry is None else ry
    n = n or max(10, round((rx + ry) * 1.1))
    a = np.arange(n) / n * 2 * np.pi
    return np.stack([cx + rx * np.cos(a), cy + ry * np.sin(a)], 1)


def box(x0, y0, x1, y1, r=0.0, n=5):
    """Corners may be rounded"""
    if r <= 0:
        return np.array([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], float)
    r = min(r, (x1 - x0) / 2, (y1 - y0) / 2)
    a = np.linspace(0, np.pi / 2, n)
    parts = [(x1 - r, y0 + r, -np.pi / 2), (x1 - r, y1 - r, 0), (x0 + r, y1 - r, np.pi / 2), (x0 + r, y0 + r, np.pi)]
    return np.concatenate([np.stack([cx + r * np.cos(a + o), cy + r * np.sin(a + o)], 1) for cx, cy, o in parts])


def turn(pts, deg, cx, cy):
    a = np.radians(deg)
    p = np.asarray(pts, float) - (cx, cy)
    return p @ np.array([[np.cos(a), np.sin(a)], [-np.sin(a), np.cos(a)]]) + (cx, cy)


def shift(m, dx, dy):
    """Moved by points of the screen (parts allowed)"""
    return cv2.warpAffine(m, np.float32([[1, 0, dx * K], [0, 1, dy * K]]), (m.shape[1], m.shape[0]), flags=cv2.INTER_LINEAR)


def blur(m, r):
    return cv2.GaussianBlur(m, (0, 0), max(.01, r * K))


class Pic:
    def __init__(s, w, h, seed=1):
        s.w, s.h, s.seed = w, h, seed
        s.rgb, s.a = np.zeros((h * K, w * K, 3), np.float32), np.zeros((h * K, w * K), np.float32)

    # masks
    def area(s, *outlines):
        m = np.zeros(s.a.shape, np.uint8)
        for p in outlines:
            cv2.fillPoly(m, [np.round((np.asarray(p, float) * K - .5) * 256).astype(np.int32)], 255, cv2.LINE_AA, 8)
        return m.astype(np.float32) / 255

    def lines(s, *paths, width=1.0):
        m = np.zeros(s.a.shape, np.uint8)
        for p in paths:
            q = np.round((np.asarray(p, float) * K - .5) * 256).astype(np.int32)
            cv2.polylines(m, [q], False, 255, max(1, round(width * K)), cv2.LINE_AA, 8)
        return m.astype(np.float32) / 255

    # laying things down
    def over(s, m, rgb, alpha=1.0):
        m = m * alpha
        c = np.asarray(rgb, np.float32) / 255
        s.rgb = s.rgb * (1 - m[..., None]) + c * m[..., None]
        s.a = s.a * (1 - m) + m
        return s

    def shadow(s, m, dx=1.0, dy=1.5, soft=1.0, dark=.34, inside=True):
        """What a sheet throws on the ones below it. `inside`: only on what is already there."""
        d = blur(shift(m, dx, dy), soft) * dark
        return s.over(d * s.a if inside else d, DARK)

    def sheet(s, m, rgb, edge=.62, thick=.14, drop=None):
        """A cut sheet: colour, pale edge towards the light (above, a little from the left), dark edge away from it"""
        if drop:
            s.shadow(m, *drop)
        c = np.broadcast_to(np.asarray(rgb, np.float32), (*m.shape, 3)).copy()
        lit = np.maximum(np.clip(m - shift(m, 0, 1), 0, 1), np.clip(m - shift(m, .7, 0), 0, 1) * .5) * edge
        low = np.maximum(np.clip(m - shift(m, 0, -.8), 0, 1), np.clip(m - shift(m, -.7, 0), 0, 1) * .7) * thick
        c = c * (1 - low[..., None])
        c += (np.asarray(CORE, np.float32) - c) * lit[..., None]
        return s.over(m, c)

    def ink(s, m, rgb, dx=0.0, dy=0.0, full=.94):
        """Printed on what is there: a little beside its place, and not quite even"""
        if dx or dy:
            m = shift(m, dx, dy)
        s.seed += 1
        n = noise(m.shape[1], m.shape[0], K * 1.3, s.seed) * .5 + noise(m.shape[1], m.shape[0], K * 9, s.seed + 99) * .5
        return s.over(np.clip(m * (full + n * .09), 0, 1) * s.a, rgb)

    def shade(s, m, by):
        """Darker (or lighter, above 1) where `m` is"""
        s.rgb *= (1 + (by - 1) * m)[..., None]
        np.minimum(s.rgb, s.a[..., None], out=s.rgb)
        return s

    def fold(s, a, b, deep=.16, wide=1.4):
        """A crease from a to b: a dark side, a lit side, a bright line where the ink has cracked"""
        d = np.subtract(b, a) / max(np.hypot(*np.subtract(b, a)), 1e-6)
        n = np.array([-d[1], d[0]])
        s.shade(blur(s.lines((a + n * wide * .7, b + n * wide * .7), width=wide), wide * .4), 1 - deep)
        return s.over(s.lines((a, b), width=.5) * s.a, CORE, .5)

    # out
    def out(s, scale=1, tooth=.07, seed=None):
        """The finished picture, colours not multiplied, 0 to 1, with the tooth of the paper"""
        k = K // scale
        p = np.concatenate([s.rgb, s.a[..., None]], 2)
        p = cv2.resize(p, (s.w * scale, s.h * scale), interpolation=cv2.INTER_AREA) if k > 1 else p
        a = p[..., 3:]
        c = np.where(a > 1e-3, p[..., :3] / np.maximum(a, 1e-3), 0)
        c = c * (1 + grain(s.w * scale, s.h * scale, seed or s.seed, scale) * tooth)[..., None]
        return np.clip(np.concatenate([c, a], 2), 0, 1)

    def cast(s, soft=1.6, room=4):
        """The shadow of the whole, opacity only, `room` points larger on every side"""
        a = blur(np.pad(s.a, room * K), soft)
        return cv2.resize(a, (s.w + 2 * room, s.h + 2 * room), interpolation=cv2.INTER_AREA)


def grain(w, h, seed, scale=1):
    """The tooth of paper, about -.5 to .5: single points, some larger, a few fibres"""
    g = np.random.default_rng(seed + 7000)
    n = g.random((h, w), np.float32) - .5
    if scale > 1:
        n = cv2.GaussianBlur(n, (0, 0), .55 * scale / 2) * 1.7
    f = np.zeros((h, w), np.float32)
    for _ in range(w * h // (260 * scale * scale)):
        x, y, a, l = g.uniform(0, w), g.uniform(0, h), g.uniform(0, np.pi), g.uniform(2, 6) * scale
        q = np.round(np.array([(x, y), (x + np.cos(a) * l, y + np.sin(a) * l)]) * 256).astype(np.int32)
        cv2.polylines(f, [q], False, float(g.choice((-.5, .6))), 1, cv2.LINE_AA, 8)
    return n * .92 + noise(w, h, 3 * scale, seed + 1) * .16 + f * .4


def scatter(n=64, rounds=24):
    """Thresholds 0 to 1 that never clump: white noise with its slow waves taken out again and again. Fits together at its sides."""
    f = np.hypot(np.fft.fftfreq(n)[:, None], np.fft.fftfreq(n)[None])
    high = 1 - np.exp(-(f / .28) ** 2)
    m = np.random.default_rng(3).random((n, n))
    for _ in range(rounds):
        m = np.fft.ifft2(np.fft.fft2(m) * high).real
        m = (np.argsort(np.argsort(m, None)).reshape(n, n) + .5) / n ** 2
    return m


def settle(a, mask=scatter()):
    """To the 16 steps the chip keeps of each colour. The steps are mixed point by point like the grain of paper: lighter and
    darker, with the hue as near as it gets, not red and green side by side."""
    h, w = a.shape[:2]
    t = np.tile(mask, (h // 64 + 1, w // 64 + 1))[:h, :w, None]
    grey = np.array([.3, .59, .11])
    v = np.clip(a[..., :3], 0, 1) * 15
    low = np.minimum(np.floor(v + 1e-6), 14)
    light = v @ grey + t[..., 0] - .5
    best, cost = low, np.full((h, w), np.inf)
    for up in np.ndindex(2, 2, 2):
        c = low + up
        off = c - v
        k = (c @ grey - light) ** 2 + ((off - (off @ grey)[..., None]) ** 2 @ grey)
        best, cost = np.where((k < cost)[..., None], c, best), np.minimum(k, cost)
    o = np.floor(a[..., 3:] * 15 + np.where(a[..., 3:] < 1, 1 - t, 0) + 1e-6)
    return np.clip(np.concatenate([best, o], 2) / 15, 0, 1)


def pale(a, tint):
    """White and cream paper as light and dark alone, 256 steps of it: `tint` gives it its colour when it is drawn"""
    grey = np.array([.3, .59, .11])
    light = np.clip(a[..., :3] @ grey / (np.array(tint) / 255 @ grey), 0, 1)
    return np.stack([light, light, light, a[..., 3]], 2)


def paste(under, over, x, y, alpha=1.0):
    """Puts a finished picture on another one"""
    h, w = over.shape[:2]
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, under.shape[1]), min(y + h, under.shape[0])
    if x1 <= x0 or y1 <= y0:
        return under
    o, u = over[y0 - y:y1 - y, x0 - x:x1 - x], under[y0:y1, x0:x1]
    a = o[..., 3:] * alpha
    ua = u[..., 3:]
    na = a + ua * (1 - a)
    u[..., :3] = np.where(na > 1e-4, (o[..., :3] * a + u[..., :3] * ua * (1 - a)) / np.maximum(na, 1e-4), 0)
    u[..., 3:] = na
    return under
