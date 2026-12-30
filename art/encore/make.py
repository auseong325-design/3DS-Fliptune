# SPDX-License-Identifier: MIT
"""Build the closed shop from the E study. One art group, loaded only in Credits Room.

counter.npz contains the original meshes, native material tiles and the three
Fliptune prints. Coordinates are y-up, in centimetres. The box is stored closed
with the brass hasp, barrel and key on their own axles.
"""
from pathlib import Path
from io import BytesIO
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / 'tools'))
import pack

source = np.load(here / 'counter.npz', allow_pickle=False)
BACK, FRONT, HALF_WIDTH = -13., 12., 24.
# Position on the counter, scale, yaw, elevation and size of the contact shadow
places = {
    'face': (.82, .26, .982, 27, 0, 4.91, 3.62),
    'globe': (-9.84, -6.16, .78, 22, 0, 3.1, 3.05),
    'camera': (-13.45, -.83, .595, 19, 0, 6.1, 1.73),
    'cassette': (-10.36, 3.8, .76, -10, 0, 4.92, 3.13),
    'capsule': (8.16, -5.96, .569, -15, 0, 3.76, 3.15),
    'floppy': (12.52, .48, .705, 15, 0, 4.48, 4.65),
    'keys': (11.77, 3.27, .76, -14, .29, 4.22, 1.69),
}


def smooth(lo, hi, value):
    t = np.clip((value-lo) / (hi-lo), 0, 1)
    return t*t*(3-2*t)


# Cast the stationary objects from the study's key light onto the counter
# at pack time. The lid, the crank and glass never leave a frozen silhouette.
contact = Image.new('L', (1024, 512))
casting = ImageDraw.Draw(contact)


def cast(p, i):
    lamp = np.array([-.75, 25., 5.])
    q = lamp + (p-lamp) * (25. / (25.-p[:, 1:2]))
    xy = np.rint((q[:, (0, 2)] + [HALF_WIDTH, -BACK]) * [1023/(2*HALF_WIDTH), 511/(FRONT-BACK)]).astype(int)
    for tri in xy[i]:
        casting.polygon(tri.ravel().tolist(), fill=255)


class Counter(pack.Group):
    def _write(self, names):
        # Keep the exact ETC1 skin of the opening model.
        raw = source['face.SKIN'].tobytes()
        assert len(raw) == 512 * 512 // 2
        i = self._add(12, pack.SMOOTH, 512, 512, raw, 'etc1 512x512', 'SKIN')
        names.append(f'pub const SKIN: Tex = {self._tex(i)};')
        super()._write(names)
        assert (self.root / 'assets' / 'encore.ftg').stat().st_size <= pack.LIMIT


def art(name):
    return Image.open(BytesIO(source['label.' + name])).convert('RGBA')


