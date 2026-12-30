# SPDX-License-Identifier: MIT
"""Author the compact cassette and record for the HOME menu (R3).
Run python art/face/home.py /path/to/pycgfx using skyfloogle/pycgfx
6c2e0cd5, gltflib and Pillow. Normal builds use the checked-in CGFX.

Keep the screen-facing pivot at the root. HOME rotates translations even
on billboarded bones. Bake the moving corners instead and reuse a single
turn of the moving parts, then rewind the opening at the loop boundary.
"""
import json
import math
import struct
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PAGES = ('pressing', 'smoke90')
STARTS = (.02, .106, .202, .282, .365, .448, .549, .650, .740)
COLUMNS = (33, 53, 73, 96, 117, 136, 156, 171, 201, 223)
# 30 degree vertical field, camera at (0, 1, 44.786) in HOME.
UNIT = 44.786 * math.tan(math.pi / 12) / 120
SIZE = 200/256
OFF = .001
# Advance every two ticks of the 60 Hz animation timeline.
# 22 opening poses + one reusable turn at 45 rpm. 63 bones including root.
OPEN, TURN, REPEAT = 22, 40, 4
STEP = 2
HOLD = STEP * OPEN
LAST = 2 * HOLD + STEP * TURN * REPEAT
FRAMES = tuple(range(OPEN+TURN))


def timeline():
    # Roll forward to the complete title, spin four times, then rewind.
    # The first pose of the next loop closes the tape. Do not hold it twice.
    sequence = [*range(OPEN), *list(range(OPEN, OPEN+TURN))*REPEAT,
                *range(OPEN, 0, -1), 0]
    runs = [(j*STEP, frame) for j, frame in enumerate(sequence)]
    assert runs[-1] == (LAST, 0)
    assert all(a != b for a, b in zip(sequence, sequence[1:]))
    return runs


def atlas_image():
    """Pack the existing source regions into one 128 KiB RGBA4 texture.
    The left 34 source columns of vinyl stay behind the cassette. Leave
    the title strips and hubs at 1:1. Source paintings stay untouched.
    """
    from PIL import Image
    atlas = Image.new('RGBA', (256, 256))
    for page, regions in zip(PAGES, (
        [((34, 0, 188, 188), (1, 138), (142, 116), True),
         ((190, 2, 254, 66), (146, 138), (54, 54), False)],
        [((0, 0, 256, 168), (1, 1), (200, 131), False),
         ((5, 170, 195, 194), (204, 1), (24, 190), True),
         ((5, 196, 195, 220), (230, 1), (24, 190), True),
         ((202, 170, 242, 210), (148, 204), (40, 40), False),
         ((202, 213, 242, 253), (202, 204), (40, 40), False)])):
        with Image.open(HERE/'brand'/(page+'.png')) as original:
            for rect, position, size, turn in regions:
                region = original.convert('RGBA').crop(rect)
                if turn:
                    region = region.transpose(Image.Transpose.ROTATE_270)
                x, y = position
                assert x+size[0] <= 256 and y+size[1] <= 256
                atlas.paste(region.resize(size, Image.Resampling.LANCZOS), position)
    return atlas


