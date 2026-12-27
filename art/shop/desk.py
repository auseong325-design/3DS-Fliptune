# SPDX-License-Identifier: MIT
"""What lies on the counter, on the lower screen, seen straight from above: x and z are points of the screen, y is height.

`grounds` are whole pages, `pieces` single things with their shadow, cut out."""
import numpy as np
from PIL import Image
from clay import Scene, blur
from stuff import *

KEY = (-.44, .80, -.40)                             # from the upper left, so that shadows fall to the lower right
WOOD, RAIL, PANEL, STRIP, SLEEVE, RECEIPT, FORM, LEAF, MACHINE, BIN, DECK, SLIP, DRAWER = (1 << i for i in range(13))

GROUND = '''
float sheet(vec2 q, vec2 b, float r, float y, float h) { return slab(flat2(q, b, r), y, h, .25); }
void map(vec3 p, int m) {
    U(1, 1, p.y)
    if ((m & 2) != 0) { float a = max(-p.y - 6., 0.); U(2, 2, box(p - vec3(160, 0, 26.6), vec3(170, .9, 2.2), .5)) U(2, 3, max(p.z - 25., p.y - .6)) }     // the box the dividers stand in, its edge
    if ((m & 4) != 0) { vec3 q = p - vec3(160, 3., 134);
        U(4, 5, box(q, vec3(153, 3., 51), 1.6))
        vec3 s = vec3(abs(q.x) - 146., q.y - 3., abs(q.z) - 44.); U(4, 6, cyl(s, 2.6, .8, .5)) }
    if ((m & 1024) != 0) { vec3 q = p - vec3(160, 3., 216); float d = flat2(q.xz, vec2(148.6, 15.6), 2.);
        U(1024, 19, max(box(q, vec3(153, 3., 20.4), 1.6), -max(d, -q.y - 2.2))) }
    U(8, 7, sheet(p.xz - vec2(160, 52), vec2(157, 26.5), 1.2, p.y - 1.9, .4))
    U(2048, 7, sheet(p.xz - vec2(160, 37), vec2(157, 14.), 1.2, p.y - 1.9, .4))
    if ((m & 16) != 0) { vec2 q = p.xz - vec2(160, 112); float d = flat2(q, vec2(157, 88.5), 1.5);
        U(16, 8, slab(d, p.y - 1.4, 1.2, .4)) U(16, 9, slab(max(d, -flat2(q + vec2(0, 9), vec2(150, 91.5), 2.)), p.y - 2.75, .35, .2)) }
    if ((m & 32) != 0) { vec2 q = p.xz - vec2(160, 106); float a = abs(fract(q.x / 8.) - .5) * 8.; float d = max(abs(q.x) - 148., q.y - 90. - a * .9); d = max(d, -q.y - 82.);
        U(32, 10, slab(d * .7, p.y - 1.2 - 1.6 * smoothstep(125., 148., abs(q.x)) - 2. * smoothstep(74., 93., q.y), .3, .2)) }
    if ((m & 64) != 0) { vec2 q = p.xz - vec2(160, 113); for (int i = 0; i < 3; i++) { float k = float(2 - i); U(64, 11 + i, sheet(q - vec2(k * 1.2, k * 1.4 - 1.), vec2(155.5, 86.5), .8, p.y - .5 - .7 * float(i), .3)) } }
    if ((m & 128) != 0) { vec2 q = p.xz - vec2(160, 113); float f = min(min(abs(q.x + 51.), abs(q.x - 51.)), 40.); U(128, 14, sheet(q, vec2(157, 87), .6, p.y - 1.2 - .9 * exp(-f * .16), .3)) }
    if ((m & 256) != 0) { vec3 q = p - vec3(160, 0, 114.5); float d = box(q, vec3(157, 9, 86.5), 5.), k = flat2(q.xz - vec2(0, 13.5), vec2(152.5, 70), 4.);
        d = max(d, -(length(max(vec2(k, 5.5 - q.y), 0.)) + min(max(k, 5.5 - q.y), 0.) - .4));
        U(256, 15, d)
        U(256, 16, max(slab(flat2(q.xz + vec2(0, 70), vec2(153.5, 12.), 2.), p.y - 9., .6, .4), -flat2(q.xz + vec2(0, 70), vec2(151.5, 10.), 1.5))) }
    if ((m & 512) != 0) { vec2 q = p.xz - vec2(160, 127); float d = flat2(q, vec2(157, 75.5), 1.);
        U(512, 17, slab(max(d, -flat2(q, vec2(152.5, 72.), .6)), p.y - 3., 3., .8)) U(512, 18, max(d, p.y - .6)) }
    if ((m & 4096) != 0) { vec2 q = p.xz - vec2(160, 114.5); float d = flat2(q, vec2(157, 87.5), 1.5);
        U(4096, 17, slab(max(d, -flat2(q, vec2(149, 80.5), 1.)), p.y - 7., 7., 1.)) U(4096, 20, max(d, p.y - .6)) }
}
'''
GROUND_SKIN = SKINS + f'''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    if (id == 1) {{ float b = floor((p.z - 20.) / 60.), e = abs(fract((p.z - 20.) / 60.) - .5); wood(p, b + 21., {PINE}, {PINE_DARK}, .4, n, s); s.rgb *= 1. - smoothstep(.4875, .4945, e) * .7; }}
    else if (id == 2 || id == 17) {{ wood(p, 31., {PINE}, {PINE_DARK}, .5, n, s); s.rgb *= vec3(.82, .74, .66); s.rgb = mix(s.rgb, C(0xF0D8B0), rim(p, n, 4610, 1.) * rubbed(p, .05) * .5); }}
    else if (id == 20) {{ wood(p, 63., 0xCFA274, 0xA06A3E, .3, n, s); s.rgb *= .84; }}
    else if (id == 3 || id == 18) {{ paint(p, 0x3A271D, .15, s); s.rgb *= .55 + .45 * smoothstep(0., 24., p.z); }}
    else if (id == 5) {{ wood(p, 47., {WALNUT}, {WALNUT_DARK}, .7, n, s); s.rgb = mix(s.rgb, C(0xC08D62), rim(p, n, 4, 1.2) * rubbed(p, .04) * .6); }}
    else if (id == 19) {{ if (p.y < 1.5) paint(p, 0x221712, .15, s); else {{ wood(p, 52., {WALNUT}, {WALNUT_DARK}, .7, n, s); s.rgb = mix(s.rgb, C(0xC08D62), rim(p, n, 1024, 1.2) * rubbed(p, .04) * .6); }} }}
    else if (id == 6) {{ metal(p, 0xD8CDB6, .3, s); vec2 q = vec2(abs(p.x - 160.) - 146., abs(p.z - 134.) - 44.); q = rot(p.x < 160. ? .7 : p.z < 134. ? 2.1 : 1.2) * q; if (abs(q.x) < .55) s.rgb *= .2; }}
    else if (id == 7) paper(p, 0xF8F0DB, s);
    else if (id == 8 || id == 9) {{ paper(p, id == 9 ? 0xF3E9D0 : 0xF8F0DB, s); vec2 q = abs(p.xz - vec2(160, 112)); float c = length(max(q - vec2(149, 81), 0.)); s.rgb = mix(s.rgb, C(0xD2B78E), smoothstep(6., 12., c + noise(p * .5) * 5.) * .7); }}
    else if (id == 10) paper(p, 0xF7F4EA, s);
    else if (id >= 11 && id <= 13) paper(p, id == 11 ? 0xE3AE9E : id == 12 ? 0xECD98F : 0xF6EFDA, s);
    else if (id == 14) paper(p, 0xF5F0E2, s);
    else if (id == 15) {{ paint(p, 0x6E8C82, 1., s); n = normalize(n + (vec3(noise(p * .8), 0, noise(p * .8 + 9.)) - vec3(.5, 0, .5)) * .12); if (p.y < 6.5) s.rgb *= .62; s.rgb = mix(s.rgb, C(0xA3BBB1), rim(p, n, 256, 1.5) * rubbed(p, -.02) * .8); }}
    else if (id == 16) metal(p, 0xD9D0BC, .25, s);
}}
'''

