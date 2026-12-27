# SPDX-License-Identifier: MIT
"""The other half of the toys."""
import math
from lie import Print, Thing
from paperware import CREAM, INK, NAVY, RED


def machine(ko):
    p = Print(60, 46)
    p.box(0, 0, 60, 46, 0xCF3A2E)
    p.box(5, 4, 27, 13, CREAM, 1)
    p.text(18.4, 10.9, '뽑기' if ko else 'TOYS', RED, 'bold', .86 if ko else .74, at='mm')
    p.text(18, 24, '100', CREAM, 'bold', .86, at='mm')
    p.box(6, 31, 23, 12, 0x3A1512, 1.5)
    return p.done()


CAPSULE = Thing((66, 104), -7, '''
void thing(vec3 p) {
    P(10, box(by(p, 0., 14., 28.), vec3(31, 13., 23), 2.4)) P(11, box(by(p, 0., 15., -47.), vec3(27, 14., 4.6), 2.)) P(11, box(by(p, 0., 15., -51.), vec3(9, 4., 2.4), 1.6)) P(12, box(by(p, 0., 14., 2.6), vec3(29, 13., 2.6), .8))
    P(13, box(by(p, 0., 6., -20.), vec3(25, 5., 22), .6))
    for (int i = 0; i < 9; i++) { float a = float(i); vec3 b = vec3(-16. + 16. * mod(a, 3.) + 3. * sin(a * 2.3), 13. + 3. * sin(a * 1.7), -7. - 13. * floor(a / 3.) + 2. * cos(a * 3.1)); P(20 + i % 4, length(p - b) - 7.6) }
    vec3 h = vec3(abs(p.x), p.yz); P(14, box(by(h, 26., 15., -20.), vec3(1.4, 13., 22), .6)) P(14, box(by(p, 0., 15., -42.), vec3(26, 13., 1.4), .6))
    vec3 k = by(p, 14.5, 28., 23.); P(15, cyl(k, 10., 2.2, .8)) P(16, box(turned(by(k, 0., 3., 0.), .6), vec3(7.4, 2.8, 2.2), 1.2))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { paint(q, 0xCF3A2E, 1., s); s.rough = .28; if (n.y > .7) ink(pic(FRONT, q.xz, vec2(0, 28), vec2(60, 46)), s); } else if (id == 11) { paint(q, 0xCF3A2E, 1., s); s.rough = .28; }
    else if (id == 12) paint(q, 0x8E2620, .8, s); else if (id == 13) plastic(q, 0xE9E3D4, .5, s); else if (id == 14) { s.rgb = C(0xD3E2E6); s.shine = 2.; s.rough = .1; } else if (id == 15) metal(q, 0xCFCBC0, .3, s); else if (id == 16) metal(q, 0xDAD6CC, .2, s);
    else { int c[4] = int[4](0xF2C64A, 0x7DBBD8, 0xE88CA2, 0x92C47A); int i = id - 20; plastic(q, n.z < .15 - .3 * float(i % 2) ? 0xF6F3EA : c[i], .18, s); s.shine = 1.6; }
}
''', dict(FRONT=machine), words=True, high=32)


def marquetry():
    """Let into the lid of the box: a star of two woods in a pale line"""
    p = Print(66, 42)
    p.box(3, 3, 60, 36, None, 2, (232, 196, 132, 235), .9)
    for i in range(8):
        a, r = i * math.pi / 4, 14.5 if i % 2 == 0 else 9.5
        tip = (33 + r * math.sin(a), 21 - r * math.cos(a))
        for side, c in ((-1, (240, 208, 146, 250)), (1, (112, 62, 34, 250))):
            b = a + side * math.pi / 8
            p.poly([(33, 21), tip, (33 + 4.6 * math.sin(b), 21 - 4.6 * math.cos(b))], c)
    for x in (10.5, 55.5):
        p.poly([(x, 16.5), (x + 3.4, 21), (x, 25.5), (x - 3.4, 21)], (240, 208, 146, 240))
    return p.done()


