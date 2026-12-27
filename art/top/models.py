# SPDX-License-Identifier: GPL-3.0-only
"""The solid things of the long desk, photographed with clay.py from straight above, the lamp at the upper left like that of the
stationery. x and z are points of the screen, y is height."""
import math
import numpy as np
import clay
import stuff
from lie import Print
from parts import Table

LIGHT = {k: v for k, v in stuff.LAMP.items() if k != 'up'}
SHADE = (.016, .094, .078)
COMMON = clay.SKINS + '''
// brushed round in circles: the light stands across it in two fans
float fans(float a) { return .80 + .34 * pow(abs(cos(a - 2.25)), 3.) + .10 * pow(abs(cos(a - .9)), 9.); }
vec4 pic(sampler2D t, vec2 q, vec2 size) { vec2 v = q / size + .5; if (any(lessThan(v, vec2(0))) || any(greaterThan(v, vec2(1)))) return vec4(0); vec4 k = texture(t, v); return vec4(pow(k.rgb, vec3(2.2)), k.a); }
void ink(vec4 k, inout Skin s) { s.rgb = mix(s.rgb, k.rgb, k.a); }
'''
GROUND = 'if (id == 1) { s.rgb = C(0x2F7362); return; }\n'


def table(shape, skin, rays, **pictures):
    return Table_(shape, COMMON + 'void skin(int id, vec3 p, inout vec3 n, inout Skin s) {\n' + GROUND + skin + '}\n', rays, pictures)


class Table_(Table):
    def __init__(self, map_, skin, rays, pictures):
        self.scene = clay.Scene(map_, skin, {k: v.done() for k, v in pictures.items()}, step=.7, room=stuff.ROOM)
        self.rays, self.shade, self.fall, self.light, self.used = rays, np.array(SHADE), .95, {'up': 1, **LIGHT}, {}

    def alone(self, w, h, **k):
        """Without its shadow, its middle in the middle"""
        return self.shoot(w, h, (-w / 2, -h / 2), 1, 3, **k)

    def with_shade(self, w, h, rim=(4, 4, 12, 14), **k):
        """`w` x `h` round the middle, the shade beside it in `rim`. Bit 1 of `parts.thing` is the ground."""
        return self.thing(2, w, h, rim, at=(-w / 2, -h / 2), **k)


# ---- the calendar: a board bound in cloth, wire through the paper
CAL_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    U(2, 2, slab(flat2(p.xz, vec2(157, 107), 4.), p.y - 2., 2., 1.1) * .9)
}
'''
CAL_SKIN = '''
    s.rgb = C(0x2B3A67) * (.86 + .16 * noise(p * vec3(2.2, 1, .5)) + .16 * noise(p * vec3(.5, 1, 2.2))) * (1. + (fbm(p * .05) - .5) * .12); s.shine = .22; s.rough = .8;
    s.rgb = mix(s.rgb, C(0x5E6B8E), smoothstep(2.2, .4, -flat2(p.xz, vec2(157, 107), 4.)) * rubbed(p, -.04) * .45);
'''
RING_MAP = '''
float every(float x, float s, float n) { return x - s * clamp(floor(x / s + .5), -n, n); }
void map(vec3 p, int m) {
    U(1, 1, p.y)
    // two wires side by side: out of the hole in the paper, over the edge of the board
    vec3 q = vec3(abs(every(p.x, 14., 10.)) - 1.7, p.yz); float r = .85;
    float d = cap(q, vec3(0, 1.5, 8.), vec3(0, 5.6, 5.), r); d = min(d, cap(q, vec3(0, 5.6, 5.), vec3(0, 6.6, -1.), r));
    d = min(d, cap(q, vec3(0, 6.6, -1.), vec3(0, 4.6, -6.5), r)); d = min(d, cap(q, vec3(0, 4.6, -6.5), vec3(0, .8, -8.), r));
    U(2, 2, d)
    U(2, 3, max(flat2(vec2(every(p.x, 14., 10.), p.z - 8.4), vec2(3.6, 2.6), .8), abs(p.y - .3) - .25))
}
'''
RING_SKIN = '''
    if (id == 3) { s.rgb = C(0x4A4038); s.shine = 0.; return; }
    metal(p, 0xDAD9D4, .24, s);
