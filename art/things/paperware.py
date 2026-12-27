# SPDX-License-Identifier: MIT
"""The stationery: what one opens to write, to draw, to look at. Every one has its name printed on it."""
import math
from lie import Print, Thing, label

CREAM, INK, RED, NAVY = 0xF6EEDC, 0x33291F, 0xC23A30, 0x2B3A67


def memo(ko):
    p = Print(62, 84)
    p.paste(label('메모장' if ko else 'NOTES'), (62 - label('메모장' if ko else 'NOTES').w) / 2, 24)
    for i in range(3):
        p.line([(13, 60 + 6.5 * i), (49, 60 + 6.5 * i)], (240, 232, 208, 150), .7)
    return p.done()


MEMO = Thing((62, 88), -6, '''
void thing(vec3 p) {
    float hole = length(vec2(every(p.x, 6.2, 4.), p.z + 37.5)) - 1.5;
    P(11, max(box(by(p, 0., .8, 1.5), vec3(31, .8, 42), .6), -hole))
    P(12, box(by(p, 0., 5., 2.), vec3(30, 3.6, 40.6), .5))
    vec3 c = tipped(by(p, 0., 9.5, -39.5), -.012); P(10, max(box(by(c, 0., 0., 42.), vec3(31.4, .75, 42), .6), -hole))
    vec3 r = by(p, 0., 5.4, -41.); r.x = every(p.x, 6.2, 4.); P(13, loop_(r, 5.4, .62))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10 || id == 11) { cloth(q, 0x3C6B5C, s); s.shine = .4; s.rough = .55; if (n.y > .6) { ink(pic(FRONT, q.xz, vec2(0, 2), vec2(62, 84)), s); } if (id == 11) s.rgb *= .8; }
    else if (id == 12) leaves(q, s);
    else metal(q, 0xD8D6D0, .28, s);
}
''', dict(FRONT=memo), True, 12)


def band(ko):
    p = Print(60, 17)
    p.box(0, 0, 60, 17, 0xFBF7EC)
    p.box(0, 0, 60, 1.1, 0x4A8FA8)
    p.box(0, 15.9, 60, 1.1, 0x4A8FA8)
    if ko:
        p.word(30, 9, '쪽지', 0x1F4A5E, .92)
    else:
        p.text(30, 8.7, 'STICKY', 0x2E5F74, 'bold', .94, at='mm')
    return p.done()


STICKY = Thing((56, 56), 8, '''
void thing(vec3 p) {
    P(12, box(turned(by(p, 3., 2., 3.), -.12), vec3(25.5, 2., 25.5), .3))
    P(11, box(turned(by(p, -1.5, 5.6, 1.), .07), vec3(25, 1.6, 25), .3))
    vec3 q = by(p, 0., 10., -1.); P(10, box(q, vec3(25, 2.7, 25), .3))
    float up = .00011 * pow(max(q.x * .7 + q.z * .7 - 9., 0.), 3.4); P(13, box(by(q, 0., 3.0 + up, 0.), vec3(25, .28, 25), .2) * .8)
    P(14, box(by(q, 0., .3, -5.), vec3(25.5, 3.25, 8.6), .3))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    int c = id == 12 ? 0x8CC7E0 : id == 11 ? 0xF2A3B4 : 0xF2D65E; paper(q, c, s); s.shine = .1;
    if (id != 13 && id != 14) s.rgb *= .84 + .16 * smoothstep(.25, .75, abs(fract(q.y * 1.3) - .5) * 2.);
    if (id == 14) { paper(q, 0xFBF7EC, s); if (n.y > .6) ink(pic(BAND, q.xz, vec2(0, -6), vec2(60, 17)), s); }
}
''', dict(BAND=band), True, 14)


CRAYONS = (0xD9362E, 0xF07A2A, 0xF6C62F, 0x8CC63F, 0x2E9B57, 0x39A9C8, 0x2C5BB0, 0x7A4BA0, 0xE77FA4, 0x8A5633, 0x4A4A4E, 0xF2EEE2)


def sleeve(ko):
    p = Print(84, 28)
    p.box(0, 0, 84, 28, 0xF2B632)
    p.box(0, 0, 84, 2.4, 0xD9362E)
    p.poly([(0, 28), (0, 23), (26, 20), (56, 24), (84, 18), (84, 28)], 0x3E8E5A)
    p.disc(71, 12, 5.4, 0xD9362E)
    for a in range(10):
        c, s = math.cos(a * math.pi / 5), math.sin(a * math.pi / 5)
        p.line([(71 + 7 * c, 12 + 7 * s), (71 + 9.2 * c, 12 + 9.2 * s)], 0xD9362E, 1.1)
    p.text(5, 12.6, '크레용' if ko else 'CRAYONS', 0x3A2418, 'bold', 1.17 if ko else .86, at='lm')
    return p.done()


