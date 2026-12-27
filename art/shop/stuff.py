# SPDX-License-Identifier: MIT
"""What the shop is built of: finishes for `clay.Scene`, shared by all its things so that they belong together."""

SKINS = '''
// a board cut along the tree, p.x along it, p.z across: the rings run lengthwise and close into arches, fibres in between
void wood(vec3 p, float id, int pale, int dark, float shine, inout vec3 n, inout Skin s) {
    vec3 q = p + vec3(id * 171.3, id * 13.7, id * 31.1); float lean = (hash(vec3(id, 1, 2)) - .5) * .05, mid = (hash(vec3(id, 5, 2)) - .5) * 50.;
    float w = (fbm(q * vec3(.006, .02, .028)) - .5) * 26. + (noise(q * vec3(.03, .1, .16)) - .5) * 2.2; float x = (p.x + hash(vec3(id, 9, 4)) * 400. - 200.) * .021;
    float r = sqrt(pow(p.z + mid + p.x * lean + w, 2.) + x * x * 30. + 6.) * .27 + p.y * .1; float f = fract(r), late = smoothstep(.15, .82, f) * smoothstep(1., .9, f);
    float fib = noise(q * vec3(.05, 2.3, 2.3)) * .6 + noise(q * vec3(.17, 4.9, 4.9)) * .4, tone = fbm(q * vec3(.012, .05, .05));
    float pore = smoothstep(.70, .82, noise(q * vec3(.07, 2.9, 2.9) + 40.));
    s.rgb = mix(C(pale), C(dark), clamp(late * .55 + (fib - .5) * .34 + (tone - .5) * .9 + pore * .25, -.15, 1.2)) * (1. + (hash(vec3(id, 3, 7)) - .5) * .2);
    s.shine = shine; s.rough = .44 + fib * .2; n = normalize(n + vec3(0, 0, (fib - .5) * .06));
}
// where hands have been: corners and rims lose their paint
float rim(vec3 p, vec3 n, int m, float e) { return smoothstep(.12, .55, (field(p - n * e, m) + e) / e); }
float rubbed(vec3 p, float k) { return smoothstep(.42, .62, noise(p * .21) * .65 + noise(p * .9) * .35 + k); }
void metal(vec3 p, int c, float rough, inout Skin s) { s.rgb = C(c) * (1. + (fbm(p * .11) - .5) * .14); s.metal = 1.; s.shine = 1.; s.rough = rough; }
void satin(vec3 p, int c, float rough, inout Skin s) { metal(p, c, rough, s); s.metal = .55; }
void paint(vec3 p, int c, float shine, inout Skin s) { s.rgb = C(c) * (1. + (fbm(p * .06) - .5) * .16 + (noise(p * .7) - .5) * .06); s.shine = shine; s.rough = .42; }
void paper(vec3 p, int c, inout Skin s) { s.rgb = C(c) * (1. + (fbm(p * .045 + 9.) - .5) * .09 + (noise(p * 1.1) - .5) * .04); s.shine = .25; s.rough = .8; }
'''
PINE, PINE_DARK = 0xDFB283, 0xB97F4E
WALNUT, WALNUT_DARK = 0x87563A, 0x432719
WALL, WALL_DARK = 0xA87B58, 0x6E4A33