PIECE = '''
uniform vec3 half_, tone; uniform float round2, high, press, grain, tilt; uniform int form, stuff_;
float shape(vec3 p) {
    vec3 q = p - vec3(half_.x, high + half_.y, half_.z); if (tilt != 0.) q.xz = rot(tilt) * q.xz;
    if (form == 1) { float d = flat2(q.xz, half_.xz, 1.); vec2 c = vec2(-half_.x - q.x * -1., 0); d = max(d, (abs(q.z) - half_.z + (-(q.x) - half_.x + 5.)) * .707); d = max(d, 1.9 - length(q.xz - vec2(-half_.x + 6., 0))); return slab(d, q.y, half_.y, .25); }     // price tag
    if (form == 2) { float a = abs(fract(q.z / 3.4) - .5) * 3.4; return slab(max(abs(q.x) - half_.x + a, abs(q.z) - half_.z) * .75, q.y, half_.y, .15); }     // tape torn off
    if (form == 3) { float k = clamp((q.y + half_.y) / (2. * half_.y), 0., 1.) * 2.6; float d = flat2(q.xz, half_.xz - k, round2); float dish = 1.6 * (1. - smoothstep(0., 1., length(q.xz / half_.xz))); return slab(d, q.y + dish * .5, half_.y + dish * 0., 1.3) * .8; }     // key
    if (form == 4) { float t = q.z / half_.z; return box(q - vec3(0, -1.2 * t * t - press * .8 * t, 0), half_, round2) * .8; }                                       // lever of a switch, bent
    if (form == 5) { float d = flat2(q.xz - vec2(0, 4), half_.xz + vec2(-1., 4), 5.); d = smin(d, flat2(q.xz - vec2(0, half_.z), vec2(half_.x + .5, 7.), 1.), 3.); return slab(d, q.y, half_.y, .4); }     // divider
    if (form == 6) { float r = length(q.xz) - half_.x, a = atan(q.z, q.x); return slab(r + (stuff_ == 11 ? 0. : .5) * smoothstep(half_.x - 4., half_.x - 2., length(q.xz)) * (.5 + .5 * cos(a * 48.)), q.y, half_.y, 1.) ; }
    if (form == 7) return slab(max(flat2(q.xz - vec2(0, 6), half_.xz + vec2(0, 6), round2), q.z - half_.z), q.y, half_.y, .4);     // card in a box: round only above
    if (form == 8) { float d = box(q, half_, 1.4); return max(d, -max(flat2(q.xz - vec2(-137, 0), vec2(13.6), .6), half_.y - 1.2 - q.y)); }     // small player, a recess for the sleeve
    if (form == 9) { float d = flat2(q.xz, half_.xz - vec2(4, 0), 2.); d = min(d, max((q.x - half_.x + abs(q.z)) * .707, half_.x - 10. - q.x)); return slab(d, q.y, half_.y, .25); }     // pointed to the right
    return box(q, half_, round2);
}
void map(vec3 p, int m) { U(1, 1, p.y) U(2, 2, shape(p)) }
'''
PIECE_SKIN = SKINS + f'''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {{
    if (id == 1) {{ s.rgb = vec3(.75); return; }}
    s.rgb = tone; s.shine = .25; s.rough = .8;
    if (stuff_ == 1) {{ s.shine = 1.; s.rough = .34; }}
    else if (stuff_ == 2) {{ wood(p, grain, {WALNUT}, {WALNUT_DARK}, .6, n, s); s.rgb *= .86; s.rgb = mix(s.rgb, C(0xB98A62), rim(p, n, 2, .9) * rubbed(p, .05) * .55); }}
    else if (stuff_ == 3) {{ satin(p, 0xE9DFCB, .27, s); vec2 v = p.xz - half_.xz; n = normalize(n + vec3(v.x, 0, v.y) / max(length(v), 1e-3) * (rnd() + rnd() - 1.) * .3); }}
    else if (stuff_ == 4) {{ wood(p, grain, {WALNUT}, {WALNUT_DARK}, .5, n, s); s.rgb = mix(s.rgb, C(0xC08D62), rim(p, n, 2, .9) * rubbed(p, .06) * .55); }}
    else if (stuff_ == 5) {{ s.shine = 1.4; s.rough = .22; }}
    else if (stuff_ == 6) {{ paper(p, 0xCDAA78, s); s.rgb *= 1. - .16 * smoothstep(.55, .8, noise(p * vec3(.5, 1, 3.1))); s.rgb = mix(s.rgb, C(0xE8CFA2), rim(p, n, 2, .8) * .6); }}
    else if (stuff_ == 8) {{ paper(p, 0xFFFFFF, s); s.rgb *= tone; }}
    else if (stuff_ == 9) {{ satin(p, 0xF6E2C6, .36, s); s.metal = .5; n = normalize(n + vec3(0, 0, (noise(vec3(3, 1, p.z * 2.7)) - .5) * .20)); s.rgb = mix(s.rgb, C(0xFFF6E2), rim(p, n, 2, 1.) * .6); }}
    else if (stuff_ == 11) {{ metal(p, 0xD8CDB6, .3, s); vec2 q = p.xz - half_.xz; if (abs(q.x * .77 + q.y * .64) < .6) s.rgb *= .2; }}
    else if (stuff_ == 10) {{ paint(p, 0x2A2523, 1., s); s.rough = .3; if (abs(p.z - half_.z) < .75) s.rgb = tone; }}
    else if (stuff_ == 7) {{ wood(p, grain, {WALNUT}, {WALNUT_DARK}, .7, n, s); if (p.x > 3. && p.x < 32. && p.y < high + 2. * half_.y - .6) s.rgb *= .66; else s.rgb = mix(s.rgb, C(0xC08D62), rim(p, n, 2, 1.1) * rubbed(p, .05) * .55); }}
}}
'''