MUSICBOX = Thing((82, 50), -8, '''
void thing(vec3 p) {
    vec3 q = by(p, -5., 0., 0.); P(10, box(by(q, 0., 7., 0.), vec3(34, 7., 22.5), .9)) P(11, box(by(q, 0., 16.6, 0.), vec3(35, 2.4, 23.5), 1.4)) P(12, box(by(q, 0., 14.2, 24.), vec3(4., 3., .8), .4))
    P(13, rod(p, vec3(29, 9, 4), vec3(37, 9, 4), 1.4, .3)) P(13, rod(p, vec3(37, 9, 4), vec3(37, 9, 15), 1.5, .5)) P(14, rod(p, vec3(36, 9, 15), vec3(43.5, 9, 15), 3.1, 1.2))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 12 || id == 13) metal(q, 0xD2AE62, .2, s); else if (id == 14) plastic(q, 0xF1EADA, .25, s);
    else { wood(q, float(id) * 1.7, 0xA0603A, 0x5C2E1C, 1.2, n, s); s.rough = .24; if (id == 11 && n.y > .8) ink(pic(TOP, q.xz, vec2(-5, 0), vec2(66, 42)), s); }
}
''', dict(TOP=marquetry()), high=20)


def plaque():
    p = Print(30, 12)
    p.box(0, 0, 30, 12, 0xD9B25C, .8)
    p.text(15, 6.6, '2007', 0x4A2C10, 'bold', .78, at='mm')
    return p.done()


GLOBE = Thing((58, 84), 16, '''
void thing(vec3 p) {
    float t = p.z - 12.; vec3 a = p.xzy; float r = 21. + 5. * smoothstep(6., 24., t); vec3 w = by(p, 0., 24., 27.);
    float base = max(length(vec2(w.x, w.y)) - (22. + 4.6 * smoothstep(-9., 6., w.z) - 1.6 * smoothstep(9., 13., w.z)), abs(w.z) - 13.) * .8; P(10, base - .6)
    vec3 g = by(p, 0., 24., -9.); P(11, length(g) - 27.5) P(12, along(by(p, 0., 24., 12.6), 21.5, 2., .8)) P(14, box(by(p, 0., 48.6, 28.), vec3(14.4, 2.2, 5.6), .6))
    P(15, rod(p, vec3(24, 24, 34), vec3(34, 20, 34), 1.4, .4)) P(15, max(length(vec2(length((by(p, 36.6, 19., 34.)).xz) - 3.4, p.y - 19.)) - 1.1, -100.))
}
''', '''
// inside: snow that has slid to the lower side of the ball, a house and trees that lie with it, painted as the water shows them
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 11) {
        vec2 v = vec2(q.x, q.z + 9.) / 27.5; float r = length(v); v *= 1. - .22 * r * r; vec3 c = mix(C(0xA9CBD8), C(0x5E93AC), smoothstep(-.9, .7, v.y));
        float hill = .30 + .06 * sin(v.x * 5.); c = mix(c, C(0xF7F8F4), smoothstep(hill, hill + .05, v.y));
        vec2 h = v - vec2(-.10, .16); float house = step(abs(h.x), .24) * step(abs(h.y - .06), .17); c = mix(c, C(0xB5533C), house); float roof = step(abs(h.x), .34 - (-.10 - h.y) * 1.15) * step(-.36, h.y) * step(h.y, -.10); c = mix(c, C(0xF4F4F0), roof);
        c = mix(c, C(0xF6D87A), step(abs(h.x + .09), .055) * step(abs(h.y - .03), .06)); c = mix(c, C(0x5C3322), step(abs(h.x - .10), .05) * step(abs(h.y - .12), .11));
        for (int i = 0; i < 2; i++) { vec2 t = v - vec2(i == 0 ? .42 : .58, i == 0 ? .30 : .36); float k = i == 0 ? 1. : .7; float w = .19 * k * fract(clamp((t.y + .52 * k) / (.52 * k), 0., .999) * 2.999) * .6 + .05 * k + (t.y / k + .52) * .16 * k; c = mix(c, C(0x2F6B4C), step(abs(t.x), w) * step(-.52 * k, t.y) * step(t.y, 0.)); }
        for (int i = 0; i < 26; i++) { vec2 f = vec2(hash(vec3(i, 1, 1)), hash(vec3(i, 2, 5))) * 1.7 - .85; c = mix(c, vec3(.95), smoothstep(.045, .02, length(v - f)) * step(length(f), .86)); }
        c *= 1. - .42 * smoothstep(.72, 1., r); s.rgb = c; s.shine = 2.6; s.rough = .06; return;
    }
    if (id == 12) { metal(q, 0xD2AE62, .25, s); return; } if (id == 14) { s.rgb = C(0xD9B25C); ink(pic(PLATE, q.xz, vec2(0, 28), vec2(30, 12)), s); s.shine = .9; s.rough = .3; return; } if (id == 15) { metal(q, 0xD2AE62, .22, s); return; }
    wood(q.xzy, 3., 0x96482C, 0x4E2014, 1.1, n, s); s.rough = .26;
}
''', dict(PLATE=plaque()), high=52)


