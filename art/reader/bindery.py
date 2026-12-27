# SPDX-License-Identifier: GPL-3.0-only
"""Books and the crate they stand in, photographed with clay.py from straight above under the lamp of the desk. Backs and boards
are grey: the console gives each book its cloth."""
import sys
from pathlib import Path
import cv2
import numpy as np
ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools' / 'art')]
import clay

LAMP = dict(up=1.0, key=(-.50, .62, -.60), warm=(1.0, .95, .86), soft=.20, sun=1.0)
ROOM = '''vec3 around(vec3 d) {
    float a = max(dot(d, normalize(vec3(-.5, .62, -.6))), 0.), low = smoothstep(-.9, .9, dot(d, vec3(-.45, .5, -.65)));
    return mix(vec3(.20, .22, .23), vec3(.52, .53, .52), low) + vec3(1.6, 1.55, 1.4) * smoothstep(.88, .97, a);
}
'''
CLOTH = '''
void cloth(vec3 p, vec2 q, inout Skin s) {      // q: the plane of the weave
    float a = sin(q.x * 3.1416) * sin(q.y * 3.1416), slub = noise(vec3(q.x * .12, 3., q.y * 1.7)) + noise(vec3(q.x * 1.7, 5., q.y * .12));
    s.rgb = vec3(.62) * (1. + a * .10 + (slub - 1.) * .20 + (fbm(vec3(q * .06, 2.)) - .5) * .16); s.shine = .22; s.rough = .7;
}
'''

# ---- backs, seen from above: x across, z along the book, y towards the eye
BACK_MAP = '''
uniform float W, H, K;       // half its width and length; K 0 bound in cloth, 1 paperback, 2 a thin comic
void map(vec3 p, int m) {
    U(2, 1, p.y)
    if (K < .5) {
        float round = 5.2 * p.x * p.x / (W * W);          // a rounded back, boards on both sides of it
        float d = box(p - vec3(0, 14. - round, 0), vec3(W - .6, 13., H - .6), 1.8) * .7;
        // cords under the cloth, two at each end: the title stands between them
        float z = min(abs(abs(p.z) - H * .88), abs(abs(p.z) - H * .76));
        U(1, 2, smin(d, length(vec2(z, p.y - 26.2 + round)) - 1.1 + smoothstep(W - 3., W, abs(p.x)) * 3., 2.) * .8)
        U(1, 3, box(p - vec3(0, 11., 0), vec3(W - 2., 11., H - 2.2), .5))
    } else {
        float r = K > 1.5 ? .7 : 1.4;
        U(1, 2, box(p - vec3(0, 12, 0), vec3(W - .5, 12., H - .5), r) * .9)
    }
}
'''
BACK_SKIN = CLOTH + '''
uniform float I;
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { s.rgb = vec3(.02); return; }
    if (id == 3) { s.rgb = C(0xD9CDB2); return; }
    float worn = smoothstep(H - 7., H, abs(p.z)) * (.4 + .9 * noise(p * .5 + I));
    if (K < .5) { cloth(p, p.xz, s); s.rgb = mix(s.rgb, vec3(.86), worn * .35); return; }
    s.rgb = vec3(.66) * (1. + (fbm(p * .07 + I) - .5) * .10); s.shine = .9; s.rough = .34;
    if (K < 1.5) {      // where it was opened wide: pale folds along the back
        float f = 0.; for (int i = 0; i < 3; i++) { float x = (hash(vec3(I, i, 7)) - .5) * 1.5 * W; f += smoothstep(.55, .1, abs(p.x - x + (noise(vec3(p.z * .05, i, I)) - .5) * 3.)) * smoothstep(.35, .6, noise(vec3(p.z * .06, I, i))); }
        s.rgb = mix(s.rgb, vec3(.93), clamp(f, 0., 1.) * .5 + worn * .5);
    } else { s.rgb = mix(s.rgb, vec3(.9), worn * .4); if (abs(abs(p.z) - H * .5) < 2.6 && abs(p.x) < 1.) { s.rgb = C(0xC9CCD0); s.metal = .8; s.shine = 1.; } }
}
'''


def back(s, w, h, k, i):
    a = s.shoot(w, h, at=(-w / 2, -h / 2), W=w / 2, H=h / 2, K=float(k), I=float(i), show=1, cast=1, rays=256, seed=i + 1, **LAMP)
    g = a[..., :3] @ (.3, .59, .11)
    return np.dstack([g, g, g, a[..., 3]])


