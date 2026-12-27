# SPDX-License-Identifier: MIT
"""The listening corner of the shop: record player, stand for the sleeve, wall."""
import numpy as np
from PIL import Image, ImageDraw
from clay import Scene, blur
from stuff import *

COUNTER, PLAYER, RECORD, STAND, SLEEVE, WALLS, ARM, PIN, SHEET, LIP = (1 << i for i in range(10))
ROOM = COUNTER | PLAYER | RECORD | STAND | LIP | WALLS | PIN

MAP = '''
const vec3 PIVOT = vec3(88, 0, -62);
float sleeve(vec3 p, vec3 foot, float lean, float turn, vec2 b, out vec2 uv) {
    vec3 q = p - foot; q.xz = rot(turn) * q.xz; q.yz = rot(lean) * q.yz; uv = vec2(q.x / b.x * .5 + .5, 1. - q.y / b.y * .5); return box(q - vec3(0, b.y, 0), vec3(b, .9), .5);
}
vec2 at_;
void map(vec3 p, int m) {
    U(1, 1, p.y)
    if ((m & 2) != 0) { vec3 q = p - vec3(22, 0, 0);
        U(2, 2, box(q - vec3(0, 16.2, 0), vec3(114, 12.2, 84), 2.2))            // walnut box
        U(2, 3, box(q - vec3(0, 28.4, 0), vec3(110.6, 1.3, 80.6), .8))          // plate
        vec3 f = vec3(abs(q.x) - 92., q.y - 2., abs(q.z) - 66.); U(2, 4, cyl(f, 9., 2.4, .8))
        U(2, 5, cyl(p - vec3(0, 32.4, 0), 79., 3.3, 1.1))                       // platter
        U(2, 6, cyl(p - vec3(0, 36.2, 0), 75.6, 1.1, .5))                       // rubber mat
        vec3 b = p - PIVOT; U(2, 8, cyl(b - vec3(0, 31, 0), 17.5, 2.2, .9)) U(2, 9, cyl(b - vec3(0, 36, 0), 12., 5., 1.2)) U(2, 9, cyl(b - vec3(0, 43, 0), 7.5, 6., 1.))
        vec3 l = p - vec3(118, 0, -30); U(2, 8, cyl(l - vec3(0, 31, 0), 4.6, 3., .8))
        U(2, 9, cap(p, vec3(118, 34, -30), vec3(121, 41, -10), 1.5)) U(2, 11, cap(p, vec3(121, 41, -12), vec3(121.6, 42.5, -5), 2.3))
        vec3 r = p - vec3(98, 0, 10); U(2, 9, cyl(r - vec3(0, 34, 0), 2.4, 7., .8)) U(2, 11, max(box(r - vec3(0, 43, 0), vec3(4.6, 3.6, 2.6), 1.2), -cap(r, vec3(0, 47, -9), vec3(0, 47, 9), 3.)))
        for (int i = 0; i < 2; i++) { vec3 k = p - vec3(101. + 19. * float(i), 0, 62); U(2, 10, box(k - vec3(0, 29.6, 0), vec3(8.8, .9, 6.6), .7)) U(2, 12 + i, box(k - vec3(0, i == 0 ? 30.6 : 32., 0), vec3(7.2, 2.2, 5.), 1.2)) }
        vec3 z = p - vec3(-80, 0, 68); U(2, 10, cyl(z - vec3(0, 29.8, 0), 5.2, 1.1, .5)) U(2, 14, length((z - vec3(0, 30, 0)) * vec3(1, .9, 1)) - 3.7) }
    U(128, 7, cap(p, vec3(0, 34, 0), vec3(0, 42.6, 0), 1.5))
    U(256, 70, p.y - 38.9)                                                     // white sheet that shows the arm's shadow
    U(4, 20, cyl(p - vec3(0, 38.1, 0), 75., .75, .5))
    U(8, 30, box(p - vec3(216, 6, -10), vec3(66, 6, 16), 1.6)) U(512, 31, box(p - vec3(216, 9, 7), vec3(66, 9, 2.4), 1.2))   // stand and its lip
    U(16, 40, sleeve(p, vec3(216, 11.5, -2), .21, 0., vec2(59, 59), at_))
    if ((m & 64) != 0) { vec3 q = p - PIVOT; float a = 118. * PI / 180.; q = vec3(q.x * cos(a) + q.z * sin(a), q.y - 50., q.z * cos(a) - q.x * sin(a));   // x along the arm, z towards the spindle
        float d = cap(q, vec3(-14, 0, 0), vec3(48, -1, 0), 2.1);
        d = smin(d, cap(q, vec3(48, -1, 0), vec3(66, -1.6, -3.4), 2.1), 1.); d = smin(d, cap(q, vec3(66, -1.6, -3.4), vec3(80, -2.2, -8), 2.1), 1.); d = smin(d, cap(q, vec3(80, -2.2, -8), vec3(92, -2.8, -9.2), 2.1), 1.);
        U(64, 60, d) U(64, 61, rod(q, vec3(90, -2.8, -9.3), vec3(98, -3.2, -7.2), 2.7, .6))
        U(64, 62, rod(q, vec3(-31, 0, 0), vec3(-15, 0, 0), 9.2, 1.2)) U(64, 63, rod(q, vec3(-14.6, 0, 0), vec3(-12, 0, 0), 7.4, .6)) U(64, 60, cap(q, vec3(-36, 0, 0), vec3(-14, 0, 0), 1.6))
        U(64, 64, box(q, vec3(6, 4.2, 5.4), 1.2))
        vec3 h = q - vec3(108, -5, -3.4); h.xz = rot(-.38) * h.xz; U(64, 65, box(h, vec3(11.5, 1.1, 5.2), .9)) U(64, 66, box(h - vec3(2, -3.2, 0), vec3(7, 2.4, 4), .7))
        U(64, 60, cap(h, vec3(8, .4, -4), vec3(13, 1.6, -11.), .8)) }
    if ((m & 32) != 0) {
        U(32, 50, p.z + 119.)
        U(32, 51, box(p - vec3(18, 13.5, -112), vec3(124, 1.8, 9), .7)) U(32, 51, box(p - vec3(18, 16.5, -104), vec3(124, 2.4, 1.), .6))
        for (int i = 0; i < 3; i++) { float x = i == 0 ? -62. : i == 1 ? 21. : 101., t = i == 0 ? .03 : i == 1 ? -.02 : .05; U(32, 52 + i, sleeve(p, vec3(x, 15.5, -107), .11, t, vec2(36.5, 36.5), at_)) } }
}
'''
SKIN = SKINS + f'''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    vec2 uv;
    if (id == 1) {{ float w = 60. / .62, b = floor(p.z / w + .5), e = abs(fract(p.z / w + .5) - .5); wood(p, b + 21., {PINE}, {PINE_DARK}, .5, n, s); s.rgb *= 1. - smoothstep(.4925, .4965, e) * .75; }}
    else if (id == 2) {{ wood(p.y > 27. ? p.xyz : p.xzy + vec3(0, 0, 40), 3., {WALNUT}, {WALNUT_DARK}, .75, n, s); s.rgb = mix(s.rgb, C(0xC69468), rim(p, n, 2, 1.6) * rubbed(p, 0.) * .7); }}
    else if (id == 3) {{ satin(p, 0xE6DBC4, .40, s); n = normalize(n + vec3(0, 0, (noise(p * vec3(.05, 1, 4.1)) - .5) * .16)); s.rgb = mix(s.rgb, C(0xF8F0DE), rim(p, n, 2, 1.) * .6); }}
    else if (id == 4) paint(p, 0x2A2523, .4, s);
    else if (id == 5) {{ satin(p, 0xDAD5CA, .28, s); float a = atan(p.z, p.x), y = p.y; if (y < 35. && y > 30.4) {{ float k = step(.42, fract(a * 108. / (2. * PI))) * step(31.4, y) * step(y, 34.2); s.rgb = mix(s.rgb, C(0x4B4640), k * .9); }} }}
    else if (id == 6) {{ paint(p, 0x2B2725, .3, s); s.rough = .7; float r = length(p.xz), g = step(.35, abs(fract(r / 7.) - .5)) * step(12., r); n = normalize(n + vec3(p.x, 0, p.z) / max(r, 1.) * g * .5); s.rgb *= 1. - g * .35; }}
    else if (id == 7) metal(p, 0xE2DDD2, .2, s);
    else if (id == 8) {{ satin(p, 0xCFC7B7, .3, s); vec2 v = p.xz - vec2(88, -62); n = normalize(n + vec3(v.x, 0, v.y) / max(length(v), 1e-3) * (noise(vec3(length(v) * 5.)) - .5) * .2); }}
    else if (id == 9) metal(p, 0xD8D3C8, .2, s);
    else if (id == 10) paint(p, 0x3A332E, .5, s);
    else if (id == 11) paint(p, 0x26221F, .9, s);
    else if (id == 12 || id == 13) paint(p, 0xEFE4C9, .9, s);
    else if (id == 14) {{ paint(p, 0xF08A2C, 1.2, s); s.glow = .8; }}
    else if (id == 20) {{ float r = length(p.xz); vec3 d = vec3(p.x, 0, p.z) / max(r, 1e-3); s.rgb = C(0x171416); s.shine = .42; s.rough = .2; s.spark = spark * 6.;
        float gap = 0.; vec4 G = vec4(62.4, 53.1, 44.6, 36.8); for (int i = 0; i < 4; i++) gap = max(gap, 1. - smoothstep(.35, .75, abs(r - G[i])));
        if (r > 28.5 && r < 72.8 && rnd() > gap * .85) {{ n = normalize(n + d * (rnd() < .5 ? -1. : 1.) * (rnd() < .3 ? rnd() * .3 : .72 + rnd() * .55)); s.rough = .30; }} }}
    else if (id == 30 || id == 31) {{ wood(id == 30 ? p.xyz : p.xzy, 8., {PINE}, 0xAE7848, .6, n, s); s.rgb = mix(s.rgb * vec3(.93, .87, .8), C(0xF2DDB8), rim(p, n, 520, 1.4) * rubbed(p, .05) * .5); }}
    else if (id == 40) {{ paper(p, 0xFFFFFF, s); s.shine = 0.; }}
    else if (id == 70) s.rgb = vec3(.9);
    else if (id == 60) {{ satin(p, 0xF0ECE2, .2, s); }}
    else if (id == 61) metal(p, 0xB9B2A4, .25, s);
    else if (id == 62) {{ paint(p, 0x2A2725, 1., s); s.rough = .35; }}
    else if (id == 63) {{ satin(p, 0xD9D3C6, .25, s); }}
    else if (id == 64) {{ satin(p, 0xCBC4B6, .3, s); }}
    else if (id == 65) {{ satin(p, 0xE2DCCF, .3, s); }}
    else if (id == 66) paint(p, 0xC9452E, .9, s);
    else if (id == 50) {{ float b = floor(p.y / 38.), e = abs(fract(p.y / 38.) - .5); wood(p.xzy + vec3(0, 0, 0), b + 61., {WALL}, {WALL_DARK}, .35, n, s); s.rgb *= 1. - smoothstep(.482, .492, e) * .7; }}
    else if (id == 51) wood(p, 77., {WALNUT}, {WALNUT_DARK}, .5, n, s);
    else {{ int i = id - 52; float x = i == 0 ? -62. : i == 1 ? 21. : 101., t = i == 0 ? .03 : i == 1 ? -.02 : .05; sleeve(p, vec3(x, 15.5, -107), .11, t, vec2(36.5), uv);
        paper(p, 0xFFFFFF, s); s.rgb *= n.z > .4 ? pow(texture(art, vec2((uv.x + float(i)) / 3., uv.y)).rgb, vec3(2.2)) : C(0xE4D8C0); s.shine = .8; s.rough = .5; }}
}}
'''


