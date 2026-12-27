# SPDX-License-Identifier: MIT
"""Draws the theme NEWTITLE and packs it:   python art/NEWID/make.py [rays]

A moulded plate with wells, and keys that lie in them, photographed with `tools/art/clay.py`. Fewer rays are quicker and grainier: 60 to
try, 1000 for the final render.
"""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from clay import SKINS, Scene
from parts import Table, crate_mesh, shot, spot
from signs import starter, tint

# what lies where: the same numbers as `skin::at` and the RIM of the theme's file
RIM = (3, 3, 4, 5)
PLATE, THING, KNOB, ROOM, TRAY, SIDE = (1 << i for i in range(6))
MATERIAL, DARK = 0xB9BFC5, 0x30353B                     # the plate, and the things that are dark

MAP = '''
uniform int page, form; uniform vec3 half_; uniform float high, big;
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
// cuts a well with this outline into d, `deep` points down, with soft edges
float well(float d, float outline, float y, float deep) { return smax(d, -max(outline, -y - deep), 1.6); }
float plate(vec3 p) {
    vec2 q = p.xz; float d = p.y;
    if (page > 0 && page < 4) d = well(d, flat2(q - vec2(160, 12), vec2(170, 14.5), 1.), p.y, 3.);          // the channel of the tabs
    if (page == 1) {                                                                                       // play
        d = well(d, flat2(q - vec2(160, 55.5), vec2(151, 22.5), 4.), p.y, 1.6);
        d = well(d, length(q - vec2(160, 134)) - 49., p.y, 5.); vec2 s = vec2(abs(q.x - 160.) - 104., q.y - 134.); d = well(d, length(s) - 36., p.y, 5.);
        for (int i = 0; i < 4; i++) d = well(d, flat2(q - vec2(46.5 + 75.6 * float(i), 216), vec2(36.5, 16), 4.), p.y, 3.); }
    if (page == 2) { d = well(d, flat2(q - vec2(160, 114.5), vec2(153, 86.5), 4.), p.y, 1.6); d = well(d, flat2(q - vec2(161, 219), vec2(154, 16), 4.), p.y, 1.6); }     // a list and the small player
    if (page == 3) d = well(d, flat2(q - vec2(160, 134), vec2(155.5, 104), 5.), p.y, 3.);                   // the keyboard
    if (page == 4) { d = well(d, flat2(q - vec2(116, 120), vec2(81, 81), 3.), p.y, 6.); d = well(d, flat2(q - vec2(302, 120), vec2(92, 81), 4.), p.y, 2.); }     // above: cover and names
    if (page == 5) d = well(d, flat2(q - half_.xz, half_.xz, 3.), p.y, 2.6);                                // a slot of any size
    return d * .9;
}
float thing(vec3 p) {
    vec3 q = p - vec3(half_.x, high + half_.y, half_.z);
    if (form == 1) { float r = length(q.xz); return slab(r - half_.x, q.y + .8 * (1. - smoothstep(0., half_.x * .8, r)), half_.y, 1.2) * .85; }          // round, a little hollow
    return box(q, half_, min(half_.y, 1.8));
}
float tray(vec3 p) { vec3 b = vec3(52, 11, 30); float d = box(p - vec3(0, 11, 0), b, 2.); return smax(d, -max(flat2(p.xz, b.xz - 5., 2.), 3. - p.y), 1.2) * .8; }
void map(vec3 p, int m) {
    U(1, 1, plate(p))
    U(2, 2, thing(p))
    if ((m & 8) != 0) { U(8, 1, p.y) U(8, 1, p.z + 130.) U(8, 1, box(p - vec3(208, 6, -128), vec3(230, 6, 5), 1.5)) }
    U(16, 3, tray(p))
    if ((m & 32) != 0) { vec2 q = vec2(p.x - 128., mod(p.z, 64.) - 32.); U(32, 1, well(p.y, flat2(q, vec2(116, 24), 4.), p.y, 2.)) }
}
'''
SKIN = SKINS + f'''
uniform vec3 tone;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    plastic(p, 0x{MATERIAL:06X}, .5, s);
    if (id == 2) s.rgb = tone;
    if (id == 3) s.rgb *= 1.04;
    n = normalize(n + (vec3(noise(p * 1.7), 0, noise(p * 1.7 + 9.)) - vec3(.5, 0, .5)) * .10);              // the grain of the mould
}}
'''


def linear(c):
    return tuple(((c >> k & 255) / 255) ** 2.2 for k in (16, 8, 0))


def draw(rays):
    g, t = pack.Group('NEWID'), Table(MAP, SKIN, rays)
    for name, page in (('G_PLAY', 1), ('G_LIST', 2), ('G_KEYS', 3)):
        g.sprite(name, t.page(PLATE, page=page), fmt='etc1')
    g.sprite('WALL', t.page(PLATE, 416, 240, page=4), fmt='etc1')

    small = dict(fmt='rgba8')
    key = lambda w, h, tone, high, corner=5, **k: t.nine(THING, w, h, RIM, corner, half_=(w / 2, 2.2, h / 2), tone=linear(tone), high=high, **k)
    for name, tone, high in (('KEY', 0xD3D8DC, .8), ('KEY_DOWN', 0xBEC4C9, -2.6), ('PLATE', 0xE2E6E9, 1.6), ('DARK', DARK, 1.2)):
        g.nine(name, *key(24, 20, tone, high), **small)
    g.nine('SLOT', *t.hole(PLATE, 24, 12, RIM, 4, page=5, half_=(12., 1., 6.)), **small)
    for name, r, high in (('BIG', 45, 0.), ('BIG_DOWN', 45, -3.), ('SIDE', 32, 0.), ('SIDE_DOWN', 32, -3.), ('ROUND', 11, .4), ('ROUND_DOWN', 11, -1.6), ('KNOB', 6, 1.)):
        g.sprite(name, t.thing(THING, 2 * r, 2 * r, (3, 3, 5, 5), form=1, half_=(float(r), 3., float(r)), high=high, tone=linear(0xD3D8DC)), **small)
    g.sprite('FADER', t.thing(THING, 21, 13, RIM, half_=(10.5, 2.5, 6.5), high=1.4, tone=linear(DARK)), **small)
    for name, r in dict(TAB_ON=0xE2E6E9, TAB=0xC2C8CD, TAB_DOWN=0xAEB5BB).items():
        top = 1 if name == 'TAB_ON' else 5
        g.sprite(name, t.shoot(64, 28, (-1.5, -top), THING | PLATE, THING | PLATE, page=3, half_=(30.5, 3., 20.), high=-1. if name == 'TAB_ON' else -3.5, tone=linear(r)), **small)

    s = Scene(MAP, SKIN)
    up, foot = .39, 120                                 # as `scene/crates.rs` looks down; row where the wall ends
    g.sprite('ROOM', s.shoot(416, 240, (0, -130 * up - foot), up=up, show=ROOM, cast=ROOM, rays=rays)[..., :3], fmt='etc1')
    g.sprite('EMPTY', shot(s, 136, 76, (-60, -46), TRAY, PLATE, rays, up=.62, page=0), fmt='etc1a4')
    g.texture('BOX_SIDE', t.page(SIDE, 256, 128), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())

    for name, mask in starter().items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (30, 32, 36)), **small)              # the shadow of the boxes, in its own colour
    g.sprite('SLEEVE', t.page(PLATE, 64, 64, page=0), fmt='rgb565')
    g.sprite('BLANK', np.ones((4, 4, 4)), **small)
    g.save()


if __name__ == '__main__':
    draw(int(sys.argv[1]) if len(sys.argv) > 1 else 1000)