PINWHEEL = Thing((96, 116), 28, '''
float sail(vec3 q) {       // one of the four: a corner of the square brought to the middle
    float d = max(max(-q.x, -q.z), (q.x + q.z - 34.) * .707); float up = 1.4 + 7. * smoothstep(0., 26., q.x) * smoothstep(20., 0., q.z);
    return max(d, abs(q.y - up) - .5) * .55;
}
void thing(vec3 p) {
    vec3 q = by(p, 0., 5., -20.); P(14, rod(p, vec3(0, 3, -20), vec3(0, 1.8, 58), 1.7, .4)) for (int i = 0; i < 4; i++) { vec3 k = turned(q, float(i) * 1.5708 + .35); P(10 + i, sail(k)) }
    P(15, length((by(q, 0., 6., 0.)) * vec3(1, 1.3, 1)) - 3.8)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 14) { s.rgb = C(0xF4EEE0) * (.72 + .28 * step(.5, fract((q.z + atan(q.x, 1.) * 3.) * .09))); s.shine = .7; s.rough = .4; } else if (id == 15) plastic(q, 0xF7F1E2, .2, s);
    else { int c[4] = int[4](0xF2CE4A, 0xDD5A44, 0x86C084, 0x5FAECB); paper(q, c[id - 10], s); s.shine = .5; s.rough = .5; if (n.y < 0.) s.rgb = mix(s.rgb, vec3(.9), .5); }
}
''', high=16)


def front_card():
    p = Print(72, 70)
    p.box(0, 0, 72, 70, 0xF1C886)
    p.disc(54, 15, 8.4, 0xFFF4D2)
    p.box(0, 48, 72, 22, 0x6F9160)
    p.box(10, 24, 50, 26, 0xD5422F, 5)
    p.box(10, 39, 50, 2.4, CREAM)
    for i in range(3):
        p.box(14.5 + 11.6 * i, 28, 9.4, 8.6, 0xBFE0EA, 1.4)
    p.box(50.4, 28, 6.8, 16, 0xBFE0EA, 1.2)
    for x in (22, 48):
        p.disc(x, 51, 5.6, 0x26282D)
        p.disc(x, 51, 2.4, 0xD9D5CA)
    return p.done()


CD = Thing((92, 80), 6, '''
void thing(vec3 p) {
    P(10, box(by(p, 0., 3.4, 0.), vec3(42, 3.4, 37), .8)) P(11, box(by(p, -38.8, 4.2, 0.), vec3(3.4, 3.8, 37), .5)) vec3 d = by(p, 12., 8.0, 1.5); P(12, max(cyl(d, 33., .5, .3), -cyl(d, 4., 3., .1))) P(13, box(by(p, 0., 6.9, 0.), vec3(0.), 0.) + 99.)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 12) {
        vec2 v = q.xz - vec2(12, 1.5); float r = length(v), a = atan(v.y, v.x); metal(q, 0xD4D8DC, .22, s); s.metal = .4;
        float fan = pow(abs(cos(a - .8)), 7.); vec3 hue = .5 + .5 * cos(6.283 * (vec3(0, .33, .67) + r * .034 + .1)); s.rgb = mix(s.rgb, hue, fan * .75 * smoothstep(10., 15., r));
        if (r < 10.) { s.rgb = C(0xBFC8CC); s.metal = 0.; } if (abs(r - 10.4) < .5 || abs(r - 6.) < .3) s.rgb *= .6; return;
    }
    s.shine = 1.8; s.rough = .1; if (id == 11) { s.rgb = C(0x34373C); return; } s.rgb = C(0xC4CCD0); if (n.y > .7) ink(pic(CARD, q.xz, vec2(3, 0), vec2(72, 70)), s);
}
''', dict(CARD=front_card()), high=10)