def texture(key):
    kind, w, h = source[key + '.shape']
    assert kind == 3
    # Decode the chip tile order, keeping the first mip for the small toys.
    order = pack.tiles(np.arange(h*w).reshape(h, w))
    v = np.empty(h*w, np.uint16)
    v[order] = source[key].view('<u2')[:h*w]
    rgb = np.stack([v >> 11, v >> 5 & 63, v & 31], 1) / [31, 63, 31]
    return rgb.reshape(h//2, 2, w//2, 2, 3).mean((1, 3))


def fit_inlays(name, p, i):
    """Join overlapping strips in counter.npz before lighting or projection.

    The small fittings are stored in units of 1/1536 cm. Keep the printed
    faces and their UVs, and change only the seams in the original parts.
    """
    if name == 'HINGE':
        # Two gilded outlines, each made of 32 short strokes. Mitre their
        # ends. Both corners of every join now use identical coordinates.
        edges = i[196:324].reshape(2, 32, 6)
        start, end = edges[:, :, [0, 5]], edges[:, :, [1, 2]]
        following = np.roll(start, -1, axis=1)
        assert np.max(abs(p[end]-p[following])) < .007
        p[end] = p[following] = (p[end]+p[following])*.5
        # The thicker beam of the engraved notes covers a second beam.
        # Terminate both stems at its lower edge.
        a, b = p[i[330, :2]]
        stems = np.unique(i[[324, 325, 328, 329]])
        tips = stems[p[stems, 2] < 0]
        assert len(tips) == 4 and b[0] > a[0]
        p[tips, 2] = a[2]+(b[2]-a[2])*(p[tips, 0]-a[0])/(b[0]-a[0])
        i = np.delete(i, [326, 327], axis=0)
    elif name == 'CATCH':
        # Seat both legs of the hasp between the upper and lower plates.
        legs = np.unique(i[64:104])
        low, high = p[legs, 1].min(), p[legs, 1].max()
        bottom, top = p[i[104:106], 1].max(), p[i[44:46], 1].min()
        assert low < bottom < top < high
        p[legs, 1] = bottom + (p[legs, 1]-low)*(top-bottom)/(high-low)
    elif name == 'CAPSULE_0':
        # The coin return's 16-sided rim was pushed into a matching
        # opening. Stop the lining at the lip and remove the folded faces.
        rim = i[658:722]
        z = np.unique(p[rim, 2])
        assert len(z) == 3
        vertices = np.unique(rim)
        p[vertices, 2] = np.maximum(p[vertices, 2], z[1])
        a, b, c = p[rim].transpose(1, 0, 2)
        keep = np.linalg.norm(np.cross(b-a, c-a), axis=1) > 1e-10
        assert keep.sum() == 32
        i = np.concatenate([i[:658], rim[keep], i[722:]])
        # The rear and underside of the cabinet overlap the chute. Both
        # point away from the player at every allowed camera angle.
        a, b, c = p[i].transpose(1, 0, 2)
        normals = np.cross(b-a, c-a)
        rear = (normals[:, :2] == 0).all(1) & (normals[:, 2] < 0)
        underside = (normals[:, (0, 2)] == 0).all(1) & (normals[:, 1] < 0)
        i = i[~(rear | underside)]
    elif name == 'FLOPPY_0':
        # Close the metal shutter at the ends of the two flat sides.
        seam = np.unique(i[472:476])
        seam = seam[p[seam, 2] == p[seam, 2].max()]
        assert len(seam) == 2
        p[seam, 2] = p[i[464:468], 2].min()
    return i


def object_parts(obj):
    x, z, scale, yaw, lift, _, _ = places[obj]
    c, s = np.cos(np.radians(yaw)), np.sin(np.radians(yaw))
    rotation = np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])
    for key in source.files:
        if not key.startswith(obj + '.') or not key.endswith('.v'):
            continue
        mat, tx, *pivot = key.split('.')[1].split(':')
        v, i = source[key], source[key[:-1] + 'i']
        p = v[:, :6].copy().view('<i2') / 1536.
        n = v[:, 6:9].view('i1') / 127.
        uv = v[:, 9:13].copy().view('<u2') / 65535.
        rgb = v[:, 13:16] / 255.
        shine = .18
        if obj == 'face':
            name = {('1', '0'): 'CASE', ('1', '1'): 'LID', ('2', '1'): 'SCORE',
                    ('3', '0'): 'BRASS', ('3', '1'): 'HINGE', ('3', '2'): 'DRUM',
                    ('3', '3'): 'KEY', ('3', '4'): 'CATCH', ('4', '0'): 'STEEL'}[mat, (pivot or ['0'])[0]]
            i = fit_inlays(name, p, i)
            shine = {'1': .16, '2': .01, '3': .96, '4': .64}[mat]
            if name == 'CASE':
                cast(p @ rotation * scale + [x, .008, z], i)
            # Restore the warm highlights compressed by the PICA light
            # accumulator. Avoid boosting the black ink on the insert.
            if mat != '2':
                rgb = np.minimum(1., rgb * [1.16, 1.13, 1.09])
        else:
            name = obj.upper() + '_' + ('BACK' if tx == 'BACK_ATLAS' else mat)
            i = fit_inlays(name, p, i)
            p = p @ rotation * scale + [x, lift - float(source[obj]) * scale + .008, z]
            n = n @ rotation
            if mat in ('8', '9'):
                # Transparent parts of the snow globe and the capsule machine.
                rgb[:] = [.70, .87, 1.]
                shine = .12 + .48 * (1 - np.abs(n @ [0, .56, .83]).clip(0, 1)) ** 2
            elif mat == '7':
                rgb[:] = [.15, .09, .06]
            elif mat == '5':
                rgb[:] = [1., .79, .49]
            else:
                cast(p, i)
                xx, yy, zz = p.T
                # The area on the counter in front of the pendants gets
                # less light as it recedes from the centre of the shop.
                edge = 1 - .31*smooth(11., 17.6, np.hypot(xx, .65*zz))
                front = 1 - .25*smooth(-5., 4., zz)
                foot = .64 + .36*smooth(.0, .85, yy)
                rgb *= np.minimum(1., edge * front * foot * (1.10 if obj == 'camera' else 1.0))[:, None]
        a = np.column_stack([p, n, uv, rgb, np.broadcast_to(shine, len(p))])
        group.mesh(name, a, [] if mat in ('8', '9') else i, i if mat in ('8', '9') else [])
    if obj != 'face':
        group.texture(obj.upper(), texture(obj + '.ATLAS'), 'etc1')
        if obj == 'camera':
            group.texture('BACK', texture(obj + '.BACK_ATLAS'), 'etc1')


