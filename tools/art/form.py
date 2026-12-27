# SPDX-License-Identifier: MIT
"""Solid things from numbers: outlines, plates with holes, turned parts, tubes, bevelled blocks. Centimetres, y up, z towards the eye.

A Mesh is a list of triangles with 12 numbers for each corner: place 3, normal 3, uv 2, colour 3, gloss 1.

    lid = block(4.6, 8.8, .9, .22, uv)              # a body with round upright edges and a bevel all round
    wire = tube(points, .04, 6, uv)                  # along any path, open or closed
    whole = shade(lid + wire, [lid, wire])           # folds and corners get darker, once and for all
    whole = weld(whole)                              # before `shade`: no pinholes where a short edge meets a long one
    assert not leaks(whole)                          # no way to look at the back of anything
    into(group, 'LID', whole)                        # into the pack"""
import math
import numpy as np
from scipy.spatial import Delaunay

WHITE = (1., 1., 1.)


def T(x=0., y=0., z=0.):
    m = np.eye(4)
    m[:3, 3] = x, y, z
    return m


def R(axis, deg):
    c, s, m = math.cos(math.radians(deg)), math.sin(math.radians(deg)), np.eye(4)
    i, j = {'x': (1, 2), 'y': (2, 0), 'z': (0, 1)}[axis]
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = -s, s
    return m


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Mesh:
    def __init__(self, t=None):
        self.t = np.zeros((0, 3, 12)) if t is None else t

    def __add__(self, o):
        return Mesh(np.concatenate([self.t, o.t]))

    def at(self, m):
        t = self.t.copy()
        t[..., :3] = t[..., :3] @ m[:3, :3].T + m[:3, 3]
        t[..., 3:6] = unit(t[..., 3:6] @ np.linalg.inv(m[:3, :3]))
        if np.linalg.det(m[:3, :3]) < 0:
            t = t[:, ::-1]
        return Mesh(t)

    def face(self, p, uv, n=None, rgb=WHITE, gloss=.5):
        """Three or four corners, counter-clockwise from outside. `n`: one normal, one for each corner, or from the corners."""
        p = np.asarray(p, float)
        flat = unit(np.cross(p[1] - p[0], p[-1] - p[0]))
        n = np.broadcast_to(flat if n is None else unit(n), p.shape)
        c = np.concatenate([p, n, np.broadcast_to(np.asarray(uv, float), (len(p), 2)), np.broadcast_to(rgb, p.shape),
                            np.full((len(p), 1), float(gloss))], 1)
        t = [c[[0, 1, 2]]] + ([c[[0, 2, 3]]] if len(p) == 4 else [])
        t = [q for q in t if np.linalg.norm(np.cross(q[1, :3] - q[0, :3], q[2, :3] - q[0, :3])) > 1e-7]
        if t:
            self.t = np.concatenate([self.t, t])
        return self


def rounded(w, h, r, k=4, x=0., y=0.):
    """Outline of a rounded rectangle and the direction outwards in each point, counter-clockwise from the right"""
    p, n = [], []
    for cx, cy, a0 in ((w / 2 - r, h / 2 - r, 0), (r - w / 2, h / 2 - r, 90), (r - w / 2, r - h / 2, 180), (w / 2 - r, r - h / 2, 270)):
        for i in range(k + 1):
            a = math.radians(a0 + 90 * i / k)
            p.append((x + cx + r * math.cos(a), y + cy + r * math.sin(a)))
            n.append((math.cos(a), math.sin(a)))
    return np.array(p), np.array(n)


def circle(r, k, x=0., y=0., a0=0.):
    a = a0 + np.arange(k) * 2 * math.pi / k
    return np.stack([x + r * np.cos(a), y + r * np.sin(a)], 1)


def inside(poly, q):
    a, b, q = np.asarray(poly), np.roll(poly, -1, 0), np.asarray(q)[:, None]
    up = (a[None, :, 1] > q[..., 1]) != (b[None, :, 1] > q[..., 1])
    d = np.where(up, b[None, :, 1] - a[None, :, 1], 1)
    x = a[None, :, 0] + (q[..., 1] - a[None, :, 1]) * (b[None, :, 0] - a[None, :, 0]) / d
    return (up & (q[..., 0] < x)).sum(1) % 2 == 1


def area(p):
    x, y = np.asarray(p).T
    return .5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def dense(p, step):
    """Points on the long sides of an outline, so that a triangulation keeps to it"""
    out = []
    for a, b in zip(p, np.roll(p, -1, 0)):
        n = max(1, math.ceil(np.linalg.norm(b - a) / step - 1e-6))
        out += [a + (b - a) * i / n for i in range(n)]
    return np.array(out)