PAINT = Thing((86, 62), 5, '''
void thing(vec3 p) {
    float b = box(by(p, 0., 6., 0.), vec3(42, 6., 30), .8);
    P(10, max(b, -box(by(p, 0., 9., -20.), vec3(40.6, 7.8, 22), .4)))
    vec3 c = by(p, 0., 5.6, -13.); float i = clamp(floor(c.x / 6.7 + 6.), 0., 11.); c.x -= (i - 5.5) * 6.7; c.z += hash(vec3(i, 3, 5)) * 1.6;
    P(20, along(by(c, 0., 0., 4.), 3.05, 14., .3))
    float t = clamp((-c.z - 8.5) / 6., 0., 1.); P(21, max(along(by(c, 0., 0., -10.6), mix(2.6, 1.2, t), 4.6, .5), -100.) * .8)
}
''', '''
const int WAX[12] = int[12](''' + ', '.join(hex(c) for c in CRAYONS) + ''');
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { paint(q, 0xF2B632, .7, s); if (n.y > .6) ink(pic(LID, q.xz, vec2(0, 16), vec2(84, 28)), s); else if (q.z < 28. && q.y < 11.) paper(q, 0xE9DFC8, s); if (n.z > .6) s.rgb = C(0x2F7348); }
    else { int i = int(clamp(floor(q.x / 6.7 + 6.), 0., 11.)); vec3 c = C(WAX[i]); s.rgb = c * (.92 + .1 * noise(q * .9)); s.shine = .6; s.rough = .45;
        if (id == 20 && q.z > -17.) { s.rgb = mix(c, vec3(1), .10) * (1. - .55 * smoothstep(.6, .9, sin((q.z + 14.) * 1.9)) * step(q.z, -11.)); s.shine = .2; s.rough = .8; } }
}
''', dict(LID=sleeve), True, 13)


def diary(ko):
    p = Print(66, 84)
    p.box(0, 0, 66, 84, 0xEFC453)
    for i in range(17):
        p.line([(4 * i + 1, 0), (4 * i + 1, 84)], (255, 246, 214, 60), .6)
    p.box(5, 6, 56, 22, CREAM, 1.5, 0xE07B39, 1.2)
    p.text(33, 17.4, '그림일기' if ko else 'MY DIARY', 0xA63A24, 'bold', 1.08 if ko else .78, at='mm')
    p.box(8, 33, 50, 36, 0xBDE3EE, 0, CREAM, 1.8)
    p.box(9.8, 57, 46.4, 10.2, 0x7DB95C)
    p.disc(18, 42, 4.6, 0xE8543A)
    for a in range(8):
        c, s = math.cos(a * math.pi / 4 + .2), math.sin(a * math.pi / 4 + .2)
        p.line([(18 + 6.2 * c, 42 + 6.2 * s), (18 + 8.4 * c, 42 + 8.4 * s)], 0xE8543A, 1.)
    p.poly([(33, 50), (33, 62), (50, 62), (50, 50)], 0xF6EEDC)
    p.poly([(30.5, 51), (52.5, 51), (41.5, 41)], 0xC9503C)
    p.box(39, 55, 5, 7, 0x8A5633)
    p.disc(24, 55.5, 2.6, 0xF4CFA6)
    p.line([(24, 58), (24, 63)], 0x3B6FB0, 3.)
    p.line([(20.5, 60), (27.5, 59)], 0xF4CFA6, 1.1)
    p.box(9, 73, 48, 7, CREAM, 1)
    p.text(12, 76.8, '3-2' if ko else 'June', 0x5B4A3A, 'small', .7, at='lm')
    p.line([(26, 78.4), (54, 78.4)], 0xB9A98A, .6)
    return p.done()


DIARY = Thing((68, 86), 7, '''
void thing(vec3 p) {
    P(12, box(by(p, .4, 2.2, .6), vec3(32.4, 2.0, 41.4), .5))
    vec3 q = by(p, 0., 4.7, 0.); q.y -= .00006 * pow(max(q.x * .75 + q.z * .65 - 20., 0.), 3.3); P(10, box(q, vec3(33, .5, 42), .4) * .8)
    P(14, box(by(p, -31.5, 5.0, -18.), vec3(.5, .5, 4), .3)) P(14, box(by(p, -31.5, 5.0, 18.), vec3(.5, .5, 4), .3))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { paint(q, 0xEFC453, .45, s); if (n.y > .5) ink(pic(FRONT, q.xz, vec2(0), vec2(66, 84)), s); if (q.x < -29.6) s.rgb = C(0x2F6E9E); }
    else if (id == 12) leaves(q, s); else metal(q, 0xC9C9C6, .3, s);
}
''', dict(FRONT=diary), True, 9)


