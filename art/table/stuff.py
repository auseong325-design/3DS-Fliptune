# SPDX-License-Identifier: GPL-3.0-only
"""The solid things of the desk, photographed with clay.py from straight above, the lamp at the upper left: erasers, the rubber
keys and the plate of an organiser, the tray for tools, the clip."""
import sys
from pathlib import Path
import numpy as np
sys.path[:0] = [str(Path(__file__).resolve().parents[2] / 'tools' / 'art')]
import clay

# from the upper left of the picture; a white room, so that rubber has soft sides
LAMP = dict(up=1.0, key=(-.50, .62, -.60), warm=(1.0, .95, .86), soft=.20, sun=1.0)
ROOM = '''vec3 around(vec3 d) {
    float a = max(dot(d, normalize(vec3(-.5, .62, -.6))), 0.), low = smoothstep(-.9, .9, dot(d, vec3(-.45, .5, -.65)));
    return mix(vec3(.20, .22, .23), vec3(.52, .53, .52), low) + vec3(1.6, 1.55, 1.4) * smoothstep(.88, .97, a);
}
'''

ERASER_MAP = '''
uniform float W, D;         // half its length; 0 free, 1 pressed: flatter, longer and wider
// a block that is a little higher in the middle, all its edges worn round
float crown(vec3 p) { return .0085 * p.z * p.z; }
float rubber_(vec3 p) { float H = 5.2 - D * 1.6; vec3 q = p - vec3(0, H, 0); q.y += crown(p) + .035 * pow(max(q.x - W + 9., 0.), 2.);
    return box(q, vec3(W - 1.2 + D * 1.6, H, 11.6 + D * .9), 4.4) * .8; }
void map(vec3 p, int m) {
    U(2, 1, p.y)
    U(1, 2, rubber_(p))
    float H = 5.2 - D * 1.6; vec3 q = p - vec3(-4.2, H, 0); q.y += crown(p); vec3 b = vec3(W - 6.8, H + .55, 12.3 + D * .9);
    // folded paper: long edges rounded, the ends cut
    float s = max(length(max(abs(q.yz) - b.yz + 2.6, 0.)) + min(max(abs(q.y) - b.y, abs(q.z) - b.z) + 2.6, 0.) - 2.6, abs(q.x) - b.x);
    U(1, 3, s * .85)
}
'''
ERASER_SKIN = '''
uniform float I;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = C(0x2F7362); return; }
    if (id == 2) {
        s.rgb = C(0xF1F0EA) * (1. + (noise(p * .9 + I) - .5) * .05); s.shine = .5; s.rough = .55;
        // where it has rubbed: a little pencil on the corner
        float end = smoothstep(6., 0., W - p.x) * smoothstep(-3., 9., p.z * (mod(I, 2.) * 2. - 1.));
        s.rgb = mix(s.rgb, C(0xA9A8A6), end * (.25 + .75 * fbm(vec3(p.x * .5, I, p.z * .5))) * .75);
        return;
    }
    paper(p + I * 13., 0xF2EBD8, s);
    float z = abs(p.z);
    {
        float line = smoothstep(.6, .4, abs(z - 9.5));
        s.rgb = mix(s.rgb, C(0x2C5A78), line * .92);
    }
    // the cut end shows the thickness of the paper
    if (p.x > W - 11.3) s.rgb *= 1.12;
}
'''

KEY_MAP = '''
uniform float W, H, D;      // half of the cell; pressed
float cell(vec3 p, float g, float r) { return flat2(p.xz, vec2(W, H) - g, r); }
void map(vec3 p, int m) {
    // the plate with the hole, the edge of the hole broken
    float hole = cell(p, 1.2, 4.4), top = .0;
    U(1, 1, max(p.y - top, -(hole - max(p.y + .8, 0.) * .7)))
    U(1, 4, p.y + 2.6)
    // the key: straight sides, a round shoulder, a top that is a little hollow
    float y = 3.9 - D * 4.3; float d = cell(p, 1.75, 4.0);
    float dish = .75 * smoothstep(1.2, 6.5, -d);     // flat in the middle: that part is stretched
    U(1, 2, slab(d, p.y + 3. - (y - dish) * .5, 3. + (y - dish) * .5, 2.4) * .75)
}
'''
KEY_SKIN = '''
uniform vec3 K; uniform float I;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = C(PLATE) * (1. + (noise(p * 2.1) - .5) * .02); s.shine = .7; s.rough = .5; return; }
    if (id == 4) { s.rgb = C(0x7C7A72); return; }
    s.rgb = pow(K, vec3(2.2)) * (1. - D * .34) * (1. + (noise(p * 1.9 + I) - .5) * .05); s.shine = .75; s.rough = .62;
}
'''
PLATE = 0xC6C3B8

PLATE_MAP = '''
uniform float W, H;
void map(vec3 p, int m) {
    U(2, 1, p.y)
    U(1, 2, slab(flat2(p.xz, vec2(W, H), 7.), p.y - 2.5, 2.5, 1.5))
}
'''
PLATE_SKIN = '''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = C(0x2F7362); return; }
    s.rgb = C(PLATE) * (1. + (noise(p * 2.1) - .5) * .02); s.shine = .7; s.rough = .5;
}
'''