# ---- the crate: two boards, the dark between them
BOX_MAP = '''
void map(vec3 p, int m) {
    U(1, 1, p.y + 30.)
    U(1, 2, box(p - vec3(0, 0, -91.5), vec3(400, 32., 7.5), 1.6))
    U(1, 3, box(p - vec3(0, 0, 88.5), vec3(400, 32., 10.5), 1.6))
}
'''
BOX_SKIN = '''
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (id == 1) { wood(p.xyz * vec3(1, 1, 1), 5., 0x8A6440, 0x5E3F26, .1, n, s); return; }
    wood(p, float(id), 0xC99B66, 0x9A6A3E, .35, n, s);
    float r = rim(p, n, 1, 1.4); s.rgb = mix(s.rgb, C(0xE2C194), r * .5);
}
'''


def crate():
    a = clay.Scene(BOX_MAP, clay.SKINS + BOX_SKIN, step=.7, room=ROOM).shoot(304, 200, at=(-152, -100), rays=256, **LAMP)[..., :3]
    # the wood goes on: the last 48 points melt into the first ones
    k = np.linspace(0, 1, 48)[None, :, None]
    a[:, 256:304] = 0 * a[:, 256:304] + a[:, 256:304]
    out = a[:, :256].copy()
    out[:, :48] = a[:, :48] * k + a[:, 256:304] * (1 - k)
    return out


# ---- a closed book on the desk: boards and pages apart
BOOK_MAP = '''
uniform float W, H;          // half of the front board
void map(vec3 p, int m) {
    U(4, 1, p.y)
    // a low sun would make no difference: the camera leans a little instead, so that the pages are seen below
    vec3 q = p;
    float groove = 1.1 * smoothstep(2.6, .4, abs(q.x + W - 13.));
    U(1, 2, box(q - vec3(0, 19.4 - groove, 0), vec3(W, 1.5, H), .9) * .8)
    U(1, 3, box(q - vec3(0, 1.5, 0), vec3(W, 1.5, H), .9))
    U(1, 4, max(cyl((q - vec3(-W + 4., 10.4, 0)).xzy, 10.6, H, .8), q.x + W - 6.) * .9)
    U(2, 5, box(q - vec3(1.4, 10.4, 0), vec3(W - 3.6, 8., H - 1.6), .6))
}
'''
BOOK_SKIN = CLOTH + '''
uniform float M;            // 1: only the pages shine
void skin(int id, vec3 p, inout vec3 n, inout Skin s) {
    if (M > .5) { s.rgb = vec3(id == 5 ? 1. : 0.); s.shine = 0.; s.glow = 1.; return; }
    if (id == 1) { s.rgb = vec3(.02); return; }
    if (id == 5) { paper(p, 0xEFE4CA, s); s.rgb *= .80 + .22 * smoothstep(.2, .8, abs(fract(p.y * .62 + noise(p * .3) * .2) - .5) * 2.); return; }
    cloth(p, id == 4 ? vec2(p.y, p.z) : p.xz, s);
    float r = rim(p, n, 1, 1.2); s.rgb = mix(s.rgb, vec3(.86), r * .30 * smoothstep(.4, .7, noise(p * .12)));
}
'''
COVER = (144, 198)
UP = .93


def book():
    """The boards in grey, the pages, and how light the front is beside its middle: for a printed cover"""
    s = clay.Scene(BOOK_MAP, clay.SKINS + BOOK_SKIN, step=.6, room=ROOM)
    lamp = LAMP | dict(up=UP)
    w, h = COVER
    W, H = w + 8, h + 14
    at = (-W / 2, -h * UP / 2 - 21 * np.sqrt(1 - UP * UP) - 3)
    look = dict(W=w / 2, H=h / 2, rays=320, seed=3)
    both = s.shoot(W, H, at=at, show=3, cast=3, **look, **lamp)
    mask = np.clip(s.shoot(W, H, at=at, show=3, cast=3, M=1.0, **look, **lamp)[..., 0], 0, 1)
    pages = both.copy()
    pages[..., 3] = mask
    g = both[..., :3] @ (.3, .59, .11)
    boards = np.dstack([g, g, g, both[..., 3] * (1 - mask)])
    # light comes from the desk into the gap between the boards
    pages[..., :3] = np.clip(pages[..., :3] * 1.5, 0, 1)
    return boards, pages


