# SPDX-License-Identifier: MIT
"""Draws the theme Matte Black and packs it:   python art/matte/make.py [rays]

A small player of 2007: a shell of black rubber paint, worn at its edges, windows of smoked plastic sunk into it, switches that lie in
one bay, and slots with an orange lamp behind. Photographed with `tools/art/clay.py`; 60 rays to try, 1000 for the final render.
"""
import sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from clay import SKINS, Scene, blur
from parts import Table, crate_mesh, shot, spot
from signs import Big, starter, tint

# what lies where: the same numbers as `skin::at` and the RIM of the theme's file
RIM = (3, 3, 4, 5)
SHELL, THING, _, ROOM, PLUG, SIDE = (1 << i for i in range(6))

MAP = '''
uniform int page, form, single; uniform vec3 half_; uniform float high, ledge;
float smax(float a, float b, float k) { return -smin(-a, -b, k); }
// cuts a well with this outline into d, `deep` points down; the edge is a chamfer
float well(float d, float outline, float y, float deep, float k) { return smax(d, -max(outline, -y - deep), k); }
float seam(float d, float q, float y) { return well(d, abs(q) - .55, y, 2.2, .9); }
float slots(vec2 q) { q -= vec2(29, 198.5); float i = single > 0 ? 0. : clamp(round(q.x / 21.), 0., 16.); return flat2(q - vec2(21. * i, 0), vec2(7, 3.5), 1.); }
float lens(vec3 p) {                                                                     // what the lamp shines through
    if (page == 4) return max(slots(p.xz) - .5, abs(p.y + 3.) - .8);
    if (page == 1) return max(abs(length(p.xz - vec2(160, 134)) - 45.) - 3., abs(p.y + 3.6) - .6);
    return 1e3;
}
float glass(vec3 p) {                                                                    // smoked windows
    if (page == 1) return max(flat2(p.xz - vec2(160, 55.5), vec2(151, 22.5), 3.), p.y + 1.7);
    if (page == 2) return max(flat2(p.xz - vec2(161, 219), vec2(154, 16), 3.), p.y + 1.7);
    if (page == 4) return max(flat2(p.xz - vec2(200, 103), vec2(180, 76), 4.), p.y + 3.);
    return 1e3;
}
float shell(vec3 p) {
    vec2 q = p.xz; float d = p.y;
    if (page > 0 && page < 4) d = well(d, flat2(q - vec2(160, 13), vec2(170, 13.5), 1.), p.y, 4., 1.4);
    if (page == 1) {
        d = well(d, flat2(q - vec2(160, 55.5), vec2(150, 21.5), 3.), p.y, 4., 1.8);
        d = well(d, length(q - vec2(160, 134)) - 49., p.y, 6., 2.2);
        vec2 s = vec2(abs(q.x - 160.) - 104., q.y - 134.); d = well(d, flat2(s, vec2(33.5), 4.), p.y, 5., 1.8);
        for (int i = 0; i < 4; i++) d = well(d, flat2(q - vec2(46.5 + 75.6 * float(i), 216), vec2(36, 15.5), 3.), p.y, 4., 1.2);
        d = seam(d, q.y - 194., p.y);
        // the loudspeaker: holes at even places between the keys and the seams
        vec2 g = q - vec2(160, 138); vec2 c = round(g / 6.) * 6.; bool open = abs(c.y) < 50. && abs(c.x) < 152. && length(c + vec2(0, 4)) > 62. && max(abs(abs(c.x) - 104.), abs(c.y + 4.)) > 39.5;
        if (open) d = well(d, length(g - c) - 1.35, p.y, 5., .7); }
    if (page == 2) { d = well(d, flat2(q - vec2(160, 127), vec2(153, 73.5), 3.), p.y, 5., 1.6); d = well(d, flat2(q - vec2(161, 219), vec2(153, 15), 3.), p.y, 4., 1.6); }
    if (page == 3) d = well(d, flat2(q - vec2(160, 130), vec2(156, 68), 3.), p.y, 5., 1.6);
    if (page == 4) { d = well(d, flat2(q - vec2(200, 103), vec2(179, 75), 4.), p.y, 7., 3.6); d = well(d, slots(q), p.y, 5., 1.3); d = seam(d, q.y - 224., p.y); }
    if (page == 5) d = well(d, flat2(q - half_.xz, half_.xz, 2.), p.y, 2.8, 1.2);
    return d * .85;
}
float thing(vec3 p) {
    vec3 q = p - vec3(half_.x, high + half_.y, half_.z);
    if (form == 1) { float r = length(q.xz); return slab(r - half_.x, q.y + 1.2 * (1. - smoothstep(0., half_.x * .8, r)), half_.y, 1.4) * .85; }
    float d = box(q - vec3(0, 0, -ledge * .5), half_ - vec3(0, 0, ledge * .5), 1.5);     // a square key, and a lower ledge along its foot
    if (ledge > 0.) d = min(d, box(q + vec3(0, 1.7, 0), half_ - vec3(0, 1.7, 0) + vec3(0, 1.0, 0), 1.2));
    if (form == 2) for (int i = -1; i < 2; i += 2) d = smax(d, -(length(vec2(q.z - 3.4 * float(i), q.y - half_.y)) - 1.1), .5);     // grooves for the finger
    return d * .9;
}
// the plug of the headphones, pulled out
float metal_(vec3 p) { float d = rod(p, vec3(-27, 6, 0), vec3(-4, 6, 0), 2.7, .5); d = min(d, length((p - vec3(-30, 6, 0)) * vec3(.75, 1, 1)) - 2.9); return max(d, -(abs(abs(p.x + 18.) - 5.) - .5)); }
float plug(vec3 p) {
    float d = min(rod(p, vec3(-4, 6, 0), vec3(17, 6, 0), 5.6, 1.4), rod(p, vec3(17, 6, 0), vec3(26, 5, 0), 3., 1.));
    for (float x = 6.; x < 16.; x += 3.) d = smax(d, -(length(vec2(p.x - x, length(p.yz - vec2(6, 0)) - 5.9)) - .8), .4);
    vec3 a = vec3(26, 5, 0); for (int i = 1; i < 9; i++) { float t = float(i); vec3 b = vec3(26. + 5.6 * t, 5. - 2.8 * min(t / 3., 1.), 13. * sin(t * .62) * min(t / 4., 1.)); d = smin(d, cap(p, a, b, 1.7), .6); a = b; }
    return d;
}
void map(vec3 p, int m) {
    U(1, 1, shell(p)) U(1, 4, glass(p)) U(1, 5, lens(p))
    U(2, 2, thing(p))
    if ((m & 8) != 0) { float d = p.z + 130.; d = well(d, abs(p.y - 44.) - 1.2, p.z + 130., 2., 1.); U(8, 1, d) U(8, 5, max(abs(p.y - 44.) - 1.4, abs(p.z + 131.6) - .4)) U(8, 1, p.y) U(8, 1, box(p - vec3(208, 4, -128), vec3(230, 4, 5), 1.)) }
    U(16, 6, metal_(p)) U(16, 7, plug(p))
    if ((m & 32) != 0) { vec2 q = vec2(p.x - 128., mod(p.z, 64.) - 32.); U(32, 1, seam(seam(p.y, abs(q.y) - 24., p.y), abs(q.x) - 116., p.y)) }
}
'''
SKIN = SKINS + '''
uniform vec3 tone; uniform float lamp, gloss;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 6) { metal(p, 0xC9CCD0, .22, s); return; }
    if (id == 4) { plastic(p, 0x0B0C0E, .10, s); s.shine = .55; return; }
    if (id == 5) { plastic(p, 0x5A2A10, .3, s); s.rgb = mix(s.rgb, vec3(1., .20, .012), lamp); s.glow = lamp * 1.7; return; }
    rubber(p, 0x1D1F22, s); s.shine = .34; s.rough = .55;
    if (id == 2) { s.rgb = tone * (1. + (noise(p * 1.3) - .5) * .10); if (gloss > 0.) { s.shine = .5; s.rough = .12; } }
    // rubber paint wears off where fingers and pockets touch it: the grey plastic below comes through at the edges
    if (gloss == 0.) { float worn = clamp(1. - n.y, 0., 1.) * step(.25, n.y) * smoothstep(.35, .7, noise(p * .06 + 3.)); s.rgb = mix(s.rgb, C(0x8C8E92), worn); s.shine = mix(s.shine, .9, worn); s.rough = mix(s.rough, .34, worn); }
    n = normalize(n + (vec3(noise(p * 2.1), 0, noise(p * 2.1 + 9.)) - vec3(.5, 0, .5)) * .07);
    if (page == 1 && id == 1) {                                                          // printed marks round the big key
        vec2 q = p.xz - vec2(160, 134); float r = length(q), a = degrees(atan(q.x, -q.y)), t = abs(a - round(a / 15.) * 15.) * r * .01745, big = mod(round(a / 15.), 2.) == 0. ? 53. : 55.;
        if (abs(a) < 127. && t < .75 && r > big && r < 58.5) s.rgb = C(0xA9ACB0); }
}
'''