def triangles(outline, holes=(), step=1.5):
    """A flat piece with holes as well-shaped triangles: points (n, 2) and numbers (m, 3), counter-clockwise"""
    outline = np.asarray(outline, float)
    want = area(outline) - sum(area(h) for h in holes)
    for fine in (step, step * .7, step * .5, step * .35, step * .2, step * .12, step * .07):
        rim = [dense(np.asarray(q, float), fine) for q in (outline, *holes)]
        lo, hi = outline.min(0), outline.max(0)
        nx, ny = (max(1, round((hi - lo)[i] / step)) for i in (0, 1))
        g = np.array([(lo[0] + (hi[0] - lo[0]) * (i + .5) / nx, lo[1] + (hi[1] - lo[1]) * (j + .5) / ny) for i in range(nx) for j in range(ny)])
        g = g[inside(outline, g) & ~np.any([inside(h, g) for h in holes], 0)] if holes else g[inside(outline, g)]
        r = np.concatenate(rim)
        g = g[np.linalg.norm(g[:, None] - r[None], axis=2).min(1) > step * .4] if len(g) else g
        p = np.concatenate([r, g])
        t = Delaunay(p).simplices
        c = p[t].mean(1)
        keep = inside(outline, c)
        for h in holes:
            keep &= ~inside(h, c)
        t = t[keep]
        e1, e2 = p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]
        a = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]
        t = np.where(a[:, None] < 0, t[:, ::-1], t)[np.abs(a) > 1e-9]
        if abs(np.abs(a).sum() / 2 - want) < 1e-4 * want:
            return p, t
    raise ValueError(f'the outline is not kept: {np.abs(a).sum() / 2} instead of {want}')


def plate(outline, z, up, uv, holes=(), step=1.5, puff=0., rgb=WHITE, gloss=.5):
    """A flat piece at height z. `puff` leans the normals outwards towards the rim, so that light wanders over it."""
    p, t = triangles(outline, holes, step)
    mid, half = (p.max(0) + p.min(0)) / 2, (p.max(0) - p.min(0)) / 2
    q = (p - mid) / half
    n = unit(np.stack([puff * q[:, 0] ** 3, puff * q[:, 1] ** 3, np.full(len(p), float(up))], 1))
    c = np.concatenate([p, np.full((len(p), 1), z), n, np.array([uv(*v) for v in p]), np.broadcast_to(rgb, (len(p), 3)),
                        np.full((len(p), 1), float(gloss))], 1)
    return Mesh(c[t if up > 0 else t[:, ::-1]])


def wall(p, n, z0, z1, uv, close=True, inward=False, n0=0., n1=0., q=None, rgb=WHITE, gloss=.5):
    """From the outline `p` at z0 to `q` (or the same) at z1 > z0, seen from outside. n0, n1: how much the normals look along z.
    uv(i, t): place in the texture of outline point i (up to len) at the foot (t 0) and the head (1)."""
    m, q = Mesh(), p if q is None else q
    k = len(p)
    for i in range(k if close else k - 1):
        j = (i + 1) % k
        c = [(*p[i], z0), (*p[j], z0), (*q[j], z1), (*q[i], z1)]
        s = -1. if inward else 1.
        nn = [(*(s * n[i]), n0), (*(s * n[j]), n0), (*(s * n[j]), n1), (*(s * n[i]), n1)]
        w = [uv(i, 0.), uv(i + 1, 0.), uv(i + 1, 1.), uv(i, 1.)]
        if inward:
            c, nn, w = c[::-1], nn[::-1], w[::-1]
        m.face(c, w, nn, rgb, gloss)
    return m


def box(w, h, d, uv=(0, 0), **k):
    m, x, y, z = Mesh(), w / 2, h / 2, d / 2
    for f in ([(-x, -y, z), (x, -y, z), (x, y, z), (-x, y, z)], [(x, -y, z), (x, -y, -z), (x, y, -z), (x, y, z)],
              [(-x, -y, -z), (-x, -y, z), (-x, y, z), (-x, y, -z)], [(-x, y, z), (x, y, z), (x, y, -z), (-x, y, -z)],
              [(-x, -y, -z), (x, -y, -z), (x, -y, z), (-x, -y, z)], [(x, -y, -z), (-x, -y, -z), (-x, y, -z), (x, y, -z)]):
        m.face(f, uv, **k)
    return m


