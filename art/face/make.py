# SPDX-License-Identifier: MIT
"""assets/face.ftg and what crates/view/src/scene/opening.rs has to know about it: the camera and the lines that are drawn."""
import sys
from pathlib import Path
import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import box as B, intro, lines, paint, shape, word    # noqa: E402
import pack                      # noqa: E402


EYES = 3.3


def y_up(v):
    """From the scripts' axes (z up, y away) to those of the app (y up, z near)"""
    return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1)


class Camera:
    """The look of the family's icon: from the left and above, from far away. The box fills `TALL` points of 240."""
    TALL, FAR = 216, 58.

    def __init__(self, whole):
        yaw, pitch = np.radians(-27), np.radians(37)
        back = np.array((np.sin(yaw) * np.cos(pitch), -np.cos(yaw) * np.cos(pitch), np.sin(pitch)))
        right = shape.unit(np.cross((0, 0, 1), back))
        self.axes, self.f, self.at = np.stack([right, np.cross(back, right), back]), 1., np.zeros(3)
        for _ in range(4):                              # the middle of the picture, then its size
            x, y, z = self.eye(whole).reshape(-1, 3).T
            sx, sy = x / -z, y / -z
            mx, my = (sx.max() + sx.min()) / 2, (sy.max() + sy.min()) / 2
            self.at = self.at + (self.axes[0] * mx + self.axes[1] * my) * self.FAR
            self.f = self.TALL / 240 * 2 / (sy.max() - sy.min())

    def eye(self, p):
        return (p - self.at) @ self.axes.T - (0, 0, self.FAR)

    def screen(self, p):
        """Points of the upper screen, and the distance from the eye"""
        x, y, z = np.moveaxis(self.eye(p), -1, 0)
        return np.stack([200 + 120 * self.f * x / -z, 120 - 120 * self.f * y / -z, -z], -1)

    def rows(self):
        a = np.stack([self.axes[:, 0], self.axes[:, 2], -self.axes[:, 1]], 1)       # the same for places with y up
        return np.column_stack([a, -self.axes @ self.at - (0, 0, self.FAR)])


def solids():
    """All parts, all their triangles where they stand, and those that never move"""
    parts = {k: f().arrays() for k, f in B.PARTS.items()}
    placed = {k: p + B.AT.get(k, 0) for k, (p, *_) in parts.items()}
    # Parts with their own pivot are drawn by the live mesh pass. A fixed silhouette
    # over the winding key cuts through the brass as soon as it starts turning.
    return parts, np.concatenate(list(placed.values())), np.concatenate([p for k, p in placed.items() if k not in B.AT])


def group(parts, whole, rays):
    g = pack.Group('face')
    g.texture('SKIN', paint.picture(), fmt='etc1', smooth=True, mips=True)
    g.texture('ROOM', paint.room(), fmt='rgb565', smooth=True)
    g.texture('GOLD', paint.room((1.0, .82, .60)), fmt='rgb565', smooth=True)
    g.sprite('NAME', word.picture(), fmt='rgba5551', dither=False)
    first, last = word.reflection()
    g.sprite('THREE_FIRST', first, fmt='rgba5551', dither=False)
    g.sprite('THREE_LAST', last, fmt='rgba5551', dither=False)
    # across a drawn line: clear, light, clear
    g.texture('LINE', np.clip(1.6 - np.abs(np.arange(16) - 7.5) / 5, 0, 1)[:, None].repeat(8, 1) ** 1.5, fmt='a8')
    intro.pictures(g)
    dark = np.array((.30, .22, .24))                    # where no light comes in, it is warm and not black
    for name, (p, n, uv, c) in parts.items():
        open_ = shape.shade(p, n, p if name in B.AT else whole, rays)[..., None]
        rgb = c[..., :3] * (dark + (1 - dark) * np.clip(open_ * 1.12, 0, 1))
        rows = np.concatenate([y_up(p), y_up(n), uv, np.clip(rgb, 0, 1), c[..., 3:] * (.35 + .65 * open_)], 2).reshape(-1, 12)
        rows, at = np.unique(np.round(rows, 5), axis=0, return_inverse=True)
        g.mesh(name, rows, at.reshape(-1, 3), np.zeros((0, 3), int))
    g.save()


def drawing(whole, still, sheet):
    """`still`: triangles of what does not turn; `sheet`: triangles of the tune sheet"""
    cam = Camera(whole)
    away = cam.screen(whole)[..., 2]
    seen = lines.Seen(cam, whole, away.min(), EYES)
    edge = lines.outline(seen, still)
    print(f'distance {away.min():.1f} to {away.max():.1f}, {len(edge)} pieces of outline')
    num = lambda v: f'{v:.5f}'
    dots = lambda p, scale: ', '.join('[' + ', '.join(str(round(v * k)) for v, k in zip(q, scale)) + ']' for q in p)
    rs = '// SPDX-License-Identifier: MIT\n//! Written by `art/face/make.py`.\n#![cfg_attr(rustfmt, rustfmt::skip)]\nuse ft_draw::{Camera, Mat};\n\n'
    rs += 'pub const CAMERA: Camera = Camera {\n    view: Mat([' + ', '.join('[' + ', '.join(map(num, r)) + ']' for r in cam.rows()) + ']),\n'
    rs += f'    fov: {num(2 * np.arctan(1 / cam.f))}, near: 30., far: 90., glass: {num(away.min())}, eyes: {EYES},\n}};\n'
    for k, v in B.AT.items():
        rs += f'pub const {k}_AT: [f32; 3] = [{", ".join(num(q) for q in y_up(v))}];\n'
    rs += '/// Letter strokes in sixteenths of a point from top left, followed by milliseconds\npub const NAME: &[&[[i16; 4]]] = &[\n'
    rs += ''.join(f'    &[{dots(r, (16, 16, 16, 1))}],\n' for r in lines.name()) + '];\n'
    rs += '/// Where the box ends and the ground begins: x, y, z at both ends of every piece\npub const EDGE: &[[[i16; 3]; 2]] = &[\n'
    rs += ''.join(f'    [{dots(e, (16, 16, 16))}],\n' for e in edge) + '];\n'
    rs += '/// The same for the sheet of the tune on the velvet\npub const SHEET: &[[[i16; 3]; 2]] = &[\n'
    rs += ''.join(f'    [{dots(seen.flat(np.array(e)), (16, 16, 16))}],\n' for e in lines.silhouette(seen, sheet)) + '];\n'
    (ROOT / 'crates/view/src/scene/opening_art.rs').write_text(rs, encoding='utf-8', newline='\n')


if __name__ == '__main__':
    parts, whole, still = solids()
    if 'lines' not in sys.argv:
        group(parts, whole, 8 if 'quick' in sys.argv else 64)
    drawing(whole, still, parts['CARD'][0])