'''

# ---- the board with the magnets
BOARD_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float e = flat2(p.xz, vec2(191, 110), 7.);
    U(2, 2, max(slab(e, p.y - 3., 3., 1.6), -(e + 8.)) * .9)
    U(2, 3, slab(e + 4., p.y - 1.2, 1.2, .3))
}
'''
BOARD_SKIN = '''
    if (id == 2) { s.rgb = C(0xB4B9BC) * (1. + (noise(vec3(p.x * .06 + p.z * .06, 1, (p.x - p.z) * 1.1)) - .5) * .05); s.metal = .55; s.shine = 1.; s.rough = .34; return; }
    // enamel that has been wiped often
    float w = noise(vec3(p.x * .02 + p.z * .012, 2., p.z * .16 - p.x * .03));
    s.rgb = C(0xE9ECEA) * (1. - .035 * smoothstep(.55, .8, w)) * (1. + (fbm(p * .02) - .5) * .05); s.shine = .8; s.rough = .30;
'''
MAGNET_MAP = '''
uniform vec3 K;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float y = p.y - 3.2; vec3 q = vec3(p.x, y + .012 * dot(p.xz, p.xz), p.z);
    U(2, 2, cyl(q, 7.4, 3.2, 1.7) * .8)
}
'''
MAGNET_SKIN = '''
    plastic(p, 0xFFFFFF, .28, s); s.rgb = pow(K, vec3(2.2)) * (1. + (fbm(p * .3) - .5) * .06);
'''

# ---- the kitchen timer from above: an enamelled ring, a dial that turns, a grip across it
TIMER_MAP = '''
float grip(vec3 p, float a) {
    p.xz = rot(a) * p.xz; float t = abs(p.x) / 52.; float w = 11. - 3.2 * t * t;
    float d = max(abs(p.z) - w, length(p.xz) - 52.); return slab(d, p.y - 15., 9. + 2. * (1. - t * t), 3.2) * .75;
}
uniform float A;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float r = length(p.xz);
    U(2, 2, slab(max(r - 97., 84. - r), p.y - 5., 5.4, 3.4) * .9)
    U(2, 3, slab(r - 86., p.y - 2.4, 2.4 + .010 * max(84. - r, 0.), .5) * .9)
    U(4, 4, slab(r - 45. - .7 * cos(atan(p.z, p.x) * 48.), p.y - 6., 3.6, 1.6) * .7)
    U(4, 5, grip(p, A))
}
'''
TIMER_SKIN = '''
    if (id == 2) { paint(p, 0xC2392B, 1.2, s); s.rough = .28; vec2 q = p.xz - vec2(0, -90.5); float t = max(abs(q.x) - (q.y + 5.) * .0 - 4.6 + (q.y + 4.5) * .5, abs(q.y) - 4.5);
        if (n.y > .5) s.rgb = mix(s.rgb, C(0xFBF3E2), smoothstep(.3, -.3, t)); return; }
    if (id == 3) { plastic(p, 0xF6F2E6, .42, s); return; }
    plastic(p, id == 4 ? 0xEDE7D8 : 0xF3EEE2, .36, s);
'''
# from the front: the skirt of the dial above, the enamelled body with the window of the counter
FRONT_MAP = '''
float drum_(vec3 p, float R, float H, float z0, float z1, float r) {        // a cylinder across the picture, flattened
    vec2 q = vec2(p.x / R, p.y / H); float d = (length(q) - 1.) * H * .62; vec2 v = vec2(d + r, abs(p.z - (z0 + z1) * .5) - (z1 - z0) * .5 + r);
    return length(max(v, 0.)) + min(max(v.x, v.y), 0.) - r;
}
void map(vec3 p, int m) {
    U(1, 1, p.y)
    U(2, 3, drum_(p, 146., 50., -101., -30., 5.) * .75)
    float b = drum_(p, 156., 58., -34., 90., 9.);
    float hole = box(p - vec3(0, 60, 34.), vec3(77., 26., 27.), 5.);
    U(2, 2, max(b, -hole) * .75)
    U(2, 4, box(p - vec3(0, 18, 34.), vec3(80., 20., 30.), 1.))
    U(2, 5, drum_(p, 150., 53., 88., 100., 3.) * .75)
}
'''
FRONT_SKIN = '''
    if (id == 2) { paint(p, 0xC2392B, 1.2, s); s.rough = .28; vec2 q = p.xz - vec2(0, -20.); float t = max(abs(q.x) - 6.5 + (6.5 - q.y) * -.0 - (q.y + 6.) * .55 + 6., abs(q.y) - 6.);
        s.rgb = mix(s.rgb, C(0xFBF3E2), smoothstep(.3, -.3, t));
        // the edge of the window is chromed
        float e = flat2(p.xz - vec2(0, 34), vec2(77, 27), 5.); if (e < 2.6) metal(p, 0xE2E0DA, .22, s); return; }
    if (id == 3) { plastic(p, 0xF6F2E6, .42, s); return; }
    if (id == 5) { plastic(p, 0x35302C, .6, s); return; }
    s.rgb = C(0x16171A); s.shine = .2; s.rough = .7;
'''

