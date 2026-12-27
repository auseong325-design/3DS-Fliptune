# SPDX-License-Identifier: MIT
"""Small painted models, photographed: shapes as distances in GLSL, light followed along its path on the PC's picture chip.

    s = Scene(MAP, SKINS + SKIN, {'ink': picture})
    im = s.shoot(w, h, at=(x, y), up=.62, show=1 | 4, rays=256)     # (h, w, 4) floats, opacity: what of `show` covers the point

Units are points of the screen. x to the right, y up, z towards the eye; `up` is the sine of the angle from which the camera looks
down (1: straight from above). It has no vanishing point, so a disc is an ellipse everywhere and can be turned as a flat picture.
A point (x, y, z) of the world lies at (x, z * up - y * cos) on the picture; `at` is what lies in its top left corner.

MAP:  float map(vec3 p, int m)     nearest distance; every thing goes through `U(bit, id, distance)`
SKIN: void skin(int id, vec3 p, inout vec3 n, inout Skin s)      colour and finish of a thing

SKINS below are finishes to begin with: wood, metal, satin, paint, plastic, rubber, paper, worn rims. The light is yours to choose, and the
themes should not all be photographed in the same room: `key` where the lamp is, `warm` its colour, `sun`, `soft`; `room`: GLSL for
`vec3 around(vec3 d)`, what a shiny thing mirrors.
"""
import moderngl
import numpy as np

HEAD = '''
#version 330
uniform vec2 size, at; uniform float up; uniform int show, cast, round_, seed; uniform float zoom, sun, soft;
uniform vec3 key, warm; uniform float spark;
out vec4 o;
const float PI = 3.14159265;
uint state;
float rnd() { state = state * 747796405u + 2891336453u; uint w = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u; return float((w >> 22u) ^ w) / 4294967296.; }
vec3 C(int c) { vec3 v = vec3((c >> 16) & 255, (c >> 8) & 255, c & 255) / 255.; return pow(v, vec3(2.2)); }
float hash(vec3 p) { p = fract(p * vec3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
float noise(vec3 p) {
    vec3 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
    return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
               mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1)), f.x), f.y), f.z);
}
float fbm(vec3 p) { return noise(p) * .53 + noise(p * 2.03 + 7.) * .27 + noise(p * 4.1 + 3.) * .13 + noise(p * 8.3) * .07; }
float smin(float a, float b, float k) { float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
float box(vec3 p, vec3 b, float r) { vec3 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, max(q.y, q.z)), 0.) - r; }
float cyl(vec3 p, float R, float h, float r) { vec2 q = vec2(length(p.xz) - R + r, abs(p.y) - h + r); return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }
float cap(vec3 p, vec3 a, vec3 b, float r) { vec3 q = p - a, d = b - a; return length(q - d * clamp(dot(q, d) / dot(d, d), 0., 1.)) - r; }
float rod(vec3 p, vec3 a, vec3 b, float R, float r) {
    vec3 d = normalize(b - a), q = p - (a + b) * .5; float t = dot(q, d); vec2 v = vec2(length(q - d * t) - R + r, abs(t) - length(b - a) * .5 + r);
    return length(max(v, 0.)) + min(max(v.x, v.y), 0.) - r;
}
float flat2(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }
float slab(float d, float y, float h, float r) { vec2 q = vec2(d + r, abs(y) - h + r); return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, s, -s, c); }
struct Skin { vec3 rgb; float shine, rough, metal, glow, spark; };
int near_; float best;
float field(vec3 p, int m);
#define U(bit, id, d) if ((m & (bit)) != 0) { float d_ = d; if (d_ < best) { best = d_; near_ = id; } }
'''

