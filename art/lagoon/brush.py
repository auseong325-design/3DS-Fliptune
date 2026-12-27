# SPDX-License-Identifier: MIT
"""A canvas that is painted at four times its size and brought down. Shapes are distances in points of the screen (inside is
negative), so edges, rims, inner shade and soft shadows all come from the same outline."""
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom

K = 4


def rgb(c):
    """0x1C8CB4 or (r, g, b) or an array, as floats"""
    if isinstance(c, (int, np.integer)):
        c = (c >> 16 & 255, c >> 8 & 255, c & 255)
    c = np.asarray(c, np.float32)
    return c / 255 if c.max(initial=0) > 1.001 else c


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(h, w, size, seed, wrap=False):
    """Soft uneven grey, -1 to 1, with spots about `size` points large"""
    r = np.random.default_rng(seed).standard_normal((h, w)).astype(np.float32)
    n = gaussian_filter(r, size / 2, mode='wrap' if wrap else 'reflect')
    return n / max(1e-6, np.abs(n).max())


class Canvas:
    def __init__(self, w, h, k=K):
        self.w, self.h, self.k = w, h, k
        self.c = np.zeros((h * k, w * k, 4), np.float32)            # colour times opacity
        y, x = np.mgrid[:h * k, :w * k].astype(np.float32)
        self.x, self.y = (x + .5) / k, (y + .5) / k

    # outlines
    def box(self, x0, y0, x1, y1, r=0):
        r = np.broadcast_to(np.asarray(r, np.float32), (4,))        # corners: top left, top right, bottom left, bottom right
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        dx, dy = self.x - cx, self.y - cy
        q = np.where(dy < 0, np.where(dx < 0, r[0], r[1]), np.where(dx < 0, r[2], r[3]))
        ax, ay = np.abs(dx) - (x1 - x0) / 2 + q, np.abs(dy) - (y1 - y0) / 2 + q
        return np.hypot(np.maximum(ax, 0), np.maximum(ay, 0)) + np.minimum(np.maximum(ax, ay), 0) - q

    def ball(self, cx, cy, rx, ry=None):
        ry = ry or rx
        p = np.hypot((self.x - cx) / rx, (self.y - cy) / ry)
        g = np.hypot((self.x - cx) / rx ** 2, (self.y - cy) / ry ** 2)
        return p * (p - 1) / np.maximum(g, 1e-6)

    def line(self, x0, y0, x1, y1, r):
        px, py, bx, by = self.x - x0, self.y - y0, x1 - x0, y1 - y0
        t = np.clip((px * bx + py * by) / max(bx * bx + by * by, 1e-9), 0, 1)
        return np.hypot(px - bx * t, py - by * t) - r

    def poly(self, pts, r=0):
        """Any closed shape, corners rounded by `r`"""
        p = np.asarray(pts, np.float32)
        d = np.full(self.x.shape, 1e9, np.float32)
        odd = np.zeros(self.x.shape, bool)
        for (ax, ay), (bx, by) in zip(p, np.roll(p, -1, 0)):
            ex, ey, wx, wy = bx - ax, by - ay, self.x - ax, self.y - ay
            t = np.clip((wx * ex + wy * ey) / max(ex * ex + ey * ey, 1e-9), 0, 1)
            d = np.minimum(d, np.hypot(wx - ex * t, wy - ey * t))
            up, dn = (ay <= self.y) & (by > self.y), (ay > self.y) & (by <= self.y)
            side = ex * wy - ey * wx
            odd ^= (up & (side > 0)) | (dn & (side < 0))
        return np.where(odd, -d, d) - r

    # paint
    def cover(self, d):
        return np.clip(.5 - d * self.k, 0, 1)

    def fade(self, a, b, y0, y1, bend=1):
        """A colour for every point: `a` at y0, `b` at y1"""
        t = np.clip((self.y - y0) / (y1 - y0), 0, 1)[..., None] ** bend
        a, b = (np.asarray(v, np.float32) if np.ndim(v) else rgb(v) for v in (a, b))
        return rgb(a) * (1 - t) + rgb(b) * t

    def ramp(self, stops, t):
        """`stops`: [(place, colour), ...]"""
        at = [s[0] for s in stops]
        c = np.stack([rgb(s[1]) for s in stops])
        return np.stack([np.interp(t, at, c[:, i]) for i in range(3)], -1).astype(np.float32)

    def paint(self, colour, mask, a=1.):
        """`mask`: 0 to 1, or an outline when it has values below 0"""
        m = np.asarray(mask, np.float32)
        m = (self.cover(m) if m.min(initial=0) < 0 else m) * a
        m = np.clip(m, 0, 1)[..., None]
        c = rgb(colour) if np.ndim(colour) < 2 else colour
        self.c[..., :3] = self.c[..., :3] * (1 - m) + c * m
        self.c[..., 3:] = self.c[..., 3:] * (1 - m) + m
        return self

    def shadow(self, d, soft, a, colour=0x003C64, dx=0, dy=0, ends=True):
        """`ends`: it has faded away where the picture ends, so that no edge is seen"""
        m = gaussian_filter(self.cover(d), soft * self.k / 2)
        if dx or dy:
            m = np.roll(m, (round(dy * self.k), round(dx * self.k)), (0, 1))
        if ends:
            side = np.minimum(np.minimum(self.x, self.w - self.x), np.minimum(self.y, self.h - self.y))
            m = m * step(0, min(3.5, soft), side)
        return self.paint(colour, m, a)

    def inner(self, d, wide, a, colour, dx=0, dy=0):
        """Shade along the inside of an outline, moved like a light from the other side"""
        m = 1 - gaussian_filter(np.roll(self.cover(d), (round(dy * self.k), round(dx * self.k)), (0, 1)), wide * self.k / 2)
        return self.paint(colour, m * self.cover(d), a)

    def rim(self, d, wide, a, colour):
        """A line of `wide` points just inside the outline"""
        return self.paint(colour, np.clip(self.cover(d) - self.cover(d + wide), 0, 1), a)

    def light(self, colour, mask, a=1.):
        """Adds light where something is painted already"""
        m = np.clip(mask * a, 0, 1)[..., None] * self.c[..., 3:]
        self.c[..., :3] = self.c[..., :3] + (self.c[..., 3:] - self.c[..., :3]) * m * rgb(colour)
        return self

    def cut(self, mask):
        self.c *= np.clip(mask, 0, 1)[..., None]
        return self

    def put(self, other, x=0, y=0):
        """Another picture (floats, h x w x 4, own size in fine points) on top"""
        h, w = other.shape[:2]
        x, y = round(x * self.k), round(y * self.k)
        d = self.c[y:y + h, x:x + w]
        a = other[..., 3:]
        d[...] = d * (1 - a) + np.concatenate([other[..., :3] * a, a], 2)
        return self

    def done(self):
        """Floats 0 to 1, colours not multiplied"""
        k = self.k
        c = self.c.reshape(self.h, k, self.w, k, 4).mean((1, 3))
        a = c[..., 3:]
        return np.concatenate([np.clip(c[..., :3] / np.maximum(a, 1e-5), 0, 1), np.clip(a, 0, 1)], 2)


def image(a):
    return Image.fromarray(np.round(np.clip(a, 0, 1) * 255).astype(np.uint8), {3: 'RGB', 4: 'RGBA'}[a.shape[2]])


def over(under, top, x=0, y=0, a=1., tint=None):
    """Puts a finished picture on another at whole points (for looking at)"""
    h, w = top.shape[:2]
    x, y = int(x), int(y)
    t = top if tint is None else top * np.append(rgb(tint), 1)
    x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + w, under.shape[1]), min(y + h, under.shape[0])
    if x1 > x0 and y1 > y0:
        t = t[y0 - y:y1 - y, x0 - x:x1 - x]
        d = under[y0:y1, x0:x1]
        m = t[..., 3:] * a
        d[..., :3] = d[..., :3] * (1 - m) + t[..., :3] * m
        if under.shape[2] == 4:
            d[..., 3:] = d[..., 3:] * (1 - m) + m
    return under
