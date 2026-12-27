# SPDX-License-Identifier: MIT
"""Packs pictures and shapes: assets/<group>.ftg and their names in art/<group>.rs of the view or of the table.

    import pack
    g = pack.Group('lagoon')                                # a name out of GROUPS in one of their art/mod.rs
    g.sprite('DISC', im, fmt='rgba4', scale=1)              # PIL image or array (h, w, 1/3/4), 0..255 or floats 0..1
    g.layer('HILLS', im, fmt='etc1a4')                      # the same without its clear margins; HILLS_AT says where it was
    g.nine('CARD', im, (8, 8, 8, 8), repeat=False)          # corners left, top, right, bottom in points of the screen
    g.texture('WATER', im, fmt='etc1', wrap='xy', smooth=True, mips=False)      # a picture alone, sides are powers of two
    g.mesh('CASE', corners, solid, glass)                   # corners (n, 12): place 3, normal 3, uv 2 (v down), r g b 0..1, gloss 0..1
    g.save()                                                # solid, glass: three numbers of corners for each triangle

Formats: rgba8 rgb8 rgba5551 rgb565 rgba4 la8 l8 a8 la4 l4 a4 etc1 etc1a4. The a formats keep only opacity: a picture without
opacity is taken as a mask, white is solid. The l formats are grey. etc1 is for large painted pictures (4 bits a point), etc1a4
the same with soft edges (8 bits); what has to stay crisp wants rgba4 or rgb565. The 16-bit formats mix neighbouring steps in a
fine pattern (`dither=False` for flat colours); a4, la4 and etc1a4 do it on request, which helps wide soft shadows.

Sprites of one format share textures, at least 4 points apart, and their edge points go on for 2 points around them, so smooth
sampling between points never meets a neighbour. A sprite whose painted part touches its own edge is cut off hard when it is turned:
leave one clear point around things that turn. Colours spread into clear parts, so soft edges have no white or dark seams.

Rules for the console (`asset.rs` has the layout of the file):
- 8x8 tiles in rows, points inside a tile in Z order (`ft_image::tile::morton`). The first tile holds the TOP left of the picture.
  The chip counts v from below: v = 1 - y / height, in smaller copies as well.
- 16-bit points least significant byte first: rgba4 r<<12|g<<8|b<<4|a, rgba5551 r<<11|g<<6|b<<1|a, rgb565 r<<11|g<<5|b.
  rgba8 is a b g r and rgb8 b g r in memory. la8 is a l; la4 has l in the upper half. l4, a4: the first point in the lower half.
- Smaller copies (mips) follow the picture directly, each half as wide and high, as long as both sides have 8 points.
- Mesh: u32 how many corner numbers are opaque, u32 how many are glass, the corners (36 bytes each), then the numbers (u16),
  opaque ones first.
"""
import re, struct, subprocess, sys, tempfile, zlib
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
LIMIT = 1_500_000
TEX3DS = '/opt/devkitpro/tools/bin/tex3ds'
# number on the chip, bits for each point
KINDS = dict(rgba8=(0, 32), rgb8=(1, 24), rgba5551=(2, 16), rgb565=(3, 16), rgba4=(4, 16), la8=(5, 16), l8=(7, 8), a8=(8, 8),
             la4=(9, 8), l4=(10, 4), a4=(11, 4), etc1=(12, 4), etc1a4=(13, 8))