BODY = '''
float field(vec3 p, int m) { best = 1e9; near_ = 0; map(p, m); return best; }
vec3 slope(vec3 p, int m, float e) {
    vec2 k = vec2(1, -1); return normalize(k.xyy * field(p + k.xyy * e, m) + k.yyx * field(p + k.yyx * e, m) + k.yxy * field(p + k.yxy * e, m) + k.xxx * field(p + k.xxx * e, m));
}
float march(vec3 a, vec3 d, float far, int m, int steps) {
    float t = 0.; for (int i = 0; i < steps; i++) { float h = field(a + d * t, m); if (h < .012) return t; t += h * STEP; if (t > far) break; } return -1.;
}
AROUND
vec3 cone(vec3 d, float s) { vec3 u = normalize(abs(d.y) < .9 ? cross(d, vec3(0, 1, 0)) : cross(d, vec3(1, 0, 0))), v = cross(d, u); float a = rnd() * 2. * PI, r = sqrt(rnd()) * s; return normalize(d + (u * cos(a) + v * sin(a)) * r); }
void main() {
    vec2 px = gl_FragCoord.xy; state = uint(px.x) * 1973u + uint(px.y) * 9277u + uint(round_) * 26699u + uint(seed) * 7919u; rnd(); rnd();
    // a soft filter a little wider than a point: painted, not cut out
    vec2 j = vec2(rnd() + rnd() - 1., rnd() + rnd() - 1.) * .82 + .5; vec2 s = at + (floor(px) + j) / zoom;
    float c = sqrt(max(0., 1. - up * up)); vec3 d = vec3(0, -up, -c), u = vec3(0, c, -up), a = vec3(s.x, 0, 0) - u * s.y - d * 600.;
    vec3 sum = vec3(0), k = vec3(1); float op = 0.; int m = show;
    for (int b = 0; b < 4; b++) {
        float t = march(a, d, 1400., m, b == 0 ? 400 : 160);
        if (t < 0.) { if (b > 0) sum += min(k * around(d), vec3(b > 0 ? 3. : 9.)); break; }
        if (b == 0) op = 1.;
        vec3 p = a + d * t; field(p, m); int id = near_; vec3 n = slope(p, m, .02), g = n; m = cast;
        Skin q = Skin(vec3(.5), 0., .5, 0., 0., 1.); skin(id, p, n, q); n = normalize(n); if (dot(n, d) > -.01) n = normalize(n - d * (dot(n, d) + .02));
        sum += k * q.rgb * q.glow;
        vec3 l = cone(key, soft), v = -d; float nl = dot(n, l); vec3 F0 = mix(vec3(.04), q.rgb, q.metal), dif = q.rgb * (1. - q.metal);
        vec3 h = normalize(l + v); float nv = max(dot(n, v), .02), nh = max(dot(n, h), 0.), al = max(q.rough * q.rough, .004), a2 = al * al, D = a2 / (PI * pow(nh * nh * (a2 - 1.) + 1., 2.));
        if (nl > 0. && dot(g, l) > 0. && march(p + g * .06, l, 500., cast, 90) < 0.) {
            vec3 f = F0 + (1. - F0) * pow(1. - max(dot(h, v), 0.), 5.);
            sum += k * warm * sun * nl * (dif / PI * 3. + min(f * D / (4. * nv * max(nl, .1) + .05), vec3(6.)) * q.shine * q.spark);
        }
        // onwards: a mirror-like bounce or a soft one
        vec3 f = (F0 + (1. - F0) * pow(1. - nv, 5.)) * q.shine; float w = clamp(max(f.r, max(f.g, f.b)) + .001, 0., 1.), pr = q.metal > .5 ? 1. : clamp(w * 1.5, .08, .6);
        if (rnd() < pr) { vec3 h2 = cone(n, al * 1.6); d = reflect(d, h2); if (dot(d, g) < 0.) d = reflect(d, g); k *= f / pr; }
        else { d = normalize(n + cone(vec3(0, 1, 0), 0.) * 0. + normalize(vec3(rnd() + rnd() + rnd() - 1.5, rnd() + rnd() + rnd() - 1.5, rnd() + rnd() + rnd() - 1.5) + 1e-4) * .999); k *= dif / (1. - pr); }
        a = p + g * .06;
        if (max(k.r, max(k.g, k.b)) < .01) break;
    }
    o = vec4(op > 0. ? min(sum, vec3(8.)) : vec3(0), op);
}
'''


