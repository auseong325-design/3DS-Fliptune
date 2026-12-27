# SPDX-License-Identifier: MIT
"""Boxes: the room where records are chosen, the drawer with index cards, an empty box, and the box that turns as a mesh."""
import numpy as np
from clay import Scene, blur
from stuff import *

WALLS, GROUND, INSIDE, FRONT, CRATE, STAMP, BOARDS = (1 << i for i in range(7))
MAP = '''
float crate(vec3 p) {                                       // two boards on every side, posts in the corners, a bottom
    vec3 b = vec3(66, 25, 42); float d = box(p - vec3(0, 2, 0), vec3(66, 2, 42), .8);
    for (int i = 0; i < 2; i++) { float y = 13.5 + 23.5 * float(i); vec3 q = vec3(abs(p.x), p.y - y, abs(p.z));
        d = min(d, box(q - vec3(0, 0, 40), vec3(66, 10.6, 2.2), .9)); d = min(d, box(q - vec3(64, 0, 0), vec3(2.2, 10.6, 38), .9)); }
    return min(d, box(vec3(abs(p.x), p.y - 24., abs(p.z)) - vec3(59.6, 0, 35.8), vec3(2.6, 24, 2.6), .8));
}
void map(vec3 p, int m) {
    U(1, 1, p.z + 130.) U(1, 3, box(p - vec3(208, 4, -127), vec3(230, 5.5, 3.4), 1.2))
    U(2, 2, p.y)
    if ((m & 4) != 0) { float x = abs(p.x - 208.); U(4, 4, p.y + 18.) U(4, 5, box(vec3(x, p.y, p.z) - vec3(209, -6, 100), vec3(14, 12, 140), 1.5)) }
    if ((m & 8) != 0) { vec3 q = p - vec3(208, 6, 236); U(8, 6, box(q, vec3(214, 7, 32), 2.)) q.z += 13.5;
        U(8, 7, slab(max(flat2(q.xz, vec2(94, 13.5), 2.5), -flat2(q.xz, vec2(87, 10), 1.)), q.y - 7.8, 1.2, .9)) U(8, 8, slab(flat2(q.xz, vec2(88, 12), 1.), q.y - 7., .4, .1))
        vec3 s = vec3(abs(q.x) - 90.5, q.y - 9., q.z); U(8, 9, cyl(s, 1.9, 1., .6)) }
    U(16, 10, crate(p))
    if ((m & 32) != 0) { U(32, 11, box(p - vec3(0, 5, 0), vec3(17, 3.4, 9), 1.)) U(32, 12, box(p - vec3(0, .9, 0), vec3(16, .9, 8), .3))
        float y = p.y - 8., r = 4.2 + 2.6 * smoothstep(8., 17., y) - 1.4 * smoothstep(17., 26., y) ; U(32, 13, slab(length(p.xz) - r, y - 11., 12., 2.) * .7) }
    if ((m & 64) != 0) { float i = clamp(floor(p.z / 32.), 0., 3.); U(64, 14, box(p - vec3(128, 0, 16. + 32. * i), vec3(127.6, 4, 15.7), 1.1)) U(64, 15, p.y + 1.) }
}
'''
SKIN = SKINS + f'''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    if (id == 1) {{ float b = floor(p.y / 38.), e = abs(fract(p.y / 38.) - .5); wood(p.xzy, b + 61., {WALL}, {WALL_DARK}, .35, n, s); s.rgb *= 1. - smoothstep(.482, .492, e) * .7; }}
    else if (id == 3) wood(p.xzy, 77., {WALNUT}, {WALNUT_DARK}, .5, n, s);
    else if (id == 2) {{ float w = 150., b = floor(p.z / w + .5), e = abs(fract(p.z / w + .5) - .5); wood(p, b + 21., {PINE}, {PINE_DARK}, .5, n, s); s.rgb *= 1. - smoothstep(.4925, .4965, e) * .75; }}
    else if (id == 4) {{ paint(p, 0x4A3324, .15, s); s.rgb *= .25 + .75 * smoothstep(0., 200., p.z); }}
    else if (id == 5) {{ wood(p.zyx, 88., {PINE}, 0xAE7848, .5, n, s); s.rgb *= vec3(.86, .78, .70) * (.45 + .55 * smoothstep(0., 170., p.z)); }}
    else if (id == 6) {{ wood(p, 91., {PINE}, 0xAE7848, .6, n, s); s.rgb = mix(s.rgb * vec3(.95, .9, .84), C(0xF2DDB8), rim(p, n, 8, 1.6) * rubbed(p, .06) * .5); }}
    else if (id == 7) {{ satin(p, 0xE3B25C, .3, s); s.shine = 1.3; }}
    else if (id == 8) paper(p, 0xFBF4E2, s);
    else if (id == 9) {{ metal(p, 0xD8B878, .25, s); if (abs(p.x - p.z + (p.x > 208. ? -76. : 105.)) < .5) s.rgb *= .3; }}
    else if (id == 10) {{ vec3 q = p; bool side = abs(p.x) > 61.6 && abs(p.z) < 38.; wood(side ? p.zxy : p.y < 4.2 ? p : p.xzy, 40. + floor(p.y / 24.) + (side ? 7. : 0.) + step(0., p.z) * 3. + step(0., p.x) * (side ? 5. : 0.), {PINE}, 0xAE7848, .5, n, s);
        s.rgb = mix(s.rgb, C(0xF4E0BC), rim(p, n, 16, 1.) * rubbed(p, .06) * .6);
        vec2 v = vec2(abs(p.x) - 59.6, abs(p.y - 25.2) - 11.75); if (p.z > 41. && min(length(v - vec2(0, 5)), length(v + vec2(0, 5))) < 1.) {{ s.rgb = C(0x8B8378); s.metal = .7; s.shine = 1.; s.rough = .3; }} }}
    else if (id == 11) wood(p, 12., {WALNUT}, {WALNUT_DARK}, .8, n, s);
    else if (id == 12) paint(p, 0xA9382B, .4, s);
    else if (id == 14) {{ float i = floor(p.z / 32.); wood(p, 40. + i, {PINE}, 0xAE7848, .5, n, s); s.rgb = mix(s.rgb, C(0xF4E0BC), rim(p, n, 64, 1.) * rubbed(p, .06) * .6);
        vec2 v = vec2(abs(p.x - 128.) - 118., abs(p.z - 32. * i - 16.) - 7.); if (i < 2. && length(v) < 1.5) {{ s.rgb = C(0x7C746A); s.metal = .6; s.shine = 1.; s.rough = .35; }} }}
    else if (id == 15) s.rgb = C(0x2A1A10);
    else {{ paint(p, 0x26221F, 1.1, s); s.rough = .3; }}
}}
'''