# ---- the stopwatch lying on its back
WATCH_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    vec3 q = p - vec3(0, 0, 14); float r = length(q.xz);
    U(2, 2, slab(r - 96., p.y - 9., 9., 6.5) * .9)
    U(2, 3, slab(max(r - 91., 82.5 - r), p.y - 18.5, 3.6, 1.8) * .9)
    U(2, 4, max(r - 84., p.y - 18.6))
    // stem, crown, the two that are pressed, the bow
    U(2, 2, rod(p, vec3(0, 9, -76), vec3(0, 9, -92), 9., 1.5))
    vec3 c = p - vec3(0, 9, -99); float f = atan(c.y, c.x);
    U(2, 5, (max(length(c.xy) - 11. - .5 * cos(f * 26.), abs(c.z) - 7.) - .6) * .7)
    vec3 k = vec3(abs(p.x), p.yz); vec3 a = normalize(vec3(.62, 0, -.78)); vec3 o = vec3(0, 9, 14);
    U(2, 2, rod(k, o + a * 92., o + a * 105., 5., 1.))
    U(2, 6, rod(k, o + a * 104., o + a * 116., 10.5, 2.4))
}
'''
WATCH_SKIN = '''
    if (id == 4) {
        vec2 q = p.xz - vec2(0, 14); s.rgb = C(0xF7F5EC) * (1. + (fbm(p * .04) - .5) * .02); s.shine = .7; s.rough = .30; ink(pic(FACE, q, vec2(168, 168)), s);
        // the display is sunk, the small dial turned in fine rings
        float l = flat2(q - vec2(0, 34), vec2(35, 11), 2.5); if (l < 0.) { s.rgb = C(0xA9B59A); s.shine = .9; s.rough = .2; s.rgb *= 1. - .35 * smoothstep(-2.6, 0., l) ; }
        else if (l < 1.4) s.rgb = C(0x8D9094);
        return;
    }
    if (id == 5) { metal(p, 0xCFCFCB, .26, s); return; }
    if (id == 6) { metal(p, 0xD6D5D0, .2, s); return; }
    metal(p, 0xE6E7E6, id == 3 ? .16 : .30, s); vec2 c = p.xz - vec2(0, 14); float a = atan(c.y, c.x);
    s.rgb *= fans(a) * (1. + (noise(vec3(length(c) * 2.6, 1., a * 1.5)) - .5) * .07);
