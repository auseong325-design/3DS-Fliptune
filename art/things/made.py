# SPDX-License-Identifier: MIT
"""What the drawer keeps: a box of cards that parts it by months, and the plain kinds of things that were made. What is on them (a
picture, the first words) is put there by `made.rs`, so these stand straight. The pencil lies on the empty mat."""
import math
from lie import Print, Thing

# cards by month in an open box of kraft board
BOX = Thing((84, 64), -6, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 13., 0.); P(11, max(box(q, vec3(40, 13, 29), 1.), -box(by(q, 0., 2., 0.), vec3(38.2, 13, 27.2), .5)))
    float k = clamp(floor((p.z + 22.) / 5.6 + .5), 0., 7.); vec3 c = tipped(by(p, .8 * hash(vec3(k, 3, 1)), 18., -22. + 5.6 * k), .12 + .05 * hash(vec3(k, 7, 2)));
    P(12, box(c, vec3(36.4, 13.4, .35), .15) * .55) P(12, box(by(c, -26. + 17.4 * mod(k, 4.), 15.6, 0.), vec3(8., 3.4, .35), .15) * .55)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 11) { paper(q, 0xC49A66, s); s.rgb *= .94 + .12 * noise(q * vec3(.05, .6, .6)); return; }
    float k = clamp(floor((q.z + 22.) / 5.6 + .5), 0., 7.), m = mod(k, 4.);
    paper(q, m < .5 ? 0xE9C46A : m < 1.5 ? 0xD98C7A : m < 2.5 ? 0x9DBBA0 : 0x9FB7CC, s); if (q.y < 31.) s.rgb = mix(s.rgb, C(0xF5EEDC), .55);
}
''', high=26)

# a page of the writing pad, torn off
LEAF = Thing((50, 58), 0, '''
float lift(vec3 p) { return .5 + 2.4 * smoothstep(8., 40., p.x * .6 + p.z); }
void thing(vec3 p) { float e = -27. + .5 * noise(vec3(p.x * 1.4, 1, 1)); P(10, max(box(by(p, 0., lift(p), 0.), vec3(23, .3, 27), .2) * .8, e - p.z)) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    paper(q, 0xF8F3E4, s); if (n.y < .5) return;
    s.rgb = mix(s.rgb, C(0xB7CAD4), .8 * smoothstep(.6, .3, abs(every(q.z + 13., 9., 4.) )) * step(-14., q.z)); s.rgb = mix(s.rgb, C(0xD98C84), .8 * smoothstep(.6, .3, abs(q.x + 18.)));
}
''', high=6)

# a sheet of the sticky pile; grey, because it takes any colour
SLIP = Thing((50, 50), 0, '''
float lift(vec3 p) { return .5 + 6.5 * pow(smoothstep(-6., 24., p.z), 2.) * (.75 + .25 * smoothstep(-20., 20., p.x)); }
void thing(vec3 p) { P(10, box(by(p, 0., lift(p), 0.), vec3(23, .3, 22.5), .2) * .7) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { paper(q, 0xF6F4EE, s); }
''', high=10)

# a drawing or a photograph on heavy paper with a white edge
PRINT = Thing((58, 46), 0, '''
float lift(vec3 p) { return .5 + .0011 * p.x * p.x; }
void thing(vec3 p) { P(10, box(by(p, 0., lift(p), 0.), vec3(27, .5, 21), .3) * .85) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { paper(q, 0xF7F3E8, s); }
''', high=5)

# leaves bound on the left
PAD = Thing((64, 46), 0, '''
void thing(vec3 p) { P(12, box(by(p, 0., 3., 0.), vec3(29, 3., 21), .4)) P(10, box(by(p, 3.5, 6.2 + .02 * max(0., p.x - 6.) * max(0., p.x - 6.) * .12, 0.), vec3(25.5, .3, 21), .2) * .8) P(11, box(by(p, -26.4, 3.8, 0.), vec3(3.4, 3.6, 21.6), .8)) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { if (id == 12) leaves(q, s); else if (id == 11) cloth(q, 0x3A4654, s); else paper(q, 0xF6F1E4, s); }
''', high=10)


def micro():
    p = Print(52, 34)
    p.box(5, 4, 42, 13, 0xF4EBD6, 1)
    p.box(5, 4, 42, 2.4, 0xC8553A)
    p.box(15, 19.5, 22, 8, 0x23252A, 2)
    return p.done()


# a small cassette out of the recorder
MICRO = Thing((58, 40), 0, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 3.4, 0.); float b = box(q, vec3(26, 3.2, 17), 1.2);
    for (int i = 0; i < 2; i++) { vec3 h = by(q, i == 0 ? -7. : 7., 0., 6.6); b = max(b, -cyl(h, 3.4, 9., .1)); P(12, cyl(h, 2.6, 2.6, .3)) }
    P(10, b)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { if (id == 12) plastic(q, 0xEFEAE0, .3, s); else { plastic(q, 0x4A4D55, .4, s); if (n.y > .7) ink(pic(FACE, q.xz, vec2(0), vec2(52, 34)), s); } }
''', dict(FACE=micro()), high=8)

# an envelope for whatever else lies there
ENVELOPE = Thing((64, 48), 0, '''
void thing(vec3 p) { P(10, box(by(p, 0., 1.4 - .0008 * p.x * p.x, 0.), vec3(28, 1., 20), .5) * .9) vec3 f = by(p, 0., 2.6, -3.); P(11, max(box(f, vec3(28, .3, 17), .2), (abs(p.x) * .64 + (p.z + 20.) - 18.) * .8)) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { paper(q, 0xB08E62, s); s.rgb *= .95 + .1 * noise(q * vec3(.9, .3, .2)); if (id == 10) s.rgb *= .62 + .38 * smoothstep(0., 2.2, (abs(q.x) * .64 + q.z + 2.) * .84); }
''', high=6)

PENCIL = Thing((190, 16), -24, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 5., 0.); q.yz = rot(.35) * q.yz; float a = atan(q.z, q.y); a = mod(a + .5236, 1.0472) - .5236; float r = length(q.yz) * cos(a);
    float tip = clamp((q.x - 62.) / 26., 0., 1.); P(10, max(max(r - 4.6, abs(q.x + 6.) - 72.), length(q.yz) - 5. * (1.02 - tip)) * .85) P(11, max(length(q.yz) - 4.9 * (1. - (q.x - 62.) / 26.), abs(q.x - 74.) - 12.) * .8)
    P(12, lying(by(q, -81., 0., 0.), 4.9 - .3 * step(.5, fract(q.x * .5)), 5., .3)) P(13, lying(by(q, -88., 0., 0.), 4.5, 4., 1.6))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { paint(q, 0x2E6B58, .6, s); s.rough = .22; if (abs(q.x + 70.) < 1.4) s.rgb = C(0xE3C27A); if (abs(q.x + 48.) < 13. && q.y > 6. && abs(q.z) < 1.2 && fract(q.x * .32) < .6) s.rgb = C(0xE3C27A); }
    else if (id == 11) { if (q.x > 81.) { s.rgb = C(0x34343A); s.shine = .8; s.rough = .4; } else { paper(q, 0xE3BC88, s); s.rgb *= .9 + .2 * noise(q * vec3(.2, 1.5, 1.5)); } }
    else if (id == 12) metal(q, 0xD9C48C, .25, s); else { s.rgb = C(0xC76A5E); s.shine = .3; }
}
''', high=14)

# the same cassette three times as large, for the upper screen
TAPE = Thing((174, 120), 0, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 10., 0.); float b = box(q, vec3(78, 9.6, 51), 3.);
    for (int i = 0; i < 2; i++) { vec3 h = by(q, i == 0 ? -21. : 21., 0., 19.8); b = max(b, -cyl(h, 10.2, 27., .3)); float a = atan(h.z, h.x); P(12, cyl(h, 7.6 + .9 * step(.55, fract(a * .955)), 7.8, .6) * .8) }
    b = max(b, -(length(by(q, 72., 0., 45.).xz) - 1.7)); b = max(b, -(length(by(q, -72., 0., 45.).xz) - 1.7)); b = max(b, -(length(by(q, 72., 0., -45.).xz) - 1.7)); b = max(b, -(length(by(q, -72., 0., -45.).xz) - 1.7));
    P(10, b) P(11, max(box(by(q, 0., 9.7, 41.), vec3(46 - (q.z - 41.) * .5, 1.4, 8.5), .6), -100.))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { if (id == 12) plastic(q, 0xEFEAE0, .3, s); else { plastic(q, 0x4A4D55, .4, s); if (n.y > .7 && id == 10) ink(pic(FACE, q.xz / 3., vec2(0), vec2(52, 34)), s); } }
''', dict(FACE=micro()), high=24)


