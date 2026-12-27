# SPDX-License-Identifier: GPL-3.0-only
"""Films: a video tape with its reels, backs for the shelf, the shelf, the recorder, the remote. Makes assets/film.ftg and
crates/table/src/art/film.rs.
    python art/film/make.py [look]        look: everything on the mat, in shots/film/things.png"""
import sys
from pathlib import Path
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / d) for d in ('tools', 'tools/art')]
import pack
from brush import Canvas, image, noise, over, step
from clay import Scene, SKINS

# black plastic: in the light it falls on a level of ETC1, or its blocks would flicker between a blue and a brown
BLACK = '0x191A2B'
RAYS = 64 if 'quick' in sys.argv else 320
PAPER = 0xF1EBDC
# two colours for each kind of label: the broad stripe and the thin one
STRIPES = ((0x2F6E9E, 0xC8452F), (0xC1502E, 0xE3A52F), (0x3F7A55, 0xD9B23C), (0x6B4A86, 0xD0607A))


def shoot(map_, skin, w, h, at=None, up=1., pictures=None, **k):
    s = Scene('void map(vec3 p, int m) {' + map_ + '}', SKINS + 'void skin(int id, vec3 p, inout vec3 n, inout Skin s) {' + skin.replace('BLACK', BLACK) + '}', pictures)
    return s.shoot(w, h, at=at or (-w / 2, -h / 2), up=up, **{'rays': RAYS, **k})


def tape():
    """The tape seen from its label's side, with the window cut out: its reels turn behind it. The end with the flap goes in
    first. 336 x 186"""
    return shoot('''
        float b = box(p, vec3(166., 9., 91.), 5.);
        b = max(b, -(box(p - vec3(0, 9.4, -78.5), vec3(200., 1.5, .7), .1)));                                 // the flap over the tape
        vec3 q = p; q.x = abs(q.x);
        b = max(b, -box(q - vec3(158., 9., -86.), vec3(4., 3., 5.), 1.));                                     // its hinges
        float w = flat2(p.xz - vec2(0, 41.), vec2(133., 42.5), 8.), f = flat2(p.xz - vec2(0, 41.), vec2(126., 36.), 5.);
        b = min(b, slab(w, p.y - 8., 3.2, 1.6)); b = max(b, -max(f, -30.));                                         // a lip around the window
        b = max(b, -box(p - vec3(0, 9.6, -48.), vec3(147.5, 1.8, 30.5), 2.));                                 // the place for the label
        b = max(b, -max(box(q - vec3(148., 9., 36.), vec3(8., 1.8, 30.), .6), abs(mod(p.z, 6.) - 3.) - 1.7));   // where the fingers hold it
        vec3 t = q; t.x = min(q.x, abs(q.x - 156.)); t.z -= 84.8;
        b = max(b, -cyl(t - vec3(0, 9., 0), 5.6, 2.4, .5));
        U(1, 1, b)
        float a = max(length(t - vec3(0, 1.4, 0)) - 8.2, length(t.xz) - 4.7); t.xz = rot(p.x * .02 + .4) * t.xz;
        U(1, 2, max(a, -max(min(abs(t.x), abs(t.z)) - .95, max(max(abs(t.x), abs(t.z)) - 3.2, 7.4 - p.y))))
    ''', '''
        if (id == 2) { metal(p, 0xD9DCE0, .3, s); s.rgb *= .12 + .88 * smoothstep(7.2, 8.3, p.y); return; }
        plastic(p, BLACK, .36, s); s.rgb = C(BLACK); if (p.z < -78.5) s.rgb *= .4;
    ''', 336, 186, light=1.3, rays=RAYS * 4)


def label(kind):
    """The paper on it, with a line to write on. 292 x 58"""
    w, h = 292, 58
    c = Canvas(w, h)
    d = c.box(0, 0, w, h, 2)
    c.paint(PAPER, d)
    c.paint(0x7A6848, c.cover(d) * np.clip(noise(h * 4, w * 4, 14, 21 + kind), 0, 1), .06)
    broad, thin = STRIPES[kind]
    c.paint(broad, c.cover(np.maximum(d, c.box(-4, 0, w + 4, 9))))
    c.paint(thin, c.cover(np.maximum(d, c.box(-4, 11, w + 4, 13))))
    c.paint(0xA79A80, c.box(12, 38.4, w - 12, 39), .75)
    c.inner(d, 1.2, .35, 0x3A2F20, -1, -1)
    c.rim(d, .6, .4, 0xFFFFFF)
    return c.done()


