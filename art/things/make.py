# SPDX-License-Identifier: MIT
"""Pictures of everything that lies in the drawer: assets/things.ftg and crates/table/src/lying.rs.

    python art/things/make.py                    packs what lies in pic/
    python art/things/make.py shoot [name ...]   photographs the models of this folder into pic/ first (all of them, or these)
    python art/things/make.py solid [name ...]   takes the pictures of finished toys out of shots/photo (all that lie there, or these):
                                                 `cargo run --release -p ft-table --example photo` makes them from the toys themselves
    python art/things/make.py wood               makes the drawer itself again (wood.py), then packs

`pic/<name>.png` is a thing as it lies: seen from above, turned as it usually lies, light from the upper left, clear around it, one
point to a point of the screen. A thing with words on it has `<name>.en.png` as well, one that can look otherwise when it is put
back (`toy::look`) `<name>.1.png` and so on. `<name>.shade.png` (grey, white is dark) is the
shade it throws, larger than the picture by 14 points on every side; when it is missing it is made from the outline. Whoever has a finished model of
a thing puts its picture in the place of the one here, about as large, and runs the first line."""
import json
import sys
from pathlib import Path
import cv2
import numpy as np
from PIL import Image
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(HERE), str(ROOT / 'tools'), str(ROOT / 'tools/art'), str(ROOT / 'art/cassette')]
PIC = HERE / 'pic'
# where the origin of a toy is in its picture, in points from the middle: with it the toy itself takes the place of the picture
SOLID = PIC / 'solid.json'
ROOM = 14                       # points that a shade is larger than its picture, on every side
# the picture, and the number of the page or toy it stands for
THINGS = dict(memo='page::NOTE', sticky='page::STICKY', words='page::WORDS', paint='page::PAINT', diary='page::DIARY', flip='page::FLIP', mix='page::MIX',
              voice='page::VOICE', calendar='page::CALENDAR', booth='page::BOOTH', qr='page::QR', photos='page::PHOTOS', reader='page::BOOK', film='page::FILM', pc='page::PC',
              box='page::HEAP', lens='page::SEARCH', tin='page::BIN', chart='page::CHART',
              cassette='toy::CASSETTE', globe='toy::GLOBE', phone='toy::PHONE', lying='toy::LYING', keys='toy::KEYS', capsule='toy::CAPSULE', camera='toy::CAMERA',
              musicbox='toy::MUSICBOX', pinwheel='toy::PINWHEEL', floppy='toy::FLOPPY', cd='toy::CD', rings='toy::RINGS', spring='toy::SPRING', viewer='toy::VIEWER',
              kaleido='toy::KALEIDO', tilt='toy::TILT')
LOOSE = 'leaf slip print pad micro envelope tape record pencil'.split()    # drawn at any place and turn
ALL = [*THINGS, *LOOSE]


def model(name):
    if name == "qr":
        from types import SimpleNamespace
        return SimpleNamespace(turn=5)
    import importlib
    for m in ('paperware', 'gear', 'made', 'toys', 'toys_b'):
        t = getattr(importlib.import_module(m), name.upper(), None)
        if t is not None:
            return t
    sys.exit(f'no model called {name}')


def developed(im):
    """Colours as on a print that has been in a drawer for some years: a little less of them, the brightest parts softer"""
    c, a = im[..., :3], im[..., 3:]
    grey = c @ np.array((.30, .59, .11), np.float32)
    c = grey[..., None] + (c - grey[..., None]) * .84
    c = c * np.array((.985, .965, .925), np.float32) + np.array((.012, .010, .014), np.float32)
    return np.concatenate([np.clip(c, 0, 1), a], 2)


