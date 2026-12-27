# SPDX-License-Identifier: MIT
"""From painted surfaces and shapes to assets/<id>.ftg: one atlas, meshes with the shade of their folds, soft shadows, and
what all of it costs. art/new-toy/make.py shows how it is used."""
import sys
from pathlib import Path
from types import SimpleNamespace
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import form
import pack
from stuff import Paint

PAD = 2                                                 # points around each piece, so that smaller copies do not mix neighbours
MOST = 900_000


class Skin:
    """A piece of the atlas: skin(x, y) in cm from the middle of what was painted; skin.flat, one colour out of its middle"""
    def __init__(self, box, size, cm, at):
        self.box, self.size, self.cm, self.at = box, size, cm, at
        self.flat = self(*at)

    def __call__(self, x, y):
        l, t, w, h = self.box
        u = min(max((x - self.at[0]) * self.cm + w / 2, .5), w - .5)
        v = min(max(h / 2 - (y - self.at[1]) * self.cm, .5), h - .5)
        return (l + u) / self.size[0], (t + v) / self.size[1]

    def part(self, s, t):
        """By shares: s 0..1 from the left, t 0..1 from below. For walls that run around: `lambda i, t: skin.part(i / n, t)`"""
        _, _, w, h = self.box
        return self((s - .5) * w / self.cm + self.at[0], (t - .5) * h / self.cm + self.at[1])


class Toy:
    def __init__(self, name):
        self.id, self.g, self.parts, self.count = name, pack.Group(name), {}, {}

    def skins(self, size=(512, 256), name='ATLAS', **what):
        """All surfaces at once: `Paint`s, or a colour (r, g, b) for something small that needs no picture. → skins by name. A second
        call with another `name` makes a second texture, for a thing of its own (the drive beside the disk)."""
        w, h = size
        what = {k: v if isinstance(v, Paint) else Paint(1, 1, 8, v) for k, v in what.items()}
        atlas, out, sky = np.zeros((h, w, 3)), {}, np.zeros(w, int)
        for key, p in sorted(what.items(), key=lambda q: (-q[1].h, -q[1].w)):
            pw, ph = p.w + 2 * PAD, p.h + 2 * PAD
            # as high up as it can lie, then as far left
            y, x = min(((int(sky[x:x + pw].max()), x) for x in range(w - pw + 1)), default=(h, 0))
            if y + ph > h:
                sys.exit(f'{self.id}: {key} ({p.w} x {p.h}) has no room in {w} x {h}; fewer points to the cm, or a second texture')
            atlas[y:y + ph, x:x + pw] = np.pad(p.done(), ((PAD, PAD), (PAD, PAD), (0, 0)), 'edge')
            out[key], sky[x:x + pw] = Skin((x + PAD, y + PAD, p.w, p.h), size, p.cm, p.at), y + ph
        self.g.texture(name, atlas / 255, 'rgb565', mips=True, dither=False)
        folder = ROOT / f'shots/{self.id}'
        folder.mkdir(parents=True, exist_ok=True)
        Image.fromarray(atlas.astype(np.uint8)).save(folder / f'{name.lower()}.png')
        return SimpleNamespace(**out)

    def part(self, name, mesh, near=(), only=None, deep=.85, reach=1.6, painted=False):
        """One thing that moves by itself. `near`: meshes, placed around it, that keep light away. `only(corners)`: which corners
        get darker (surfaces that are painted with their shade already: leave them out); `painted`: none."""
        self.parts[name] = mesh
        form.into(self.g, name, mesh if painted else form.shade(mesh, [mesh, *near], reach, deep=deep, only=only))
        self.count[name] = len(mesh.t)
        return mesh

    def glass(self, name, mesh):
        """Clear: its texture has opacity and is given to `picture` with fmt='la4', and `gloss` of a corner is
        its opacity too: 1 for all there is. Drawn last with `Easel::glass`"""
        form.into(self.g, name, mesh, True)
        self.count[name] = len(mesh.t)

    def picture(self, name, im, fmt, wrap='', mips=False):
        self.g.texture(name, im, fmt, wrap, mips=mips, dither=False)

    def whole(self, *meshes, ways=60):
        """Closed from all sides? The parts in their places, once for every state (open, shut)."""
        found = form.leaks(sum(meshes, form.Mesh()), ways)
        for place, way, _ in found:
            print(f'  a hole: one sees the back of something at {place}, looking along {way}')
        if found:
            sys.exit(f'{self.id}: not closed')

    def shadow(self, name, outline, room=1.6, k=5, soft=(.60, .16)):
        """The soft shadow of something with this outline (cm) that lies on the mat: a sprite for `Easel::shadow`. Prints `half`."""
        p = np.asarray(outline, float)
        half = np.abs(p).max(0) + room
        w, h = np.round(2 * half * k).astype(int)
        im = Image.new('L', (w * 4, h * 4), 0)
        ImageDraw.Draw(im).polygon([(w * 2 + x * k * 4, h * 2 - y * k * 4) for x, y in p], 255)
        a = np.asarray(im).astype(float) / 255
        a = np.maximum(gaussian_filter(a, soft[0] * k * 4) * .75, gaussian_filter(a, soft[1] * k * 4))
        self.g.sprite(name, np.asarray(Image.fromarray((a * 255).astype(np.uint8)).resize((w, h), Image.BOX)).astype(float) / 255, 'a4')
        print(f'  {name}: half ({half[0]:.2f}, {half[1]:.2f})')

    def save(self):
        self.g.save()
        size = (ROOT / f'assets/{self.id}.ftg').stat().st_size
        print('  triangles: ' + ', '.join(f'{k} {v}' for k, v in self.count.items()) + f'; each once {sum(self.count.values())} (3500 on one screen)')
        print(f'  {size} bytes of {MOST}' + ('  TOO MUCH' if size > MOST else ''))
