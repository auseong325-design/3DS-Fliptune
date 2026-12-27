# SPDX-License-Identifier: MIT
"""Photographs of single things and of whole pages, on top of `clay.py`.

    t = Table(MAP, SKIN, rays=600, key=(-.44, .80, -.40), shade=(.13, .07, .04))
    t.page(BITS)                                # 320 x 240, everything of BITS
    t.thing(KEY, 24, 20, (3, 3, 4, 5), ...)     # a thing of 24 x 20 points with the shadow it throws, cut out; the rim is for the shadow
    t.nine(KEY, 24, 20, (3, 3, 4, 5), 5, ...)   # the same as (picture, corners) for `pack.Group.nine`; its middle can be stretched
    t.hole(PLATE, 24, 20, (3, 3, 4, 5), ...)    # something sunk into a plate: the plate goes with it for `lip` points
    crate_mesh()                                # the box of `scene/crates.rs`, for `pack.Group.mesh`

Things are seen from straight above, as on the lower screen: x and z are points of the screen, y is height. In MAP bit 1 has to be the
ground the shadows fall on. More arguments (`half_=...`) are uniforms of MAP and SKIN. While you try, 100 rays do; hand in with 1000 or more.
"""
import numpy as np
from clay import Scene, blur, ROOM


class Table:
    def __init__(self, map_, skin, rays=600, room=ROOM, shade=(.06, .06, .07), fall=.95, **light):
        self.scene, self.rays, self.shade, self.fall = Scene(map_, skin, room=room), rays, np.array(shade), fall
        self.light = {**dict(up=1, key=(-.44, .80, -.40), sun=.80, soft=.12), **light}
        self.used = {}

    def shoot(self, w, h, at, show, cast, **k):
        # a number of `map` or `skin` that is not given is 0, not what the picture before had
        self.used |= {n: (0.,) * len(v) if isinstance(v, tuple) else 0 for n, v in k.items()}
        k = {**{n: v for n, v in self.used.items() if n not in self.light and n != 'rays'}, **k}
        return self.scene.shoot(w, h, at, show=show, cast=cast, **{'rays': self.rays, **self.light, **k})

    def page(self, bits, w=320, h=240, at=(0, 0), **k):
        return self.shoot(w, h, at, bits, bits, **k)[..., :3]

    def thing(self, bit, w, h, rim, at=(0, 0), **k):
        l, t, r, b = rim
        s = w + l + r, h + t + b, (at[0] - l, at[1] - t)
        a = self.shoot(*s, bit, bit | 1, **k)
        lit, dark = (self.shoot(*s, 1, c, **k)[..., :3].mean(2) for c in (1, 1 | bit))
        fall = np.clip(1 - dark / np.maximum(lit, 1e-3), 0, 1)
        fall = np.where(fall < .03, 0, blur(fall, .6)) * self.fall
        o = a[..., 3] + (1 - a[..., 3]) * fall
        c = (a[..., :3] * a[..., 3:] + self.shade * ((1 - a[..., 3]) * fall)[..., None]) / np.maximum(o, 1e-4)[..., None]
        return np.concatenate([c, np.where(o < .03, 0, o)[..., None]], 2)

    def nine(self, bit, w, h, rim, corner, grain=False, **k):
        """`grain`: leave what the middle has; right only with `repeat=True`."""
        return even(self.thing(bit, w, h, rim, **k), rim, corner, grain)

    def hole(self, bit, w, h, rim, corner=5, lip=1.5, round_=3., grain=False, **k):
        l, t, r, b = rim
        a = self.shoot(w + l + r, h + t + b, (-l, -t), bit, bit, **k)[..., :3]
        y, x = np.mgrid[:a.shape[0], :a.shape[1]] + .5
        q = np.abs(np.stack([x - l - w / 2, y - t - h / 2])) - np.array([w / 2 + lip, h / 2 + lip])[:, None, None] + round_ + lip
        d = np.hypot(*np.maximum(q, 0)) + np.minimum(q.max(0), 0) - round_ - lip
        return even(np.concatenate([a, np.clip(.5 - d, 0, 1)[..., None]], 2), rim, corner, grain)


def even(a, rim, corner, grain=False):
    """What is stretched has no grain, it would become streaks: the middle rows and columns take one tone each."""
    edge = tuple(v + corner for v in rim)
    if not grain:
        x, y = slice(edge[0], -edge[2]), slice(edge[1], -edge[3])
        a[:, x] = a[:, x].mean(1, keepdims=True)
        a[y] = a[y].mean(0, keepdims=True)
    return a, edge