def shoot(names):
    PIC.mkdir(exist_ok=True)
    for name in names:
        if name == "qr":
            import runpy
            runpy.run_path(str(ROOT / "art/qr/make.py"))
            continue
        t = model(name)
        for ko in ((True, False) if t.words else (True,)):
            im, shade, mid = t.shoot(ko, 640)
            a = im[..., 3]
            ys, xs = np.where(a > .02)
            x0, y0, x1, y1 = max(0, xs.min() - 1), max(0, ys.min() - 1), xs.max() + 2, ys.max() + 2
            cut = developed(im)[y0:y1, x0:x1]
            end = '' if ko else '.en'
            Image.fromarray((cut * 255 + .5).astype(np.uint8), 'RGBA').save(PIC / f'{name}{end}.png')
            if ko:
                s = np.pad(shade, ROOM + 2)[y0 + 2:y1 + 2 * ROOM + 2, x0 + 2:x1 + 2 * ROOM + 2]
                s = cv2.GaussianBlur(s.astype(np.float32), (0, 0), .8)
                h, w = s.shape
                y, x = np.mgrid[:h, :w]
                edge = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y))
                s = np.clip(s - .035, 0, 1) * np.clip(edge / 7, 0, 1)
                Image.fromarray((np.clip(s, 0, 1) * 255 + .5).astype(np.uint8), 'L').save(PIC / f'{name}.shade.png')
        print(name, end=' ', flush=True)
    print()


def solid(names):
    at = json.loads(SOLID.read_text()) if SOLID.exists() else {}
    for f in sorted((ROOT / 'shots/photo').glob('*.png')):
        name, *en = f.stem.split('.')
        if en or names and name not in names:
            continue
        others = ['en', *map(str, range(1, 10))]
        for old in ('shade', *others):
            (PIC / f'{name}.{old}.png').unlink(missing_ok=True)
        for g in (f, *(f.with_name(f'{name}.{o}.png') for o in others)):
            if not g.exists():
                continue
            both = np.asarray(Image.open(g).convert('RGB')).astype(np.float32) / 255
            dark, light = both[:, :320], both[:, 320:]
            a = np.clip(1 - (light - dark).mean(2), 0, 1)
            a[a < .03] = 0
            c = np.clip(dark / np.maximum(a, .05)[..., None], 0, 1)
            if g == f:              # the others are cut out at the same place
                ys, xs = np.where(a > 0)
                x0, y0, x1, y1 = xs.min() - 1, ys.min() - 1, xs.max() + 2, ys.max() + 2
            Image.fromarray((np.dstack([c, a])[y0:y1, x0:x1] * 255 + .5).astype(np.uint8), 'RGBA').save(PIC / g.name)
        at[name] = [160 - (x0 + x1) / 2, 120 - (y0 + y1) / 2]
        print(name, (x1 - x0, y1 - y0), at[name])
    SOLID.write_text(json.dumps(at, indent=0) + '\n', encoding='utf-8', newline='\n')


def cast(a):
    """The shade of a thing of which only the outline is known: close below it, and soft to the lower right"""
    a = np.pad(a, ROOM).astype(np.float32)
    move = lambda dx, dy: cv2.warpAffine(a, np.float32([[1, 0, dx], [0, 1, dy]]), (a.shape[1], a.shape[0]))
    return np.clip(np.maximum(cv2.GaussianBlur(move(2.5, 1.8), (0, 0), 1.4) * .72, cv2.GaussianBlur(move(4.5, 3), (0, 0), 3.2) * .55), 0, 1)


def outline(a):
    """Around the thing, convex, at most ten corners, from the middle of its picture"""
    ys, xs = np.where(a > .5)
    h = cv2.convexHull(np.stack([xs, ys], 1).astype(np.float32))
    e = .5
    while True:
        p = cv2.approxPolyDP(h, e, True)[:, 0]
        if len(p) <= 10:
            break
        e += .25
    p = np.rint(p + .5 - np.array((a.shape[1], a.shape[0])) / 2).astype(int)
    if np.sum(p[:, 0] * np.roll(p[:, 1], -1) - np.roll(p[:, 0], -1) * p[:, 1]) < 0:
        p = p[::-1]             # clockwise on the screen
    return [(int(x), int(y)) for x, y in p]


def digits():
    """Large numbers for the page of the calendar"""
    from lie import Print
    for i in range(10):
        p = Print(16, 24)
        p.text(8, 12, str(i), 0xFFFFFF, 'bold', 1.55, at='mm')
        a = np.asarray(p.done().convert('RGBA')).astype(np.float32)[..., 3] / 255
        k = p.K
        yield a[:24 * k, :16 * k].reshape(24, k, 16, k).mean((1, 3))