def turned(profile, k, uv, hard=(), a0=0., **s):
    """A part from the lathe: (radius, z) from the back to the front along its outside. `hard`: numbers of points with a sharp edge.
    uv(i, t, x, y): segment i of the profile, t around 0..1, and the place."""
    m, p = Mesh(), np.asarray(profile, float)
    d = np.diff(p, axis=0)
    f = unit(np.stack([d[:, 1], -d[:, 0]], 1))
    ang = a0 + np.arange(k + 1) * 2 * math.pi / k
    for i in range(len(d)):
        lo = f[i] if i == 0 or i in hard else unit(f[i - 1] + f[i])
        hi = f[i] if i == len(d) - 1 or i + 1 in hard else unit(f[i] + f[i + 1])
        for j in range(k):
            c, n, w = [], [], []
            for (r, z), q, a, t in ((p[i], lo, ang[j], j / k), (p[i], lo, ang[j + 1], (j + 1) / k), (p[i + 1], hi, ang[j + 1], (j + 1) / k), (p[i + 1], hi, ang[j], j / k)):
                x, y = r * math.cos(a), r * math.sin(a)
                c.append((x, y, z))
                n.append((q[0] * math.cos(a), q[0] * math.sin(a), q[1]))
                w.append(uv(i, t, x, y))
            if p[i][0] < 1e-6:
                c, n, w = (v[1:] for v in (c, n, w))
            elif p[i + 1][0] < 1e-6:
                c, n, w = (v[:3] for v in (c, n, w))
            m.face(c, w, n, **s)
    return m


def hits(o, d, tri, far):
    """How near the first triangle lies on each ray, `far` if there is none"""
    a, e1, e2 = (v.astype(np.float32) for v in (tri[:, 0], tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]))
    out = np.empty(len(o), np.float32)
    for q in range(0, len(o), 1500):
        dd, oo = d[q:q + 1500, None].astype(np.float32), o[q:q + 1500, None].astype(np.float32)
        h = np.cross(dd, e2[None])
        det = (e1[None] * h).sum(2)
        inv = 1 / np.where(np.abs(det) < 1e-9, 1e12, det)
        s = oo - a[None]
        u = (s * h).sum(2) * inv
        c = np.cross(s, e1[None])
        v = (dd * c).sum(2) * inv
        t = (e2[None] * c).sum(2) * inv
        out[q:q + 1500] = np.where((u >= 0) & (v >= 0) & (u + v <= 1) & (t > .004), t, far).min(1)
    return out


def shade(mesh, around, reach=1.6, rays=48, deep=.85, only=None):
    """Darkens corners and folds: how much of the sky each corner sees past `around` (meshes in the same place), worked into its
    colour once and for all. `only(corners)`: which corners take part."""
    c = mesh.t.reshape(-1, 12)
    k = np.round(c[:, :6], 3)
    _, first, back = np.unique(k, axis=0, return_index=True, return_inverse=True)
    v, n = c[first, :3], unit(c[first, 3:6])
    s = unit(np.cross(np.where(np.abs(n[:, 1:2]) < .9, (0, 1, 0), (1, 0, 0)), n))
    t = np.cross(n, s)
    tri = np.concatenate([m.t[..., :3] for m in around])
    hit = np.zeros(len(v))
    for i in range(rays):
        r, a = math.sqrt((i + .5) / rays), i * 2.399963
        d = s * r * math.cos(a) + t * r * math.sin(a) + n * math.sqrt(1 - r * r)
        hit += 1 - np.minimum(hits(v + n * .012 + d * .006, d, tri, reach) / reach, 1)
    o = 1 - deep * hit / rays
    o = o[back.ravel()]
    if only is not None:
        o = np.where(only(c), o, 1)
    out = c.copy()
    out[:, 8:11] *= o[:, None]
    out[:, 11] *= .3 + .7 * o
    return Mesh(out.reshape(-1, 3, 12))


def ball(r, k, rows, uv, lo=-90., hi=90., **s):
    """A ball, or a part of one between two heights in degrees. uv(i, t, x, y) as in `turned`"""
    a = np.radians(np.linspace(lo, hi, rows + 1))
    p = np.stack([r * np.cos(a), r * np.sin(a)], 1)
    p[np.abs(p[:, 0]) < 1e-6, 0] = 0
    return turned(p, k, uv, **s)


def pushed(p, n, by):
    """An outline moved inwards, with the directions outwards of its points"""
    return np.asarray(p, float) - np.asarray(n, float) * by