def boxes(rays):
    s = Scene(MAP, SKIN)
    out = {}
    up = .39                                            # as `scene/crates.rs` looks down
    c = (1 - up * up) ** .5
    foot = 120                                          # row where the wall ends
    out['ROOM'] = s.shoot(416, 240, (0, -130 * up - foot), up=up, show=WALLS | GROUND, cast=WALLS | GROUND, rays=rays)[..., :3]
    above = dict(up=1, key=(-.44, .80, -.40), sun=.8, soft=.12)
    out['DRAWER'] = s.shoot(416, 240, (0, 0), show=INSIDE, cast=INSIDE | FRONT, rays=rays, **above)[..., :3]
    out['DRAWER_FRONT'] = s.shoot(416, 40, (0, 200), show=FRONT, cast=FRONT, rays=rays, **above)

    def thing(w, h, at, bit):
        a = s.shoot(w, h, at, show=bit, cast=bit | GROUND, rays=rays, up=.62)
        lit, dark = (s.shoot(w, h, at, show=GROUND, cast=k, rays=rays, up=.62)[..., :3].mean(2) for k in (GROUND, GROUND | bit))
        fall = np.clip(1 - dark / lit, 0, 1)
        fall = np.where(fall < .03, 0, blur(fall, .8))
        o = a[..., 3] + (1 - a[..., 3]) * fall
        return a, fall, np.concatenate([(a[..., :3] * a[..., 3:] + np.array([.13, .07, .04]) * ((1 - a[..., 3]) * fall)[..., None]) / np.maximum(o, 1e-4)[..., None], np.where(o < .03, 0, o)[..., None]], 2)
    out['EMPTY'], fall, _ = thing(192, 104, (-70, -68), CRATE)
    fall = np.where(out['EMPTY'][..., 3] > .5, 0, fall)         # its shadow alone and half as large: as wide and soft as it is, 16 steps would show
    out['EMPTY_SHADOW'] = fall.reshape(52, 2, 96, 2).mean((1, 3))
    out['BOX_WOOD'] = s.shoot(256, 128, (0, 0), show=BOARDS, cast=BOARDS, rays=rays, **above)[..., :3]
    out['STAMP_TOOL'] = thing(56, 48, (-20, -32), STAMP)[2]
    return out


