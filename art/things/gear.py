# SPDX-License-Identifier: MIT
"""The other half of the stationery: what stands on a desk, what records, what is read and watched; and what lies with the
things that were made: the glass, the tin, the chart of the month."""
import math
from lie import Print, Thing, label
from paperware import CREAM, INK, NAVY, RED


def month(ko):
    p = Print(64, 46)
    p.box(0, 0, 64, 46, 0xFBF6EA)
    p.box(0, 7, 64, 16, RED)
    if ko:
        p.word(32, 16, '달력', 0xFFFAEE, .9)
    else:
        p.text(32, 15.2, 'CALENDAR', CREAM, 'bold', .8, at='mm')
    p.line([(3, 43.4), (61, 43.4)], 0xD9CDB4, .7)
    return p.done()


# the day of today is written on its page by the drawer
CALENDAR = Thing((68, 62), 3, '''
void thing(vec3 p) {
    vec3 a = tipped(by(p, 0., 13., 3.), .34); P(10, box(a, vec3(32, .7, 24), .4)) P(12, box(by(a, 0., -1.8, .8), vec3(33, 1.0, 25.4), .4))
    P(12, box(by(p, 0., .7, -3.), vec3(33, .7, 27), .4))
    vec3 r = by(a, 0., .3, -23.); r.x = every(p.x, 6.6, 4.); P(13, loop_(r, 2.3, .55)) P(14, max(cyl(by(vec3(every(p.x, 6.6, 4.), a.yz), 0., .6, -21.2), 1.2, .25, .1), -100.))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    vec3 a = tipped(by(q, 0., 13., 3.), .34);
    if (id == 10) { paper(q, 0xFBF6EA, s); if (tipped(n, .34).y > .6) ink(pic(PAGE, a.xz, vec2(0, 1), vec2(64, 46)), s); }
    else if (id == 12) paint(q, 0x2B3A67, .5, s); else if (id == 14) { s.rgb = C(0x4A3A30); s.shine = 0.; } else metal(q, 0xD8D6D0, .28, s);
}
''', dict(PAGE=month), True, 22)


def dymo(s):
    """Letters pressed into a strip of plastic"""
    w = Print(1, 1).width(s, 'bold', .85) + 7
    p = Print(w, 12)
    p.box(0, 0, w, 12, 0xB02A2A, .8)
    p.text(w / 2, 6.3, s, 0xFBF1E8, 'bold', .85, at='mm')
    return p


def dial(ko):
    p = Print(34, 80)
    k = dymo('녹음' if ko else 'REC')
    p.paste(k, 17 - k.w / 2, 60.5)
    for i in range(7):
        for j in range(4):
            p.disc(8 + 3 * i, 8 + 3 * j, .85, (20, 22, 26, 235))
    p.box(5.5, 21, 23, 14.5, 0x2A2D31, 1.2)
    p.box(7, 22.4, 20, 11.6, 0xB9C6A4, .6)
    p.text(17, 28.6, '00:42', 0x2E3A2A, 'small', .74, at='mm')
    return p.done()


VOICE = Thing((36, 82), -9, '''
void thing(vec3 p) {
    P(10, box(by(p, 0., 6., 0.), vec3(17, 6., 40), 4.2))
    P(11, cyl(by(p, 0., 12.2, 4.6), 6.4, 1.2, .7)) P(12, cyl(by(p, 0., 12.6, 4.6), 4.6, 1.9, 1.0))
    P(13, box(by(p, -9.8, 12.2, 15.), vec3(4.4, 1., 2.7), .8)) P(13, box(by(p, 0., 12.2, 15.), vec3(4.2, 1., 2.7), .8)) P(13, box(by(p, 9.8, 12.2, 15.), vec3(4.4, 1., 2.7), .8))
    P(14, box(by(p, 17.2, 7., -14.), vec3(.9, 1.6, 6.), .6))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { satin(q, 0xAEB4BA, .34, s); if (q.y < 5.2) plastic(q, 0x2A2E34, .4, s); s.rgb *= 1. - .5 * smoothstep(.35, .1, abs(q.y - 5.2)); if (n.y > .9) ink(pic(FACE, q.xz, vec2(0), vec2(34, 80)), s); }
    else if (id == 11) metal(q, 0xD6D4CE, .22, s); else if (id == 12) plastic(q, 0xC8281E, .25, s); else plastic(q, 0x33373D, .35, s);
}
''', dict(FACE=dial), True, 14)