'''
# its upper edge, looked at from above
BAND_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float e = flat2(p.xz, vec2(136, 95), 30.);
    float d = slab(e, p.y - 8., 8. , 6.);
    float l = length(p.xz - vec2(-64, -20)), r = length(p.xz - vec2(64, -20));
    d = max(d, 56. - min(l, r) - max(p.y - 14., 0.));
    U(2, 2, d * .8)
    U(2, 3, slab(e + 9., p.y - 2., 2., .5))
}
'''
BAND_SKIN = '''
    if (id == 3) { s.rgb = C(0x3A3D40); s.metal = .4; s.shine = .5; s.rough = .5; return; }
    metal(p, 0xE2E3E2, .34, s); s.rgb *= (.90 + .22 * smoothstep(.9, 0., abs(p.z * .011 + .45 + p.x * .0016)) + .10 * smoothstep(.3, 0., abs(p.z * .011 - .55))) * (1. + (noise(vec3(p.x * .035, 1., p.z * 2.1)) - .5) * .09);
'''
PUSH_MAP = '''
uniform float D, KIND;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float r = length(p.xz), H = 20. - D * 9., f = atan(p.z, p.x);
    U(2, 2, slab(r - 50. + .8 * cos(f * 72.) * smoothstep(-2., -6., p.y - H * 2.), p.y - H * .5 - .5, H * .5, 4.) * .75)
    U(2, 3, slab(max(r - 38., 27. - r), p.y - H - .55, .5, .3))
}
'''
PUSH_SKIN = '''
    if (id == 3) { if (KIND > .5) { paint(p, 0xC2392B, 1.2, s); s.rough = .26; } else { paint(p, 0x35424E, 1.2, s); s.rough = .26; } return; }
    metal(p, 0xEDEDEA, .24, s); s.rgb *= fans(atan(p.z, p.x));
    // turned on a lathe: fine rings, and the light goes round with them
    float r = length(p.xz); s.rgb *= 1. + .05 * sin(r * 2.6) * smoothstep(50., 44., r);
    if (n.y > .9 && r > 1.) n = normalize(n + vec3(p.x, 0., p.z) / r * .10 * sin(r * 1.3));
'''

# ---- the calculator, in one piece over both screens; z = 0 is where they meet
CALC_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    vec3 q = p - vec3(0, 0, 28.); float e = flat2(q.xz, vec2(136, 172), 14.);
    float d = slab(e, p.y - 9., 9., 5.);
    // what the paper comes out of, and the cover over the roll
    d = max(d, -box(p - vec3(0, 18, -128.), vec3(94, 7, 5.), 2.));
    U(2, 2, d * .9)
    U(2, 3, max(length(vec2(p.y - 12., (p.z + 113.) * .9)) - 11., abs(p.x) - 96.) * .85)
    U(2, 4, slab(flat2(p.xz - vec2(0, -67.), vec2(122, 27), 6.), p.y - 18., 1.6, .9))
    U(2, 6, slab(flat2(p.xz - vec2(68., -21.), vec2(54, 11), 2.), p.y - 18., 1., .5))
}
'''
CALC_SKIN = '''
    if (id == 2) { plastic(p, 0xD6D4CB, .46, s); s.rgb *= 1. + (noise(p * 2.) - .5) * .03;
        if (p.y < 12. && p.z < -120. && abs(p.x) < 95. && p.z > -134.) s.rgb *= .25; return; }
    if (id == 3) { plastic(p, 0x55585C, .3, s); s.rgb *= .8 + .2 * smoothstep(.2, .5, abs(fract(p.x * .25) - .5) * 2.); return; }
    if (id == 4) {
        plastic(p, 0x26292D, .22, s); float l = flat2(p.xz - vec2(0, -67.), vec2(114, 20), 2.);
        if (l < 0.) { s.rgb = C(0xB4BFA2) * (1. - .4 * smoothstep(-3.5, 0., l) * step(p.z, -68.)); s.shine = .7; s.rough = .25; } return;
    }
    if (id == 6) {
        // four cells behind glass, silver lines between them
        float x = (p.x - 68. + 52.) / 26., c = abs(fract(x) - .5) * 2.; s.rgb = C(0x2C1F2B) * (1. + (noise(vec3(floor(x), 1, 1)) - .5) * .4); s.shine = 1.; s.rough = .14;
        if (c > .93 || abs(fract((p.z + 21.) * .19) - .5) > .46) s.rgb = C(0x8E8790); return;
    }