def frames(faces):
    # Keep each inlay, mitred frame and two feet in one coordinate system.
    # A less oblique angle preserves the pixel marks at 400x240 resolution.
    for side, yaw, tilt in [(-1, 25, -10), (1, -22, -8)]:
        def joint(deg, lean):
            a, b = np.radians([deg, lean])
            c, s, u, v = np.cos(a), np.sin(a), np.cos(b), np.sin(b)
            return np.array([[c, 0, -s], [s*v, u, c*v], [s*u, -v, c*u]])
        origin = np.array([14.02*side, 3.97, -10.38])
        inv = joint(yaw, tilt).T
        x, y, z = ((faces[:, :, :3].mean(1)-origin) @ inv).T
        frame = (abs(x)<3.35) & (abs(y)<3.38) & (z>-.69) & (z<.52)
        r = inv @ joint(-side*15, -12)
        faces[frame, :, :3] = (faces[frame, :, :3]-origin) @ r + origin
        faces[frame, :, 3:6] = faces[frame, :, 3:6] @ r


def join_counter(faces):
    # In the original set the window sill extends 3.05 cm into the
    # countertop at exactly y=0. Give the two surfaces one shared edge.
    flat = (faces[:, :, 1] == 0).all(1)
    sill = flat & (faces[:, 0, 4] > .99)
    assert sill.sum() == 1 and flat.sum() == 3
    faces[sill, :, 2] = np.minimum(faces[sill, :, 2], BACK)
    faces[sill, :, 0] = np.clip(faces[sill, :, 0], -HALF_WIDTH, HALF_WIDTH)
    edge = faces[sill].reshape(4, 11)
    assert sorted(edge[edge[:, 2] == BACK, 0]) == [-HALF_WIDTH, HALF_WIDTH]
    assert np.min(edge[:, 2]) < BACK
    # The underside of either shelf, the far backs of the window frames
    # and the caps outside the view can never be seen from this room.
    n = faces[:, 0, 3:6]
    outer = (n[:, 2] == -1) & (faces[:, 0, 2] < -15.)
    outer |= (abs(n[:, 1]) == 1) & ((faces[:, 0, 1] < 0) | (faces[:, 0, 1] >= 18.5))
    return faces[~(flat & ~sill) & ~outer]


def mount(verts):
    """Set the lettering, woodwork and brass into the wall at their front-view angle."""
    c, s = np.cos(-.215), np.sin(-.215)
    turn = np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
    verts[:, :3] = (verts[:, :3]-[0, 9.33, -11.52]) @ turn + [0, 9.33, -11.14]
    verts[:, 3:6] = verts[:, 3:6] @ turn
    return verts