MESH = 0x80
SMOOTH, WRAP_X, WRAP_Y, SMALLER = 1, 2, 4, 8
OPAQUE = ('rgb8', 'rgb565', 'l8', 'l4', 'etc1')
PAD, GAP = 2, 4
BAYER = np.array([[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]) * 16 + 8


def rgba(im):
    """Any picture as floats 0..1, (h, w, 4), colours not multiplied by opacity."""
    if isinstance(im, Image.Image):
        im = im if im.mode in ('L', 'RGB', 'RGBA') else im.convert('RGBA')
    a = np.asarray(im)
    a = a.astype(np.float32) / (255 if a.dtype.kind in 'ui' else 1)
    if not np.isfinite(a).all() or a.max(initial=0) > 1.01:
        sys.exit('a picture has whole numbers from 0 to 255 or floats from 0 to 1')
    a = np.clip(a[..., None] if a.ndim == 2 else a, 0, 1)
    if a.shape[2] == 1:
        return np.concatenate([a, a, a, np.ones_like(a)], 2)
    return a if a.shape[2] == 4 else np.concatenate([a, np.ones_like(a[..., :1])], 2)


def bleed(a):
    """Colours of clear points come from the painted points next to them; barely visible points lean on their neighbours too."""
    if a[..., 3].min() >= 1:
        return a
    levels, w = [], np.minimum(a[..., 3:] * 16, 1)
    c = a[..., :3] * w
    while True:
        levels.append((c, w))
        h, l = w.shape[:2]
        if h == l == 1:
            break
        c, w = (np.pad(v, ((0, h & 1 if h > 1 else 0), (0, l & 1 if l > 1 else 0), (0, 0))) for v in (c, w))
        c, w = (v if h == 1 else v[::2] + v[1::2] for v in (c, w))
        c, w = (v if l == 1 else v[:, ::2] + v[:, 1::2] for v in (c, w))
        k = np.maximum(w, 1)                                # keep the sum of weights below 1
        c, w = c / k, w / k
    c, w = levels.pop()
    full = c / np.maximum(w, 1e-6)
    for c, w in reversed(levels):
        h, l = w.shape[:2]
        up = np.repeat(full, 2, 0) if h > 1 else full
        up = np.repeat(up, 2, 1) if l > 1 else up
        full = c + up[:h, :l] * (1 - w)
    return np.concatenate([full, a[..., 3:]], 2)


def steps(v, top, dither, other=False):
    """0..1 to steps 0..top. A value that the chip has exactly stays as it is; others mix the steps below and above, or round.
    `other`: mixed the other way round. Green goes against red and blue, which leaves half as much of the pattern to be seen."""
    bits = top.bit_length()
    has = np.arange(top + 1)
    has = has << 8 - bits | has >> 2 * bits - 8
    v = np.round(v * 255).astype(np.int64)
    low = np.minimum(np.searchsorted(has, v, 'right') - 1, top - 1)
    h, w = v.shape
    t = np.tile(256 - BAYER if other else BAYER, (h // 4 + 1, w // 4 + 1))[:h, :w] if dither else 128
    return low + ((v - has[low]) * 256 >= t * (has[low + 1] - has[low]))


def tiles(a):
    """Points in the order of the chip."""
    h, w = a.shape[:2]
    y, x = np.mgrid[:8, :8]
    z = sum((x >> i & 1) << 2 * i | (y >> i & 1) << 2 * i + 1 for i in range(3)).ravel()
    t = a.reshape(h // 8, 8, w // 8, 8, *a.shape[2:]).swapaxes(1, 2).reshape(-1, 64, *a.shape[2:])
    out = np.empty_like(t)
    out[:, z] = t
    return out.reshape(-1, *a.shape[2:])


def encode(a, fmt, dither):
    """The bytes of one picture as the chip wants them."""
    if fmt.startswith('etc1'):
        # the encoder paints clear points black, so it gets the colours alone; the opacity goes column by column before each block
        c = np.round(np.concatenate([a[..., :3], a[..., 3:] * 0 + 1], 2) * 255).astype(np.uint8)
        c = np.frombuffer(tex3ds(c, 'etc1'), np.uint8).reshape(-1, 8)
        if fmt == 'etc1':
            return c.tobytes()
        columns = [x & 1 | (y & 1) << 1 | (x & 2) << 1 | (y & 2) << 2 for x in range(4) for y in range(4)]
        o = tiles(steps(a[..., 3], 15, dither)).reshape(-1, 16)[:, columns].astype(np.uint8)
        return np.concatenate([o[:, ::2] | o[:, 1::2] << 4, c], 1).tobytes()
    r, g, b, o = (a[..., i] for i in range(4))
    grey = a[..., :3] @ np.array([.299, .587, .114], np.float32)
    s = lambda v, top, other=False: steps(v, top, dither, other)
    full = lambda v: np.round(v * 255).astype(np.int64)
    if fmt == 'rgba8':
        p = full(a[..., ::-1]).astype(np.uint8)
    elif fmt == 'rgb8':
        p = full(a[..., 2::-1]).astype(np.uint8)
    elif fmt == 'rgba5551':
        p = (s(r, 31) << 11 | s(g, 31, True) << 6 | s(b, 31) << 1 | (o >= .5)).astype('<u2')
    elif fmt == 'rgb565':
        p = (s(r, 31) << 11 | s(g, 63, True) << 5 | s(b, 31)).astype('<u2')
    elif fmt == 'rgba4':
        p = (s(r, 15) << 12 | s(g, 15, True) << 8 | s(b, 15) << 4 | s(o, 15)).astype('<u2')
    elif fmt == 'la8':
        p = (full(grey) << 8 | full(o)).astype('<u2')
    elif fmt in ('l8', 'a8'):
        p = full(grey if fmt == 'l8' else o).astype(np.uint8)
    elif fmt == 'la4':
        p = (s(grey, 15) << 4 | s(o, 15)).astype(np.uint8)
    else:
        p = tiles(s(grey if fmt == 'l4' else o, 15).astype(np.uint8))
        return (p[::2] | p[1::2] << 4).tobytes()
    return tiles(p).tobytes()


def tex3ds(a, fmt):
    """The encoder of devkitPro for (h, w, 4) bytes, in WSL when this runs on Windows."""
    win = sys.platform == 'win32'
    with tempfile.TemporaryDirectory(prefix='ftpack') as d:
        png, out = Path(d) / 'in.png', Path(d) / 'out.bin'
        Image.fromarray(a).save(png, compress_level=1)
        there = lambda p: f'/mnt/{p.drive[0].lower()}{p.as_posix()[2:]}' if win else str(p)
        cmd = ['wsl.exe', '-e'] * win + [TEX3DS, '--raw', '-f', fmt, '-q', 'high', '-z', 'none', '-o', there(out), there(png)]
        r = subprocess.run(cmd, capture_output=True)
        if r.returncode or not out.exists():
            sys.exit(f'tex3ds: {r.stderr.decode(errors="replace")}{r.stdout.decode(errors="replace")}')
        return out.read_bytes()[4:]                         # behind a head of 4 bytes: kind of compression, size


def pack(cells, w, h):
    """Places for as many (w, h) as go into w x h, largest first, each into the tightest free rectangle: {number: (x, y)}"""
    free, put = [(0, 0, w, h)], {}
    for i in sorted(range(len(cells)), key=lambda i: (-max(cells[i]), -cells[i][0] * cells[i][1], i)):
        cw, ch = cells[i]
        fits = [(min(fw - cw, fh - ch), y, x) for x, y, fw, fh in free if fw >= cw and fh >= ch]
        if not fits:
            continue
        _, y, x = min(fits)
        put[i] = (x, y)
        new = []
        for fx, fy, fw, fh in free:
            if x >= fx + fw or x + cw <= fx or y >= fy + fh or y + ch <= fy:
                new.append((fx, fy, fw, fh))
                continue
            new += [r for r in ((fx, fy, x - fx, fh), (x + cw, fy, fx + fw - x - cw, fh), (fx, fy, fw, y - fy),
                                (fx, y + ch, fw, fy + fh - y - ch)) if r[2] > 0 and r[3] > 0]
        new = sorted(set(new))
        free = [r for r in new if not any(r != q and q[0] <= r[0] and q[1] <= r[1] and q[0] + q[2] >= r[0] + r[2]
                                          and q[1] + q[3] >= r[1] + r[3] for q in new)]
    return put


def share(cells):
    """Textures for all cells: [(w, h, {number: (x, y)})]. The least memory, a few larger textures rather than many small ones."""
    sides = [8 << i for i in range(8)]
    done, left = [], list(range(len(cells)))
    while left:
        now, best = [cells[i] for i in left], None
        need = sum(w * h for w, h in now)
        for w, h in sorted(((w, h) for w in sides for h in sides), key=lambda s: (s[0] * s[1], abs(s[0] - s[1]), s)):
            if best and w * h >= best[0]:
                break
            put = pack(now, w + GAP, h + GAP)
            if not put:
                continue
            rest = need - sum(now[i][0] * now[i][1] for i in put)
            cost = w * h if len(put) == len(now) else w * h + rest * 1.3 + 8192
            if best is None or cost < best[0]:
                best = (cost, w, h, put)
        _, w, h, put = best
        done.append((w, h, {left[i]: at for i, at in put.items()}))
        left = [n for i, n in enumerate(left) if i not in put]
    return done


def home(group, root=ROOT):
    """Where the names of a group belong, and its number: a theme or a toy, or a page of the drawer."""
    for folder in ('crates/view/src/art', 'crates/table/src/art'):
        mod = root / folder / 'mod.rs'
        text = mod.read_text(encoding='utf-8') if mod.exists() else 'GROUPS = &[]'
        names = re.findall(r'"(\w+)"', re.search(r'GROUPS[^=]*=\s*&\[(.*?)\]', text, re.S)[1])
        if group in names:
            first = re.search(r'const FIRST: u16 = (\d+)', text)
            return root / folder, names.index(group) + (int(first[1]) if first else 0)
    sys.exit(f'{group}: no such group in GROUPS')


def licence(home):
    return 'GPL-3.0-only' if 'table' in home.parts else 'MIT'


class Group:
    def __init__(self, group, root=ROOT):
        self.root = Path(root)
        self.group, (self.home, self.number) = group, home(group, self.root)
        self.names, self.sprites, self.alone, self.meshes = set(), [], [], []

    def _name(self, name):
        if not re.fullmatch(r'[A-Z][A-Z0-9_]*', name) or name in self.names:
            sys.exit(f'{self.group}: {name}: a name in capital letters, used once')
        self.names.add(name)

    def _picture(self, name, im, fmt):
        a = rgba(im)
        if fmt not in KINDS:
            sys.exit(f'{self.group} {name}: no format {fmt}')
        if fmt in ('a4', 'a8') and a[..., 3].min() >= 1:
            a = np.concatenate([a[..., :3] * 0 + 1, a[..., :1]], 2)
        if fmt in OPAQUE and a[..., 3].min() < 1:
            sys.exit(f'{self.group} {name}: {fmt} has no opacity but the picture has clear parts')
        return bleed(a)

    def sprite(self, name, im, fmt='rgba4', scale=1, smooth=True, dither=None, page='', _more=None):
        """`scale` 2: two points of the picture on one of the screen. Pictures with the same `page` lie on the same textures:
        what is drawn one after the other from one texture is one order for the picture chip."""
        self._name(name)
        a = self._picture(name, im, fmt)
        if a.shape[0] % scale or a.shape[1] % scale:
            print(f'  {name}: {a.shape[1]}x{a.shape[0]} is not whole at scale {scale}')
        if max(a.shape[:2]) > 1024:
            sys.exit(f'{self.group} {name}: larger than 1024')
        self.sprites.append(dict(name=name, a=a, fmt=fmt, scale=scale, smooth=smooth, dither=dither, page=page, more=_more or {}))

    def layer(self, name, im, scale=1, **k):
        a = rgba(im)
        ys, xs = np.nonzero(a[..., 3])
        if not len(xs):
            sys.exit(f'{self.group} {name}: nothing to be seen')
        x0, y0 = xs.min() // scale, ys.min() // scale       # in points of the screen
        x1, y1 = xs.max() // scale + 1, ys.max() // scale + 1
        self.sprite(name, a[y0 * scale:y1 * scale, x0 * scale:x1 * scale], scale=scale, _more=dict(at=(x0, y0)), **k)

    def nine(self, name, im, edge, repeat=False, **k):
        l, t, r, b = edge
        h, w = rgba(im).shape[:2]
        s = k.get('scale', 1)
        if (l + r) * s >= w or (t + b) * s >= h:
            sys.exit(f'{self.group} {name}: nothing left between the corners')
        self.sprite(name, im, _more=dict(edge=edge, repeat=repeat), **k)

    def texture(self, name, im, fmt='rgba4', wrap='', smooth=True, mips=False, dither=None):
        self._name(name)
        a = self._picture(name, im, fmt)
        h, w = a.shape[:2]
        if any(v not in [8 << i for i in range(8)] for v in (w, h)):
            sys.exit(f'{self.group} {name}: {w}x{h}, sides have to be 8, 16, ... 1024')
        self.alone.append(dict(name=name, a=a, fmt=fmt, wrap=wrap, smooth=smooth, mips=mips, dither=dither))

    def mesh(self, name, corners, solid, glass=()):
        """Equal corners are joined; numbers follow the order in which they are first used."""
        self._name(name)
        c = np.asarray(corners, np.float32)
        solid, glass = (np.asarray(v, np.int64).ravel() for v in (solid, glass))
        use = np.concatenate([solid, glass])
        if c.ndim != 2 or c.shape[1] != 12 or not np.isfinite(c).all() or len(solid) % 3 or len(glass) % 3:
            sys.exit(f'{self.group} {name}: corners are 12 numbers each, triangles three corners each')
        if not len(use) or use.min() < 0 or use.max() >= len(c):
            sys.exit(f'{self.group} {name}: numbers of corners that do not exist, or none')
        if c[:, 8:].min() < 0 or c[:, 8:].max() > 1.01:
            sys.exit(f'{self.group} {name}: colours and gloss lie between 0 and 1')
        if len(glass) and c[glass, 11].max() <= 0:
            sys.exit(f'{self.group} {name}: a clear mesh takes its opacity from the gloss of its corners, and that is 0: nothing to be seen')
        c[:, 3:6] /= np.maximum(np.linalg.norm(c[:, 3:6], axis=1, keepdims=True), 1e-6)
        raw = np.zeros(len(c), np.dtype([('f', '<f4', 8), ('c', 'u1', 4)]))
        raw['f'], raw['c'] = c[:, :8] + 0.0, np.round(np.minimum(c[:, 8:], 1) * 255)
        same = np.concatenate([np.round(c[:, :8] * 4096).astype(np.int64), raw['c'].astype(np.int64)], 1)[use]
        _, first, back = np.unique(same, axis=0, return_index=True, return_inverse=True)
        order = np.argsort(first)
        place = np.empty_like(order)
        place[order] = np.arange(len(order))
        if len(order) > 65535:
            sys.exit(f'{self.group} {name}: {len(order)} corners, more than 65535')
        numbers = place[back.ravel()].astype('<u2')
        data = struct.pack('<II', len(solid), len(glass)) + raw[use[first[order]]].tobytes() + numbers.tobytes()
        self.meshes.append((name, len(order), len(solid) // 3, len(glass) // 3, data))

    def _add(self, kind, flags, w, h, data, size, what):
        """One entry of the file. Returns its number."""
        self.entries.append((kind, flags, w, h, data))
        n = len(self.entries) - 1
        print(f'{self._tex(n):11} {size:20} {len(data) / 1024:7.1f} KB  {what}')
        return n

    def _tex(self, n):
        return f'Tex(0x{0x100 * (self.number + 1) + n:03X})'

    def _texture(self, a, fmt, flags, dither, what):
        dither = KINDS[fmt][1] == 16 if dither is None else dither
        h, w = a.shape[:2]
        data = encode(a, fmt, dither)
        while flags & SMALLER and min(a.shape[:2]) > 8:
            a = np.concatenate([a[..., :3] * a[..., 3:], a[..., 3:]], 2)
            a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
            a = bleed(np.concatenate([a[..., :3] / np.maximum(a[..., 3:], 1e-6), a[..., 3:]], 2))
            data += encode(a, fmt, dither)
        return self._add(KINDS[fmt][0], flags, w, h, data, f'{fmt} {w}x{h}', what)

    def _sheets(self, fmt, smooth, dither, sprites):
        """Textures for the sprites of one kind; each sprite learns where it is."""
        unit = 4 if fmt.startswith('etc1') else 1           # no block of 4x4 points is shared
        cell = lambda v: -(-(v + GAP) // unit) * unit
        for w, h, put in share([(cell(s['a'].shape[1]), cell(s['a'].shape[0])) for s in sprites]):
            page = np.zeros((h + 2 * PAD, w + 2 * PAD, 4), np.float32)
            page[..., 3] = fmt in OPAQUE
            painted = 0
            for i, (x, y) in put.items():
                a = np.pad(sprites[i]['a'], ((PAD, PAD), (PAD, PAD), (0, 0)), 'edge')
                page[y:y + a.shape[0], x:x + a.shape[1]] = a
                painted += (a.shape[0] - 2 * PAD) * (a.shape[1] - 2 * PAD)
            what = f'{100 * painted // (w * h)} % used: ' + ' '.join(sprites[i]['name'] for i in sorted(put))
            n = self._texture(page[PAD:-PAD, PAD:-PAD], fmt, SMOOTH * smooth, dither, what)
            for i, at in put.items():
                sprites[i]['tex'], sprites[i]['xy'] = n, at

    def save(self):
        self.entries, names = [], []
        kinds = {}
        for s in self.sprites:
            kinds.setdefault((s['fmt'], s['smooth'], s['dither'], s['page']), []).append(s)
        for (*kind, _), sprites in kinds.items():
            self._sheets(*kind, sprites)
        for s in self.sprites:
            (x, y), (h, w), more = s['xy'], s['a'].shape[:2], s['more']
            what = f'Sprite {{ tex: {self._tex(s["tex"])}, x: {x}, y: {y}, w: {w}, h: {h}, scale: {s["scale"]} }}'
            if 'edge' in more:
                what = f'Nine {{ sprite: {what}, edge: {list(more["edge"])}, repeat: {str(more["repeat"]).lower()} }}'
            names.append(f'pub const {s["name"]}: {what.split()[0]} = {what};')
            if 'at' in more:
                names.append(f'pub const {s["name"]}_AT: (f32, f32) = ({more["at"][0]}., {more["at"][1]}.);')
        for t in self.alone:
            flags = SMOOTH * t['smooth'] | WRAP_X * ('x' in t['wrap']) | WRAP_Y * ('y' in t['wrap']) | SMALLER * t['mips']
            n = self._texture(t['a'], t['fmt'], flags, t['dither'], t['name'])
            names.append(f'pub const {t["name"]}: Tex = {self._tex(n)};')
        for name, corners, solid, glass, data in self.meshes:
            n = self._add(MESH, 0, corners, 0, data, f'mesh {corners} corners', f'{solid} + {glass} triangles: {name}')
            names.append(f'pub const {name}: Tex = {self._tex(n)};')
        if len(self.entries) > 256:
            sys.exit(f'{self.group}: {len(self.entries)} textures and meshes, more than 256')
        self._write(names)

    def _write(self, names):
        whole = lambda n: -(-n // 128) * 128
        start = whole(16 + 16 * len(self.entries))
        table, body = b'', b''
        for kind, flags, w, h, data in self.entries:
            table += struct.pack('<BBHHHII', kind, flags, w, h, 0, start + len(body), len(data))
            body += data.ljust(whole(len(data)), b'\0')
        rest = table.ljust(start - 16, b'\0') + body
        total = 16 + len(rest)
        out = self.root / 'assets' / f'{self.group}.ftg'
        out.parent.mkdir(exist_ok=True)
        out.write_bytes(struct.pack('<4sHHII', b'FTG1', len(self.entries), 0, total, zlib.crc32(rest)) + rest)
        rs = f'// SPDX-License-Identifier: {licence(self.home)}\n//! Written by `tools/pack.py`: what is in `assets/{self.group}.ftg`.\n'
        used = [n for n in ('Nine', 'Sprite', 'Tex') if any(re.search(rf'\b{n}\b', c) for c in names)]
        if names:
            rs += f'#![cfg_attr(rustfmt, rustfmt::skip)]\nuse ft_draw::{{{", ".join(used)}}};\n\n' + '\n'.join(names) + '\n'
        (self.home / f'{self.group}.rs').write_text(rs, encoding='utf-8', newline='\n')
        print(f'{out.name}: {len(self.entries)} entries, {total / 1024:.0f} KB of {LIMIT // 1024}')
        if total > LIMIT:
            print(f'  TOO LARGE by {(total - LIMIT) / 1024:.0f} KB: smaller pictures, etc1 for painted ones, a4 for masks')