TRAY_MAP = '''
float well(vec3 p, float x0, float x1) {       // pressed out of sheet metal: round corners below
    vec3 q = p - vec3((x0 + x1) * .5, 9., 1.); return box(q, vec3((x1 - x0) * .5, 11., 15.6), 5.);
}
void map(vec3 p, int m) {
    float d = slab(flat2(p.xz - vec2(0, 2.), vec2(159.4, 21.5), 4.5), p.y - 2., 5., 1.4);
    float w = min(well(p, -155., -128.), well(p, -124.5, 155.));
    U(1, 2, -smin(-d, w, 1.6))
}
'''
TRAY_SKIN = '''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    s.rgb = C(0x7D8C92) * (1. + (fbm(p * .05) - .5) * .06); s.shine = .9; s.rough = .46;
    // pencils have made the bottom duller and left lines
    float low = smoothstep(4., -1., p.y);
    float line = smoothstep(.70, .78, noise(vec3(p.x * .06, 3., p.z * 1.7))) * low;
    s.rgb = mix(s.rgb, C(0x66747B), low * .35); s.rgb = mix(s.rgb, C(0x93A0A6), line * .16);
}
'''

CLIP_MAP = '''
void map(vec3 p, int m) {
    U(2, 1, p.y)
    // the black body: a wedge, its back round, z = 0 at the edge of the paper
    vec3 q = p - vec3(0, 0, 3.); float t = clamp((q.z + 7.) / 14., 0., 1.);
    float w = 19. - 1.5 * t, h = 5.4 - 4.0 * t;
    float body = max(slab(abs(q.x) - w, 0., 1., .3), abs(q.z) - 7.);
    float roof = abs(q.y) - h; vec2 v = vec2(abs(q.x) - w + 1., max(abs(q.z) - 7. + 1., roof + 1.));
    float b = (length(max(v, 0.)) + min(max(v.x, v.y), 0.) - 1.) * .8;
    U(1, 2, smin(b, rod(p, vec3(-19., 2.9, -1.6), vec3(19., 2.9, -1.6), 3.6, 1.), 2.))
    // the lips
    U(1, 2, cap(p, vec3(-17.2, 1.4, 10.), vec3(17.2, 1.4, 10.), 1.25))
    // one arm of wire, laid back over the edge
    vec3 k = vec3(abs(p.x), p.yz); float r = .95;
    float a = cap(k, vec3(9.5, 2.2, 9.6), vec3(8., 5.8, -6.), r);
    a = min(a, cap(k, vec3(8., 5.8, -6.), vec3(4.6, 5.2, -13.), r)); a = min(a, cap(k, vec3(4.6, 5.2, -13.), vec3(0., 5., -14.4), r));
    U(1, 3, a)
}
'''
CLIP_SKIN = '''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = C(0xB8B4A2); return; }
    if (id == 2) { s.rgb = C(0x1D1F22); s.shine = 2.2; s.rough = .36; return; }
    metal(p, 0xC9CBC9, .22, s);
}
'''


def scene(m, s):
    s = s.replace('PLATE', str(PLATE))
    return clay.Scene(m, clay.SKINS + s, step=.7, room=ROOM)


def eraser(s, w, down, rays=256):
    d = 1.0 if down else 0.0
    W, H = w + 4 * down, 28 + 2 * down
    return s.shoot(W, H, at=(-W / 2, -H / 2), W=w / 2, D=d, I=float(w % 7), show=1, cast=3, rays=rays, seed=w, **LAMP)


def key(s, colour, down, w=30, h=34):       # as large as a letter key: those are drawn in one piece
    k = tuple(((colour >> n) & 255) / 255 for n in (16, 8, 0))
    a = s.shoot(w, h, at=(-w / 2, -h / 2), W=w / 2, H=h / 2, D=float(down), K=k, I=3.0, show=1, cast=1, rays=384, **LAMP)
    # only what lies in the hole and its broken edge; around it the plate itself is seen
    y, x = np.mgrid[:h, :w] + .5
    q = np.maximum(np.abs(np.stack([x - w / 2, y - h / 2])) - np.array([w / 2, h / 2])[:, None, None] + 5.0, 0)
    a[..., 3] = np.clip(5.0 - np.hypot(*q) + .5, 0, 1)
    return a


def all_():
    out = {}
    s = scene(ERASER_MAP, ERASER_SKIN)
    for w in (48, 64, 88, 120):
        for down in (0, 1):
            out[f'RUBBER{w}' + '_DOWN' * down] = eraser(s, w, down)
    s = scene(KEY_MAP, KEY_SKIN)
    for name, c in (('KEY', 0x43484C), ('KEY_B', 0x71808A)):
        for down in (0, 1):
            out[name + '_DOWN' * down] = key(s, c, down)
    s = scene(PLATE_MAP, PLATE_SKIN)
    out['PLATE'] = s.shoot(48, 48, at=(-24, -24), W=23.5, H=23.5, show=1, cast=3, rays=384, **LAMP)
    out['TRAY'] = scene(TRAY_MAP, TRAY_SKIN).shoot(320, 40, at=(-160, -20), show=1, cast=1, rays=384, **LAMP)
    out['CLIP'] = scene(CLIP_MAP, CLIP_SKIN).shoot(44, 30, at=(-22, -17), show=1, cast=3, rays=384, **LAMP)
    return out