def shot(scene, w, h, at, bit, ground, rays, shade=(.06, .06, .07), **k):
    """A thing seen at an angle, for the upper screen or an empty page: with its shadow on `ground`"""
    a = scene.shoot(w, h, at, show=bit, cast=bit | ground, rays=rays, **k)
    lit, dark = (scene.shoot(w, h, at, show=ground, cast=c, rays=rays, **k)[..., :3].mean(2) for c in (ground, ground | bit))
    fall = np.clip(1 - dark / np.maximum(lit, 1e-3), 0, 1)
    fall = np.where(fall < .03, 0, blur(fall, .8))
    o = a[..., 3] + (1 - a[..., 3]) * fall
    c = (a[..., :3] * a[..., 3:] + np.array(shade) * ((1 - a[..., 3]) * fall)[..., None]) / np.maximum(o, 1e-4)[..., None]
    return np.concatenate([c, np.where(o < .03, 0, o)[..., None]], 2)


def crate_mesh(tone=(1., 1., 1.), gloss=.06):
    """The box records stand in: four closed walls on a bottom, open above. Its texture (256 x 128): the upper half is the outside, the
    lower half the inside; the rim takes the lowest part of the upper half (rows 52 to 62)."""
    v, tri = [], []

    def face(p, uv, c):
        p = np.array(p, float)
        n = np.cross(p[1] - p[0], p[3] - p[0])
        n /= np.linalg.norm(n)
        k = len(v)
        for q, t, s in zip(p, uv, c):
            v.append((*q, *n, *t, *(s * c for c in tone), gloss))
        tri.extend(((k, k + 1, k + 2), (k, k + 2, k + 3)))

    def wall(x0, x1, z0, z1, tops, inside):
        """Upright; `tops`: its height at z0 and z1. `inside`: which of its sides the records see."""
        a, b = tops
        P = lambda x, y, z: (x, y, z)
        sides = [[P(x0, 0, z1), P(x1, 0, z1), P(x1, b, z1), P(x0, b, z1)], [P(x1, 0, z0), P(x0, 0, z0), P(x0, a, z0), P(x1, a, z0)],
                 [P(x1, 0, z1), P(x1, 0, z0), P(x1, a, z0), P(x1, b, z1)], [P(x0, 0, z0), P(x0, 0, z1), P(x0, b, z1), P(x0, a, z0)]]
        for side, q in enumerate(sides):
            w = (z1 - z0) if side > 1 else (x1 - x0)
            dark = inside == (2, 3, 0, 1)[side]
            top = .5 if dark else 0.
            m = min(w / 1.9, 1.) if w > .2 else .03
            u0 = .5 - m / 2 if w > .2 else .3
            high = lambda y: top + .496 * (1 - min(y / (.8 if max(tops) > .6 else .5), 1.)) + .002
            uv = [(u0, high(q[0][1])), (u0 + m, high(q[1][1])), (u0 + m, high(q[2][1])), (u0, high(q[3][1]))]
            shade = (lambda y: .30 + .52 * min(y / .5, 1.) ** 1.3) if dark else (lambda y: .90 + .10 * min(y / .3, 1.))
            face(q, uv, [shade(p[1]) for p in q])
        q = [P(x0, b, z1), P(x1, b, z1), P(x1, a, z0), P(x0, a, z0)]
        face(q, [(.05, .48), (.95, .48), (.95, .41), (.05, .41)] if x1 - x0 > z1 - z0 else [(.05, .48), (.05, .41), (.95, .41), (.95, .48)], [1.] * 4)

    wall(-.61, .61, .725, .79, (.50, .50), 3)
    wall(-.61, .61, -1.05, -.985, (.80, .80), 2)
    for s in (-1, 1):
        wall(*sorted((s * .61, s * .553)), -.985, .725, (.62, .50), 0 if s < 0 else 1)
    under = [(.1, .98), (.9, .98), (.9, .52), (.1, .52)]
    face([(-.553, .012, .725), (.553, .012, .725), (.553, .012, -.985), (-.553, .012, -.985)], under, [.26] * 4)
    face([(-.61, 0, -1.05), (.61, 0, -1.05), (.61, 0, .79), (-.61, 0, .79)], under, [.3] * 4)
    return np.array(v, np.float32), np.array(tri)


def spot(w=64, h=32, k=.6):
    """A soft round shadow; `signs.tint` gives it its colour, which `dress` needs: a one-coloured sign would shine there."""
    y, x = (np.mgrid[:h, :w] + .5) / np.array([h, w])[:, None, None] * 2 - 1
    return np.clip(1 - np.hypot(x, y), 0, 1) ** 1.5 * k