def verse(ko):
    p = Print(62, 70, 0xFAF6EA)
    p.text(7, 5, '가사' if ko else 'LYRICS', INK, 'bold', 1.1 if ko else .78)
    ink = (60, 52, 48, 235)
    wide = (31, 26, 34, 22, 30, 27)
    for i, w in enumerate(wide):
        y = 25 + 7.2 * i
        if i < 4:
            p.box(4, y - 1.7, 11, 3.2, (194, 58, 48, 210), .5)
            p.box(6, y - .8, 7, 1.2, (250, 230, 220, 220))
        x = 19
        for k in (5, 8, 4, 9, 6):
            k = min(k, 19 + w - x)
            if k > 1:
                p.box(x, y - 1.1, k, 2., ink, .7)
            x += k + 2
    return p.done()


WORDS = Thing((64, 72), 9, '''
float lift(vec3 p) { return 1.2 + 2.6 * exp(-pow(p.z * .11, 2.)) * 0. + 1.6 * smoothstep(20., 34., p.z + p.x * .3) + 1.1 * abs(p.z) / 35. + .5 * sin(p.x * .08 + 1.); }
void thing(vec3 p) { float h = lift(p); P(10, box(by(p, 0., h, 0.), vec3(31, .3, 35), .2) * .75)
    vec3 c = by(p, 21., lift(vec3(21, 0, -33)) + .2, -31.); P(12, min(min(cap(c, vec3(-3, .5, -4), vec3(-3, .5, 7), .55), cap(c, vec3(3, .5, -4), vec3(3, .5, 9), .55)), min(cap(c, vec3(-3, .5, 7), vec3(-1, .5, 9), .55), min(cap(c, vec3(-1, .5, 9), vec3(3, .5, 9), .55), cap(c, vec3(-3, .5, -4), vec3(3, .5, -4), .55))))) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 12) { metal(q, 0xC9CCD0, .2, s); return; }
    paper(q, 0xFAF6EA, s); ink(pic(SHEET, q.xz, vec2(0), vec2(62, 70)), s); s.rgb *= 1. - .16 * exp(-abs(q.z) * 1.3) - .10 * exp(-abs(q.x + 1.) * 1.6);
}
''', dict(SHEET=verse), True, 8)


def sea():
    """What the picture shows that looks out of the envelope"""
    p = Print(66, 34, 0xF3B873)
    p.box(0, 0, 66, 6, 0xEFA268)
    p.disc(46, 9, 5.5, 0xFFF0C4)
    p.box(0, 14, 66, 20, 0x3F8FA6)
    for x, y, w in ((8, 18, 12), (30, 17, 8), (42, 19, 14), (16, 22, 9)):
        p.box(x, y, w, .9, 0x8CC4CC)
    return p


def envelope(ko):
    p = Print(82, 52)
    p.box(0, 0, 82, 52, 0xE9A23A)
    p.box(0, 34, 82, 10, CREAM)
    p.box(0, 36.4, 82, 5.2, 0xB8432E)
    p.text(8, 18, '사진' if ko else 'PHOTOS', 0x4A2412, 'bold', 1.6 if ko else 1.02, at='lm')
    p.disc(69, 17, 7.6, CREAM)
    p.disc(69, 17, 5.8, 0xB8432E)
    p.disc(69, 17, 2.7, CREAM)
    p.text(76, 39.2, '24', CREAM, 'small', .75, at='rm')
    return p.done()