ROOM = '''vec3 around(vec3 d) {                                       // the shop as a shiny thing sees it: a window, a pale ceiling, a warm floor
    vec3 c = mix(vec3(.15, .12, .10), vec3(.50, .48, .44), smoothstep(-.4, .7, d.y)) * .85;
    vec2 q = vec2(d.x, d.y * .8 + d.z * .25) / max(.25, .35 + abs(d.z)); vec2 w = smoothstep(vec2(-1.5, .25), vec2(-1.3, .4), q) * smoothstep(vec2(-.35, 1.3), vec2(-.5, 1.1), q);
    return c + w.x * w.y * vec3(2.4, 2.3, 2.1) + vec3(.35, .30, .22) * smoothstep(.55, .9, d.x) * smoothstep(-.1, .5, d.y);
}
'''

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
void plastic(vec3 p, int c, float rough, inout Skin s) { s.rgb = C(c) * (1. + (fbm(p * .05) - .5) * .05); s.shine = 1.; s.rough = rough; }
void rubber(vec3 p, int c, inout Skin s) { s.rgb = C(c) * (1. + (noise(p * 1.3) - .5) * .10); s.shine = .5; s.rough = .75; }
void paper(vec3 p, int c, inout Skin s) { s.rgb = C(c) * (1. + (fbm(p * .045 + 9.) - .5) * .09 + (noise(p * 1.1) - .5) * .04); s.shine = .25; s.rough = .8; }
'''


class Scene:
    gl = None

    def __init__(self, map_, skin, pictures=None, step=.85, room=ROOM):
        Scene.gl = Scene.gl or moderngl.create_standalone_context()
        names = pictures or {}
        src = HEAD + ''.join(f'uniform sampler2D {n};\n' for n in names) + map_ + skin + BODY.replace('STEP', str(step)).replace('AROUND\n', room)
        self.prog = Scene.gl.program(vertex_shader='#version 330\nin vec2 p; void main() { gl_Position = vec4(p, 0, 1); }', fragment_shader=src.strip())
        self.pictures = []
        for n, im in names.items():
            a = np.asarray(im.convert('RGBA') if hasattr(im, 'convert') else im)
            t = Scene.gl.texture((a.shape[1], a.shape[0]), a.shape[2], a.tobytes(), dtype='f1')
            t.build_mipmaps()
            t.filter = moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR
            t.repeat_x = t.repeat_y = False
            self.pictures.append((n, t))

    def _set(self, **k):
        for n, v in k.items():
            if n in self.prog:
                self.prog[n].value = v

    def shoot(self, w, h, at=(0, 0), up=.62, show=-1, cast=-1, rays=192, zoom=1, sun=.95, soft=.09, key=(-.46, .74, .50), seed=1, light=1.0, spark=1.0, warm=(1.0, .90, .76), **more):
        """Linear light is added up over `rays` pictures, then brought to the steps of a screen."""
        gl = Scene.gl
        W, H = w * zoom, h * zoom
        tex = gl.texture((W, H), 4, dtype='f4')
        fb = gl.framebuffer([tex])
        fb.use()
        fb.clear()
        vb = gl.buffer(np.array([-1, -1, 3, -1, -1, 3], 'f4'))
        va = gl.vertex_array(self.prog, [(vb, '2f', 'p')])
        gl.enable(moderngl.BLEND)
        gl.blend_func = moderngl.ONE, moderngl.ONE
        for i, (n, t) in enumerate(self.pictures):
            t.use(i)
            self._set(**{n: i})
        k = np.array(key, float)
        self._set(size=(W, H), at=at, up=up, show=show & 0x7fffffff, cast=cast & 0x7fffffff, zoom=float(zoom), sun=sun, soft=soft, key=tuple(k / np.linalg.norm(k)), warm=warm, seed=seed, spark=spark, **more)
        for i in range(rays):
            self._set(round_=i)
            va.render(moderngl.TRIANGLES)
            if i % 16 == 15:
                gl.finish()
        a = np.frombuffer(tex.read(), 'f4').reshape(H, W, 4).copy()
        for x in (va, vb, fb, tex):
            x.release()
        o = a[..., 3:]
        c = a[..., :3] / np.maximum(o, 1e-6) * light
        return np.concatenate([screen(c), o / rays], 2).astype(np.float32)


def screen(c):
    """Bright parts bend over softly instead of being cut; then the curve of a screen."""
    c = np.maximum(c, 0)
    s = np.where(c < .6, c, .6 + .4 * (1 - np.exp(-(c - .6) / .4)))
    return np.clip(s, 0, 1) ** (1 / 2.2)


def blur(a, r):
    """Gaussian, `r` in points; the edge goes on outside."""
    n = int(np.ceil(r * 3))
    k = np.exp(-np.arange(-n, n + 1) ** 2 / (2 * r * r))
    k /= k.sum()
    for axis in (0, 1):
        pad = [(n, n) if i == axis else (0, 0) for i in range(a.ndim)]
        a = np.apply_along_axis(np.convolve, axis, np.pad(a, pad, 'edge'), k, 'valid')
    return a


if __name__ == '__main__':
    import sys
    from PIL import Image
    MAP = 'void map(vec3 p, int m) { U(1, 1, p.y) U(2, 2, cyl(p - vec3(30, 9, 30), 20., 9., 2.)) U(4, 3, box(p - vec3(84, 7, 30), vec3(20, 7, 16), 3.)) U(8, 4, box(p - vec3(136, 5, 30), vec3(20, 5, 16), 5.)) }'
    SKIN = '''void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
        if (id == 1) wood(p, 3., 0xDFB283, 0xB97F4E, .4, n, s); else if (id == 2) metal(p, 0xC8C6C0, .25, s);
        else if (id == 3) plastic(p, 0xC23E2C, .3, s); else rubber(p, 0x26282C, s); }'''
    a = Scene(MAP, SKINS + SKIN).shoot(168, 72, (0, -26), rays=96)
    print('covered', round(float(a[..., 3].mean()), 3), 'brightest', a[..., :3].max((0, 1)).round(2), 'mean', a[..., :3].mean((0, 1)).round(2))
    if len(sys.argv) > 1:
        Image.fromarray((a[..., :3] * 255).astype(np.uint8)).resize((1008, 432), Image.NEAREST).save(sys.argv[1])