def outward(p):
    """The direction outwards in each point of a counter-clockwise outline"""
    d = unit(np.roll(p, -1, 0) - p)
    n = np.stack([d[:, 1], -d[:, 0]], 1)
    return unit(n + np.roll(n, 1, 0))


def solid(p, n, z0, z1, bevel, front, back, side, step=1.5, puff=0., holes=(), **s):
    """An outline with thickness and a round edge to both faces (bevel in two steps, so that it catches the light).
    front(x, y), back(x, y), side(i, t): places in the texture; t from 0 (back) to 1 (front) over the whole edge."""
    c, q = 1 - math.sqrt(.5), pushed(p, n, bevel)
    m = plate(q, z1, 1, front, holes, step, puff, **s)
    m += plate(q[::-1] * (-1, 1), -z0, 1, lambda x, y: back(-x, y), [h[::-1] * (-1, 1) for h in holes], step, puff, **s).at(R('y', 180))
    whole = z1 - z0
    rows = [(bevel, z0, -.95), (bevel * c, z0 + bevel * c, -.7), (0, z0 + bevel, 0), (0, z1 - bevel, 0), (bevel * c, z1 - bevel * c, .7), (bevel, z1, .95)]
    for (a, za, na), (b, zb, nb) in zip(rows, rows[1:]):
        if zb - za > 1e-6:
            f = lambda i, t, za=za, zb=zb: side(i, (za + (zb - za) * t - z0) / whole)
            m += wall(pushed(p, n, a), n, za, zb, f, n0=na * 1.4, n1=nb * 1.4, q=pushed(p, n, b), **s)
    return m


def block(w, h, d, r, uv, bevel=.06, k=4, step=1.5, puff=0., **s):
    """A moulded body, the middle in the origin: upright edges with radius r, a bevel all round. uv(face, x, y): face is 'front', 'back' or
    'side' (there x runs around from 0 to 1, y over the thickness)"""
    p, n = rounded(w, h, r, k)
    m = len(p)
    return solid(p, n, -d / 2, d / 2, bevel, lambda x, y: uv('front', x, y), lambda x, y: uv('back', x, y), lambda i, t: uv('side', i / m, t), step, puff, **s)


def tube(path, r, k, uv, closed=False, ends=True, **s):
    """Round stuff along a path: wire, cord, springs, handles. `r`: one radius, or one for each point. uv(t, a): along the path and
    around it, 0..1. It does not twist where the path bends."""
    p = np.asarray(path, float)
    n, r = len(p), np.broadcast_to(np.asarray(r, float), (len(p),))
    d = unit(np.roll(p, -1, 0) - np.roll(p, 1, 0)) if closed else unit(np.gradient(p, axis=0))
    u = unit(np.cross(d[0], (0, 0, 1) if abs(d[0][2]) < .9 else (1, 0, 0)))
    us = [u]
    for i in range(1, n):                               # carried along
        u = unit(u - d[i] * (u @ d[i]))
        us.append(u)
    turn = 0.
    if closed:                                          # what is left over at the end is spread over the whole
        last = unit(u - d[0] * (u @ d[0]))
        turn = math.atan2(np.cross(last, us[0]) @ d[0], last @ us[0])
    a = np.arange(k + 1) * 2 * math.pi / k
    ring, norm = [], []
    for i in range(n + (1 if closed else 0)):
        j, b = i % n, a + turn * i / n
        u = us[j] if i < n else unit(us[-1] - d[0] * (us[-1] @ d[0]))
        v = np.cross(d[j], u)
        q = u * np.cos(b)[:, None] + v * np.sin(b)[:, None]
        ring.append(p[j] + q * r[j]), norm.append(q)
    m, rows = Mesh(), len(ring) - 1
    long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([p, p[:1]]) if closed else p, axis=0), axis=1))])
    long = long / long[-1]
    for i in range(rows):
        for j in range(k):
            m.face([ring[i][j], ring[i][j + 1], ring[i + 1][j + 1], ring[i + 1][j]], [uv(long[i], j / k), uv(long[i], (j + 1) / k), uv(long[i + 1], (j + 1) / k), uv(long[i + 1], j / k)],
                   [norm[i][j], norm[i][j + 1], norm[i + 1][j + 1], norm[i + 1][j]], **s)
    if ends and not closed:
        for i, way in ((0, -1), (n - 1, 1)):
            for j in range(k):
                c = [p[i], ring[i][j], ring[i][j + 1]]
                m.face(c if way > 0 else c[::-1], [uv(long[i], .5)] * 3, d[i] * way, **s)
    return m