def pose(frame):
    """Visible corners and atlas coordinates of a screen-facing rigid mesh."""
    t = min(frame / OPEN, 1.)
    progress = t*t*(3-2*t)
    spin = (frame - OPEN)*math.tau/TURN if frame >= OPEN else -(math.pi * OPEN/TURN)*(1.-t*t)
    positions, texels = [], []

    def card(uv, x, y, depth, angle=0., size=None, tilt=0., rotated=False):
        left, top, w, h = uv
        a, b = (d/2 for d in (size or (w, h)))
        c, s = math.cos(angle), math.sin(angle)
        for u, v in [(-a, b), (-a, -b), (a, -b), (a, b)]:
            # The rotating flaps hinge at their common inner edge. The
            # outer edge travels toward the viewer like a physical leaf.
            along = v + (b if tilt >= 0 else -b)
            lift = along * math.sin(tilt)
            v = v + along * (math.cos(tilt)-1)
            dx, dy = x + c*u - s*v, y + s*u + c*v
            unit = SIZE * UNIT * (1-depth/44.786)
            positions.append((dx*unit, dy*unit, depth+lift*unit))
        # For a clockwise packed rectangle, source top left is top right.
        corners = [(w, 0), (0, 0), (0, h), (w, h)] if rotated else [(0, 0), (0, h), (w, h), (w, 0)]
        for u, v in corners:
            texels.append(((left+u)/256, (top+v)/256))

    record, tape = 86*progress/SIZE, -36*progress/SIZE
    card((1, 138, 142, 116), record+17, 0, .10, size=(154, 188), rotated=True)
    card((146, 138, 54, 54), record, 0, .19, -spin, (62, 62))
    card((1, 1, 200, 131), tape, 0, .32, size=(256, 168))
    for right in (False, True):
        card((148+54*right, 204, 40, 40), tape+(45 if right else -45), -5, .41, spin)
    t *= .94
    # Upper leaves cover the letters until they turn over. Lower leaves
    # complete them. Join adjacent parked leaves into one uninterrupted strip.
    edge = math.pi/2 + math.atan2(42*SIZE*UNIT, 44.786)
    strips = []
    for start, x, end in zip(STARTS, COLUMNS, COLUMNS[1:]):
        a = math.pi * max(0., min(1., (t-start)/.194))**1.34
        upper = a < edge
        angle = a if upper else a-math.pi
        if strips and not angle and strips[-1][2:] == (upper, 0.):
            x = strips.pop()[0]
        strips.append((x, end, upper, angle))
    for x, end, upper, angle in strips:
        width = end-x
        card((204 if upper else 230, 1+x-COLUMNS[0], 24, width),
             tape+(x+end)/2-128, 54 if upper else 30, .41, size=(width, 24), tilt=angle, rotated=True)
    return positions, texels


def scene(folder):
    from PIL import Image
    nodes, meshes, views, accessors = [], [], [], []
    animation = dict(channels=[], samplers=[])
    data = bytearray()

    def stream(rows, indices=False):
        data.extend(bytes(-len(data) % 4))
        start = len(data)
        for row in rows:
            data.extend(struct.pack('<' + ('H' if indices else 'f') * len(row), *row))
        views.append(dict(buffer=0, byteOffset=start, byteLength=len(data) - start))
        accessors.append(dict(bufferView=len(views)-1, count=len(rows), componentType=5123 if indices else 5126,
                              type=['', 'SCALAR', 'VEC2', 'VEC3'][len(rows[0])]))
        return len(accessors)-1

    atlas = atlas_image()
    atlas.save(folder/'R3.png')
    for j in FRAMES:
        name = f'View{j:02d}'
        positions, texels = pose(j)
        attr = dict(POSITION=stream(positions), NORMAL=stream([(0, 0, 1)]*len(positions)),
                    TEXCOORD_0=stream(texels))
        ids = [(k+i,) for k in range(0, len(positions), 4) for i in (0, 1, 2, 0, 2, 3)]
        prim = dict(attributes=attr, material=0, indices=stream(ids, True))
        meshes.append(dict(name=name, primitives=[prim]))
        # A reader that does not animate shows the complete title.
        nodes.append(dict(name=name, mesh=j, scale=[1. if j == OPEN else OFF]*3))
        times, values = [], []
        for frame, active in timeline():
            value = (1. if j == active else OFF,)*3
            if not values or values[-1] != value or frame == LAST:
                times.append(frame)
                values.append(value)
        animation['samplers'].append(dict(input=stream([(f/60,) for f in times]), output=stream(values),
                                          interpolation='STEP'))
        animation['channels'].append(dict(sampler=j, target=dict(node=j, path='scale')))
    model = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=list(range(len(nodes))))],
                 nodes=nodes, meshes=meshes, images=[dict(name='R3', uri='R3.png')],
                 samplers=[dict(wrapS=33071, wrapT=33071)], textures=[dict(source=0, sampler=0)],
                 materials=[dict(name='R3', alphaMode='BLEND',
                                 pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))],
                 animations=[animation], accessors=accessors, bufferViews=views,
                 buffers=[dict(uri='r3.bin', byteLength=len(data))])
    (folder/'r3.bin').write_bytes(data)
    (folder/'r3.gltf').write_text(json.dumps(model), encoding='utf8')
    return atlas


