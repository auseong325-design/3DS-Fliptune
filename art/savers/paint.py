# SPDX-License-Identifier: MIT
"""Painting by distance: every shape is a field of signed distances (points of the screen, below 0 inside), the light comes from
the upper left, everything is drawn four times larger and brought down at the end. Small brush marks instead of clean gradients."""
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

K = 4
LIGHT = np.array([-.46, -.72, .52]) / np.linalg.norm([-.46, -.72, .52])


def hexa(v):
    return np.array([v >> 16 & 255, v >> 8 & 255, v & 255], np.float32) / 255


def norm(v):
    v = np.array(v, float)
    return v / np.linalg.norm(v)


class Field:
    """Middles of all points of a picture w x h, in points of the screen."""
    def __init__(s, w, h, x0=0, y0=0):
        s.w, s.h = w, h
        s.y, s.x = np.mgrid[0:h * K, 0:w * K].astype(np.float32)
        s.x = (s.x + .5) / K + x0
        s.y = (s.y + .5) / K + y0

    def box(s, x0, y0, x1, y1, r=0):
        r = min(r, (x1 - x0) / 2, (y1 - y0) / 2)
        a = np.abs(s.x - (x0 + x1) / 2) - (x1 - x0) / 2 + r
        b = np.abs(s.y - (y0 + y1) / 2) - (y1 - y0) / 2 + r
        return np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - r

    def disc(s, cx, cy, r):
        return np.hypot(s.x - cx, s.y - cy) - r

    def oval(s, cx, cy, rx, ry):
        a, b = (s.x - cx) / rx, (s.y - cy) / ry
        q = np.hypot(a, b)
        return (q - 1) * q / np.maximum(np.hypot(a / rx, b / ry), 1e-6)

    def line(s, x0, y0, x1, y1, r):
        dx, dy = x1 - x0, y1 - y0
        t = np.clip(((s.x - x0) * dx + (s.y - y0) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
        return np.hypot(s.x - x0 - t * dx, s.y - y0 - t * dy) - r

    def path(s, pts, r):
        d = s.x * 0 + 1e9
        for (a, b), (c, e) in zip(pts, pts[1:]):
            d = np.minimum(d, s.line(a, b, c, e, r))
        return d

    def shape(s, pts):
        """Any closed outline."""
        d, inside = s.x * 0 + 1e9, np.zeros(s.x.shape, bool)
        for (ax, ay), (bx, by) in zip(pts, pts[1:] + pts[:1]):
            d = np.minimum(d, s.line(ax, ay, bx, by, 0))
            hit = (ay > s.y) != (by > s.y)
            inside ^= hit & (s.x < (bx - ax) * (s.y - ay) / (by - ay if by != ay else 1e-9) + ax)
        return np.where(inside, -d, d)


def inside(d, soft=0.):
    """How much of a point lies inside: 0..1, over one point of the screen or `soft`."""
    return np.clip(.5 - d / max(soft, 1.0 / K * 1.6), 0, 1)


def normals(d, width, top=1.):
    """A rounded rim of `width` that falls away towards the outline, flat behind it. (.., 3)"""
    gy, gx = np.gradient(gaussian_filter(d, K * .35), 1 / K)
    n = np.maximum(np.hypot(gx, gy), 1e-3)
    t = np.clip(1 + d / width, 0, 1)                         # 0 on the flat part, 1 at the outline
    s = np.sin(t * np.pi / 2 * .94) * top
    return np.stack([gx / n * s, gy / n * s, np.sqrt(np.maximum(1 - s * s, 0))], -1)


def lit(n, around=.40, key=.72, gloss=0., power=24, light=LIGHT):
    """How bright a painted surface is. 1 is the plain colour."""
    k = np.clip(n @ light, 0, 1)
    h = norm(light + np.array([0, 0, 1]))
    return around + key * k / light[2] * .62 + gloss * np.clip(n @ h, 0, 1) ** power


def noise(shape, size, seed, stretch=(1, 1)):
    """Soft spots about `size` points wide, 0 in the middle, spread about 1."""
    g = np.random.default_rng(seed).standard_normal(shape)
    g = gaussian_filter(g, (size * K * stretch[1] / 2, size * K * stretch[0] / 2), mode='wrap')
    return (g / max(g.std(), 1e-9)).astype(np.float32)


class Layer:
    """Colours multiplied by opacity, four times as large as on the screen."""
    def __init__(s, f):
        s.f = f
        s.c = np.zeros((f.h * K, f.w * K, 3), np.float32)
        s.a = np.zeros((f.h * K, f.w * K, 1), np.float32)

    def put(s, colour, m):
        """Paint over what is there. `colour`: one colour or a picture, `m`: opacity."""
        m = m[..., None] if m.ndim == 2 else m
        s.c = s.c * (1 - m) + np.clip(colour, 0, 1) * m
        s.a = s.a * (1 - m) + m
        return s

    def mul(s, k, m=1.):
        """Make what is there darker (below 1) or brighter."""
        k = np.asarray(k)
        k = k[..., None] if k.ndim == 2 else k
        m = m[..., None] if getattr(m, 'ndim', 0) == 2 else m
        s.c = np.clip(s.c * (1 + (k - 1) * m), 0, s.a)
        return s

    def add(s, colour, m):
        s.c = np.clip(s.c + np.asarray(colour) * m[..., None] * s.a, 0, s.a)
        return s

    def shadow(s, d, dx, dy, blur, a, colour=(.05, .03, .08), only=None):
        """Of a shape on whatever lies here already."""
        m = gaussian_filter(inside(d), blur * K)
        m = np.roll(m, (round(dy * K), round(dx * K)), (0, 1)) * a
        if only is not None:
            m = m * only
        s.c = s.c * (1 - m[..., None]) + np.array(colour, np.float32) * m[..., None] * s.a
        return s

    def clear(s, m):
        s.c, s.a = s.c * (1 - m[..., None]), s.a * (1 - m[..., None])
        return s

    def done(s, scale=1):
        """(h, w, 4), 0..1, colours not multiplied."""
        q = K // scale
        v = np.concatenate([s.c, s.a], 2)
        v = v.reshape(v.shape[0] // q, q, v.shape[1] // q, q, 4).mean((1, 3))
        return np.concatenate([np.clip(v[..., :3] / np.maximum(v[..., 3:], 1e-4), 0, 1), v[..., 3:]], 2)


def soft(w, h, fn):
    """Opacity alone, from a function of -1..1, -1..1."""
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    return np.clip(fn((x + .5) / w * 2 - 1, (y + .5) / h * 2 - 1), 0, 1)


def show(a, path, z=2, back=(60, 64, 84)):
    b = np.array(back, np.float32) / 255
    if a.ndim == 2:
        a = np.concatenate([np.ones(a.shape + (3,)), a[..., None]], 2)
    c = a[..., :3] * a[..., 3:] + b * (1 - a[..., 3:])
    im = Image.fromarray((np.clip(c, 0, 1) * 255 + .5).astype(np.uint8))
    im.resize((im.width * z, im.height * z), 0).save(path)