'''

# ---- the alarm clock from the front, and its back
CLOCK_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float r = length(p.xz); vec3 k = vec3(abs(p.x), p.yz);
    U(2, 2, slab(r - 88., p.y - 14., 14., 8.) * .9)
    U(2, 3, slab(max(r - 82., 74. - r), p.y - 28.5, 4., 2.6) * .9)
    U(2, 4, max(r - 76., p.y - 28.6))
    // feet, the two bells on their posts, the handle over them
    U(2, 5, cap(k, vec3(52, 12, 66), vec3(68, 12, 92), 5.) )
    U(2, 5, length(k - vec3(69, 12, 94)) - 7.)
    vec3 a = normalize(vec3(.60, 0, -.80)), o = a * 104. + vec3(0, 15, 0); vec3 q = k - o; float t = dot(q, a); vec3 s = q - a * t;
    U(2, 6, rod(k, a * 84. + vec3(0, 15, 0), a * 122. + vec3(0, 15, 0), 3.4, .6))
    float d = length(vec2(length(s), max(t + 2., 0.) * 1.35)); U(2, 6, max(abs(d - 33.) - 1.3, -t - 4.) * .7)
    U(2, 6, length(k - a * 124. - vec3(0, 15, 0)) - 5.)
    float h = abs(length(vec2(p.x * .80, p.z + 74.)) - 50.); U(2, 5, max(length(vec2(h, p.y - 12.)) - 3., p.z + 92.) * .7)
}
'''
CLOCK_SKIN = '''
    if (id == 2) { paint(p, 0x6FA79A, 1.3, s); s.rough = .26; return; }
    if (id == 3) { metal(p, 0xDCD9D0, .18, s); return; }
    if (id == 4) { s.rgb = C(0xFAF5E6) * (1. + (fbm(p * .04) - .5) * .03); s.shine = .6; s.rough = .34; ink(pic(DIAL, p.xz, vec2(152, 152)), s); return; }
    metal(p, 0xD9D6CC, id == 6 ? .17 : .28, s);
'''
BACK_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float e = flat2(p.xz, vec2(136, 97), 44.);
    U(2, 2, slab(max(e, -e - 11.), p.y - 8., 8., 5.) * .9)
    float d = slab(e + 8., p.y - 4., 4., .8);
    d = max(d, -box(p - vec3(0, 10, -58.), vec3(52., 8., 17.), 3.));                         // the counter
    d = max(d, -box(p - vec3(0, 10, 7.), vec3(9., 8., 27.), 8.5));                            // the switch
    float px = p.x - 27. * clamp(floor(p.x / 27. + .5), -3., 3.);
    d = max(d, -(max(length(vec2(px, p.z - 66.)) - 8.4, 3. - p.y)));                         // a hole for each day
    U(2, 3, d * .9)
    U(2, 4, max(p.y - 2.5, e + 9.))
    vec3 k = vec3(abs(p.x), p.yz);
    U(2, 5, cyl(k - vec3(78, 8, 4), 31., 2., 1.))
    // two screws hold the plate
    U(2, 6, max(cyl(k - vec3(103, 8, -56), 6., 2., 1.2), -max(abs(k.x + (k.z + 56.) * .5 - 103.) - .9, 8.6 - k.y)))
}
'''
BACK_SKIN = '''
    if (id == 2) { paint(p, 0x6FA79A, 1.3, s); s.rough = .26; return; }
    if (id == 4) { s.rgb = C(0x16171A); s.shine = .2; return; }
    metal(p, 0xDFE0DB, .36, s); if (id == 3) s.rgb *= (.88 + .24 * smoothstep(.8, 0., abs(p.z * .011 + .3 + p.x * .002))) * (1. + (noise(vec3(p.x * .04, 1., p.z * 1.9)) - .5) * .08); else s.rough = .22;