def build(tool):
    sys.path.insert(0, str(tool))
    import main as pycgfx
    from cgfx.mtob import DepthFlag
    with TemporaryDirectory() as path:
        scene(Path(path))
        gltf = pycgfx.gltflib.GLTF.load(str(Path(path)/'r3.gltf'), load_file_resources=True)
        obj = pycgfx.convert_gltf(gltf)
    texture = obj.data.textures['R3']
    assert texture.width == texture.height == 256 and len(texture.pixel_based_image.data) == 131072
    anim = obj.data.skeletal_animations['COMMON']
    anim.looping = True
    assert abs(anim.frame_size-LAST) < .001
    anim.frame_size = float(LAST)
    from cgfx.sobj import BillboardMode, BoneFlag
    model = obj.data.models['COMMON']
    # pycgfx sorts the skeleton after constructing its Patricia tree.
    # Rebuild the index and explicitly bind every mesh to its named node.
    model.skeleton.bones.dict.regenerate()
    for index, mesh in enumerate(model.meshes.data.contents):
        name = f'View{index:02d}'
        assert mesh.name == name + '_R3'
        mesh.mesh_node_name = name
    for name in model.skeleton.bones:
        bone = model.skeleton.bones[name]
        bone.billboard_mode = BillboardMode.ScreenViewpoint
        bone.flags |= BoneFlag.IsLocalMatrixCalculate | BoneFlag.IsWorldMatrixCalculate
        if bone.parent is not None:
            assert bone.parent is model.skeleton.root_bone
            bone.flags &= ~(BoneFlag.IsIdentity | BoneFlag.IsScaleOne)
            channel = anim.member_animations_data[name]
            for axis in (channel.scale_x, channel.scale_y, channel.scale_z):
                for key in axis.segments[0].keys:
                    key.frame = round(key.frame)
    mat = model.materials['R3']
    mat.flags = 0
    mat.fragment_operations.depth_operation.flags = DepthFlag.MaskEnabled | DepthFlag.TestEnabled
    shader = mat.fragment_shader
    shader.alpha_test.enabled, shader.alpha_test.cutoff = True, 8
    for i, combiner in enumerate(shader.texture_combiners):
        combiner.src_rgb = combiner.src_alpha = 3 if i == 0 else 15
        combiner.combine_rgb = combiner.combine_alpha = 0

    # https://github.com/skyfloogle/pycgfx/issues/2
    # Align the texture and every GPU buffer, including small index buffers.
    class AlignedImages(pycgfx.StringTable):
        @staticmethod
        def correct(block):
            assert isinstance(block, (bytes, bytearray))
            return bytes(block) + bytes(-len(block) % 128)

        def prepare(self, offset):
            assert not (offset | self.total) % 128
            self.offset, self.padding = offset, 0
            return offset + self.total

    strings, images = pycgfx.StringTable(), AlignedImages()
    images.add(texture.pixel_based_image.data)
    offset = strings.prepare(obj.prepare(0, strings, images))
    strings.padding += -(offset + 8) % 128
    start = strings.offset + len(strings.write())
    obj.data.section_size = start - obj.data.offset
    obj.header.nr_blocks = 2
    end = images.prepare(start + 8)
    images.padding += -end % 128
    obj.header.file_size = end + (-end % 128)
    data = (obj.write(strings, images) + strings.write() +
            struct.pack('<4sI', b'IMAG', obj.header.file_size - start) + images.write())
    assert len(data) == obj.header.file_size and not len(data) % 128
    assert len(data) <= 0x44000
    (HERE.parents[1]/'app/banner.cgfx').write_bytes(data)
    print('R3:', len(data), 'bytes,', anim.frame_size, 'frames,', len(FRAMES), 'meshes')


if __name__ == '__main__':
    build(Path(sys.argv[1]).resolve())
