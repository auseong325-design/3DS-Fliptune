"""Pictures, letters and the cassette model for the probe app.  Run from anywhere:
   python probe/assets/make.py [scene ui font]
The model and its materials come from the concept renderer of the first sketches (our own work), which is not in this repository."""
import sys, os, re, glob, struct, math, io
APP = os.path.dirname(os.path.abspath(__file__)); ART = os.path.abspath(APP + '/../../../art'); OUTD = APP + '/out/'; os.chdir(ART); sys.path.insert(0, ART)
from finish import *; import finish as Q, toys as Y, pica
from pica import Tex
want = sys.argv[1:] or ['scene', 'ui', 'font']
def rgb565(im, path):
    a = np.asarray(im.convert('RGB')).astype(np.uint16); v = ((a[..., 0] >> 3) << 11) | ((a[..., 1] >> 2) << 5) | (a[..., 2] >> 3); v.astype('<u2').tofile(path)
def sprite(im, path):                             # u16 w,h, then RGB565 and 8-bit coverage
    im = im.convert('RGBA'); a = np.asarray(im).astype(np.uint16); v = ((a[..., 0] >> 3) << 11) | ((a[..., 1] >> 2) << 5) | (a[..., 2] >> 3)
    with open(path, 'wb') as f: f.write(struct.pack('<HH', *im.size)); f.write(v.astype('<u2').tobytes()); f.write(np.asarray(im)[..., 3].tobytes())
def cass():
    DETAIL[0] = 2; m, tx = Y.cassette(); tx[0].a = np.asarray(cassette_label().convert('RGBA')).astype(np.float32) / 255; return m
MINI2 = Look(**MINI)