def flip(ko):
    p = Print(56, 42)
    p.box(0, 0, 56, 42, 0x3F7FB5)
    p.box(0, 0, 11, 42, 0x26303C)
    if ko:
        p.word(33.5, 11, '플립북', CREAM, .92)
    else:
        p.text(33.5, 11, 'FLIP', CREAM, 'bold', 1.17, at='mm')
    for i, (a, b) in enumerate(((.9, -.7), (.3, .5), (-.5, 1.))):           # somebody who runs over the pages
        x, y, c = 20 + 13 * i, 27.5 - (1.4 if i == 1 else 0), (246, 238, 220, 110 + 70 * i)
        p.disc(x + 1.2, y - 3.6, 2., c)
        p.line([(x + .8, y - 1), (x, y + 4)], c, 1.5)
        p.line([(x, y + 4), (x + 4 * a, y + 7), (x + 4 * a - 1.5, y + 10)], c, 1.2)
        p.line([(x, y + 4), (x + 4 * b, y + 7), (x + 4 * b - 2, y + 9.5)], c, 1.2)
        p.line([(x + .5, y + .5), (x + 3.5 * b, y + 3)], c, 1.)
        p.line([(x + .5, y + .5), (x - 3.5 * b, y + 2)], c, 1.)
    return p.done()


FLIP = Thing((58, 44), -11, '''
void thing(vec3 p) {
    vec3 q = p; q.x -= p.y * .22; P(12, box(by(q, .6, 7., .3), vec3(27, 6.6, 20.4), .4))
    P(10, box(by(q, 0., 14.2, 0.), vec3(28, .7, 21), .5)) P(10, box(by(q, 0., .7, 0.), vec3(28, .7, 21), .5))
    P(13, box(by(q, -23.4, 7.4, 0.), vec3(5., 7.8, 21.2), .8))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    q.x -= q.y * .22;
    if (id == 12) { leaves(q * vec3(1, 1.6, 1), s); }
    else if (id == 13) cloth(q, 0x26303C, s);
    else { paint(q, 0x3F7FB5, .5, s); if (n.y > .6) ink(pic(FRONT, q.xz, vec2(0), vec2(56, 42)), s); }
}
''', dict(FRONT=flip), True, 20)


def inlay(ko):
    p = Print(84, 54)
    p.box(0, 0, 84, 54, 0xF5ECD6)
    for i, c in enumerate((0xD8472F, 0xEB7B32, 0xF3B23C)):
        p.box(0, 33 + 4.4 * i, 84, 4.4, c)
    p.box(5, 5, 9, 9, 0x26303C, .6)
    p.text(9.7, 9.8, 'A', CREAM, 'small', .9, at='mm')
    p.text(48, 18, '믹스테이프' if ko else 'mixtape', 0x1E3486, 'pen', 1.3, at='mm', turn=-3)
    p.line([(17, 27.5), (79, 27.5)], 0xC7B894, .6)
    p.text(80, 51.4, '60', 0x5B4A3A, 'small', .8, at='rb')
    return p.done()


MIX = Thing((90, 58), -4, '''
void thing(vec3 p) {
    P(10, box(by(p, 1., 5.5, 0.), vec3(43, 5.5, 28), 1.2)) P(11, box(by(p, -40.5, 6., 0.), vec3(3.4, 6., 28.6), 1.))
    P(11, box(by(p, 2., 11.2, 27.4), vec3(41.5, .5, .6), .3)) P(11, box(by(p, 2., 11.2, -27.4), vec3(41.5, .5, .6), .3)) P(11, box(by(p, 43.2, 11.2, 0.), vec3(.7, .5, 28), .3))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { s.rgb = C(0xF5ECD6); if (n.y > .5) ink(pic(CARD, q.xz, vec2(1.6, 0), vec2(84, 54)), s); else s.rgb = C(0x4A443E); s.rgb = s.rgb * .93 + .015; s.shine = 1.6; s.rough = .10; }
    else { s.rgb = C(0xB9C0C2); s.shine = 2.; s.rough = .14; }
}
''', dict(CARD=inlay), True, 12)