PHOTOS = Thing((84, 66), -8, '''
void thing(vec3 p) {
    P(13, box(by(turned(p, .10), 5., 1.4, -9.), vec3(35, .5, 24), .2)) P(12, box(by(turned(p, -.03), -3., 2.6, -7.), vec3(35, .4, 25), .2))
    vec3 q = by(p, 0., 3.6, 7.); q.y -= .8 * (1. - pow(abs(q.x) / 41., 2.)) ; P(10, box(q, vec3(41, 1.1, 26), .5) * .9)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { paper(q, 0xE9A23A, s); if (n.y > .5) ink(pic(FRONT, q.xz, vec2(0, 7), vec2(82, 52)), s); return; }
    vec3 p = id == 12 ? turned(q, -.03) : turned(q, .10); vec2 v = p.xz - (id == 12 ? vec2(-3, -32) : vec2(5, -33));
    s.rgb = C(0xFAF7F0); s.shine = 1.; s.rough = .2; if (abs(v.x) < 33. && v.y > 2.) { vec4 k = pic(VIEW, v, vec2(0, 19), vec2(66, 34)); s.rgb = id == 12 ? k.rgb : k.bgr * .8; }
}
''', dict(FRONT=envelope, VIEW=sea().done()), True, 8)


def binding(ko):
    p = Print(62, 84)
    p.box(4, 4, 54, 76, None, 0, (222, 190, 120, 230), .8)
    p.box(5.8, 5.8, 50.4, 72.4, None, 0, (222, 190, 120, 200), .5)
    s = '책' if ko else 'BOOK'
    p.box(31 - 16, 20, 32, 24, CREAM, 0, (150, 112, 60, 255), .8)
    p.text(31, 32.6, s, 0x4A1F22, 'bold', 1.35 if ko else .78, at='mm')
    p.poly([(31, 56), (35, 60), (31, 64), (27, 60)], (222, 190, 120, 230))
    p.line([(18, 60), (24, 60)], (222, 190, 120, 230), .8)
    p.line([(38, 60), (44, 60)], (222, 190, 120, 230), .8)
    return p.done()


READER = Thing((66, 90), 6, '''
void thing(vec3 p) {
    P(12, box(by(p, .6, 7.4, 0.), vec3(29.4, 6., 40), .5)) P(10, box(by(p, 0., 14.2, 0.), vec3(31, 1., 42), .8)) P(10, box(by(p, 0., 1., 0.), vec3(31, 1., 42), .8))
    vec3 q = by(p, -30.4, 7.5, 0.); P(10, max(box(q, vec3(1.8, 7.6, 42), 1.7), -100.))
    float g = length(vec2(p.x + 26.5, p.y - 15.4)) - .7; P(10, max(g, -100.) + 99.)
    vec3 r = by(p, 8. + sin(p.z * .16) * 1.4, 8. - max(p.z - 40., 0.) * .55, 46.); P(13, box(r, vec3(1.5, .25, 7.5), .2) * .7)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { cloth(q, 0x8A2F33, s); s.rgb *= 1. - .35 * exp(-pow((q.x + 26.) * .9, 2.)) * step(.5, n.y); if (n.y > .6) ink(pic(FRONT, q.xz, vec2(1.5, 0), vec2(62, 84)), s); }
    else if (id == 12) leaves(q * vec3(1, .9, 1), s); else { cloth(q, 0xD8B45A, s); s.shine = .8; s.rough = .4; }
}
''', dict(FRONT=binding), True, 18)


def cassette_label(ko):
    p = Print(92, 50)
    p.box(24, 6, 44, 30, 0xF4EEDD, 1)
    p.box(24, 6, 44, 3, 0x2F6E9E)
    p.box(24, 9.6, 44, 1.4, RED)
    p.text(46, 22.5, '비디오' if ko else 'VIDEO', NAVY, 'bold', 1.1, at='mm')
    p.line([(28, 32), (64, 32)], 0xB9A98A, .6)
    for x in (13, 79):
        p.box(x - 9.5, 9, 19, 26, 0x0D0E10, 2)
    return p.done()


FILM = Thing((94, 54), 4, '''
void thing(vec3 p) {
    float b = box(by(p, 0., 6.4, 0.), vec3(46, 6.4, 25.5), 1.0);
    b = max(b, -box(by(vec3(abs(p.x), p.yz), 33., 13., -3.), vec3(9., 1.6, 12.4), 1.2)); P(10, b)
    P(12, box(by(p, 0., 7., 26.), vec3(45.4, 5.4, 1.), .5))
    vec3 q = by(vec3(abs(p.x), p.yz), 33., 11.6, -3.); P(13, max(cyl(q, p.x < 0. ? 13. : 9., .4, .2), box(q, vec3(8.6, 2, 12), .5))) P(14, max(ring(q, 5.2, 1.2), -100.))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 13) { plastic(q, 0x2A1C18, .3, s); return; } if (id == 14) { plastic(q, 0xEDEBE4, .4, s); return; }
    plastic(q, 0x26282D, .42, s); if (id == 12) s.rgb *= .8;
    if (n.y > .7 && id == 10) { if (abs(q.x) < 22.6) ink(pic(LABEL, q.xz, vec2(0), vec2(92, 50)), s); else if (q.z > 13.) s.rgb *= .75 + .4 * smoothstep(.3, .7, fract(q.x * .5)); }
}
''', dict(LABEL=cassette_label), True, 13)