'''
WING_MAP = '''
uniform float A;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    vec3 q = p; q.xz = rot(A) * q.xz; float x = abs(q.x);
    // a key with two round wings on a post
    float w = max(length(vec2(x - 15., q.z * 1.12)) - 13., abs(q.z) - 10.); w = smin(w, flat2(vec2(x, q.z), vec2(9, 7), 3.), 6.);
    float hole = 5.5 - length(vec2(x - 17., q.z));
    U(2, 2, slab(max(w, hole), p.y - 16., 3.2, 2.4) * .8)
    U(2, 3, cyl(p - vec3(0, 10, 0), 7.5, 11., 2.2))
}
'''
WING_SKIN = 'metal(p, 0xD9BE7A, id == 3 ? .3 : .22, s);'
KNOB_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y)
    U(2, 2, slab(flat2(p.xz, vec2(7.6, 10.5), 5.), p.y - 5., 5., 2.4) * .8)
}
'''
KNOB_SKIN = 'plastic(p, 0x2E3236, .34, s); s.rgb *= .8 + .35 * smoothstep(-.3, .3, sin(p.z * 1.6));'
PEG_MAP = '''
uniform float D;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    float H = 6. - D * 4.4; vec3 q = p - vec3(0, H, 0); q.y += .02 * dot(p.xz, p.xz);
    U(2, 2, cyl(q, 7.2, H, min(H, 1.8)) * .85)
}
'''
PEG_SKIN = 'plastic(p, 0xFFFFFF, .32, s); s.rgb = D > .5 ? C(0x3B4147) : C(0xD9482F);'


def face():
    """Sixty seconds, five marks in each, and thirty minutes in the small dial"""
    p, m = Print(168, 168), 84
    at = lambda r, a: (m + r * math.sin(a), m - r * math.cos(a))
    for i in range(300):
        a = i * math.pi / 150
        long = 10 if i % 25 == 0 else 7 if i % 5 == 0 else 3.6
        p.line([at(79, a), at(79 - long, a)], 0x24272B, 1.5 if i % 25 == 0 else 1. if i % 5 == 0 else .45)
    for i in range(12):
        x, y = at(59.5, i * math.pi / 6)
        p.text(x, y, str(i * 5 or 60), 0x24272B if i else 0xB8342A, 'bold', 1.12, at='mm')
    for i in range(30):
        a = i * math.pi / 15
        x, y = m, m - 26
        q = lambda r: (x + r * math.sin(a), y - r * math.cos(a))
        p.line([q(18), q(13.5 if i % 5 == 0 else 15.6)], 0x3B4147, .9 if i % 5 == 0 else .5)
    return p


def dial():
    p, m = Print(152, 152), 76
    at = lambda r, a: (m + r * math.sin(a), m - r * math.cos(a))
    for i in range(60):
        a = i * math.pi / 30
        p.line([at(71, a), at(63 if i % 5 == 0 else 67, a)], 0x2B2E31, 2.2 if i % 5 == 0 else .7)
    for i in range(1, 13):
        x, y = at(51.5, i * math.pi / 6)
        p.text(x, y + .4, str(i), 0x2B2E31, 'bold', 1.55, at='mm')
    return p