def record():
    p = Print(62, 62)
    p.box(0, 0, 62, 62, 0x3E4E5C)
    p.box(0, 0, 62, 62, None, 0, 0x2C3945, 1.2)
    p.disc(31, 31, 20, 0x1F2226)
    for r in (17.5, 15, 12.5):
        p.line([(31 + r * math.cos(a / 24 * math.pi), 31 + r * math.sin(a / 24 * math.pi)) for a in range(49)], 0x31353B, .5)
    p.disc(31, 31, 7.6, 0xD9B45C)
    p.disc(31, 31, 1.5, 0x1F2226)
    return p.done()


# a sleeve for a song that has no picture, or that is not on the card any more
RECORD = Thing((68, 68), 0, '''
void thing(vec3 p) { P(10, box(by(p, 0., 1., 0.), vec3(31, .6, 33.3), .2)) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { paper(q, 0x3E4E5C, s); if (n.y > .5) ink(pic(FACE, q.xz / vec2(1, 1.075), vec2(0), vec2(62, 62)), s); }
''', dict(FACE=record()), high=4)

# the tin from above, empty: what was thrown away is spread out in it on the lower screen. `make.py` cuts it into nine parts, so
# everything between its corners is the same all along
INSIDE = Thing((124, 124), 0, '''
float edge(vec3 p) { vec2 q = abs(p.xz) - vec2(60. - 36.); return length(max(q, vec2(0))) + min(max(q.x, q.y), 0.) - 36.; }
void thing(vec3 p) {
    float o = edge(p);
    P(11, max(max(o, abs(p.y - 8.5) - 8.5), -max(o + 2.4, 2. - p.y)))
    P(12, length(vec2(o + 13., p.y - 1.2)) - 1.7)
    P(13, length(vec2(o + 1.6, p.y - 17.)) - 2.6)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    float o = edge(q);
    if (id == 13 && o > -2.3) { paint(q, 0x2E5E8C, .3, s); s.rough = .22; s.shine = 1.; }
    else if (id == 13) metal(q, 0xE0D9C4, .3, s);
    else if (o > -1.2) { paint(q, 0x2E5E8C, .3, s); s.rough = .22; if (abs(q.y - 8.) < 2.) s.rgb = C(0xF3E6C8); }
    else { satin(q, 0xD6D2CC, .5, s); s.shine *= .5; }
}
''', high=18)