def gilt():
    """What is stamped on a front board without a picture: two lines with corners, a small sign below. For gold on any cloth"""
    w, h = COVER[0], round(COVER[1] * UP)
    k = 8
    im = np.zeros((h * k, w * k), np.float32)
    line = lambda x0, y0, x1, y1, d: cv2.rectangle(im, (round(x0 * k), round(y0 * k)), (round(x1 * k), round(y1 * k)), 1, round(d * k))
    line(20, 8, w - 8, h - 8, 1.6)
    line(24, 12, w - 12, h - 12, .8)
    for x in (24, w - 12):
        for y in (12, h - 12):
            cv2.circle(im, (x * k, y * k), round(5.5 * k), 0, -1)
            cv2.circle(im, (x * k, y * k), round(5.5 * k), 1, round(.9 * k))
            cv2.circle(im, (x * k, y * k), round(1.5 * k), 1, -1)
    x, y = (w + 12) / 2, h * .72
    cv2.fillPoly(im, [np.int32([(x * k, (y - 5) * k), ((x + 4) * k, y * k), (x * k, (y + 5) * k), ((x - 4) * k, y * k)])], 1)
    for e in (-1, 1):
        cv2.line(im, (round((x + e * 8) * k), round(y * k)), (round((x + e * 22) * k), round(y * k)), 1, round(1.1 * k))
    a = cv2.resize(im, (w, h), interpolation=cv2.INTER_AREA)
    r = np.random.default_rng(2)
    worn = cv2.GaussianBlur(r.random((h, w)).astype(np.float32), (0, 0), 1.2)
    a *= np.clip(1.25 - 3.2 * np.clip(worn - .52, 0, 1), .3, 1)
    y, x = np.mgrid[:h, :w]
    g = .92 + .10 * np.cos((x + y) / 60) + (r.random((h, w)) - .5) * .06
    return np.dstack([g, g, g, a]).clip(0, 1)


def edges():
    """The cut edge of the pages beside an open one: 8 wide, goes on downwards"""
    r = np.random.default_rng(4)
    lines = np.array([.93, .74, .90, .70, .92, .76, .88, .72])[None, :] + (r.random((64, 8)) - .5) * .05
    lines += .02 * np.sin(np.arange(64) / 64 * 2 * np.pi)[:, None]
    return np.clip(lines[..., None] * np.array([.98, .92, .79]), 0, 1)


def ribbon():
    """Satin, 7 wide, its end cut into a swallow's tail"""
    h = 40
    y, x = np.mgrid[:h * 8, :7 * 8] / 8 + 1 / 16
    light = .80 + .30 * np.exp(-((x - 2.4) / 1.1) ** 2) - .22 * np.clip((x - 4.6) / 2, 0, 1)
    light += .03 * np.sin(y * np.pi * 2 / 2)
    a = ((x > .6) & (x < 6.4) & (y < h - 1 - 3.0 * (1 - np.abs(x - 3.5) / 2.9))).astype(float)
    im = np.dstack([light * .76, light * .20, light * .17, a])
    im[..., :3] *= a[..., None]
    out = cv2.resize(im, (7, h), interpolation=cv2.INTER_AREA)
    out[..., :3] /= np.maximum(out[..., 3:], 1e-3)
    return np.clip(out, 0, 1)


def ear():
    """The folded corner of a page, 26 x 26: the sheet below it, the back of the corner, its shade. Grey, for any paper"""
    n = 26
    y, x = np.mgrid[:n * 8, :n * 8] / 8 + 1 / 16
    d = (x + y - n) / np.sqrt(2)           # from the fold, towards the corner of the page
    inside = d < 0
    flap = inside & (x > 3) & (y > 3) & True
    # the corner lies back over the page: a triangle on the inner side of the fold
    g = np.where(d >= 0, .80 + .12 * np.clip(d / 8, 0, 1), .97 - .16 * np.exp(-((d + .8) / 1.4) ** 2))
    a = np.where(d >= 0, 1.0, (flap & (x > 0) & (y > 0)).astype(float))
    # its own shade on the page
    out = np.zeros((n, n, 4), np.float32)
    im = np.dstack([g * a, g * a, g * a, a])
    im = cv2.resize(im, (n, n), interpolation=cv2.INTER_AREA)
    shade = cv2.GaussianBlur(np.pad(im[..., 3], 4), (0, 0), 1.6)[3:-5, 3:-5] * .35
    a = im[..., 3]
    out[..., 3] = a + shade * (1 - a)
    out[..., :3] = im[..., :3] / np.maximum(out[..., 3:], 1e-3)
    return np.clip(out, 0, 1)
