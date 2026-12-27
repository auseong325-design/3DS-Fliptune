# SPDX-License-Identifier: MIT
"""The toys as they lie in the drawer until their makers photograph the finished ones. Their sizes against each other are true
where they may be; what is larger than a hand is smaller here."""
import math
from lie import Print, Thing
from paperware import CREAM, INK, NAVY, RED


def tape():
    p = Print(94, 60)
    p.box(5, 5, 84, 38, 0xF3EAD3, 2)
    p.line([(18, 18.4), (86, 18.4)], 0xCDBE9C, .5)
    for i, c in enumerate((0xD8472F, 0xEB7B32, 0xF3B23C)):
        p.box(5, 35.4 + 2.5 * i, 84, 2.5, c)
    p.box(8, 8, 8, 8, 0x222636, .6)
    p.text(12.2, 12.3, 'A', CREAM, 'small', .8, at='mm')
    p.text(13.5, 27, '60', 0x222636, 'small', .9, at='mm')
    p.text(80.5, 27, 'NR', 0x222636, 'small', .8, at='mm')
    p.box(21, 20.4, 52, 13.4, 0x1C1D22, 2.4)
    p.box(22.4, 21.8, 49.2, 10.6, 0x3A2A24, 1.6)
    for x, r in ((31, 7.6), (63, 6.2)):
        p.disc(x, 27.1, r, 0x5B4136, min(r, 5.2))
    for x in (31, 63):
        p.disc(x, 27.1, 4.7, 0xE6E2D8)
        p.disc(x, 27.1, 3.1, 0x2B2523)
        for a in range(6):
            c, s = math.cos(a * math.pi / 3), math.sin(a * math.pi / 3)
            p.line([(x + 3.2 * c, 27.1 + 3.2 * s), (x + 2.1 * c, 27.1 + 2.1 * s)], 0xE6E2D8, .9)
    star = [(13 + (4.6 if i % 2 == 0 else 2.0) * math.sin(i * math.pi / 5 + .2), 47.5 - (4.6 if i % 2 == 0 else 2.0) * math.cos(i * math.pi / 5 + .2)) for i in range(10)]
    p.poly([(13 + (x - 13) * 1.35, 47.5 + (y - 47.5) * 1.35) for x, y in star], 0xFBF7EC)
    p.poly(star, 0xF0B429)
    return p.done()


# the title of the song is written on its label by the drawer
CASSETTE = Thing((94, 60), -6, '''
void thing(vec3 p) {
    P(10, box(by(p, 0., 4.4, 0.), vec3(47, 4.4, 30), 2.)) vec3 t = by(p, 0., 9.4, 22.6);
    P(11, box(by(p, 0., 4.8, 22.8), vec3(30. - .16 * (p.z - 15.), 5.4, 7.4), 1.)) P(12, box(by(p, 0., 8.9, -6.), vec3(42, .25, 19), .2))
    vec3 h = vec3(abs(p.x), p.yz); P(13, cyl(by(h, 43.4, 8.8, 26.4), 1.6, .5, .3)) P(13, cyl(by(h, 43.4, 8.8, -26.4), 1.6, .5, .3)) P(13, cyl(by(p, 0., 10.2, 19.), 1.5, .5, .3))
    P(14, cyl(by(h, 17., 10.0, 22.), 1.9, .4, .1)) P(14, cyl(by(h, 8.6, 10.0, 24.4), 1.5, .4, .1))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 13) { metal(q, 0xD8D8D6, .25, s); return; } if (id == 14) { s.rgb = vec3(.008); s.shine = 0.; return; }
    plastic(q, id == 11 ? 0x33353B : 0x2C2E34, .42, s); if (id == 12) { s.shine = .6; s.rough = .35; } if (n.y > .7 && id != 11) ink(pic(LABEL, q.xz, vec2(0), vec2(94, 60)), s);
}
''', dict(LABEL=tape()), high=10)


def disk(ko):
    p = Print(76, 80)
    p.box(9, 35, 58, 45, 0xF7F1E0, 1.4)
    p.box(9, 35, 58, 7, RED, 1.4)
    p.box(9, 39, 58, 3, RED)
    p.text(37, 52.5, '노래 모음' if ko else 'my songs', 0x1E3486, 'pen', 1.12, at='mm', turn=-2)
    p.text(38, 68.5, 'MP3 세 곡' if ko else '3 x MP3', 0xC22E2A, 'pen', .92, at='mm', turn=-1)
    p.poly([(5, 8), (10, 8), (7.5, 3.8)], (236, 240, 248, 220))
    return p.done()