TAGGED = 0xF2BE62                # as on the page


def tag(ko):
    p = Print(34, 20)
    p.poly([(28, 0), (0, 0), (0, 20), (28, 20), (34, 14), (34, 6)], TAGGED)
    p.disc(28.8, 10, 2., (90, 60, 34, 255))
    p.disc(28.8, 10, 1.1, (60, 44, 30, 255))
    p.text(13.5, 10.6, 'PC', INK, 'bold', 1.17, at='mm')
    return p.done()


# the same small router as on its page (art/pc), its tag on a string from the right aerial
PC = Thing((74, 66), -5, '''
const float LEAN = .42;
void thing(vec3 p) {
    vec3 a = tipped(by(p, 0., 8., -3.), LEAN);           // it leans back: its lamps look up
    P(10, box(a, vec3(31, 5.4, 13.5), 1.8)) P(11, box(by(a, 0., -.6, 13.4), vec3(21, 2.6, .5), .4)) P(16, box(by(a, 0., -.6, 13.9), vec3(9.4, .7, .4), .3))
    vec3 b = p; b.x = abs(b.x);
    P(12, cap(b, vec3(24.5, 11, -15), vec3(28, 18, -31), 1.9)) P(12, box(by(b, 24.4, 10., -15.), vec3(3.4, 2.4, 2.2), .8))
    vec3 g = turned(by(p, -7., .8, 24.), .13); P(13, max(box(g, vec3(17, .4, 10), .2), (g.x + abs(g.z) - 21.5) * .7))
    // the string: round the foot of the aerial, over the lid and its front edge, through the hole of the tag
    for (float i = -1.; i < 2.; i += 2.) {
        float x = 24.4 + 3.9 * i;
        P(15, min(cap(p, vec3(24.4, 11.2, -18.), vec3(x, 11., -13.), .45), cap(p, vec3(x, 11., -13.), vec3(20.4 + 1.6 * i, 19.1, 7.4), .45)))
        P(15, min(cap(p, vec3(20.4 + 1.6 * i, 19.1, 7.4), vec3(16. + 1.2 * i, 9., 12.6), .45), cap(p, vec3(16. + 1.2 * i, 9., 12.6), vec3(4.7, 1.6, 22.5), .45)))
    }
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { plastic(q, 0xE4DECD, .5, s); float x = abs(q.x), z = q.z + 6.; if (n.y > .7 && x < 13. && abs(z) < 5.5) s.rgb *= 1. - .62 * smoothstep(.40, .70, abs(fract(z * .4) - .5) * 2.); }
    else if (id == 11) plastic(q, 0x232A33, .3, s); else if (id == 12) rubber(q, 0x3A404B, s); else if (id == 15) { s.rgb = C(0xE9CFA2); s.shine = .1; }
    else if (id == 16) { float x = abs(q.x); s.rgb = x < 1.3 || abs(x - 7.) < 1.3 ? C(0x7FE0B8) * 1.3 : C(0x232A33); s.shine = .1; }
    else { vec3 g = turned(by(q, -7., .8, 24.), .13); vec4 k = pic(TAG, g.xz, vec2(0), vec2(34, 20)); paper(q, 0xF2BE62, s); ink(k, s); }
}
''', dict(TAG=tag), False, 16)