def glass():
    """What lies over the reels: the clear rims of both, the marks between them, the shade of the edge and a lamp far away.
    252 x 72"""
    w, h = 252, 72
    c = Canvas(w, h)
    d = c.box(0, 0, w, h, 5)
    for x in (w / 2 - 62, w / 2 + 62):
        rim = c.ball(x, 36, 57)
        c.paint(0xE6EEF2, c.cover(np.maximum(rim, d)), .07)
        c.rim(np.maximum(rim, d - 9), 1.1, .34, 0xF4F8FA)
        turn = np.arctan2(c.y - 36, c.x - x)
        c.paint(0xFFFFFF, c.cover(np.maximum(rim, d)) * np.clip(np.cos(2 * (turn + .95)), 0, 1) ** 9, .16)
    for i in range(-3, 4):
        long = 13 if i == 0 else 8
        c.paint(0xE9EEF0, c.cover(c.box(w / 2 + i * 9 - .6, 7, w / 2 + i * 9 + .6, 7 + long)), .8)
    c.inner(d, 8, .8, 0x040506, 4, 5)
    t = (c.x + c.y * .7) / (w + h * .7)
    m = step(.20, .22, t) * (1 - step(.37, .39, t)) + .6 * step(.405, .415, t) * (1 - step(.44, .45, t))
    c.paint(0xDDE8EE, m * c.cover(d + 1), .11)
    c.rim(d, .8, .3, 0xFFFFFF)
    return c.done()


def pack_():
    """Wound up tape: rings one can just see, and two fans of light that do not turn with it. 160 x 160, radius 79"""
    c = Canvas(160, 160)
    x, y = c.x - 80, c.y - 80
    r, turn = np.hypot(x, y), np.arctan2(y, x)
    fan = np.clip(np.cos(2 * (turn + .95)), 0, 1) ** 4
    rings = noise(4, 160 * 4, 3, 5)[1][np.clip((r * 7).astype(int), 0, 639)]
    c.paint(0x4A3128, r - 79)
    c.paint(0x9A7763, c.cover(r - 79) * np.clip(fan * .8 + .2 * rings, 0, 1), .85)
    c.paint(0x150D0A, c.cover(r - 79) * step(75.5, 79, r), .6)
    return c.done()


def hub():
    """The white reel with six teeth. 40 x 40"""
    return shoot('''
        float r = length(p.xz), a = atan(p.z, p.x);
        float d = cyl(p, 18.5, 2., .5); d = max(d, -(r - 11.)); d = max(d, -(abs(r - 15.) - .9) - max(0., p.y - 20.) + max(0., 1.2 - p.y));
        float s = mod(a + PI / 6., PI / 3.) - PI / 6.; vec2 q = r * vec2(cos(s), sin(s)); d = min(d, max(box(vec3(q.x - 10., p.y, q.y), vec3(3., 1.7, 1.5), .5), -100.));
        U(1, 1, d)
    ''', 'plastic(p, 0xE9E6DC, .5, s);', 40, 40)


def spine(kind):
    """A tape on the shelf, seen from its back. 296 x 32, the label 262 x 23 in it"""
    im = spines()
    c = Canvas(296, 32)
    c.c = np.repeat(np.repeat(np.dstack([im[..., :3] * im[..., 3:], im[..., 3]]), c.k, 0), c.k, 1).astype(np.float32)
    d = c.box(16, 4.5, 280, 27.5, 1.2)
    c.shadow(d, 1., .5, 0x000000, 0, .5)
    c.paint(PAPER, d)
    c.paint(0x7A6848, c.cover(d) * np.clip(noise(32 * 4, 296 * 4, 14, 31 + kind), 0, 1), .06)
    broad, thin = STRIPES[kind]
    c.paint(broad, c.cover(np.maximum(d, c.box(16, 0, 25, 40))))
    c.paint(thin, c.cover(np.maximum(d, c.box(27, 0, 29, 40))))
    c.paint(0x3A2F20, c.cover(d) * step(19, 27.5, c.y), .13)
    c.rim(d, .6, .35, 0xFFFFFF)
    return c.done()