def mesh():
    """The box of `scene/crates.rs`: four closed boards on a bottom, posts in its corners. Corners are (place, normal, uv, colour, gloss);
    the texture is BOX_WOOD: two boards with nails for the outside, two for the inside."""
    v, tri = [], []

    def face(p, uv, c):
        p = np.array(p, float)
        n = np.cross(p[1] - p[0], p[3] - p[0])
        n /= np.linalg.norm(n)
        k = len(v)
        for q, t, s in zip(p, uv, c):
            v.append((*q, *n, *t, s, s * .87, s * .70, .06))
        tri.extend(((k, k + 1, k + 2), (k, k + 2, k + 3)))

    def board(x0, x1, z0, z1, y0, tops, inside):
        """Upright, `tops`: its height at the corners z0 and z1. `inside`: the side the records see (0 x1, 1 x0, 2 z1, 3 z0, 4 none)."""
        a, b = tops
        P = lambda x, y, z: (x, y, z)
        c = [[P(x0, y0, z1), P(x1, y0, z1), P(x1, b, z1), P(x0, b, z1)], [P(x1, y0, z0), P(x0, y0, z0), P(x0, a, z0), P(x1, a, z0)],
             [P(x1, y0, z1), P(x1, y0, z0), P(x1, a, z0), P(x1, b, z1)], [P(x0, y0, z0), P(x0, y0, z1), P(x0, b, z1), P(x0, a, z0)]]
        for side, q in enumerate(c):
            across = 'z' if side > 1 else 'x'
            w = (z1 - z0) if across == 'z' else (x1 - x0)
            dark = inside == (2, 3, 0, 1)[side]
            top = .5 if dark else 0.
            m = min(w / 1.9, 1.) if w > .2 else .03
            u0 = .5 - m / 2 if w > .2 else .3
            high = lambda y: top + .496 * (1 - min(y / (.8 if max(tops) > .6 else .5), 1.)) + .002
            uv = [(u0, high(q[0][1])), (u0 + m, high(q[1][1])), (u0 + m, high(q[2][1])), (u0, high(q[3][1]))]
            shade = (lambda y: .30 + .95 * min(y / .5, 1.) ** 1.3 * .55) if dark else (lambda y: .90 + .10 * min(y / .3, 1.))
            face(q, uv, [shade(p[1]) for p in q])
        wide = x1 - x0 > z1 - z0
        q = [P(x0, b, z1), P(x1, b, z1), P(x1, a, z0), P(x0, a, z0)]
        uv = [(.05, .245), (.95, .245), (.95, .205), (.05, .205)] if wide else [(.05, .245), (.05, .205), (.95, .205), (.95, .245)]
        face(q, uv, [1.] * 4)

    lo = 0.
    board(-.61, .61, .725, .79, lo, (.50, .50), 3)
    board(-.61, .61, -1.05, -.985, lo, (.80, .80), 2)
    for s in (-1, 1):
        x = sorted((s * .61, s * .553))
        board(*x, -.985, .725, lo, (.62, .50), 0 if s < 0 else 1)
    q = [(-.553, .012, .725), (.553, .012, .725), (.553, .012, -.985), (-.553, .012, -.985)]
    face(q, [(.1, .98), (.9, .98), (.9, .52), (.1, .52)], [.26] * 4)
    q = [(-.61, 0, -1.05), (.61, 0, -1.05), (.61, 0, .79), (-.61, 0, .79)]
    face(q, [(.1, .98), (.9, .98), (.9, .52), (.1, .52)], [.3] * 4)
    return np.array(v, np.float32), np.array(tri)