def strip(ko):
    p = Print(36, 96, 0xF08FA8)
    for i in range(24):
        for j in range(9):
            p.disc(2 + 4 * j + (i & 1) * 2, 2 + 4 * i, .55, (255, 226, 232, 160))
    skies = (0x9BD3E8, 0xF6D978, 0xB9DFA6, 0xCDB6E6)
    for i, c in enumerate(skies):
        y = 3 + 19 * i
        p.box(3, y, 30, 17, c)
        x = 18 + (-3, 2, 0, 3)[i]
        fur, dark = (0xF4B25E, 0xFBF3E4, 0x9A7A66, 0xF4B25E)[i], (0x8A5326, 0x6B5B52, 0x4A352C, 0x8A5326)[i]
        p.poly([(x - 6, y + 9), (x - 5.4, y + 2), (x - 1.6, y + 5)], fur)
        p.poly([(x + 6, y + 9), (x + 5.4, y + 2), (x + 1.6, y + 5)], fur)
        p.disc(x, y + 9.4, 6.4, fur, 5.2)
        p.box(x - 5, y + 13.4, 10, 3.6, fur)
        p.disc(x - 2.4, y + 8.8, .85, dark)
        p.disc(x + 2.4, y + 8.8, .85, dark)
        p.line([(x - 1.2, y + 11), (x, y + 11.7), (x + 1.2, y + 11)], dark, .6)
        if i in (1, 3):
            p.line([(x - 6.6, y + 8), (x - 5.4, y + 4.4), (x, y + 2.6), (x + 5.4, y + 4.4), (x + 6.6, y + 8)], RED, 1.2)
            p.disc(x - 6.4, y + 9.4, 1.8, RED)
            p.disc(x + 6.4, y + 9.4, 1.8, RED)
    p.text(18, 86.6, '스티커' if ko else 'BOOTH', 0x9A2748, 'bold', .82 if ko else .68, at='mm')
    return p.done()


BOOTH = Thing((40, 98), 13, '''
void thing(vec3 p) { float h = .8 + .0016 * p.z * p.z + .02 * p.x * p.x * .3; P(10, box(by(p, 0., h, 0.), vec3(18, .4, 48), .3) * .8) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { s.rgb = C(0xF7F2E8); if (n.y > .5) { ink(pic(FRONT, q.xz, vec2(0), vec2(36, 96)), s); s.shine = 1.3; s.rough = .16; } }
''', dict(FRONT=strip), True, 6)


LENS = Thing((66, 88), 24, '''
void thing(vec3 p) {
    vec3 q = by(p, 0., 5., -18.); P(10, max(length(vec2(length(q.xz) - 27., q.y * .8)) - 3.0, -100.)) P(13, ring(q, 24.6, .7))
    P(11, along(by(p, 0., 5., 14.4), 2.5, 5., .6)) P(12, along(by(p, 0., 5., 36.), 4.2 - .5 * cos(p.z * .25), 17., 2.8) * .8)
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { metal(q, 0xC9A45A, .22, s); } else if (id == 11) metal(q, 0xC9A45A, .2, s); else if (id == 13) metal(q, 0x8A7040, .3, s);
    else { wood(q.zyx, 5., 0x8A4A2C, 0x4A2418, 1.2, n, s); s.rough = .22; }
}
''', high=12)


def lid():
    p = Print(60, 60)
    p.disc(30, 30, 29.6, 0x2E5E8C)
    p.disc(30, 30, 25, 0xF3E6C8)
    p.disc(30, 30, 23.4, 0x7FB2C6)
    p.poly([(7, 36), (16, 30), (26, 36), (38, 27), (53, 35), (50, 44), (40, 51), (22, 52), (11, 45)], 0x7DA35C)
    p.box(26, 27, 13, 11, 0xF6EEDC)
    p.poly([(24, 28), (41, 28), (32.5, 19.5)], RED)
    p.box(31, 32, 3.4, 6, 0x6B4428)
    p.disc(17, 20, 4, 0xFFF4DA, 2.2)
    p.disc(21, 21, 3.4, 0xFFF4DA, 1.8)
    for a in range(28):
        t = a / 28 * 2 * math.pi
        p.disc(30 + 27.3 * math.cos(t), 30 + 27.3 * math.sin(t), .8, 0xE0B24A)
    return p.done()