BUTTON = '''
uniform float big, press;
void map(vec3 p, int m) {
    vec3 w = p - vec3(50, 0, 50); float r = length(w.xz), a = atan(w.z, w.x);
    U(1, 1, p.y)
    U(2, 2, slab(abs(r - big + 1.5) - 1.5, w.y - 1.4, 1.4, .8))                  // ring round the hole
    U(2, 3, max(w.y - .4, r - big + 1.))
    float h = 7. - press * 3.2, n = big > 40. ? 100. : 72., rib = smoothstep(big - 9.5, big - 8., r) * (.5 + .5 * cos(a * n)), e = big - 9.;
    float dish = .9 * (1. - smoothstep(0., e, r)) - .9 * smoothstep(e - 1.6, e, r) * (1. - smoothstep(e, e + 1.2, r));
    U(4, 4, (slab(r - big + 4.2 + rib * .75, w.y - h * .5, h * .5, 1.7) + dish * .5) * .85)
}
'''
BUTTON_SKIN = SKINS + '''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    vec2 v = p.xz - vec2(50); float r = length(v); vec3 d = vec3(v.x, 0, v.y) / max(r, 1e-3);
    if (id == 1) s.rgb = vec3(.75);
    else if (id == 2) { satin(p, 0xD9BE96, .26, s); n = normalize(n + d * (rnd() - .5) * .2); }
    else if (id == 3) paint(p, 0x1C1411, .2, s);
    else { satin(p, 0xFFF1DC, .27, s); s.metal = .60;
        if (r < big - 10.5) { n = normalize(n + d * (rnd() + rnd() - 1.) * .34); float worn = exp(-r * r / 150.) * (.5 + .7 * noise(p * .16)); s.rough = mix(.30, .17, worn); s.rgb = mix(s.rgb, C(0xFFFAEE), worn * .5); }
        else if (r < big - 8.4) s.rgb *= .8; }
}
'''