def weld(mesh, near=2e-4):
    """Where a corner lies on the long side of a neighbour, single points flash through while the thing moves: the picture chip rounds
    both sides for itself. Cuts the neighbour there."""
    t = [q for q in mesh.t[::-1]]                           # the order stays: what covers most was drawn first
    v = np.unique(np.round(mesh.t[..., :3].reshape(-1, 3), 5), axis=0)
    out = []
    while t:
        q = t.pop()
        for i in range(3):
            a, b = q[i], q[(i + 1) % 3]
            d = b[:3] - a[:3]
            k = (v - a[:3]) @ d / max(d @ d, 1e-12)
            far = np.linalg.norm(v - a[:3] - k[:, None] * d, axis=1)
            on = np.flatnonzero((far < near) & (k * np.linalg.norm(d) > 5 * near) & ((1 - k) * np.linalg.norm(d) > 5 * near))
            if len(on):
                j = on[np.abs(k[on] - .5).argmin()]
                m = a + (b - a) * k[j]
                m[:3] = v[j]
                m[3:6] = unit(m[3:6])
                c = q[(i + 2) % 3]
                t += [np.stack([m, b, c]), np.stack([a, m, c])]
                break
        else:
            out.append(q)
    return Mesh(np.array(out))


def leaks(mesh, ways=60, m=26, tell=6):
    """Rays from all sides at the whole thing: those that first meet the back of a surface have found a hole. Returns the worst as
    (place, direction, triangle); an empty list is what you want. Clear parts (glass) stay out of `mesh`."""
    tri = mesh.t[..., :3]
    lo, hi = tri.reshape(-1, 3).min(0), tri.reshape(-1, 3).max(0)
    far = np.linalg.norm(hi - lo) * 2 + 1
    g, bad = np.random.default_rng(3), []
    a, e1, e2 = tri[:, 0], tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]
    nn = np.cross(e1, e2)
    for i in range(ways):
        z = 1 - 2 * (i + .5) / ways
        d = np.array([math.sqrt(1 - z * z) * math.cos(i * 2.399963), math.sqrt(1 - z * z) * math.sin(i * 2.399963), z])
        h = np.cross(d, e2)
        det = (e1 * h).sum(1)
        inv = 1 / np.where(np.abs(det) < 1e-12, 1e18, det)
        for o in np.array_split(lo + (hi - lo) * g.random((m * m, 3)) - d * far, 8):
            s = o[:, None] - a[None]
            u = (s * h[None]).sum(2) * inv
            c = np.cross(s, e1[None])
            v = (c * d).sum(2) * inv
            t = (c * e2[None]).sum(2) * inv
            t = np.where((u >= -1e-7) & (v >= -1e-7) & (u + v <= 1 + 1e-7) & (t > 0), t, np.inf)
            k = t.argmin(1)
            met = np.isfinite(t[np.arange(len(o)), k])
            bad += [(np.round(o[j] + d * t[j, k[j]], 3), np.round(d, 2), int(k[j])) for j in np.flatnonzero(met & ((nn[k] * d).sum(1) > 1e-9))]
    return bad[:tell]


def into(group, name, mesh, glass=False):
    """Into a `pack.Group`"""
    t = np.arange(len(mesh.t) * 3).reshape(-1, 3)
    group.mesh(name, mesh.t.reshape(-1, 12), t[:0] if glass else t, t if glass else t[:0])


if __name__ == '__main__':
    at = lambda *a: (0, 0)
    a = np.linspace(0, 2 * math.pi, 40, endpoint=False)
    spring = np.stack([np.cos(a * 3), np.sin(a * 3), a * .4], 1)
    for name, m in dict(block=block(4.6, 8.8, .9, .6, at), ball=ball(1.5, 16, 8, at), wire=tube(spring, .1, 7, at), ring=tube(np.stack([np.cos(a) * 2, np.sin(a) * 2, a * 0], 1), .2, 8, at, closed=True),
                        frame=solid(*rounded(6, 4, .5), -.2, .2, .05, at, at, at)).items():
        t = m.t[..., :3]
        n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        out = (n[:, None] * m.t[..., 3:6]).sum(2)
        print(f'{name:6} {len(t):5} triangles, {len(leaks(m))} leaks, {(out < -1e-9).sum()} normals inwards, volume {(t[:, 0] * n).sum() / 6:.3f}')