TIN = Thing((76, 66), 0, '''
void thing(vec3 p) {
    vec3 q = by(p, -4., 9., 2.); float c = cyl(q, 29., 9., .8); P(11, max(c, -cyl(by(q, 0., 2., 0.), 27.8, 9.2, .4))) P(13, ring(by(q, 0., 9., 0.), 28.6, .7))
    vec3 w = by(q, -6., -1., 4.); P(14, length(w) - 9. + 1.3 * noise(w * .45) + .6 * noise(w * 1.1)) w = by(q, 12., -2., 8.); P(15, (length(w) - 8. + 1.4 * noise(w * .5 + 9.)) * .9)
    vec3 l = turned(rolled(by(p, 9., 21., -7.), -.17), .5); P(10, max(cyl(l, 30., 2.4, .9), -cyl(by(l, 0., -1.4, 0.), 29., 2.4, .3)))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    vec3 l = turned(rolled(by(q, 9., 21., -7.), -.17), .5);
    if (id == 10) { metal(q, 0xC8C4BA, .3, s); s.metal = 0.; s.rgb = C(0x2E5E8C); if (l.y > 2.) ink(pic(LID, l.xz, vec2(0), vec2(60)), s); s.shine = 1.2; s.rough = .2; if (l.y < -1.) metal(q, 0xD0C9B4, .25, s); }
    else if (id == 11) { if (length(q.xz - vec2(-4, 2)) > 28.4) { paint(q, 0x2E5E8C, 1.2, s); s.rough = .22; if (abs(q.y - 9.) < 4.) s.rgb = C(0xF3E6C8); } else satin(q, 0xBDB8A8, .35, s); }
    else if (id == 13) metal(q, 0xD8D2BE, .2, s); else paper(q, id == 14 ? 0xF4EFE2 : 0xF2D65E, s);
}
''', dict(LID=lid()), high=26)


def chart(ko):
    p = Print(74, 98, 0xFBF7EC)
    p.box(0, 0, 74, 19, 0xD8472F)
    p.text(37, 11, '이달의 노래' if ko else 'TOP SONGS', CREAM, 'bold', .8 if ko else .66, at='mm')
    inks = (0x26408F, 0xB3402A, 0x2F7348, 0x26408F, 0x6B4A8A)
    for i, w in enumerate((40, 33, 43, 28, 36)):
        y = 29 + 13.4 * i
        p.text(8.5, y, str(i + 1), inks[i], 'pen', 1.05, at='mm')
        c = [(0xE8A24A, 0x7FB2C6), (0xC94F3D, 0xF3D98B), (0x5E8C6A, 0xF1E6C8), (0x4A4F7A, 0xE9A0A8), (0xD9A441, 0x6B4A3A)][i]
        p.box(16, y - 4.6, 9.2, 9.2, c[0])
        p.disc(20.6, y, 2.6, c[1])
        x = 29
        for k in (6, 9, 5, 11, 7, 8):
            k = min(k, 29 + w - x)
            if k > 1:
                p.line([(x + .8, y - .6), (x + k * .35, y + .9), (x + k * .7, y - .9), (x + k - .6, y + .5)], inks[i], 1.0)
            x += k + 2
        p.line([(5, y + 6.7), (69, y + 6.7)], 0xDCCFB4, .5)
    p.disc(66, 91.5, 2.2, 0xD8472F)
    return p.done()


CHART = Thing((76, 100), -4, '''
float lift(vec3 p) { return .8 + .9 * pow(abs(p.x) / 37., 3.) * smoothstep(20., 49., p.z) * 3. + .7 * smoothstep(30., 50., -p.z); }
void thing(vec3 p) { P(10, box(by(p, 0., lift(p), 0.), vec3(37, .35, 49), .2) * .75) vec3 t = turned(by(p, 34., lift(p) + .6, -47.5), .75); P(12, box(t, vec3(9., .2, 4.2), .1) * .75) t = turned(by(p, -34., lift(p) + .6, -47.5), -.8); P(12, box(t, vec3(8.4, .2, 4.2), .1) * .75) }
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) { paper(q, 0xFBF7EC, s); if (id == 12) { s.rgb = C(0xE9DDB4); s.shine = 1.1; s.rough = .3; return; }; if (n.y > .5) ink(pic(FRONT, q.xz, vec2(0), vec2(74, 98)), s); }
''', dict(FRONT=chart), True, 6)
