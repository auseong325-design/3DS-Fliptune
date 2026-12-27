# SPDX-License-Identifier: MIT
"""Checks pack.py against tex3ds and against itself.    python tools/pack_test.py"""
import struct, subprocess, sys, tempfile, zlib
from pathlib import Path
import numpy as np
from PIL import Image
import pack

rng = np.random.default_rng(1)


def formats():
    """Points that every format can hold exactly must give the same bytes."""
    five = np.arange(32) << 3 | np.arange(32) >> 2
    six = np.arange(64) << 2 | np.arange(64) >> 4
    four, any8 = np.arange(1, 16) * 17, np.arange(256)      # tex3ds paints clear points black
    pick = lambda *v: np.stack([rng.choice(x, (32, 64)) for x in v], 2).astype(np.uint8)
    for fmt, v in dict(rgba8=(any8,) * 3 + (any8[1:],), rgb8=(any8,) * 3 + ([255],), rgb565=(five, six, five, [255]), rgba4=(four,) * 4,
                       rgba5551=(five, five, five, [255]), a8=([255],) * 3 + (any8,), a4=([255],) * 3 + (four,)).items():
        a = pick(*v)
        ours = pack.encode(a.astype(np.float32) / 255, fmt, True)
        assert ours == pack.tex3ds(a, fmt), fmt
    a = np.asarray(Image.fromarray(pick(any8, any8, any8, four)[::4, ::4]).resize((64, 32), Image.BICUBIC)) | [0, 0, 0, 17]
    a[..., 3] = a[..., 3] // 17 * 17
    for fmt in ('etc1', 'etc1a4'):
        assert pack.encode(a.astype(np.float32) / 255, fmt, False) == pack.tex3ds(a.astype(np.uint8), fmt), fmt
    for fmt, v, o in (('l8', any8, [255]), ('l4', four, [255]), ('la8', any8, any8[1:]), ('la4', four, four)):
        g = rng.choice(v, (32, 64))
        a = np.stack([g, g, g, rng.choice(o, (32, 64))], 2).astype(np.uint8)
        assert pack.encode(a.astype(np.float32) / 255, fmt, True) == pack.tex3ds(a, fmt), fmt


def group():
    """A made-up group: read back, every sprite must be where its name says, with its edge going on around it."""
    with tempfile.TemporaryDirectory() as d:
        art = Path(d) / 'crates/view/src/art'
        art.mkdir(parents=True)
        (art / 'mod.rs').write_text('pub const GROUPS: &[&str] = &["one", "two"];')
        g = pack.Group('two', d)
        ims = [rng.integers(0, 16, (int(h), int(w), 4), np.uint8) * 17 for h, w in rng.integers(1, 90, (40, 2))]
        ims.append(rng.integers(0, 16, (256, 256, 4), np.uint8) * 17)
        for im in ims:
            im[..., 3] = np.maximum(im[..., 3], 17)         # nothing clear, so no colours change
        for i, im in enumerate(ims):
            g.sprite(f'S{i}', im, dither=False)
        g.nine('N', ims[0].repeat(8, 0).repeat(8, 1), (1, 2, 3, 4), True)
        g.texture('T', np.zeros((16, 32), np.uint8), 'l8', 'xy', mips=True)
        g.mesh('M', np.eye(12)[[0, 1, 2, 0, 2, 3]], [0, 1, 2, 3, 4, 5], [5, 1, 0])
        g.save()
        f = (Path(d) / 'assets/two.ftg').read_bytes()
        magic, count, _, size, crc = struct.unpack_from('<4sHHII', f)
        assert (magic, size, crc) == (b'FTG1', len(f), zlib.crc32(f[16:]))
        e = [struct.unpack_from('<BBHHHII', f, 16 + 16 * i) for i in range(count)]
        assert all(o % 128 == 0 and o + l <= len(f) for *_, o, l in e)
        import re
        rs = (art / 'two.rs').read_text()
        pages = {}
        for name, t, x, y, w, h in re.findall(r'const (S\d+): Sprite = Sprite \{ tex: Tex\(0x2(\w\w)\), x: (\d+), y: (\d+), w: (\d+), h: (\d+)', rs):
            t, x, y, w, h = int(t, 16), int(x), int(y), int(w), int(h)
            kind, flags, tw, th, _, o, l = e[t]
            assert kind == 4 and flags == 1 and l == tw * th * 2
            if t not in pages:
                p = np.frombuffer(f, '<u2', tw * th, o)
                yy, xx = np.mgrid[:th, :tw]
                z = sum((xx >> i & 1) << 2 * i | (yy >> i & 1) << 2 * i + 1 for i in range(3))
                p = p[(yy >> 3) * tw * 8 + (xx >> 3) * 64 + z]
                pages[t] = np.stack([p >> 12, p >> 8 & 15, p >> 4 & 15, p & 15], 2) * 17
            im = np.pad(ims[int(name[1:])] // 17 * 17, ((2, 2), (2, 2), (0, 0)), 'edge')
            x0, y0, x1, y1 = max(x - 2, 0), max(y - 2, 0), min(x + w + 2, tw), min(y + h + 2, th)
            assert (pages[t][y0:y1, x0:x1] == im[y0 - y + 2:y1 - y + 2, x0 - x + 2:x1 - x + 2]).all(), name
        kind, _, n, _, _, o, l = e[-1]
        assert kind == 0x80 and n == 4 and struct.unpack_from('<II', f, o) == (6, 3) and l == 8 + 4 * 36 + 18
        assert struct.unpack_from('<9H', f, o + 8 + 4 * 36) == (0, 1, 2, 0, 2, 3, 3, 1, 0)
        assert e[-2][6] == 32 * 16 + 16 * 8 and e[-2][1] == 15


def colours():
    """Soft white discs on clear black: no dark seam in what is next to them."""
    y, x = np.mgrid[:64, :64]
    a = np.clip(20 - np.hypot(x - 31.5, y - 31.5), 0, 1)
    b = pack.bleed(pack.rgba(np.stack([a * 0 + .5 * (a > 0)] * 3 + [a], 2).astype(np.float32)))
    assert np.abs(b[..., :3] - .5).max() < 1e-3
    s = pack.steps(np.linspace(0, 1, 256).reshape(16, 16), 15, True)
    assert s[0, 0] == 0 and s[-1, -1] == 15


def sample():
    """For tools/soft/tests/packed.rs: the same picture in every format, to be drawn by the other side."""
    data = Path(__file__).resolve().parent / 'soft/tests/data'
    y, x = np.mgrid[:22, :38]
    im = np.stack([x * 6, y * 11, 200 - x * 3, np.clip(x * 20 + y * 10, 0, 255)], 2).astype(np.uint8)
    with tempfile.TemporaryDirectory() as d:
        art = Path(d) / 'crates/view/src/art'
        art.mkdir(parents=True)
        (art / 'mod.rs').write_text('pub const GROUPS: &[&str] = &["packed"];')
        g = pack.Group('packed', d)
        for fmt in pack.KINDS:
            g.sprite(fmt.upper(), im[..., :3] if fmt in pack.OPAQUE else im, fmt)
        g.save()
        (data / 'packed.ftg').write_bytes((Path(d) / 'assets/packed.ftg').read_bytes())
        (data / 'packed.rs').write_bytes((art / 'packed.rs').read_bytes())


colours(), print('colours'), group(), print('group'), formats(), print('formats like tex3ds'), sample()