_spines = []


def spines():
    if not _spines:
        _spines.append(shoot('''
            float b = box(p, vec3(148., 12., 15.6), 2.2); b = max(b, -box(p - vec3(0, 12., 0), vec3(134., 1., 12.6), .8));
            vec3 q = p; q.x = abs(q.x); b = max(b, -box(q - vec3(141., 12., 0.), vec3(2.6, 1.2, 9.), .6));
            U(1, 1, b)
        ''', 'plastic(p, BLACK, .4, s); s.rgb = C(BLACK);', 296, 32, light=1.3, rays=RAYS * 4))
    return _spines[0]


def shelf():
    """The back wall between two uprights, and the board on which they stand. 320 x 240"""
    a = shoot('''
        U(1, 1, box(p - vec3(0, -30., 0), vec3(200., 2., 200.), .1))
        U(2, 2, box(vec3(abs(p.x) - 160., p.y + 2., p.z), vec3(7., 34., 200.), .8))
        U(4, 3, box(p - vec3(0, 4., 112.), vec3(200., 22., 28.), 1.2))
    ''', '''
        if (id == 1) { wood(p.xyz, 3., 0x6A4A30, 0x4A3120, .3, n, s); s.rgb *= .8; }
        else if (id == 2) wood(p.zxy, 5., 0xA87B4E, 0x7C5432, .5, n, s);
        else wood(p, 8., 0xB4875A, 0x83592F, .5, n, s);
    ''', 320, 240, light=1.05)
    a[..., 3] = 1
    return a


def recorder():
    """The front half of the recorder from above: it covers the tape that goes in. 400 x 92"""
    return shoot('''
        float b = box(p - vec3(0, 0, -60.), vec3(190., 26., 100.), 4.);
        vec3 q = p; q.x = mod(q.x + 6., 12.) - 6.; float v = box(q - vec3(0, 26., -22.), vec3(3.4, 2.4, 12.), 1.); b = max(b, -max(v, abs(p.x) - 150.));
        U(1, 1, b)
        U(1, 2, box(p - vec3(0, 4., 41.), vec3(178., 15., 2.5), 1.5))
    ''', '''
        if (id == 2) { plastic(p, 0x17181B, .35, s); return; }
        satin(p, 0x83888F, .42, s); s.rgb *= .985 + .03 * noise(vec3(p.x * .015, p.yz * 2.)); if (p.z > 26.) s.rgb *= .72;
    ''', 400, 92, at=(-200, -46))


def halved(a):
    """Half as wide and high; clear points give no colour"""
    a = np.asarray(a, np.float32)
    k = a.copy(); k[..., :3] *= a[..., 3:]
    k = (k[::2, ::2] + k[1::2, ::2] + k[::2, 1::2] + k[1::2, 1::2]) / 4
    k[..., :3] /= np.maximum(k[..., 3:], 1e-6)
    return k


def remote():
    """The body of the remote: a plate of metal around the large keys, wells for all of them, an eye that lights up. 308 x 134"""
    return shoot('''
        float b = box(p, vec3(152., 11., 65.), 10.);
        b = min(b, box(p, vec3(153., 7., 66.), 7.));
        vec3 q = p; q.x = abs(q.x);
        float w = min(box(p - vec3(0, 11., -24.), vec3(49.5, 4., 25.5), 7.), box(q - vec3(97., 11., -24.), vec3(41.5, 4., 22.5), 7.));
        for (int i = 0; i < 6; i++) w = min(w, box(p - vec3(-120. + 48. * i, 11., 34.), vec3(23., 2., 13.), 5.));
        b = max(b, -box(p - vec3(0, 11., -24.), vec3(145.5, 1.5, 32.5), 7.));
        U(1, 1, max(b, -w))
        U(1, 2, max(slab(flat2(p.xz - vec2(0, -24.), vec2(144.8, 31.8), 6.5), p.y - 6., 4.6, .8), -w))
    ''', '''
        if (id == 2) { satin(p, 0xB4BAC2, .34, s); s.rgb *= .94 + .12 * noise(vec3(p.x * .02, p.y, p.z * 2.6)); return; }
        plastic(p, BLACK, .38, s); s.rgb = C(BLACK);
    ''', 308, 134, light=1.3, rays=RAYS * 4)