def game():
    p = Print(56, 74)
    p.box(7, 7, 42, 42, 0x8ED3E6, 5)
    p.box(7, 34, 42, 15, 0x5FB6D6, 5)
    p.box(7, 34, 42, 6, 0x5FB6D6)
    for x, y in ((14, 14), (40, 18), (33, 11), (19, 25), (43, 29)):
        p.disc(x, y, 1.4, None, line=(255, 255, 255, 210), wide=.5)
    for x in (20, 36):
        p.line([(x, 46), (x, 27)], 0xFBF7EC, 1.6)
        p.box(x - 5, 45, 10, 3, 0xFBF7EC, 1)
    for x, y, c in ((20, 42.6, 0xE4503C), (36, 42.6, 0xF2C230), (36, 39.4, 0x5AA85E), (27.5, 31, 0xF2C230), (14, 37, 0xEE86A4), (41, 23, 0xE4503C)):
        p.disc(x, y, 4., None, 1.9, line=c, wide=1.3)
    p.text(28, 56.4, 'GOAL', 0xFBF7EC, 'small', .7, at='mm')
    return p.done()


RINGS = Thing((60, 78), 8, '''
void thing(vec3 p) {
    P(10, max(box(by(p, 0., 7., 0.), vec3(29, 7., 38), 5.), -box(by(p, 0., 15.4, -9.6), vec3(21.6, 2.6, 21.6), 2.))) P(12, box(by(p, 0., 12.4, -9.6), vec3(21.8, .5, 21.8), .4))
    vec3 h = vec3(abs(p.x), p.yz); P(11, cyl(by(h, 17., 15., 26.), 8., 3.4, 1.8)) P(13, max(ring(by(h, 17., 14., 26.), 9.2, .8), -100.))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 11) { plastic(q, 0xF2BE3A, .24, s); return; } plastic(q, 0x3E9CC8, .26, s); s.shine = 1.3; if (id == 13) { s.rgb *= .6; return; }
    if (n.y > .7) ink(pic(FRONT, q.xz, vec2(0), vec2(56, 74)), s); if (id == 12) { s.shine = 2.4; s.rough = .07; }
}
''', dict(FRONT=game()), high=18)