def cards():
    """The index cards of the months, white, for the console to tint: the card with its shadow on the desk (nine parts), its tab"""
    from lie import Print
    rng = np.random.default_rng(3)

    def paper(p, w, h):
        """Its edge catches the light above and to the left; the card is a little uneven."""
        k = p.K
        a = np.asarray(p.done().convert('RGBA')).astype(np.float32)[: h * k, : w * k] / 255
        solid = a[..., 3]
        up = np.clip(solid - np.roll(solid, (k * 3 // 4, k * 3 // 4), (0, 1)), 0, 1)
        down = np.clip(solid - np.roll(solid, (-k * 3 // 4, -k * 3 // 4), (0, 1)), 0, 1)
        # the middle of the card repeats
        grain = np.tile(rng.normal(0, 1, (24, 24)), (3, 5))[12: 12 + h, 12: 12 + w].astype(np.float32)
        grain = cv2.GaussianBlur(grain, (0, 0), .6)
        grain = cv2.resize(grain, (w * k, h * k), interpolation=cv2.INTER_LINEAR) * .02
        v = np.clip(.95 + grain + .05 * up - .16 * down, 0, 1)
        fall = np.zeros_like(solid)
        fall[k * 2:, k:] = solid[: -k * 2, : -k]
        fall = cv2.GaussianBlur(fall, (0, 0), 1.6 * k) * .42
        alpha = solid + (1 - solid) * fall
        c = np.dstack([v * solid + np.float32(c0) * (1 - solid) for c0 in (.10, .08, .06)] + [alpha])
        c = c.reshape(h, k, w, k, 4)
        m = c[..., 3:]
        rgb = (c[..., :3] * m).sum((1, 3)) / np.maximum(m.sum((1, 3)), 1e-4)
        return np.dstack([rgb, m.mean((1, 3))[..., 0]])

    p = Print(48, 48)
    p.box(5, 5, 38, 38, 0xFFFFFF, 3)
    yield 'CARD', paper(p, 48, 48)
    p = Print(72, 28)
    p.poly([(4, 28), (4, 8), (5, 5.2), (8, 4), (60, 4), (63, 5), (65, 8), (70, 28)], 0xFFFFFF)
    yield 'TAB', paper(p, 72, 28)


def inside():
    """The inside of the tin out of its picture, cut so that it can be of any size: 52 points of every corner, 24 points between
    them that repeat"""
    a = np.asarray(Image.open(PIC / 'inside.png').convert('RGBA')).astype(np.float32) / 255
    a = np.pad(a, ((0, 5), (0, 4), (0, 0)))         # room for its shade
    s = np.asarray(Image.open(PIC / 'inside.shade.png').convert('L')).astype(np.float32)[ROOM:, ROOM:, None][:a.shape[0], :a.shape[1]] / 255 * .7
    m = a[..., 3:]
    a = np.dstack([(a[..., :3] * m + np.float32((.05, .08, .07)) * s * (1 - m)) / np.maximum(m + s * (1 - m), 1e-4), m + s * (1 - m)])
    for axis in (0, 1):
        a = np.moveaxis(a, axis, 0)
        n = len(a)
        middle = a[n // 2 - 8:n // 2 + 8].mean(0, keepdims=True)
        a = np.concatenate([a[:52], np.repeat(middle, 24, 0), a[n - 52:]])
        a = np.moveaxis(a, 0, axis)
    grain = cv2.GaussianBlur(np.tile(np.random.default_rng(8).normal(0, 1, (24, 24)), (6, 6)).astype(np.float32), (0, 0), .7)[16:16 + 128, 16:16 + 128]
    solid = np.clip(a[..., 3:] * 4 - 3, 0, 1)
    a[..., :3] = np.clip(a[..., :3] * (1 + grain[..., None] * .022 * solid), 0, 1)
    return a


def pack_all():
    import pack
    import wood
    g = pack.Group('things')
    wood.into(g)
    rows = []
    for name in ALL:
        im = np.asarray(Image.open(PIC / f'{name}.png').convert('RGBA')).astype(np.float32) / 255
        en = PIC / f'{name}.en.png'
        big = name.upper()
        g.sprite(big, im, 'rgba4')
        if en.exists():
            g.sprite(big + '_EN', np.asarray(Image.open(en).convert('RGBA')).astype(np.float32) / 255, 'rgba4')
        more = sorted(PIC.glob(f'{name}.[1-9].png'))
        for k, other in enumerate(more, 1):
            g.sprite(f'{big}_{k}', np.asarray(Image.open(other).convert('RGBA')).astype(np.float32) / 255, 'etc1a4')
        f = PIC / f'{name}.shade.png'
        s = np.asarray(Image.open(f).convert('L')).astype(np.float32) / 255 if f.exists() else cast(im[..., 3])
        h, w = s.shape
        s = cv2.resize(np.pad(s, ((0, h & 1), (0, w & 1))), ((w + 1) // 2, (h + 1) // 2), interpolation=cv2.INTER_AREA)
        g.sprite(big + '_SHADE', s, 'a4', dither=True)
        rows.append((name, big, en.exists(), len(more), outline(im[..., 3])))
    for i, im in enumerate(digits()):
        g.sprite(f'DIGIT{i}', im, 'a4', dither=True)
    (_, card), (_, tab) = cards()
    g.nine('CARD', card, (12, 12, 12, 12), repeat=True, fmt='rgba4')
    g.sprite('TAB', tab, 'rgba4')
    g.nine('INSIDE', inside(), (52, 52, 52, 52), repeat=True, fmt='rgba4', dither=True)
    g.save()
    from layout import CM, PLACES
    rs = '''// SPDX-License-Identifier: GPL-3.0-only
//! Written by `art/things/make.py`: the pictures of the things in the drawer, their shades and outlines, and where they lie.
#![cfg_attr(rustfmt, rustfmt::skip)]
use crate::{art::things as art, page};
use ft_draw::Sprite;
use ft_view::toy;

pub struct Lies {
    /// With Korean words on it, with English ones
    pub looks: [Sprite; 2],
    /// Instead of that when `toy::look` is 1, 2 and so on, of the same size
    pub more: &'static [Sprite],
    /// Half as fine as the screen; larger than the picture by `ROOM` points on every side
    pub shade: Sprite,
    /// Its outline from the middle of the picture, clockwise and convex
    pub outline: &'static [(i8, i8)],
    /// How far it is turned in the picture, clockwise
    pub turn: f32,
    /// If the toy itself was photographed: points to the centimetre, and where its origin is, from the middle of the picture
    pub cm: f32,
    pub origin: Option<(f32, f32)>,
}
/// A thing and the place it lies at when nobody has moved it: its middle, in points from the upper left corner of the first floor
pub struct Thing {
    /// Of the page or the toy
    pub number: u8,
    pub lies: &'static Lies,
    pub at: (i16, i16),
}
'''
    rs += f'pub const ROOM: f32 = {ROOM:.1f};\n'
    at = json.loads(SOLID.read_text())
    for name, big, en, n, p in rows:
        more = ', '.join(f'art::{big}_{k + 1}' for k in range(n))
        origin = 'Some((%.1f, %.1f))' % tuple(at[name]) if name in at else 'None'
        rs += f'pub static {big}: Lies = Lies {{ looks: [art::{big}, art::{big}{"_EN" if en else ""}], more: &[{more}], shade: art::{big}_SHADE, outline: &{p}, turn: {np.radians(model(name).turn):.3f}, cm: {CM.get(name, 11):.1f}, origin: {origin} }};\n'
    rs += f'pub static DIGITS: [Sprite; 10] = [{", ".join(f"art::DIGIT{i}" for i in range(10))}];\n'
    rs += '/// The later ones lie over the earlier ones.\npub static THINGS: &[Thing] = &[\n'
    for name, at in PLACES.items():
        rs += f'    Thing {{ number: {THINGS[name]}, lies: &{name.upper()}, at: {at} }},\n'
    rs += '];\n'
    (ROOT / 'crates/table/src/lying.rs').write_text(rs, encoding='utf-8', newline='\n')


if __name__ == '__main__':
    if sys.argv[1:2] == ['shoot']:
        shoot(sys.argv[2:] or [*ALL, 'inside'])
    if sys.argv[1:2] == ['solid']:
        solid(sys.argv[2:])
    if sys.argv[1:2] == ['wood']:
        import wood
        wood.paint()
    pack_all()