def shop():
    names = {'-3': 'SHELVES', '-4': 'TRIM', '-8': 'SLEEVES', '-10': 'SHADE', '-11': 'BULB',
             '-9': 'TOWN'}
    for key in source.files:
        if not key.startswith('set.') or not key.endswith('.v'):
            continue
        _, mat, tex, _ = key.split('.')
        a = source[key].astype(np.float64)
        name = names[mat] if tex == 'one' else tex.upper() + '_PANEL'
        # Discard invisible faces and the ends of the street beyond both eyes at maximum yaw.
        faces = a.reshape(-1, 4, 11)
        if name == 'SHELVES':
            faces = join_counter(faces)
            assert not np.any((faces[:, :, 1] == 0).all(1) & (faces[:, :, 2].max(1) > BACK))
        if name in ('SHELVES', 'TRIM', 'PURPLE_PANEL', 'GREEN_PANEL'):
            frames(faces)
        trim = None
        if name in ('SHELVES', 'TRIM'):
            # Bake the same placement into all three materials. The
            # surround can be drawn with the rest of the wall.
            x, y, z = faces[:, :, :3].mean(1).T
            plaque = (abs(x)<8.3) & (y>7.2) & (y<11.5) & (z>-12.2)
            b = mount(faces[plaque].reshape(-1, 11))
            assert len(b) == (72 if name == 'SHELVES' else 48)
            trim = np.column_stack([b, np.full(len(b), .08)])
            faces = faces[~plaque]
        center = faces.mean(1)
        keep = (abs(center[:, 0]) <= 34) | (tex != 'one')
        if name in ('TOWN', 'SLEEVES'):
            keep &= (center[:, 5] > .1) | ((center[:, 4] > .1) & (np.ptp(faces[:, :, 2], axis=1) > .4))
        if name == 'SLEEVES':
            keep &= (abs(center[:, 0]) < 21.9)
        a = faces[keep].reshape(-1, 11)
        if name == 'PRINT_PANEL':
            a = mount(a)
        shine = .19 if name in ('SHADE', 'TRIM') else .04
        if name in ('SHELVES', 'SLEEVES'):
            x, y, z = a[:, :3].T
            pool = np.exp(-np.square((abs(x)-13.9)/4.1) - np.square((z+8.1)/5.))
            a[:, 8:] *= (.75 + .20 * pool + .19 * np.exp(-.026*x*x))[:, None]
        if name in ('PURPLE_PANEL', 'GREEN_PANEL'):
            a[:, 8:] *= np.array([.68, .59, .52]) + .22 * smooth(1., 7., a[:, 1:2])
        vertices = np.column_stack([a, np.full(len(a), shine)])
        if trim is not None:
            vertices = np.concatenate([vertices, trim])
        i = (np.arange(len(vertices)//4)[:, None] * 4 + [0, 1, 2, 0, 2, 3]).ravel()
        group.mesh(name, vertices, i)
    # The three prints are inset in the existing bevelled frames.
    for tag, w, h, ident in [('PRINT', 256, 64, 'sign'), ('PURPLE', 64, 64, 'ds'), ('GREEN', 64, 64, 'dsi')]:
        yy, xx = np.mgrid[:h, :w]
        if ident == 'sign':
            pixels = np.full((h, w, 3), (26, 35, 37))
            pixels[(xx == 3) | (xx == w-4) | (yy == 3) | (yy == h-4)] = (166, 114, 57)
            pixels[((abs(xx-10)<2) | (abs(xx-245)<2)) & (abs(yy-32)<2)] = (211, 151, 77)
            left, top, rw, rh = 18, 6, 220, 52
        else:
            right = ident == 'dsi'
            pixels = np.full((h, w, 3), (22, 86, 71) if right else (106, 41, 72))
            if right:
                pixels[(abs(xx-32) < yy*.46) & (yy < 56)] = (247, 200, 126)
            else:
                pixels[(xx-32)**2 + (yy-31)**2 < 22**2] = (62, 19, 51)
                pixels[(abs(xx-32) > 18) & (xx % 3 == 1) & (yy < 39)] = (224, 155, 101)
            pixels[(xx == 2) | (xx == 61) | (yy == 2) | (yy == 61)] = (235, 186, 122)
            pixels[56, 7:57] = (237, 180, 114)
            left, top, rw, rh = 12, 10, 40, 40
        # Sample the original inlay in its own UV rectangle.
        print_data = np.asarray(art(ident))
        def tap(i, count, span):
            u = np.clip((i+.5)*count/span-.5, 0, count-1)
            lo = np.floor(u).astype(int)
            return lo, np.minimum(count-1, lo+1), (u-lo)[:, :, None]
        u, u2, fx = tap(xx-left, print_data.shape[1], rw)
        v, v2, fy = tap(yy-top, print_data.shape[0], rh)
        ink = ((1-fx)*print_data[v, u] + fx*print_data[v, u2])*(1-fy)
        ink += ((1-fx)*print_data[v2, u] + fx*print_data[v2, u2])*fy
        mask = (xx >= left) & (xx < left+rw) & (yy >= top) & (yy < top+rh)
        coverage = mask[:, :, None] * ink[:, :, 3:] / 255
        panel = (1-coverage)*pixels + coverage*ink[:, :, :3]
        if ident != 'sign':
            panel = panel*.79 + np.array([25., 15., 16.])
        group.texture(tag, panel.clip(0, 255)/255, 'rgb565')
    group.texture('WHITE', np.ones((8, 8, 3)), 'rgb565')
    y, x = np.mgrid[:64, :256]
    sky = np.stack([np.interp(y, [0, 25, 48, 63], colors) for colors in
                    [[13, 37, 116, 44], [19, 57, 89, 36], [39, 82, 80, 52]]], axis=2)
    sky[(np.random.default_rng(276).random(y.shape) < .01) & (y < 29)] = (221, 209, 178)
    group.texture('SKY', sky/255, 'etc1')


def wood():
    # One textured plane receives shadows from all seven objects. The mesh
    # itself stays perfectly flush with the bottom of the winding box.
    z, x = np.mgrid[BACK:FRONT:256j, -HALF_WIDTH:HALF_WIDTH:512j]
    rng = np.random.default_rng(419)
    grain = .033 * np.sin(99*z + 2*np.sin(x/2+z)) + rng.normal(0, .025, z.shape)
    line = (z + .8) % 3.1
    value = .96 + grain - .28 * (line < .105) + .13 * (line > 3.0)
    # Separate wood for the lower screen, outside the upper spotlight.
    group.texture('DESK', value[16:80, :128, None] * [124/255, 76/255, 48/255], 'etc1')
    def visibility(radius):
        mask = np.asarray(contact.filter(ImageFilter.GaussianBlur(radius))) / 255.
        return 1 - mask.reshape(256, 2, 512, 2).mean((1, 3))
    s = (.48*visibility(3.6) + .52*visibility(12.8))[:, :, None]
    spot = (1 - smooth(4.5, 15.7, np.hypot(x, 1.05*z)))[:, :, None]
    local = np.exp(-.018*((abs(x)-12.)**2 + (z+4.)**2))[:, :, None]
    light = [.215, .185, .285] + [.13, .115, .07]*local + [.21, .17, .13]*spot
    light += s * ([.21, .16, .095]*local + [.71, .78, .64]*spot + [.11, .078, .085])
    # A pool around the open box. Keep the outermost planks in shade.
    reflected = (.098 + .13*smooth(-1., 6., z))[:, :, None]
    light += [.87, 1.02, .94] * s * reflected * smooth(.015, .59, spot)
    ao = np.ones_like(x)
    for name, (cx, cz, scale, yaw, height, w, h) in places.items():
        c, s = np.cos(np.radians(yaw)), np.sin(np.radians(yaw))
        def shadow(dx, dz, size):
            u, v = x-cx-dx, z-cz-dz
            r = np.maximum(abs((u*c-v*s)/(w*scale)), abs((u*s+v*c)/(h*scale)))
            if name in ('globe', 'keys', 'capsule'):
                r = np.hypot((u*c-v*s)/(w*scale), (u*s+v*c)/(h*scale))
            return np.exp(-np.square(np.maximum(0., r-.83)/size))
        ao *= 1 - .65*shadow(.02, -.02, .32+height)
    a = ao[:, :, None]
    table = value[:, :, None] * [168, 105, 63] * light + [22, 17, 8]*spot*s
    table = table * (.89+.11*a) * a + [15, 8, 17]*(1-a)
    group.texture('WOOD', table.clip(0, 255)/255, 'etc1')
    group.mesh('COUNTER', [[x, 0, z, 0, 1, 0, u, v, 1, 1, 1, .09] for x, z, u, v in
               [(-HALF_WIDTH, BACK, 0, 0), (-HALF_WIDTH, FRONT, 0, 1),
                (HALF_WIDTH, FRONT, 1, 1), (HALF_WIDTH, BACK, 1, 0)]],
               [0, 1, 2, 0, 2, 3])
    y, x = np.mgrid[-1:1:64j, -1:1:64j]
    group.texture('REFLECTION', np.clip(
        .07 + (.4 + .36 * np.cos(x*13)) * np.exp(-30*(y+.37)**2)
        + .63 * np.exp(-40*(x+.61)**2-3*y*y), 0, 1), 'l8')


def record():
    import deck
    deck.pack(group, art('lp'))
    y, x = np.mgrid[-1:1:64j, -1:1:64j]
    group.texture('HALO', np.maximum(0, 1 - (x*x + y*y))**3, 'a4')


group = Counter('encore')
for obj in places:
    object_parts(obj)
shop()
wood()
record()
group.save()
