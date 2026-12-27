# SPDX-License-Identifier: MIT
"""How a thing is photographed as it lies in the drawer, and the pencils its print is drawn with.

A thing is a model for `tools/art/clay.py` in points of the screen: x to the right, y up from the floor, z towards the hand, its
middle at the origin. It is seen from above, a little from the hand's side (`UP`), under the lamp at the upper left that all
things in the drawer share. `shoot` gives its picture and the shade it throws on the floor.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools/art'), str(ROOT / 'tools')]
import clay

FONTS = ROOT.parents[1] / 'fonts'
UP = .93                        # sine of the angle from which the eye looks down
KEY = (-.52, .80, -.30)         # where the lamp is
ROOM = '''vec3 around(vec3 d) {                                       // a room by day: a pale ceiling, a window at the upper left, a table around
    vec3 c = mix(vec3(.16, .13, .11), vec3(.60, .58, .55), smoothstep(-.3, .6, d.y));
    vec2 q = d.xz / max(.2, d.y); float w = smoothstep(-1.5, -1.3, q.x) * smoothstep(-.35, -.5, q.x) * smoothstep(-1.1, -.95, q.y) * smoothstep(.25, .1, q.y);
    float bar = smoothstep(.02, .05, abs(q.x + .92)) * smoothstep(.02, .05, abs(q.y + .42));
    return c + step(0., d.y) * w * bar * vec3(2.2, 2.2, 2.1);
}
'''
TOOLS = '''
const float TURN = float(ANGLE);
vec3 own(vec3 p) { p.xz = rot(TURN) * p.xz; return p; }
vec3 back(vec3 n) { n.xz = n.xz * rot(TURN); return n; }
vec3 by(vec3 p, float x, float y, float z) { return p - vec3(x, y, z); }
vec3 turned(vec3 p, float a) { p.xz = rot(a) * p.xz; return p; }
vec3 tipped(vec3 p, float a) { p.yz = rot(a) * p.yz; return p; }
vec3 rolled(vec3 p, float a) { p.xy = rot(a) * p.xy; return p; }
float ring(vec3 p, float R, float r) { return length(vec2(length(p.xz) - R, p.y)) - r; }        // lies flat
float wheel(vec3 p, float R, float r) { return length(vec2(length(p.xy) - R, p.z)) - r; }       // stands, its axis along z
float loop_(vec3 p, float R, float r) { return length(vec2(length(p.yz) - R, p.x)) - r; }       // stands, its axis along x
float lying(vec3 p, float R, float h, float r) { return cyl(p.yxz, R, h, r); }                  // a roll along x
float along(vec3 p, float R, float h, float r) { return cyl(p.xzy, R, h, r); }                  // a roll along z
float every(float x, float step_, float n) { return x - step_ * clamp(floor(x / step_ + .5), -n, n); }
// its print: a picture of `size` points with its middle at `c`, x to the right, y down
vec4 pic(sampler2D t, vec2 q, vec2 c, vec2 size) { vec2 v = (q - c) / size + .5; if (any(lessThan(v, vec2(0))) || any(greaterThan(v, vec2(1)))) return vec4(0); vec4 k = texture(t, v); return vec4(pow(k.rgb, vec3(2.2)), k.a); }
void ink(vec4 k, inout Skin s) { s.rgb = mix(s.rgb, k.rgb * (.94 + .06 * s.rgb / max(max(s.rgb.r, s.rgb.g), max(s.rgb.b, .02))), k.a); }
'''
FINISH = '''
void leaves(vec3 q, inout Skin s) { paper(q, 0xEFE6D2, s); s.rgb *= .80 + .20 * smoothstep(.2, .6, abs(fract(q.y * .9 + hash(vec3(floor(q.x * .1), 1, 2)) * .1) - .5) * 2.); }
void cloth(vec3 q, int c, inout Skin s) { s.rgb = C(c) * (.90 + .14 * noise(q * vec3(2.2, 1, .5)) + .14 * noise(q * vec3(.5, 1, 2.2))) * (1. + (fbm(q * .07) - .5) * .12); s.shine = .22; s.rough = .8; }
'''
WRAP = '''
void map(vec3 p, int m) { U(1, 1, p.y) if ((m & 2) != 0) thing(own(p)); }
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = vec3(.62, .57, .46); s.shine = 0.; return; }
    vec3 q = own(p), k = own(n); s.shine = .3; s.rough = .5; cover(id, q, k, s); n = back(k);
}
'''


class Thing:
    """`shape`: GLSL `void thing(vec3 p)` out of `P(id, distance)`, `cover`: `void cover(int id, vec3 q, inout vec3 n, inout Skin s)`.
    `size`: across and down in points before it is turned (degrees, clockwise). `prints`: name → picture or a function of the
    language; a thing whose print has words has two pictures."""
    def __init__(self, size, turn, shape, cover, prints=None, words=False, high=20):
        self.size, self.turn, self.shape, self.cover, self.prints, self.words, self.high = size, turn, shape, cover, prints or {}, words, high

    def shoot(self, korean=True, rays=256):
        """(picture (h, w, 4), shade (h, w), middle of the thing in both)"""
        pics = {n: (f(korean) if callable(f) else f) for n, f in self.prints.items()}
        head = '#define P(id, d) { float d_ = d; if (d_ < best) { best = d_; near_ = id; } }\n' + TOOLS.replace('ANGLE', repr(float(-np.radians(self.turn))))
        s = clay.Scene(head + self.shape + WRAP.split('void skin')[0], clay.SKINS + FINISH + self.cover + 'void skin' + WRAP.split('void skin')[1], pics, room=ROOM)
        a = np.radians(self.turn)
        c, k = abs(np.cos(a)), abs(np.sin(a))
        w, h = self.size
        W = int(np.ceil(w * c + h * k)) + 28
        H = int(np.ceil((h * c + w * k) * UP + self.high * .37)) + 28
        mid = (W // 2, int(round((h * c + w * k) * UP / 2 + self.high * .37)) + 12)
        o = dict(at=(-mid[0], -mid[1]), up=UP, key=KEY, soft=.10, rays=rays, sun=1.02, warm=(1.0, .95, .87))
        im = s.shoot(W, H, show=2, cast=3, **o)
        lit, dim = (s.shoot(W, H, show=1, cast=v, **o)[..., :3].mean(2) ** 2.2 for v in (1, 3))
        shade = np.clip(1 - dim / np.maximum(lit, 1e-3), 0, 1)
        return im, shade, mid


class Print:
    """A picture of the print, `K` times as fine as the screen."""
    K = 8

    def __init__(self, w, h, ground=(0, 0, 0, 0)):
        self.w, self.h = w, h
        self.im = Image.new('RGBA', (round(w * self.K), round(h * self.K)), ground if isinstance(ground, tuple) else rgb(ground))
        self.d = ImageDraw.Draw(self.im)

    def _v(self, v):
        return [tuple(c * self.K for c in p) for p in v]

    def box(self, x, y, w, h, c, r=0., line=None, wide=1.):
        k = self.K
        self.d.rounded_rectangle((x * k, y * k, (x + w) * k - 1, (y + h) * k - 1), r * k, rgb(c) if c is not None else None, rgb(line) if line is not None else None, max(1, round(wide * k)))

    def disc(self, x, y, r, c, ry=None, line=None, wide=1.):
        k, ry = self.K, ry or r
        self.d.ellipse(((x - r) * k, (y - ry) * k, (x + r) * k, (y + ry) * k), rgb(c) if c is not None else None, rgb(line) if line is not None else None, max(1, round(wide * k)))

    def poly(self, pts, c):
        self.d.polygon(self._v(pts), rgb(c))

    def line(self, pts, c, wide=1.):
        v = self._v(pts)
        w = max(1, round(wide * self.K))
        self.d.line(v, rgb(c), w, joint='curve')
        for x, y in (v[0], v[-1]):
            self.d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), rgb(c))

    def width(self, s, f, size=1.):
        name, px = FACE[f]
        return ImageFont.truetype(str(FONTS / name), round(px * self.K * size)).getlength(s) / self.K

    def text(self, x, y, s, c, f='body', size=1., at='lt', turn=0.):
        """`f`: small 10, body 12, bold 12, title 15, pen; `size`: its multiple"""
        name, px = FACE[f]
        font = ImageFont.truetype(str(FONTS / name), round(px * self.K * size))
        if turn:
            w = max(font.getbbox(s)[2:]) * 2 + 40
            im = Image.new('RGBA', (w, w), rgb(c)[:3] + (0,))
            ImageDraw.Draw(im).text((w / 2, w / 2), s, font=font, fill=rgb(c), anchor=at)
            im = im.rotate(-turn, Image.BICUBIC)
            self.im.alpha_composite(im, (max(0, round(x * self.K - w / 2)), max(0, round(y * self.K - w / 2))), (max(0, -round(x * self.K - w / 2)), max(0, -round(y * self.K - w / 2))))
        else:
            self.d.text((x * self.K, y * self.K), s, font=font, fill=rgb(c), anchor=at)

    def word(self, x, y, s, c, size=1.):
        """A Korean word around (x, y): the bold letters are too full of strokes to be read as small as this, so it is the
        larger ones, printed twice, half a point apart"""
        for d in (-.27, .27):
            self.text(x + d, y, s, c, 'title', size, at='mm')

    def paste(self, im, x, y):
        self.im.alpha_composite(im.im if isinstance(im, Print) else im, (round(x * self.K), round(y * self.K)))

    def turned(self, deg):
        self.im = self.im.rotate(-deg, Image.BICUBIC)
        return self

    def done(self):
        """Clear parts take the colour of what is painted beside them, or a grey rim would show."""
        import pack
        a = np.asarray(self.im).astype(np.float32) / 255
        small = pack.bleed(a) if a[..., 3].min() < 1 else a
        return Image.fromarray((np.clip(small, 0, 1) * 255 + .5).astype(np.uint8), 'RGBA')


FACE = dict(small=('Galmuri9.ttf', 10), body=('Galmuri11.ttf', 12), bold=('Galmuri11-Bold.ttf', 12), title=('Galmuri14.ttf', 15), pen=('NanumPen.ttf', 18))


def rgb(c):
    if isinstance(c, tuple):
        return c if len(c) == 4 else (*c, 255)
    return (c >> 16 & 255, c >> 8 & 255, c & 255, 255)


def label(s, w=None, f='bold', c=0x33291F):
    """The name label with a red border that the stationer sells by the sheet"""
    w = w or round(Print(1, 1).width(s, f)) + 12
    p = Print(w, 20)
    p.box(0, 0, w, 20, 0xF7F1E2, 2)
    p.box(1.5, 1.5, w - 3, 17, None, 1.2, 0xC23A30, .9)
    p.text(w / 2, 10.4, s, c, f, at='mm')
    return p