def all_(rays):
    o = {}
    big, soft, crisp = 'etc1a4', 'etc1a4', 'rgba8'
    t = table(CAL_MAP, CAL_SKIN, rays)
    o['CALENDAR'] = t.with_shade(320, 220, (4, 2, 12, 12)), big
    t = table(RING_MAP, RING_SKIN, rays)
    o['RINGS'] = t.with_shade(296, 22, (1, 1, 7, 9)), 'rgba4'
    t = table(BOARD_MAP, BOARD_SKIN, rays)
    o['BOARD'] = t.with_shade(386, 224, (2, 2, 10, 14)), big
    t = table(MAGNET_MAP, MAGNET_SKIN, rays)
    for i, c in enumerate((0xC8402F, 0x2F6FA8, 0xE3B02E, 0x3C8C5C)):
        o[f'MAGNET{i}'] = t.with_shade(18, 18, (1, 1, 5, 6), K=tuple((c >> n & 255) / 255 for n in (16, 8, 0))), crisp
    t = table(TIMER_MAP, TIMER_SKIN, rays)
    o['TIMER'] = t.with_shade(198, 198, (2, 2, 14, 12), A=0.), big
    for i in range(12):
        o[f'GRIP{i}'] = t.thing(4, 108, 108, (0, 0, 18, 20), at=(-54, -54), A=i * math.pi / 12), soft
    t = table(FRONT_MAP, FRONT_SKIN, rays)
    o['FRONT'] = t.with_shade(318, 206, (4, 2, 32, 26)), big
    t = table(WATCH_MAP, WATCH_SKIN, rays, FACE=face())
    o['WATCH'] = t.with_shade(196, 222, (2, 2, 22, 14)), big
    t = table(BAND_MAP, BAND_SKIN, rays)
    o['BAND'] = t.with_shade(274, 192, (3, 2, 12, 8)), big
    t = table(PUSH_MAP, PUSH_SKIN, rays)
    for k in (0, 1):
        for d in (0, 1):
            o[f'PUSH{k}' + '_DOWN' * d] = t.with_shade(104, 104, (1, 1, 18, 20), D=float(d), KIND=float(k)), soft
    t = table(CALC_MAP, CALC_SKIN, rays)
    o['CALC_TOP'] = t.thing(2, 276, 150, (3, 2, 20, 0), at=(-138, -150)), big
    o['CALC'] = t.thing(2, 276, 203, (3, 0, 20, 20), at=(-138, 0)), big
    s = stuff.scene(stuff.KEY_MAP, stuff.KEY_SKIN.replace('PLATE', str(0xD6D4CB)))
    for n, c in (('WHITE', 0xF1EFE6), ('GREY', 0x5A6168), ('RED', 0xD0602F)):
        for d in (0, 1):
            o[f'KEY_{n}' + '_DOWN' * d] = stuff.key(s, c, d, 40, 42), 'rgba4'
    t = table(CLOCK_MAP, CLOCK_SKIN, rays, DIAL=dial())
    o['CLOCK'] = t.thing(2, 200, 232, (2, 0, 26, 8), at=(-100, -130)), big
    t = table(BACK_MAP, BACK_SKIN, rays)
    o['BACK'] = t.with_shade(274, 196, (3, 2, 12, 8)), big
    t = table(WING_MAP, WING_SKIN, rays)
    for i in range(12):
        o[f'WING{i}'] = t.with_shade(58, 58, (1, 1, 11, 13), A=i * math.pi / 12), soft
    o['KNOB'] = table(KNOB_MAP, KNOB_SKIN, rays).with_shade(18, 24, (2, 2, 6, 7)), crisp
    t = table(PEG_MAP, PEG_SKIN, rays)
    for d in (0, 1):
        o['PEG' + '_IN' * d] = t.with_shade(18, 18, (1, 1, 5, 6), D=float(d)), crisp
    return o