def singles(k=4):
    """Three sleeves on the ledge of the wall, plain printing in two or three inks."""
    n = 74 * k
    im = Image.new('RGB', (3 * n, n))
    d = ImageDraw.Draw(im)
    q = lambda i, *v: tuple(int(round(a * k)) + (i * n if j % 2 == 0 else 0) for j, a in enumerate(v))
    d.rectangle(q(0, 0, 0, 74, 74), fill=(222, 205, 170))                         # a sun over stripes
    d.pieslice(q(0, 17, 16, 57, 56), 180, 360, fill=(196, 84, 58))
    for i in range(5):
        d.rectangle(q(0, 0, 39 + i * 7, 74, 41.5 + i * 7), fill=(58, 92, 96))
    d.rectangle(q(1, 0, 0, 74, 74), fill=(64, 88, 92))                            # a window at night
    d.rectangle(q(1, 20, 16, 54, 58), fill=(216, 178, 104))
    d.rectangle(q(1, 35.6, 16, 38.4, 58), fill=(64, 88, 92))
    d.rectangle(q(1, 20, 34.6, 54, 37.4), fill=(64, 88, 92))
    d.rectangle(q(2, 0, 0, 74, 74), fill=(178, 74, 56))                           # rings
    for r, c in ((29, (232, 214, 178)), (23, (178, 74, 56)), (17, (232, 214, 178)), (11, (178, 74, 56)), (5, (232, 214, 178))):
        d.ellipse(q(2, 37 - r, 37 - r, 37 + r, 37 + r), fill=c)
    return im


