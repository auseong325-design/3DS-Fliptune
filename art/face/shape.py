# SPDX-License-Identifier: MIT
"""Solid shapes out of triangles, with their inner shade worked out by rays. Right-handed; z is up here, y points away."""
import numpy as np


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Shape:
    """Triangles: place, normal, uv for every corner, colour and gloss."""

    def __init__(self):
        self.p, self.n, self.uv, self.c = [], [], [], []

    def tri(self, p, n, uv, c):
        p, n = np.array(p, float), np.array(n, float)
        cross = np.cross(p[1] - p[0], p[2] - p[0])
        if np.linalg.norm(cross) < 1e-7:
            return
        turn = [0, 1, 2] if cross @ n.sum(0) > 0 else [0, 2, 1]
        c = np.array(c, float)
        for to, of in ((self.p, p), (self.n, unit(n)), (self.uv, np.array(uv, float)), (self.c, c if c.ndim == 2 else np.tile(c, (3, 1)))):
            to.append(of[turn])

    def quad(self, p, n, uv, c):
        """Corners in the order 0 1 / 2 3, as in a letter Z."""
        c = np.array(c, float)
        c = c if c.ndim == 2 else np.tile(c, (4, 1))
        for t in ((0, 1, 2), (1, 3, 2)):
            self.tri([p[i] for i in t], [n[i] for i in t], [uv[i] for i in t], [c[i] for i in t])

    def strip(self, a, b, na, nb, uva, uvb, ca, cb=None, closed=False):
        """Between two rows of points. The uv rows of a closed strip have one entry more than the points."""
        m = len(a)
        cb = ca if cb is None else cb
        for i in range(m if closed else m - 1):
            j = (i + 1) % m
            self.quad((a[i], a[j], b[i], b[j]), (na[i], na[j], nb[i], nb[j]), (uva[i], uva[i + 1], uvb[i], uvb[i + 1]), (ca, ca, cb, cb))

    def fan(self, ring, n, uv, c, middle=None):
        """A flat face. With a middle its shade can differ from the edge."""
        m, n = len(ring), [n] * 3
        if middle is None:
            for i in range(1, m - 1):
                self.tri((ring[0], ring[i], ring[i + 1]), n, (uv(ring[0]), uv(ring[i]), uv(ring[i + 1])), c)
        else:
            for i in range(m):
                j = (i + 1) % m
                self.tri((middle, ring[i], ring[j]), n, (uv(middle), uv(ring[i]), uv(ring[j])), c)

    def box(self, lo, hi, uv, c, bevel=0., skip=()):
        """`skip`: sides nobody can see because something stands there, as (axis, sign)."""
        lo, hi = np.array(lo, float), np.array(hi, float)
        for axis in range(3):
            u, v = [k for k in range(3) if k != axis]
            for s in (-1, 1):
                if (axis, s) in skip:
                    continue
                n = np.zeros(3)
                n[axis] = s
                e = [bevel if (k, s2) not in skip else 0. for k, s2 in ((u, -1), (u, 1), (v, -1), (v, 1))]
                at = hi[axis] if s > 0 else lo[axis]
                pts = []
                for a, b in ((0, 0), (1, 0), (0, 1), (1, 1)):
                    q = np.zeros(3)
                    q[axis], q[u], q[v] = at, (hi[u] - e[1]) if a else lo[u] + e[0], (hi[v] - e[3]) if b else lo[v] + e[2]
                    pts.append(q)
                self.quad(pts, [n] * 4, [uv(q) for q in pts], c)
        if bevel:
            for axis in range(3):                               # the twelve edges, round to the light
                u, v = [k for k in range(3) if k != axis]
                for su in (-1, 1):
                    for sv in (-1, 1):
                        if (u, su) in skip or (v, sv) in skip:
                            continue
                        ends = [lo[axis] + (0 if (axis, -1) in skip else bevel), hi[axis] - (0 if (axis, 1) in skip else bevel)]
                        U, V = hi[u] if su > 0 else lo[u], hi[v] if sv > 0 else lo[v]
                        pts, ns = [], []
                        for at in ends:
                            for on_u in (True, False):
                                q, n = np.zeros(3), np.zeros(3)
                                q[axis] = at
                                q[u], q[v] = (U, V - sv * bevel) if on_u else (U - su * bevel, V)
                                n[u if on_u else v] = su if on_u else sv
                                pts.append(q), ns.append(n)
                        self.quad(pts, ns, [uv(q) for q in pts], c)
            for sx in (-1, 1):
                for sy in (-1, 1):
                    for sz in (-1, 1):
                        s = (sx, sy, sz)
                        if any((k, s[k]) in skip for k in range(3)):
                            continue
                        C = np.array([hi[k] if s[k] > 0 else lo[k] for k in range(3)])
                        pts, ns = [], []
                        for k in range(3):
                            q, n = C.copy(), np.zeros(3)
                            for m in range(3):
                                q[m] -= 0 if m == k else s[m] * bevel
                            n[k] = s[k]
                            pts.append(q), ns.append(n)
                        self.tri(pts, ns, [uv(q) for q in pts], c)

    def lathe(self, at, axis, profile, sides, uv, start=0.):
        """Turned parts. `profile`: (along the axis, radius, slope of the normal along the axis, across it, colour) in pairs, each pair
        one band. `uv(t, k, along)`: t from 0 to 1 around, k the number of the band."""
        axis = {'x': (0, 1, 2), 'y': (1, 2, 0), 'z': (2, 0, 1)}[axis]
        a = start + np.arange(sides + 1) / sides * 2 * np.pi
        def ring(d, r):
            q = np.zeros((sides + 1, 3))
            q[:, axis[0]], q[:, axis[1]], q[:, axis[2]] = d, r * np.cos(a), r * np.sin(a)
            return q
        for k in range(0, len(profile), 2):
            (d0, r0, nd0, nr0, c0), (d1, r1, nd1, nr1, c1) = profile[k:k + 2]
            t = np.arange(sides + 1) / sides
            self.strip(ring(d0, r0) + at, ring(d1, r1) + at, ring(nd0, nr0), ring(nd1, nr1),
                       [uv(q, k // 2, 0) for q in t], [uv(q, k // 2, 1) for q in t], c0, c1)

    def torus(self, at, big, small, n, k, uv, c, axis='x'):
        i0, i1, i2 = {'x': (0, 1, 2), 'z': (2, 0, 1)}[axis]
        def ring(i):
            a, b = i / n * 2 * np.pi, np.arange(k + 1) / k * 2 * np.pi
            q, m = np.zeros((k + 1, 3)), np.zeros((k + 1, 3))
            for v, r, e in ((q, big, small), (m, 0, 1)):
                v[:, i0], v[:, i1], v[:, i2] = e * np.sin(b), (r + e * np.cos(b)) * np.cos(a), (r + e * np.cos(b)) * np.sin(a)
            return q + at, m
        for i in range(n):
            (p, m), (q, o) = ring(i), ring(i + 1)
            self.strip(p, q, m, o, [uv(i / n, j / k) for j in range(k + 1)], [uv((i + 1) / n, j / k) for j in range(k + 1)], c)

    def add(self, other, turn=np.eye(3), move=(0, 0, 0)):
        for p, n, uv, c in zip(other.p, other.n, other.uv, other.c):
            self.p.append(p @ turn.T + move), self.n.append(n @ turn.T), self.uv.append(uv), self.c.append(c)
        return self

    def arrays(self):
        return np.array(self.p), np.array(self.n), np.array(self.uv), np.array(self.c)


def hits(origin, way, a, e1, e2, near=1e-3, far=1e9):
    """Distance to the first of the triangles for every ray, `far` when there is none."""
    out = np.full(len(origin), far, np.float32)
    for q in range(0, len(origin), 2048):
        o, d = origin[q:q + 2048, None], way[q:q + 2048, None]
        h = np.cross(d, e2[None])
        det = (e1[None] * h).sum(2)
        inv = 1 / np.where(np.abs(det) < 1e-9, 1e12, det)
        s = o - a[None]
        u = (s * h).sum(2) * inv
        c = np.cross(s, e1[None])
        v = (d * c).sum(2) * inv
        t = (e2[None] * c).sum(2) * inv
        out[q:q + 2048] = np.where((u >= 0) & (v >= 0) & (u + v <= 1) & (t > near), t, far).min(1)
    return np.minimum(out, far)


def shade(p, n, around, rays=48, reach=3.):
    """How open every corner is to the light from all sides, 0 to 1. `around`: triangles (n, 3, 3) that stand in the way."""
    a, e1, e2 = (v.astype(np.float32) for v in (around[:, 0], around[:, 1] - around[:, 0], around[:, 2] - around[:, 0]))
    middle = p.mean(1, keepdims=True)
    q = (p + (middle - p) * .06).reshape(-1, 3)                 # a little inside the triangle: corners lie on other parts
    m = n.reshape(-1, 3)
    _, first, back = np.unique(np.round(np.hstack([q, m]), 4), axis=0, return_index=True, return_inverse=True)
    v, w = q[first], m[first]
    up = np.where(np.abs(w[:, 2:]) < .9, (0, 0, 1), (1, 0, 0))
    s = unit(np.cross(up, w))
    t = np.cross(w, s)
    lost = np.zeros(len(v))
    for i in range(rays):
        r, b = np.sqrt((i + .5) / rays), i * 2.39996
        d = s * r * np.cos(b) + t * r * np.sin(b) + w * np.sqrt(1 - r * r)
        lost += 1 - np.minimum(hits((v + w * .015).astype(np.float32), d.astype(np.float32), a, e1, e2, far=reach) / reach, 1)
    return (1 - lost / rays)[back.ravel()].reshape(-1, 3)