FLOPPY = Thing((76, 80), 9, '''
void thing(vec3 p) {
    float b = max(box(by(p, 0., 2.8, 0.), vec3(38, 2.8, 40), .7), (p.x - p.z - 70.) * .707); b = max(b, -box(by(p, 33.6, 3., 35.4), vec3(1.9, 6, 2.1), .3)); P(10, b)
    float w = box(by(p, 1.6, 3., -24.4), vec3(20, 3.15, 15.8), .5); w = max(w, -box(by(p, 9.6, 3., -25.), vec3(5., 6, 11.), .8)); P(11, w) P(12, box(by(p, 9.6, 2.8, -25.), vec3(5.4, 2.9, 11.4), .2))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { plastic(q, 0x2C56A8, .4, s); if (n.y > .7) { s.rgb *= 1. - .22 * smoothstep(.8, .2, abs(abs(q.x - 1.6) - 28.)) * step(q.z, -7.); ink(pic(FRONT, q.xz, vec2(0), vec2(76, 80)), s); } }
    else if (id == 11) { satin(q, 0xC6C9CC, .3, s); s.rgb *= .95 + .1 * noise(q * vec3(6, 1, .3)); } else { s.rgb = C(0x2A2320); s.shine = .8; s.rough = .25; }
}
''', dict(FRONT=disk), words=True, high=6)


def caps():
    p = Print(96, 24)
    c = (0x33291F, 0xFFF6EA, 0x4A3010, 0xF2FBFF)
    p.disc(10.5, 14.4, 2.2, c[0], 1.8), p.line([(12.4, 14.4), (12.4, 7), (16.4, 9.4)], c[0], 1.1)
    p.poly([(33.6, 7), (33.6, 16.4), (41, 11.7)], c[1])
    p.poly([(59 + (5.2 if i % 2 == 0 else 2.2) * math.sin(i * math.pi / 5), 12 - (5.2 if i % 2 == 0 else 2.2) * math.cos(i * math.pi / 5)) for i in range(10)], c[2])
    p.box(79, 7.4, 8.6, 8.6, c[3], .8), p.poly([(87.6, 12), (87.6, 16), (83.6, 16)], 0x3E8CB0)
    return p.done()


KEYS = Thing((116, 34), -5, '''
float knob(vec3 q) { float k = clamp(q.y / 9., 0., 1.); return (box(by(q, 0., 4.5, 0.), vec3(11.2 - 3.0 * k, 4.8, 11.2 - 3.0 * k), 1.5) + .35 * smoothstep(9., 0., length(q.xz)) * step(6., q.y)) * .85; }
void thing(vec3 p) {
    P(10, box(by(p, -6., 3.8, 0.), vec3(50, 3.8, 14.5), 3.)) vec3 q = by(p, -6., 7., 0.); float i = clamp(floor(q.x / 24. + 2.), 0., 3.); q.x -= (i - 1.5) * 24.; P(20 + int(i), knob(q))
    P(11, max(ring(by(p, 51., 3.4, 1.), 7.4, 1.1), -100.)) P(11, box(by(p, 44., 4., 0.), vec3(2.6, 1.6, 4.), 1.2))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 10) { plastic(q, 0x8E8B93, .4, s); return; } if (id == 11) { metal(q, 0xD6D6D4, .2, s); return; }
    int c[4] = int[4](0xEFE6D2, 0xD85C44, 0xF0BC42, 0x4FA6C4); plastic(q, c[id - 20], .5, s); if (n.y > .7) ink(pic(TOPS, q.xz, vec2(-6, 0), vec2(96, 24)), s);
}
''', dict(TOPS=caps()), high=18)


def window(pink):
    p = Print(44, 84)
    if pink:
        p.box(11, 14, 22, 17, 0x2A3350, 2)
        p.box(12.4, 15.4, 19.2, 14.2, 0x9CC6E8, 1)
        p.text(22, 20.8, '9:41', 0x22325A, 'small', .72, at='mm')
        p.box(14, 25.4, 16, 1.4, 0xE0566E)
        p.text(22, 45, 'TENA', (255, 255, 255, 235), 'small', .86, at='mm')
    else:
        p.disc(22, 24, 9, 0xD9DEE6)
        p.disc(22, 24, 7.6, 0x2A3350)
        p.disc(22, 24, 7.6, 0x2A3350)
        p.text(22, 24.4, '9:41', 0xCDE4F6, 'small', .6, at='mm')
        p.poly([(18, 47), (22, 43.6), (26, 47), (22, 50.4)], 0xE4643C)
    return p.done()


