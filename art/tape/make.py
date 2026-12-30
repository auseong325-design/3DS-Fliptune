# SPDX-License-Identifier: MIT
"""Draws the theme Tape Deck and packs it:   python art/tape/make.py [rays]

A moulded plate with wells, and keys that lie in them, photographed with `tools/art/clay.py`. Fewer rays are quicker and grainier: 60 to
try, 1000 for the final render.
"""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
import well
from clay import SKINS, Scene
from parts import Table, crate_mesh, spot
from signs import Big, starter, star, tint

# what lies where: the same numbers as `skin::at` and the RIM of the theme's file
RIM = (3, 3, 4, 5)
PLATE, THING, ROOM, SIDE = 1, 2, 8, 32
MATERIAL, DARK = 0xD7CBAD, 0x193D43                     # the plate, and the things that are dark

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
        d = well(d, length(q - vec2(160, 134)) - 49., p.y, 5.); vec2 s = vec2(abs(q.x - 160.) - 104., q.y - 134.); d = well(d, flat2(s, vec2(36., 35.), 7.), p.y, 5.);
        for (int i = 0; i < 4; i++) d = well(d, flat2(q - vec2(46.5 + 75.6 * float(i), 216), vec2(36.5, 16), 4.), p.y, 3.); }
    if (page == 2) { d = well(d, flat2(q - vec2(160, 114.5), vec2(153, 86.5), 4.), p.y, 1.6); d = well(d, flat2(q - vec2(161, 219), vec2(154, 16), 4.), p.y, 1.6); }     // a list and the small player
    if (page == 3) d = well(d, flat2(q - vec2(160, 134), vec2(155.5, 104), 5.), p.y, 3.);                   // the keyboard
    if (page == 5) d = well(d, flat2(q - half_.xz, half_.xz, 3.), p.y, 2.6);                                // a slot of any size
    return d * .9;
}
float thing(vec3 p) {
    vec3 q = p - vec3(half_.x, high + half_.y, half_.z);
    if (form == 1) {
        float r = length(q.xz);
        if (half_.x > 20.) {
            float ring = slab(r - half_.x, q.y, half_.y, 1.2);
            float top = slab(r - 40., q.y - 1.4, half_.y, 3.);
            return min(ring, top);
        }
        return slab(r - half_.x, q.y + .8 * (1. - smoothstep(0., half_.x * .8, r)), half_.y, 1.2) * .85;
    }
    if (form == 2) {
        float edge = flat2(q.xz, half_.xz, 5.);
        float wall = slab(edge, q.y, half_.y, 1.5);
        return min(wall, slab(flat2(q.xz + vec2(0, 3), half_.xz - vec2(.6, 4.5), 5.), q.y - 2., half_.y, 2.5));
    }
    return box(q, half_, min(half_.y, 1.2));
}
void map(vec3 p, int m) {
    U(1, 1, plate(p))
    U(2, 2, thing(p))
    if ((m & 8) != 0) { U(8, 1, p.y) U(8, 1, p.z + 130.) U(8, 1, box(p - vec3(208, 6, -128), vec3(230, 6, 5), 1.5)) }
    if ((m & 32) != 0) { vec2 q = vec2(p.x - 128., mod(p.z, 64.) - 32.); U(32, 1, well(p.y, flat2(q, vec2(116, 24), 4.), p.y, 2.)) }
}
'''
SKIN = SKINS + f'''
uniform vec3 tone;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    plastic(p, 0x{MATERIAL:06X}, .5, s);
    if (id == 1 && page == 1) {{
        if (p.z >= 123. && p.z < 144.) {{
            int band = int((p.z-123.)/7.);
            if (mod(p.z-123.,7.) < 5.8) paint(p, band==0 ? 0xDF4B21 : band==1 ? 0xE69A2A : 0x27605D, .3, s);
        }}
        if (p.y < -2. && p.z > 85.) s.rgb *= .085;
        if (p.z > 190. && p.z < 192.) s.rgb *= .34;
        if (p.z > 192. && p.z < 193.) s.rgb *= 1.3;
        if (p.z >= 70. && p.z < 73. && p.x >= 22. && p.x < 299. && mod(p.x-22.,11.5) < 1.) s.rgb *= .14;
        if (abs(p.x-160.)>129. && abs(p.x-160.)<151. && p.z>=83. && p.z < 92.) {{
            float d = length(vec2(mod(abs(p.x-160.)-129.,4.)-2.,mod(p.z-83.,4.)-2.));
            if (d<1.) s.rgb *= .21;
        }}
        if (p.z > 34. && p.z < 77. && p.x > 10. && p.x < 310.) paper(p, 0xFFF7E2,s);
        float r = length(p.xz - vec2(160,134));
        if (abs(r - 47.5) < 2.) satin(p,0xB7A78B,.46,s);
    }}
    if (id == 1 && page == 2 && p.z < 200. && p.z > 28. && p.x >= 7. && p.x < 313.) {{
        paper(p,0xFFFAE8,s);
        if (p.x < 13.) s.rgb = C(p.x<9.?0x255552:p.x<11.?0xE89D2E:0xDF4D25);
        if (p.x >= 13. && p.x < 21.) s.rgb *= .78 + (p.x-13.)*.028;
        if (p.z >= 52. && p.z < 53. && p.x < 16.) s.rgb *= .5;
    }}
    if (id == 1 && page == 2 && p.z >= 211. && p.z < 226. && p.x > 300.) {{
        s.rgb = C(p.z < 216.?0xD74821:p.z<221.?0xE9A123:0x20545B);
    }}
    if (id == 1 && page == 3 && p.z > 30. && p.z < 201. && p.y < -1.8) rubber(p,0x5D5144,s);
    if (id == 2) {{
        s.rgb = tone;
        if (half_.x == 10.5) {{
            if (abs(p.z - 6.5) < .85) s.rgb = C(0xFFA53B);
            else if (mod(p.z, 2.) < .75) s.rgb *= .52;
        }}
        if (form == 0 && p.z > 2.*half_.z-2.5) s.rgb *= .63;
        if (form == 1) {{
            float r = length(p.xz - half_.xz);
            if (half_.x>20.) {{
                if (r > 40.) {{
                    satin(p,0xD8CAAC,.43,s);
                    if (r < 41.3) s.rgb *= .22;
                    if (r > 44.2) s.rgb *= .48;
                }} else {{
                    paint(p,0xB03519,1.,s);
                    s.rough = .44;
                    if (r > 37.8) s.rgb *= .60;
                    float u = smoothstep(29., 38., r);
                    n = normalize(n + vec3(p.x - half_.x,0.,p.z - half_.z) * (.004 + .008*u));
                }}
            }} else s.rough = .33;
        }}
        if (form == 2 && p.z > 57.) s.rgb *= .47;
        if (form == 2 && p.z > 56. && p.z <= 57.) s.rgb *= 1.25;
        if (form == 2 && p.z > 48. && p.z < 54. && abs(p.x-half_.x)<20.)
            s.rgb *= mod(p.z,3.) < 1.? .42:(mod(p.z,3.) < 2.? 1.23:1.);
    }}
    n = normalize(n + (vec3(noise(p * 1.7), 0, noise(p * 1.7 + 9.)) - vec3(.5, 0, .5)) * .10);              // the grain of the mould
}}
'''


def linear(c):
    return tuple(((c >> k & 255) / 255) ** 2.2 for k in (16, 8, 0))


def draw(rays):
    g, t = pack.Group('tape'), Table(MAP, SKIN, rays)
    for name, page in (('G_PLAY', 1), ('G_LIST', 2), ('G_KEYS', 3)):
        g.sprite(name, t.page(PLATE, page=page), fmt='etc1')
    well.parts(g)

    small = dict(fmt='rgba8')
    key = lambda w, h, tone, high, corner=5, **k: t.nine(THING, w, h, RIM, corner, half_=(w / 2, 2.2, h / 2), tone=linear(tone), high=high, **k)
    for name, tone, high in (('KEY', 0xF7EBCD, .8), ('KEY_DOWN', 0xDBCAA4, -2.6), ('PLATE', 0xFFF9E6, 1.6), ('DARK', DARK, 1.2), ('RETURN', 0xAD3317, .5)):
        g.nine(name, *key(24, 20, tone, high), **small)
    g.nine('SLOT', *t.hole(PLATE, 24, 12, RIM, 4, page=5, half_=(12., 1., 6.)), **small)
    for name, r, high in (('BIG', 45, 0.), ('BIG_DOWN', 45, -3.), ('ROUND', 11, .4), ('ROUND_DOWN', 11, -1.6), ('KNOB', 6, 1.)):
        g.sprite(name, t.thing(THING, 2 * r, 2 * r, (3, 3, 5, 5), form=1, half_=(float(r), 3., float(r)), high=high, tone=linear(0xCD3918 if r >= 11 else 0x643423)), **small)
    for name, height in [('SIDE', .8), ('SIDE_DOWN', -3.)]:
        g.sprite(name, t.thing(THING, 66, 64, (5, 5, 5, 5), form=2, half_=(33., 3., 32.), high=height, tone=linear(0xF0E4C6)), **small)
    g.sprite('FADER', t.thing(THING, 21, 13, RIM, half_=(10.5, 2.5, 6.5), high=1.4, tone=linear(DARK)), **small)
    for name, r in dict(TAB_ON=0x183F48, TAB=0xE4D3B2, TAB_DOWN=0xCBAB7A).items():
        top = 1 if name == 'TAB_ON' else 5
        g.sprite(name, t.shoot(64, 28, (-1.5, -top), THING | PLATE, THING | PLATE, page=3, half_=(30.5, 3., 20.), high=-1. if name == 'TAB_ON' else -3.5, tone=linear(r)), **small)

    s = Scene(MAP, SKIN)
    up, foot = .39, 120                                 # as `scene/crates.rs` looks down; row where the wall ends
    room = s.shoot(416, 240, (0, -130 * up - foot), up=up, show=ROOM, cast=ROOM, rays=rays)[..., :3]
    well.rack(g, t.page(SIDE, 256, 128), room)
    g.mesh('BOX', *crate_mesh())

    icons = starter()
    skip = Big(36, 24).poly([(1, 2), (17, 12), (1, 22)]).poly([(16, 2), (32, 12), (16, 22)]).box(32, 2, 35, 22).done()
    icons.update(S_PLAY=Big(32, 36).poly([(2, 1), (31, 18), (2, 35)]).done(),
                 S_PAUSE=Big(30, 34).round(2, 1, 11, 33, 1).round(19, 1, 28, 33, 1).done(),
                 GRIP=Big(16,18).poly([(4,5),(8,1),(12,5)]).box(1,6,15,8).box(1,10,15,12).poly([(4,13),(12,13),(8,17)]).done(),
                 S_NEXT=skip, S_PREV=skip[:, ::-1], STAR=star(8, 4.2, 17),
                 STAR_OFF=star(8, 4.2, 17) - star(5.4, 2.6, 17), STAR_ROW=star(5, 2.7, 11),
                 DOT=Big(10, 10).oval(0, 0, 6, 6).line([(5, 3), (5, 10), (9, 9)], 1.6).done()[::-1],
                 K_ALBUM=Big(16, 12).round(0, 1, 16, 11, 1).round(2, 3, 14, 8, 2, 0).oval(3, 4, 6, 7).oval(10, 4, 13, 7).box(4, 10, 12, 11, 0).done(),
                 PLAYS=Big(14, 14).oval(0, 0, 14, 14).poly([(5, 3), (11, 7), (5, 11)], 0).done())
    for name, mask in icons.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (30, 32, 36)), **small)              # the shadow of the boxes, in its own colour
    g.sprite('BLANK', np.ones((4, 4, 4)), **small)
    g.save()


if __name__ == '__main__':
    draw(int(sys.argv[1]) if len(sys.argv) > 1 else 1000)
