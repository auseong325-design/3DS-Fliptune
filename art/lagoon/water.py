# SPDX-License-Identifier: MIT
"""Light on the floor of a lagoon: rays bent by small waves and collected where they land. The nets repeat without a seam."""
import numpy as np
from scipy.ndimage import gaussian_filter
from brush import Canvas, noise


def net(w, h, waves, steep, seed, long, rays=6, blur=.7):
    """How much light falls on each point of a tile, 1 on average. `long`: least and most waves in 256 points"""
    r = np.random.default_rng(seed)
    x, y = np.meshgrid(*((np.arange(n * rays) + .5) / rays for n in (w, h)))
    dx, dy = np.zeros_like(x), np.zeros_like(x)
    for _ in range(waves):
        while True:
            kx, ky = r.integers(-9, 10, 2) * 256 / np.array((w, h))
            k = np.hypot(kx, ky)
            if long[0] <= k <= long[1]:
                break
        s = -np.sin((kx * x + ky * y) * np.pi / 128 + r.uniform(0, 2 * np.pi)) * k ** -1.7 * r.uniform(.6, 1.2)
        dx += s * kx
        dy += s * ky
    q = steep / np.sqrt((dx ** 2 + dy ** 2).mean())
    u, v = (np.floor(t + d * q).astype(int) % n for t, d, n in ((x, dx, w), (y, dy, h)))
    out = np.bincount((v * w + u).ravel(), minlength=w * h).reshape(h, w) / rays ** 2
    return gaussian_filter(out.astype(np.float32), blur, mode='wrap')


def floor_():
    """Sand under water with the large net: multiplied by the colours of the depth, white only where light meets"""
    c = net(512, 256, 30, 5.2, 11, (2, 6.5), 6, .62)
    line = 1 - np.exp(-np.clip(c - .5, 0, None) * .8)
    near = gaussian_filter(c, 6, mode='wrap')
    near = (near - near.min()) / np.ptp(near)
    t = np.clip(line * .86 + near * .24 - .03, 0, 1)
    a = Canvas(1, 1).ramp([(0, 0x30A2C8), (.15, 0x42B8D8), (.38, 0x74DAEC), (.7, 0xC8F7FB), (1, 0xFFFFFF)], t)
    sand = noise(256, 512, 60, 5, True)[..., None] * np.float32((.10, .03, -.02)) + noise(256, 512, 5, 6, True)[..., None] * .025
    return np.clip(a * (1 + sand), 0, 1)


def ripple():
    """The second net, nearer and wider, only light"""
    c = net(256, 256, 16, 7.5, 5, (1.5, 5), 6, .9)
    return 1 - np.exp(-np.clip(c - .72, 0, None) * .55)