def smaller(a, n):
    """Square picture with opacity, `n` points wide"""
    p = np.concatenate([a[..., :3] * a[..., 3:], a[..., 3:]], 2)
    p = np.stack([np.asarray(Image.fromarray(p[..., i]).resize((n, n), Image.LANCZOS)) for i in range(4)], 2)
    o = np.clip(p[..., 3:], 0, 1)
    return np.concatenate([np.clip(p[..., :3] / np.maximum(o, 1e-3), 0, 1), o], 2)


def linear(c):
    return tuple(((c >> k & 255) / 255) ** 2.2 for k in (16, 8, 0))


class Desk:
    def __init__(self, rays):
        self.rays, self.ground = rays, Scene(GROUND, GROUND_SKIN)
        self.piece, self.knob = Scene(PIECE, PIECE_SKIN), Scene(BUTTON, BUTTON_SKIN)

    def shoot(self, s, w, h, at, show, cast, n=1., **k):
        return s.shoot(w, h, at, up=1, show=show, cast=cast, rays=int(self.rays * n), key=KEY, sun=.80, soft=.12, **k)

    def grounds(self):
        page = lambda bits: self.shoot(self.ground, 320, 240, (0, 0), bits | WOOD | RAIL, bits | WOOD | RAIL)[..., :3]
        return dict(G_PLAY=page(PANEL | DECK | STRIP), G_SLEEVE=page(SLEEVE), G_BIN=page(SLIP | BIN), G_RECEIPT=page(RECEIPT), G_FORM=page(FORM), G_LEAF=page(LEAF), G_KEYS=page(MACHINE), G_DRAWER=page(DRAWER))

    def cut(self, s, w, h, at, thing, **k):
        """The thing and the shadow it throws, on nothing."""
        a = self.shoot(s, w, h, at, thing, thing | 1, **k)
        lit, dark = self.shoot(s, w, h, at, 1, 1, **k), self.shoot(s, w, h, at, 1, 1 | thing, **k)
        fall = np.clip(1 - dark[..., :3].mean(2) / lit[..., :3].mean(2), 0, 1)
        fall = np.where(fall < .03, 0, blur(fall, .6)) * .95
        o = a[..., 3] + (1 - a[..., 3]) * fall
        c = (a[..., :3] * a[..., 3:] + np.array([.13, .07, .04]) * ((1 - a[..., 3]) * fall)[..., None]) / np.maximum(o, 1e-4)[..., None]
        o = np.where(o < .03, 0, o)
        return np.concatenate([c, o[..., None]], 2)

    def thing(self, w, h, tone, rim=(4, 4, 8, 8), high=.3, thick=.5, r=1., form=0, stuff=0, press=0., grain=53., tilt=0.):
        """`w` x `h` points of paper, plastic... with `rim` points around it for the shadow."""
        l, t, rr, b = rim
        return self.cut(self.piece, w + l + rr, h + t + b, (-l, -t), 2, half_=(w / 2, thick, h / 2), tone=linear(tone), round2=float(r), high=float(high), form=form, stuff_=stuff, press=press, grain=grain, tilt=tilt)

    def button(self, big, press):
        n = big + 6
        return self.cut(self.knob, 2 * n, 2 * n, (50 - n, 50 - n), 6, big=float(big), press=press, n=2)

    def pieces(self):
        """name -> picture, or (picture, corners) for what can be made longer"""
        t = self.thing
        out = dict(BIG=self.button(46, 0.), BIG_DOWN=self.button(46, 1.), SIDE=self.button(33, 0.), SIDE_DOWN=self.button(33, 1.), ROUND=smaller(self.button(33, 0.), 28), ROUND_DOWN=smaller(self.button(33, 1.), 28))

        def nine(name, w, h, tone, c=4, rim=(3, 3, 5, 5), **k):
            a, edge = t(w, h, tone, rim=rim, **k), tuple(v + c for v in rim)
            if name != 'BOARD':                     # what stretches has no grain, it would become streaks; wood may have them
                x, y = slice(edge[0], -edge[2]), slice(edge[1], -edge[3])
                a[:, x] = a[:, x].mean(1, keepdims=True)
                if k.get('form') not in (3, 4):     # but keys are hollow
                    a[y] = a[y].mean(0, keepdims=True)
            out[name] = a, edge
        for i, g in enumerate((30., 35.)):
            out['TAB_A' if i == 0 else 'TAB_B'] = t(61, 24, 0, rim=(3, 3, 5, 2), form=5, stuff=4, thick=2., high=.4, grain=g)[:27]
        a = t(62, 27, 0xFAF3E0, rim=(3, 1, 6, 2), form=5, thick=.8, high=2.4)[:28]
        a[..., :3] = np.clip(a[..., :3] * (253 / 255) / np.median(a[12:, 20:50, :3], (0, 1)), 0, 1)     # white: it takes the colour of the page it belongs to
        out['TAB_ON'] = a
        nine('IVORY', 24, 28, 0xF1E8D2, c=5, r=2.6, form=4, stuff=1, thick=2.4, high=1.)
        nine('IVORY_DOWN', 24, 28, 0xE2D7BC, c=5, r=2.6, form=4, stuff=1, thick=2.4, high=-.6, press=1.)
        nine('KRAFT_SLIP', 24, 20, 0xE4D3BA, r=.8, thick=.5)
        nine('KRAFT_DOWN', 24, 20, 0xCDB699, r=.8, thick=.3, high=0.)
        nine('STRIPE', 24, 24, 0xF5E1C6, c=5, r=1.5, high=.9)
        for n, w, h in (('', 51, 17), ('_L', 68, 21)):
            out['TAG' + n] = t(w, h, 0xCB5038, rim=(3, 3, 5, 5), form=1, high=1.)
            out['TAG_DOWN' + n] = t(w, h, 0xA93C28, rim=(3, 3, 5, 5), form=1, high=.2)
            out['TAG_IN' + n] = t(w, h, 0xF1E2C8, rim=(3, 5, 5, 7), form=1, high=1.4, tilt=.09)
        nine('BOARD', 30, 24, 0, c=6, rim=(3, 3, 5, 5), form=7, stuff=6, thick=1.6, high=.4, r=3.)
        nine('LABEL', 24, 17, 0xF9F2DE, c=4, rim=(1, 1, 2, 2), r=1., thick=.2, high=.0)
        nine('INDEX', 30, 26, 0xFBF7EC, c=6, rim=(3, 3, 5, 5), form=7, thick=.6, high=.5, r=2.)
        nine('EMBOSS', 28, 20, 0xB93A2C, c=6, rim=(2, 3, 4, 5), form=2, stuff=5, thick=.7, high=.4)
        for n, c, d in (('LETTER', 0xF4ECD8, 0xDFD3B6), ('MODE', 0xB7A888, 0x9C8D6E), ('GO', 0xD0553B, 0xB03F28)):
            nine('KEY_' + n, 27, 30, c, c=8, r=4., form=3, stuff=1, thick=3.4, high=.6)
            nine('KEY_' + n + '_DOWN', 27, 30, d, c=8, r=4., form=3, stuff=1, thick=3.4, high=-1.6)
        out['MINI'] = t(308, 32, 0, rim=(3, 3, 5, 5), form=8, stuff=7, thick=2.6, high=.4, grain=58.)
        nine('SHEET', 40, 40, 0xF5E8D2, c=5, rim=(5, 3, 9, 9), r=1.2, thick=.6, high=3.4)
        nine('SHEET_EDGE', 24, 24, 0xF6E4BC, c=4, rim=(2, 2, 4, 4), r=1., thick=.4, high=.2)
        nine('NOTE', 40, 24, 0xF7F4EA, c=6, rim=(4, 4, 7, 6), form=2, thick=.5, high=1.6)
        a = t(144, 72, 0xFBF4E2, rim=(5, 4, 9, 9), r=2., thick=.9, high=2.6, stuff=8)
        x = slice(12, -16)                          # its middle repeats on a longer card: the grain has to go on where it begins
        k = np.clip(np.abs(np.linspace(-1, 1, a[:, x].shape[1])) * 3 - 2, 0, 1)[:, None]
        a[:, x] = a[:, x] * (1 - k) + np.roll(a[:, x], a[:, x].shape[1] // 2, 1) * k
        out['CARD'] = a, (12, 12, 16, 16)
        a = t(28, 58, 0, rim=(3, 3, 6, 7), r=2., thick=1.4, high=1.4, stuff=9)      # front of a thing of brushed metal: every row has one tone
        a[:, 11:-14] = a[:, 11:-14].mean(1, keepdims=True)
        a[..., :3] = np.clip(a[..., :3] * (1.05, 1.105, 1.225), 0, 1)            # champagne; the program darkens it towards its foot
        out['FACE'] = a, (11, 11, 14, 15)
        out['SCREW'] = t(7, 7, 0, rim=(1, 1, 1, 1), form=6, stuff=11, thick=.5, high=.3)
        out['FADER'], out['FADER_ON'] = (t(19, 13, c, rim=(3, 2, 5, 6), r=1.6, thick=2.2, high=1.6, stuff=10) for c in (0xF3E9D2, 0xFF9A3C))
        nine('PLATE', 30, 26, 0xFBF4E2, c=5, rim=(3, 2, 5, 4), r=1.6, thick=.6, high=1.2)
        out['KNOB'] = t(13, 13, 0, rim=(3, 3, 4, 4), form=6, stuff=3, thick=2.4, high=1.)
        out['BUBBLE'] = t(40, 32, 0xFBF4E2, rim=(1, 4, 7, 7), form=9, thick=.6, high=3.)
        nine('FLAG', 24, 17, 0xCB5038, c=5, rim=(3, 3, 5, 5), r=1.5, thick=.5, high=1.6)
        return out