def phone(shell, dark, ring_, print_, charm):
    return Thing((62 if charm else 46, 86), 14 if charm else -12, '''
float half_(vec3 q, float y, float h) { return box(by(q, 0., y, 0.), vec3(20, h, 40), 3.2) - .8 * smoothstep(20., 0., abs(q.x)) * step(y, q.y); }
void thing(vec3 p) {
    P(10, half_(p, 4., 3.6) * .8) P(11, half_(by(p, 0., 0., .4), 11.4, 3.2) * .8) P(12, lying(by(p, 0., 8., -39.), 4.2, 13., 1.6)) P(13, box(by(p, 0., 7.6, 1.), vec3(19, 1.4, 38), 1.))
    P(14, rod(p, vec3(15., 6., -40.), vec3(15., 6., -47.), 2., .8))''' + ('''
    vec3 q = p; P(15, min(cap(q, vec3(-15, 6, -40), vec3(-22, 1.2, -30), .7), cap(q, vec3(-22, 1.2, -30), vec3(-27, 1.2, -16), .7)))
    for (int i = 0; i < 5; i++) { vec3 b = vec3(-25.6 - .9 * float(i) + 2. * sin(float(i) * .7), 2., -21. + 5. * float(i)); P(16 + i % 3, length(q - b) - 2.4) }
    vec3 k = turned(by(p, -29., 1.6, 8.), .3); float a = atan(k.x, k.z), r = length(k.xz); P(19, max(r - 6.6 * (.72 + .28 * cos(a * 5.)), abs(k.y) - 1.3) * .6)''' if charm else '') + '''
}
''', f'''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {{
    if (id == 10) plastic(q, {dark}, .35, s); else if (id == 11) {{ plastic(q, {shell}, .26, s); s.shine = 1.3; if (n.y > .7) ink(pic(LID, q.xz, vec2(0), vec2(44, 84)), s); }} else if (id == 12) plastic(q, {ring_}, .3, s);
    else if (id == 13) plastic(q, 0x3A3A44, .4, s); else if (id == 14) plastic(q, {dark}, .3, s); else if (id == 15) {{ s.rgb = C(0xF7F0E0); }}
    else if (id == 19) plastic(q, 0xF2C230, .25, s); else plastic(q, id == 16 ? 0xF2D65E : id == 17 ? 0x8FD0E4 : 0xF7F3EA, .2, s);
}}
''', dict(LID=print_), high=16)


PHONE = phone('0xE99CB1', '0xE8E4E6', '0xF7F0F2', window(True), True)
LYING = phone('0xEDEFF2', '0xB9C0CC', '0xA6AEBC', window(False), False)


def wrap():
    p = Print(100, 50)
    p.box(0, 0, 100, 50, 0x2C5E94)
    p.poly([(0, 33), (0, 50), (100, 50), (100, 24), (60, 30)], 0xF3EAD6)
    p.poly([(0, 40), (0, 50), (100, 50), (100, 34), (60, 38)], RED)
    p.text(17, 12.5, '27', CREAM, 'title', 1.05, at='mm')
    p.box(66, 5.5, 24, 13, 0x16181C, 2)
    p.box(68, 7.4, 20, 9.2, 0xFBF8EE, 1)
    for i in range(6):
        p.line([(70 + 3.2 * i, 7.6), (70 + 3.2 * i, 16.4)], (200, 206, 206, 200), .5)
    p.box(43, 5, 14, 8.6, 0x16181C, 1.4)
    p.box(45, 6.6, 10, 5.4, 0x9DB6C4, .8)
    return p.done()


CAMERA = Thing((104, 54), 5, '''
void thing(vec3 p) {
    P(10, box(by(p, 0., 8., 0.), vec3(51, 8., 26), 4.4)) P(11, box(by(p, 0., 8.4, 0.), vec3(49.6, 8.2, 24.6), 1.6))
    vec3 q = by(p, 0., 17., 5.); P(12, max(cyl(q, 14.5, 3.2, 1.2), -cyl(by(q, 0., 3., 0.), 9., 2.6, .6))) P(13, length(by(q, 0., -2.6, 0.)) - 6.4) P(14, max(ring(by(q, 0., 1.6, 0.), 10., .7), -100.))
    P(15, box(by(p, -33., 9., -26.), vec3(6., 4., 1.8), 1.2)) P(10, max(cyl((by(p, 45., 9., -24.)).xzy, 6., 2., .8), -100.))
}
''', '''
void cover(int id, vec3 q, inout vec3 n, inout Skin s) {
    if (id == 11) { paper(q, 0x2C5E94, s); s.shine = .8; s.rough = .3; if (n.y > .6) ink(pic(WRAP_, q.xz, vec2(0), vec2(100, 50)), s); }
    else if (id == 13) { s.rgb = C(0x1C2A44); s.shine = 3.; s.rough = .06; } else if (id == 14) metal(q, 0xB8BCC0, .2, s); else if (id == 15) plastic(q, 0xD85C44, .3, s); else plastic(q, 0x26282D, .42, s);
}
''', dict(WRAP_=wrap()), high=20)