SPRING = Thing((62, 58), 0, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 0., 0.); for (int i = 0; i < 9; i++) { float a = float(i); vec3 k = by(q, sin(a * .5) * 1.3 + a * .35, 1.6 + 3.0 * a, cos(a * .6) * .9 - a * .1); float d = length(vec2(length(k.xz) - 25., k.y * .85)) - 1.45; d = max(d, abs(k.y) - 1.15); P(10 + i, d * .85) }
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    float a = atan(q.z, q.x) / 6.2832 + .5; vec3 c = .5 + .5 * cos(6.2832 * (vec3(0., .36, .68) + a * 1. + float(id) * .012 + .05)); c = mix(c * c, c, .5); s.rgb = mix(vec3(dot(c, vec3(.3, .6, .1))), c, .72) * .92; s.shine = 1.2; s.rough = .2;
}
''', high=30)


def reel():
    """The disc of small pictures, seen where it looks out of the viewer"""
    p = Print(56, 56)
    p.disc(28, 28, 27.6, 0xF4EFE2)
    for i in range(14):
        a = i / 14 * 2 * math.pi
        x, y = 28 + 21.5 * math.cos(a), 28 + 21.5 * math.sin(a)
        p.box(x - 3.2, y - 3.2, 6.4, 6.4, (0x5B8FB8, 0xD9743E, 0x5E8C6A, 0xE3B24A)[i % 4], .8)
    p.disc(28, 28, 5, 0x9A8F7C)
    return p.done()


VIEWER = Thing((92, 70), -7, '''
void thing(vec3 p) {
    P(13, cyl(by(p, -1., 9., -19.), 27.5, .6, .3)) P(10, box(by(p, 0., 9., 6.), vec3(42, 9., 23), 6.)) P(11, box(by(p, 0., 9.6, 7.), vec3(33, 9.6, 16.5), 5.))
    vec3 h = by(vec3(abs(p.x), p.yz), 15.4, 19., 7.); P(12, max(cyl(h, 11., 3., 1.2), -cyl(by(h, 0., 2.6, 0.), 8., 2.8, .3))) P(14, length(by(h, 0., -5.4, 0.)) - 8.2)
    P(15, rod(p, vec3(40, 9, 2), vec3(45, 12, -12), 1.7, .5)) P(15, length(p - vec3(45.4, 12.4, -14)) - 3.6)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { plastic(q, 0xC8402F, .3, s); s.shine = 1.2; } else if (id == 11) plastic(q, 0xB23527, .4, s); else if (id == 12) plastic(q, 0x26282D, .4, s); else if (id == 14) { s.rgb = C(0x4E7E96); s.shine = 3.; s.rough = .05; }
    else if (id == 13) { paper(q, 0xF4EFE2, s); if (n.y > .5) ink(pic(REEL, q.xz, vec2(-1, -19), vec2(56, 56)), s); } else metal(q, 0xD6D2C6, .2, s);
}
''', dict(REEL=reel()), high=24)


def tube():
    p = Print(130, 30)
    p.box(0, 0, 130, 30, 0x2F6A6E)
    for i in range(-2, 16):
        x = 9 * i
        p.poly([(x, 30), (x + 4.5, 15), (x + 9, 30)], 0xE3B24A if i % 2 else 0xD85C44)
        p.poly([(x, 0), (x + 4.5, 15), (x + 9, 0)], 0xF3EAD6 if i % 2 else 0x7FB9B4)
        p.disc(x, 15, 2.0, 0xF3EAD6)
    return p.done()


KALEIDO = Thing((126, 38), -14, '''
void thing(vec3 p) {
    P(10, lying(by(p, 0., 14., 0.), 13.4, 46., .5)) P(11, lying(by(p, -48., 14., 0.), 14.8, 5., 1.6)) P(11, lying(by(p, 44., 14., 0.), 14.8, 2., 1.)) P(12, lying(by(p, 53., 14., 0.), 15.6, 7., 1.6)) P(13, lying(by(p, 60.6, 14., 0.), 13., .8, .3)) P(14, lying(by(p, -53.6, 14., 0.), 4., .8, .2))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { float a = atan(q.z, q.y - 14.) * 13.4; paper(q, 0x2F6A6E, s); vec2 v = vec2(q.x, mod(a + 90., 30.) - 15.); ink(pic(BAND, v, vec2(0), vec2(130, 30)), s); s.shine = .8; s.rough = .3; }
    else if (id == 11) metal(q, 0xD2AE62, .2, s); else if (id == 12) { metal(q, 0xD2AE62, .22, s); s.rgb *= .72 + .38 * step(.5, fract(atan(q.z, q.y - 14.) * 6.)); } else { s.rgb = C(id == 13 ? 0xA8CCD6 : 0x1C1D22); s.shine = 2.; s.rough = .1; }
}
''', dict(BAND=tube()), high=30)


def two(night):
    p = Print(48, 58)
    p.box(0, 0, 48, 58, 0x33507E if night else 0xF3D9A0)
    p.box(0, 42, 48, 16, 0x24443E if night else 0x7DA35C)
    if night:
        p.box(12, 14, 24, 24, 0xF6E3A6), p.line([(24, 14), (24, 38)], 0x6B4A3A, 1.6), p.line([(12, 26), (36, 26)], 0x6B4A3A, 1.6)
        p.disc(40, 8, 3.4, 0xFFF4D2)
    else:
        p.disc(37, 11, 5.6, 0xFFF7DC), p.box(7, 24, 34, 18, 0xD5422F, 4), p.box(7, 34, 34, 1.8, CREAM)
        for x in (10.5, 19.5, 28.5):
            p.box(x, 27, 7, 6, 0xBFE0EA, 1)
        for x in (15, 33):
            p.disc(x, 43, 4, 0x26282D), p.disc(x, 43, 1.6, 0xD9D5CA)
    return p.done()


TILT = Thing((58, 76), 11, '''
void thing(vec3 p) { float h = 1.6 + .0009 * p.z * p.z; P(10, box(by(p, 0., h, 0.), vec3(27, .9, 36), .5) * .85) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    s.rgb = C(0xF7F3E8); s.shine = .8; s.rough = .3; if (n.y < .5) return;
    vec2 v = q.xz - vec2(0, -4); if (abs(v.x) < 24. && abs(v.y) < 29.) { float t = smoothstep(4., 22., v.x + .3 * v.y); float w = fract(v.x * .34); vec4 a = pic(DAY, v, vec2(0), vec2(48, 58)), b = pic(NIGHT, v, vec2(0), vec2(48, 58)); ink(mix(a, b, t), s); s.rgb *= .92 + .12 * smoothstep(.0, .5, w) * smoothstep(1., .5, w); s.shine = 1.8; s.rough = .12; n = normalize(n + vec3((w - .5) * .25, 0, 0)); }
}
''', dict(DAY=two(False), NIGHT=two(True)), high=8)