def eye(on):
    """The eye of the remote. Lit as long as a key is down. 16 x 12"""
    c = Canvas(16, 12)
    d = c.box(4, 3.5, 12, 8.5, 2.4)
    if on:
        c.shadow(d, 3, .9, 0xFF3A20)
    c.paint(0xFF5A3C if on else 0x5A1712, d)
    c.paint(0xFFE2C8 if on else 0xB06058, c.cover(c.box(5.6, 4.6, 9.4, 6, .7)), .85)
    c.inner(d, 1, .5, 0x100000, 0, .6)
    return c.done()


def key(w, h, colour, down):
    """A rubber key, 94 x 46 and smaller; pressed it lies deeper and has less light on its rim"""
    y = -3.6 if down else 1.4
    return shoot(f'''
        float b = box(p - vec3(0, {y}, 0), vec3({w / 2 - 2.5}, 5., {h / 2 - 2.5}), 4.8);
        b = max(b, -(length(p - vec3(0, {y + 3. + w * 6.}, 0)) - {w * 6.}));
        U(1, 1, b) U(2, 2, box(p - vec3(0, -6., 0), vec3({w / 2 - .5}, 2., {h / 2 - .5}), 6.))
    ''', f'if (id == 2) {{ plastic(p, 0x101114, .6, s); return; }} rubber(p, {colour}, s); s.shine = 1.; s.rough = .42;', w, h, light=1.2 if not down else 1.)


g = pack.Group('film')
art = dict(TAPE=tape(), GLASS=glass(), PACK=pack_(), HUB=hub(), RECORDER=recorder(), REMOTE=remote(), EYE=eye(False), EYE_ON=eye(True))
# the reels beside the time line: half as large, every point of it the middle of four
art['HUB_SMALL'] = halved(art['HUB'])
art |= {f'LABEL{i}': label(i) for i in range(4)} | {f'SPINE{i}': spine(i) for i in range(4)}
for name, w, h, colour in (('PLAY', 96, 48, '0xC9C5BA'), ('SIDE', 80, 42, '0x8B8F96'), ('SMALL', 44, 24, '0x8B8F96')):
    art[name], art[name + '_DOWN'] = key(w, h, colour, False), key(w, h, colour, True)
for name, a in art.items():
    crisp = 'rgba5551' if name[:5] in ('LABEL', 'SPINE') else 'rgba8'
    g.sprite(name, a, fmt='etc1a4' if name in ('TAPE', 'REMOTE', 'PACK') else crisp)
wall = shelf()
g.sprite('SHELF', wall, fmt='rgb565')
g.save()

if 'look' in sys.argv:
    under = np.zeros((760, 720, 3), np.float32) + np.array((.12, .42, .37), np.float32)
    under[8:80, 50:302] = (.05, .04, .035)
    a = art
    over(under, a['PACK'][::2, ::2], 30, 20); over(under, a['PACK'], 190, -30)
    y = 8
    over(under, a['TAPE'], 8, 8); over(under, a['LABEL0'], 30, 15); over(under, a['GLASS'], 50, 106); over(under, a['HUB'], 94, 122); over(under, a['HUB'], 218, 122)
    for i in range(4):
        over(under, a[f'SPINE{i}'], 8, 204 + 33 * i); over(under, a[f'LABEL{i}'], 360, 330 + 62 * i)
    over(under, a['RECORDER'], 316, 8); over(under, a['REMOTE'], 316, 110)
    x, y = 316 + 154, 110 + 67
    over(under, a['PLAY'], x - 48, y - 48); over(under, a['SIDE_DOWN'], x - 137, y - 45); over(under, a['SIDE'], x + 57, y - 45)
    for i in range(6):
        over(under, a['SMALL_DOWN' if i == 2 else 'SMALL'], x - 142 + 48 * i, y + 22)
    under[350:590, 8:328] = wall[..., :3]
    over(under, a['SPINE1'], 20, 520)
    out = ROOT / 'shots' / 'film'
    out.mkdir(parents=True, exist_ok=True)
    image(under).resize((1440, 1520), 0).save(out / 'things.png')