def linear(c):
    return tuple(((c >> k & 255) / 255) ** 2.2 for k in (16, 8, 0))


def light(t, w, h, at, grow, **k):
    """What a lamp adds to the picture: with it less without it, and a little haze around."""
    on, off = (t.page(SHELL, w, h, at, lamp=v, **k) for v in (1., 0.))
    a = np.clip(on - off, 0, 1)[..., 0]
    a = np.clip(a + grow * blur(a, 2.) + grow * .7 * blur(a, 6.), 0, 1)
    hot = np.clip(a * 3 - 2.2, 0, 1)                     # one colour, paler only where it is hottest
    return np.clip(a[..., None] * np.array([1., .43, .06]) + hot[..., None] * np.array([0., .16, .12]), 0, 1)


LOUD = [0, 1, 1, 2, 1, 3, 5, 3, 4, 6, 4, 2, 3, 1, 1, 0]


def sleeve(n=128, high=LOUD, m=4):
    """For a song without a cover: the holes of the loudspeaker, and behind some of them the lamp, as loud as a sound is.
    `high` is how many are lit on each side of the middle, column by column; the small one has fewer and larger holes."""
    k = len(high)
    y, x = (np.mgrid[:n*m, :n*m] + .5) / m * 128/n
    a = np.zeros((n*m, n*m, 3)) + (.275 - .0002 * (x + y) / 2)[..., None]
    u, v = x * k / 128, y * k / 128                                # one hole and what is around it is 1 wide
    i, j = np.floor(u), np.floor(v)
    d = np.hypot(u - i - .5, v - j - .5) * 8
    lower = np.hypot(u - i - .5, v - j - .6) * 8
    a += (np.clip(3.2 - lower, 0, 1) * .1)[..., None]              # light on the far edge of each hole
    row = np.where(j < k // 2, k // 2 - 1 - j, j - k // 2)
    on = (row < np.array(high)[np.clip(i, 0, k - 1).astype(int)])[..., None] * 1.
    hole = np.clip((3. + .3 * on[..., 0] - d) * 128 / k / 8, 0, 1)[..., None]
    hot = np.clip(1 - d / 3.4, 0, 1)[..., None]
    lamp = np.array([.95, .37, .06]) + hot * np.array([.05, .36, .3])
    a = a * (1 - hole) + hole * (on * lamp + (1 - on) * .05)
    glow = np.clip(1 - (d - 2.4) / 3.2, 0, 1)[..., None] ** 2 * (1 - hole) * on
    a += glow * np.array([.36, .12, .02])
    return a.reshape(n, m, n, m, 3).mean((1, 3)).clip(0, 1)


def draw(rays):
    g = pack.Group('matte')
    # the lamp stands upper left and low: it runs along the edges and leaves the black black
    t = Table(MAP, SKIN, rays, shade=(.02, .02, .025), fall=.98, key=(-.52, .66, -.50), sun=1.25, soft=.10, warm=(1., .97, .93), light=1.)
    for name, page in (('G_PLAY', 1), ('G_LIST', 2), ('G_KEYS', 3)):
        g.sprite(name, t.page(SHELL, page=page), fmt='etc1')
    g.sprite('WALL', t.page(SHELL, 416, 240, (-8, 0), page=4), fmt='etc1')

    small = dict(fmt='rgba8')
    key = lambda w, h, tone, high, corner=5, **k: t.nine(THING, w, h, RIM, corner, **{**dict(half_=(w / 2, 2.4, h / 2), tone=linear(tone), high=high), **k})
    for name, tone, high, foot in (('KEY', 0x2E3135, .6, 3.), ('KEY_DOWN', 0x1D1F22, -2.8, 3.), ('ROW', 0x26282C, -.4, 0.), ('ROW_IN', 0x101113, -4.4, 0.), ('PLATE', 0x202225, 1.8, 0.)):
        g.nine(name, *key(24, 20, tone, high, ledge=foot), **small)
    g.nine('DARK', *key(24, 20, 0x0D0E10, 1.4, gloss=1.), **small)
    g.nine('LIVE_KEY', *key(24, 20, 0xE0620C, .6, ledge=3.), **small)
    g.nine('SLOT', *t.hole(SHELL, 24, 12, RIM, 4, page=5, half_=(12., 1., 6.)), **small)
    for name, r, high in (('BIG', 42, .5), ('BIG_DOWN', 42, -3.), ('ROUND', 11, .4), ('ROUND_DOWN', 11, -1.8)):
        g.sprite(name, t.thing(THING, 2 * r, 2 * r, (3, 3, 5, 5), form=1, half_=(float(r), 3., float(r)), high=high, tone=linear(0x2A2D31)), **small)
    for name, high in (('SIDE', .8), ('SIDE_DOWN', -3.)):
        g.sprite(name, t.thing(THING, 62, 62, (3, 3, 5, 5), ledge=7., half_=(31., 3., 31.), high=high, tone=linear(0x2E3135 if high > 0 else 0x1D1F22)), **small)
    g.sprite('KNOB', t.thing(THING, 9, 15, RIM, half_=(4.5, 3., 7.5), high=1., tone=linear(0x8D9095)), **small)
    g.sprite('FADER', t.thing(THING, 21, 15, RIM, form=2, half_=(10.5, 2.6, 7.5), high=1.4, tone=linear(0x3A3D42)), **small)
    for name, tone, high in (('TAB', 0x26282C, -1.4), ('TAB_DOWN', 0x1A1C1F, -3.4), ('TAB_ON', 0x101113, -4.6)):
        g.sprite(name, t.shoot(64, 28, (0, 0), THING | SHELL, THING | SHELL, page=3, half_=(30.6, 2.6, 11.6), high=high, tone=linear(tone), off=(1.4, 1.4)), **small)

    # light that is added: one slot above, the ring under the big key, a small lamp
    g.sprite('GLOW', light(t, 48, 40, (29 - 24, 198 - 20), .55, page=4, single=1), fmt='rgb565')
    g.sprite('RING', light(t, 124, 124, (160 - 62, 134 - 62), .5, page=1), fmt='etc1')
    y, x = np.mgrid[:13, :21] + .5
    q = np.hypot(np.maximum(abs(x - 10.5) - 4, 0), np.maximum(abs(y - 6.5) - 1.0, 0))
    core, haze = np.clip(1.2 - q, 0, 1), .5 * np.exp(-q / 1.9)
    a = np.clip(core + haze, 0, 1)
    c = np.array([1., .478, .10])[None, None] * (1 - core[..., None] * .0) + np.array([0., .28, .30]) * np.clip(.9 - q, 0, 1)[..., None]
    g.sprite('LAMP', np.dstack([np.clip(c, 0, 1), np.where(a < .03, 0, a)]), **small)

    # what the window mirrors: a wide and a narrow band of light, from the upper left
    y, x = np.mgrid[:144, :160] + .5
    q = x + y * .7
    bands = np.clip(np.minimum(q - 40, 130 - q) / 6, 0, 1) + .6 * np.clip(np.minimum(q - 142, 160 - q) / 5, 0, 1)
    g.sprite('GLARE', bands * np.clip(1 - y / 150, 0, 1), fmt='a4', dither=True)

    s = Scene(MAP, SKIN)
    up, foot = .39, 120                                 # as `scene/crates.rs` looks down; row where the wall ends
    g.sprite('ROOM', s.shoot(416, 240, (0, -130 * up - foot), up=up, show=ROOM, cast=ROOM, rays=rays, sun=1.3, lamp=1.)[..., :3], fmt='etc1')
    g.sprite('EMPTY', shot(s, 136, 60, (-46, -34), PLUG, SHELL, rays, up=.72, page=0, sun=1.5, shade=(.02, .02, .02)), fmt='etc1a4')
    g.texture('BOX_SIDE', t.page(SIDE, 256, 128), fmt='etc1', mips=True)
    g.mesh('BOX', *crate_mesh())

    signs = starter() | dict(
        JACK=Big(11, 11).oval(.5, .5, 10.5, 10.5).oval(2, 2, 9, 9, 0).oval(3.6, 3.6, 7.4, 7.4).done(),
        JACK_IN=Big(11, 11).oval(.5, .5, 10.5, 10.5).oval(4.2, 4.2, 6.8, 6.8, 0).done())
    for name, mask in signs.items():
        g.sprite(name, mask, fmt='a4')
    g.sprite('SPOT', tint(spot(), (0, 0, 0)), **small)              # the shadow of the boxes, in its own colour
    g.sprite('SLEEVE', sleeve(), fmt='etc1')
    g.sprite('SLEEVE_SMALL', sleeve(32, [0, 1, 3, 2, 4, 2, 1, 0]), fmt='rgb565')
    g.sprite('BLANK', np.ones((4, 4, 4)), **small)
    g.save()


if __name__ == '__main__':
    draw(int(sys.argv[1]) if len(sys.argv) > 1 else 1000)