def scene(rays):
    """The layers of the play page, from back to front: name -> (picture, number of points on one point of the screen)."""
    s = Scene(MAP, SKIN, {'art': singles()})
    w, at = 416, (-112, -166)                       # the spindle stands at (104, 166) minus its height; 8 points more on each side
    shot = lambda show, cast, y0=0, y1=240, n=1, zoom=1, **k: s.shoot(w, y1 - y0, (at[0], at[1] + y0), show=show, cast=cast, rays=int(rays * n), zoom=zoom, **k)
    grey = lambda a: a[..., :3].mean(2)
    out = {}
    out['WALL'] = shot(WALLS, ROOM, 0, 96)[..., :3]
    out['COUNTER'] = shot(COUNTER, ROOM, 93, 240)[..., :3]
    out['PLAYER'] = shot(PLAYER, ROOM)
    out['STAND'], out['LIP'] = shot(STAND, ROOM), shot(LIP, ROOM)
    out['RECORD'] = shot(RECORD, ROOM, n=2, spark=0.)
    out['MAT'] = shot(PLAYER, ROOM & ~RECORD) * [1, 1, 1, 0] + out['RECORD'] * [0, 0, 0, 1]      # the empty platter
    lit = shot(RECORD, ROOM, n=2)
    out['GLINT'] = np.clip((lit - out['RECORD'])[..., :3].mean(2), 0, 1) * lit[..., 3]
    out['PIN'] = shot(PIN, ROOM)
    room = COUNTER | STAND | WALLS
    a, b = shot(room, ROOM), shot(room, ROOM | SLEEVE)
    out['SLEEVE_SHADOW'] = blur(np.clip(1 - grey(b) / np.maximum(grey(a), .05), 0, 1), 1.2) * (np.arange(w) > 250)
    a = shot(SLEEVE, ROOM | SLEEVE, n=2)
    out['SLEEVE_LIGHT'] = np.where(a[..., 3] > .02, np.clip(grey(a) / np.percentile(grey(a)[a[..., 3] > .9], 97), 0, 1), 1.)
    out['ARM'] = shot(ARM, ROOM | ARM, zoom=2)
    a, b = shot(SHEET, SHEET | ARM), shot(SHEET, SHEET)
    y = np.arange(240)[:, None] - 74.                # nothing behind the pivot: there it would fall on the wall
    out['ARM_SHADOW'] = blur(np.clip(1 - grey(a) / grey(b), 0, 1), .8) * np.clip(y / 14, 0, 1)
    return out