if 'scene' in want:
    m = cass(); atlas = Image.new('RGBA', (512, 512), (255, 255, 255, 255)); atlas.paste(cassette_label().convert('RGBA'), (0, 0)); slots = {}
    parts = [(m, np.eye(4), 'casse'), (Y.pencil(5.4), T(2.12, -.15, .2) @ R('x', 62) @ R('z', -50) @ T(0, -1.3, 0), 'pencile')]
    solid, glass = [], []
    for mesh, mt, key in parts:
        P, N, U, M = pica.tri(mesh, mt); ao = pica.bake(P, N, key=key)
        for p, n, u, mat, o in zip(P, N, U, M, ao):
            if np.linalg.norm(np.cross(p[1] - p[0], p[2] - p[0])) < 1e-6: continue
            see = mat.alpha < 31 or mat.order > 0; c = np.array(mat.rgb, float) / 255; metal = mat.spec >= .65 and mat.gloss >= 12
            if mat.tex is not None: uv = np.stack([u[:, 0] / mat.tex.w, 1 - u[:, 1] / mat.tex.h * .5], 1)
            else: uv = np.repeat([[.5, .25]], 3, 0)
            for k in range(3):
                q = np.clip(c * (.30 + .70 * o[k]), 0, 1) * (.8 if metal else 1); a = mat.alpha / 31 if see else min(1, mat.gloss / 14)
                (glass if see else solid).append((*np.round(p[k], 4), *np.round(n[k] / max(1e-9, np.linalg.norm(n[k])), 3), *np.round(uv[k], 5), *[int(v * 255 + .5) for v in q], int(a * 255 + .5)))
    verts, idx = {}, []
    for v in solid + glass: idx.append(verts.setdefault(v, len(verts)))
    with open(OUTD + 'cassette.msh', 'wb') as f:
        f.write(struct.pack('<4sIII', b'MSH1', len(verts), len(solid), len(glass)))
        for v in verts: f.write(struct.pack('<8f4B', *v))
        f.write(np.array(idx, '<u2').tobytes()); f.write(b'\0' * (-f.tell() % 4))
    print('mesh', len(verts), 'vertices', len(solid) // 3, 'solid', len(glass) // 3, 'glass')
    atlas.convert('RGB').save(APP + '/gfx/atlas.png')
    b = Image.new('RGB', (512, 256), (46, 118, 98)); g = mat_green(480, 256); b.paste(g, (0, 0)); b.paste(g.crop((9, 0, 41, 256)), (480, 0)); b.save(APP + '/gfx/desk.png')
    # what a glossy part mirrors, looked up by its normal
    n = 64; y, x = np.mgrid[1:-1:n * 1j, -1:1:n * 1j]; r2 = np.clip(x * x + y * y, 0, .998); z = np.sqrt(1 - r2); N = np.stack([x, y, z], -1).reshape(-1, 3); r = 2 * N[:, 2:3] * N - np.array((0, 0, 1.)); fr = (.045 + .955 * (1 - N[:, 2]) ** 5)[:, None] * 1.5 + .05
    Image.fromarray((np.clip(pica.ROOM(r) * fr * .75, 0, 1) * 255).astype(np.uint8).reshape(n, n, 3)).save(APP + '/gfx/room.png')
    s = Scene(cy=0, fov=20.5, look=MINI2); s.put(cass(), T(-.75, -.55, 0) @ R('x', -26) @ R('y', -17) @ R('z', 5), 'casse'); s.draw(); c = Image.fromarray((np.clip(s.cover, 0, 1) * 255).astype(np.uint8)).resize((400, 240)); sh = c.filter(ImageFilter.GaussianBlur(9)).resize((128, 128)); k = Image.new('RGBA', (128, 128), (14, 26, 40, 255)); k.putalpha(sh); k.save(APP + '/gfx/shade.png')

if 'ui' in want:
    def paper(W, H, box, seed=1, fold=None):       # a card lying on the desk
        im = wood(W, H, base=(150, 106, 72)).convert('RGBA'); k = 4; x0, y0, x1, y1 = box; g = np.random.default_rng(seed)
        s = Image.new('L', (W, H)); ImageDraw.Draw(s).rectangle((x0 + 3, y0 + 5, x1 + 2, y1 + 5), fill=150); sh = Image.new('RGBA', (W, H), (30, 16, 10, 255)); sh.putalpha(s.filter(ImageFilter.GaussianBlur(4))); im = Image.alpha_composite(im, sh)
        c = Image.new('RGBA', (W * k, H * k), (0, 0, 0, 0)); ImageDraw.Draw(c).rounded_rectangle((x0 * k, y0 * k, x1 * k, y1 * k), 3 * k, fill=(249, 242, 224, 255)); c = c.resize((W, H), Image.LANCZOS); a = np.asarray(c).astype(np.float32); t = np.asarray(Image.fromarray((g.random((H // 2 + 1, W // 2 + 1)) * 255).astype(np.uint8)).resize((W, H), Image.BICUBIC)).astype(np.float32) / 255; a[..., :3] *= (1 + (t - .5) * .028)[..., None]
        return Image.alpha_composite(im, Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)))
    def tape(im, x, y, w=46, h=15, ang=-8, c=(238, 206, 128)):
        k = 4; t = Image.new('RGBA', (w * k, h * k), (*c, 205)); d = ImageDraw.Draw(t)
        for i in range(0, h * k, 2 * k): d.rectangle((0, i, k // 2 * (1 + i // k % 3), i + k), fill=(0, 0, 0, 0)); d.rectangle((w * k - k // 2 * (1 + i // k % 2), i, w * k, i + k), fill=(0, 0, 0, 0))
        t = t.rotate(ang, Image.BICUBIC, expand=True); t = t.resize((t.width // k, t.height // k), Image.LANCZOS); im.alpha_composite(t, (x - t.width // 2, y - t.height // 2)); return im
    top = tape(paper(400, 240, (16, 18, 384, 224)), 200, 18); rgb565(top, OUTD + 'top.565'); top.convert('RGB').save(OUTD + 'top.png')
    bot = paper(320, 240, (10, 8, 310, 234), 2); d = ImageDraw.Draw(bot)
    for y in range(58, 232, 22): d.line((18, y, 302, y), fill=(206, 214, 222))
    rgb565(bot, OUTD + 'bottom.565'); bot.convert('RGB').save(OUTD + 'bottom.png')
    # red pencil marks, each a little different
    def mark(pts, seed, c=(206, 52, 44), w=2.6, size=(22, 20)):
        k = 6; im = Image.new('RGBA', (size[0] * k, size[1] * k), (*c, 0)); d = ImageDraw.Draw(im); r = random.Random(seed)
        for a, b in zip(pts, pts[1:]):
            for i in range(40): t = i / 39; x = (a[0] + (b[0] - a[0]) * t + r.uniform(-.12, .12)) * k; y = (a[1] + (b[1] - a[1]) * t + r.uniform(-.12, .12)) * k; q = w * k / 2 * (.72 + .3 * math.sin(t * 3)); d.ellipse((x - q, y - q, x + q, y + q), fill=(*c, 235))
        return im.resize(size, Image.LANCZOS)
    for i in range(3): sprite(mark([(3, 9 + i), (7.5 + i * .5, 15), (19 - i, 3 + i * .7)], i), OUTD + f'ok{i}.spr')
    def marks(*m):
        im = mark(*m[0])
        for k in m[1:]: im = Image.alpha_composite(im, mark(*k))
        return im
    blue = (38, 92, 168)
    sprite(marks(([(4, 4), (16, 16)], 5), ([(16, 4), (4, 15)], 6)), OUTD + 'no.spr'); sprite(marks(([(4, 10), (17, 9.4)], 7, (120, 124, 134))), OUTD + 'skip.spr'); sprite(marks(([(3, 10), (16, 10)], 8, blue), ([(11, 5), (17, 10), (11, 15)], 9, blue)), OUTD + 'now.spr')
    # the cassette beside the words, its reels at six angles
    im = []
    for f in range(6):
        DETAIL[0] = 2; m, tx = Y.cassette(spin=10 * f); tx[0].a = np.asarray(cassette_label().convert('RGBA')).astype(np.float32) / 255
        s = Scene(W=132, H=96, fov=19, look=MINI2); s.put(m, R('x', -14) @ R('y', -10) @ R('z', 5), f'ui{f}'); i = s.draw(); a = down(i); c = s.cover.reshape(96, 2, 132, 2).mean((1, 3)); q = np.dstack([np.clip(a / np.maximum(c, 1e-3)[..., None], 0, 1), c]); im.append(Image.fromarray((q * 255 + .5).astype(np.uint8)))
    st = Image.new('RGBA', (132, 96 * 6)); [st.paste(p, (0, 96 * i)) for i, p in enumerate(im)]; sprite(st, OUTD + 'reel.spr'); st.save(OUTD + 'reel.png')
    # the console, as a painted model: no maker's marks, no particular model
    def console(angle, plug=None, home=False, W=188, H=128):
        body = Mat((58, 88, 124), .5, .4, gloss=8); inner = Mat((70, 102, 140), .55, .25, gloss=5); dark = Mat((34, 40, 52), .5, .4, gloss=9); lit = Mat((150, 214, 206), .6, emit=.35); cream = Mat((240, 232, 212), .6, .2, gloss=5); hot = Mat((232, 96, 60), .6, emit=.35); wire = Mat((236, 230, 216), .6)
        s = Scene(W=W, H=H, fov=21, dist=33.5, eye=30, look=MINI2); slab = lambda c: K.extrude(K.rrect(9.4, 4.9, .7, 3), .62, c, .1); flat = R('x', -90); b = slab(body).at(flat)
        b = b + K.box(3.9, .06, 2.9, dark, .02).at(T(0, .33, -.1)) + K.box(3.5, .06, 2.5, lit, .02).at(T(0, .36, -.1))
        b = b + K.lathe([(.55, 0), (.55, .16), (.42, .2), (0, .2)], 10, cream).at(T(-3.3, .3, -.9)); b = b + K.box(1.5, .14, .42, dark, .03).at(T(-3.3, .36, .8)) + K.box(.42, .14, 1.5, dark, .03).at(T(-3.3, .37, .8))
        for x, z in ((.62, 0), (-.62, 0), (0, .62), (0, -.62)): b = b + K.lathe([(.28, 0), (.28, .14), (.2, .18), (0, .18)], 8, cream).at(T(3.4 + x, .3, -.6 + z))
        b = b + K.box(1.5 if home else 1.1, .16 if home else .1, .42 if home else .3, hot if home else dark, .03).at(T(0, .36, 1.85))
        l = slab(body).at(flat) + K.box(6.1, .06, 3.5, dark, .02).at(T(0, -.33, 0)) + K.box(5.7, .06, 3.1, lit, .02).at(T(0, -.36, 0)); hinge = T(0, .62, -2.35) @ R('x', angle) @ T(0, .06, 2.35)
        pose = T(0, -2.3 if abs(angle) > 40 else -.6, 0) @ R('y', -18); s.put(b + K.lathe([(.3, -4.2), (.3, 4.2)], 10, body).at(T(0, .55, -2.4) @ R('z', 90)), pose, f'conb{int(home)}'); s.put(l, pose @ hinge, f'conl{int(angle)}')
        if plug is not None:
            j = K.lathe([(.13, 0), (.13, .7), (.3, .7), (.3, 1.7), (.16, 1.9), (0, 1.9)], 10, cream).at(R('x', 90)); s.put(j, pose @ T(-1.9, 0, 2.5 + plug), 'plug'); c = [np.array(p, float) for p in ((-1.9, 0, 4.3 + plug), (-2.0, -.05, 5.2 + plug), (-2.8, -.1, 5.9 + plug), (-4.2, -.1, 5.9 + plug), (-5.6, -.1, 5.3 + plug), (-7.4, -.1, 5.2 + plug))]; s.put(K.tube(c, .11, 6, wire), pose, 'cord')
        i = s.draw(); a = down(i); cv = s.cover.reshape(H, 2, W, 2).mean((1, 3)); q = np.dstack([np.clip(a / np.maximum(cv, 1e-3)[..., None], 0, 1), cv]); o = Image.fromarray((q * 255 + .5).astype(np.uint8)); s2 = Image.new('RGBA', (W, H), (60, 40, 26, 0)); s2.putalpha(o.getchannel('A').filter(ImageFilter.GaussianBlur(3)).point(lambda v: int(v * .4))); r = Image.new('RGBA', (W, H)); r.alpha_composite(s2, (0, 4)); r.alpha_composite(o); return r
    import kit3d as K
    shots = {'plug0': console(-118, 1.5), 'plug1': console(-118, 0.), 'shut0': console(-70, 0.), 'shut1': console(-2, 0.), 'pull0': console(-2, 0.), 'pull1': console(-2, 1.7), 'open0': console(-2), 'open1': console(-118), 'home': console(-118, home=True)}
    for k, v in shots.items(): sprite(v, OUTD + k + '.spr')
    W = Image.new('RGBA', (188 * 3, 128 * 3), (249, 242, 224, 255)); [W.alpha_composite(v, (188 * (i % 3), 128 * (i // 3))) for i, v in enumerate(shots.values())]; W.convert('RGB').resize((1128, 768), Image.NEAREST).save(OUTD + 'shots.png')

if 'font' in want:
    used = set(map(chr, range(32, 127)))
    for f in glob.glob(APP + '/../src/**/*.rs', recursive=True) + glob.glob(APP + '/../../core/src/**/*.rs', recursive=True): used |= {c for c in open(f, encoding='utf-8').read() if ord(c) > 126}
    used |= set('·…—‘’“”°×→←↑↓▶■●○✓'); used = sorted(c for c in used if ord(c) < 65536)
    for name, file, size in (('f11', 'Galmuri11.ttf', 12), ('f11b', 'Galmuri11-Bold.ttf', 12), ('f14', 'Galmuri14.ttf', 15)):
        ft = ImageFont.truetype(Q.F + file, size); asc = ft.getmetrics()[0]; recs, bits, miss = [], bytearray(), []
        from fontTools.ttLib import TTFont
        cmap = TTFont(Q.F + file).getBestCmap()
        for c in used:
            if ord(c) not in cmap: miss.append(c); continue
            im = Image.new('1', (24, 24)); d = ImageDraw.Draw(im); d.fontmode = '1'; d.text((4, 2), c, font=ft, fill=1); bb = im.getbbox(); adv = round(ft.getlength(c))
            if not bb: recs.append((ord(c), adv, 0, 0, 0, 0, len(bits))); continue
            g = np.asarray(im.crop(bb)); recs.append((ord(c), adv, bb[2] - bb[0], bb[3] - bb[1], bb[0] - 4, bb[1] - 2, len(bits)))
            for row in g: bits += np.packbits(row).tobytes()
        with open(OUTD + name + '.fnt', 'wb') as f:
            f.write(struct.pack('<4sHH', b'FNT1', len(recs), size))
            for r in recs: f.write(struct.pack('<HBBBbbxI', *r))
            f.write(bits)
        print(name, len(recs), 'letters', len(bits), 'bytes', 'missing', ''.join(miss))
