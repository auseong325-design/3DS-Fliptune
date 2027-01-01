# SPDX-License-Identifier: MIT
"""Regenerate R4 using Python 3.12, Pillow, numpy, gltflib and
skyfloogle/pycgfx at 6c2e0cd5. Ordinary builds use the checked-in CGFX.
"""
import argparse
import json
import math
import struct
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
import compact
from transport import FPS, STOP, UNIT

ROOT = Path(__file__).resolve().parents[2]


def quat(angles):
    a, b, c = (math.sin(t/2) for t in angles)
    x, y, z = (math.cos(t/2) for t in angles)
    return (a*y*z-x*b*c, x*b*z+a*y*c, x*y*c-a*b*z, x*y*z+a*b*c)


def gltf_scene(folder, brand):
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
                              type=['', 'SCALAR', 'VEC2', 'VEC3', 'VEC4'][len(rows[0])]))
        return len(accessors)-1

    compact.sheet(brand).save(folder/'R4.png')
    by_name, roots = {}, []
    for j, (name, parent, keys, part) in enumerate(compact.model()):
        xyz, normals, texels = zip(*part.vertices)
        attr = dict(POSITION=stream(xyz), NORMAL=stream(normals), TEXCOORD_0=stream(texels))
        prim = dict(attributes=attr, material=0, indices=stream([(i,) for i in part.ids], True))
        meshes.append(dict(name=name, primitives=[prim]))
        p = np.array([row[1] for row in keys])*UNIT
        r = [quat(row[2]) for row in keys]
        nodes.append(dict(name=name, mesh=j, translation=p[-1].tolist(), rotation=r[-1]))
        if parent:
            nodes[by_name[parent]].setdefault('children', []).append(j)
        else:
            roots.append(j)
        by_name[name] = j
        times = stream([(t/FPS,) for t, _, _ in keys])
        for path, values in [('translation', p), ('rotation', r)]:
            if not np.ptp(values, axis=0).any():
                continue
            animation['channels'].append(dict(sampler=len(animation['samplers']), target=dict(node=j, path=path)))
            animation['samplers'].append(dict(input=times, output=stream(values), interpolation='LINEAR'))
    model = dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=roots)],
                 nodes=nodes, meshes=meshes, images=[dict(name='R4', uri='R4.png')],
                 samplers=[dict(wrapS=33071, wrapT=33071)], textures=[dict(source=0, sampler=0)],
                 materials=[dict(name='R4', alphaMode='OPAQUE',
                                 pbrMetallicRoughness=dict(baseColorTexture=dict(index=0)))],
                 animations=[animation], accessors=accessors, bufferViews=views,
                 buffers=[dict(uri='r4.bin', byteLength=len(data))])
    (folder/'r4.bin').write_bytes(data)
    (folder/'r4.gltf').write_text(json.dumps(model), encoding='utf8')


def bind(obj):
    from cgfx.sobj import BoneFlag, BillboardMode
    from cgfx.shared import Matrix, Vector4

    anim = obj.data.skeletal_animations['COMMON']
    anim.looping = False
    assert abs(anim.frame_size-STOP) < .001
    anim.frame_size = float(STOP)
    model = obj.data.models['COMMON']
    model.skeleton.bones.dict.regenerate()
    poses = list(compact.keys())
    assert list(model.skeleton.bones) == ['Scene root'] + [k[0] for k in poses]
    base = {'Scene root': np.eye(4)}

    def matrix(transform):
        return Matrix(*(Vector4(*row) for row in transform[:3]))

    for j, mesh in enumerate(model.meshes.data.contents):
        name, parent, keys = poses[j]
        parent = parent or 'Scene root'
        assert mesh.name == name + '_R4'
        mesh.mesh_node_name = name
        bone = model.skeleton.bones[name]
        assert bone.parent.name == parent and bone.joint_id == j+1
        assert bone.billboard_mode == BillboardMode.Off
        _, pos, angles = keys[-1]
        x, y, z, w = quat(angles)
        local = np.array([[1-2*y*y-2*z*z, 2*x*y-2*w*z, 2*x*z+2*w*y, UNIT*pos[0]],
                          [2*x*y+2*w*z, 1-2*x*x-2*z*z, 2*y*z-2*w*x, UNIT*pos[1]],
                          [2*x*z-2*w*y, 2*y*z+2*w*x, 1-2*x*x-2*y*y, UNIT*pos[2]],
                          [0, 0, 0, 1]])
        base[name] = base[parent] @ local
        bone.local, bone.world = matrix(local), matrix(base[name])
        bone.inverse_base = matrix(np.linalg.inv(base[name]))
        channel = anim.member_animations_data[name]
        for kind, flag, index in [('rot', BoneFlag.IsRotateZero, 2), ('pos', BoneFlag.IsTranslateZero, 1)]:
            for i, axis in enumerate('xyz'):
                curve = getattr(channel, kind+'_'+axis)
                if curve is None:
                    continue
                bone.flags &= ~(BoneFlag.IsIdentity | flag)
                segment, = curve.segments
                curve.start_frame = segment.start_frame = 0.
                curve.end_frame = segment.end_frame = float(STOP)
                assert len(segment.keys) == len(keys)
                for key, sample in zip(segment.keys, keys):
                    assert abs(key.frame-sample[0]) < .001
                    value = sample[index][i] * (UNIT if index == 1 else 1.)
                    assert abs(key.value-value) < .00001
                    key.frame, key.value = sample[0], float(value)
    model.skeleton.root_bone.flags |= BoneFlag.IsLocalMatrixCalculate | BoneFlag.IsWorldMatrixCalculate


def build(tool, brand, out):
    sys.path.insert(0, str(tool))
    import main as pycgfx
    from cgfx.mtob import DepthFlag
    with TemporaryDirectory() as path:
        gltf_scene(Path(path), brand)
        gltf = pycgfx.gltflib.GLTF.load(str(Path(path)/'r4.gltf'), load_file_resources=True)
        obj = pycgfx.convert_gltf(gltf)
    texture = obj.data.textures['R4']
    assert texture.width == texture.height == 256 and len(texture.pixel_based_image.data) == 131072
    bind(obj)
    model = obj.data.models['COMMON']
    mat = model.materials['R4']
    mat.flags = 0
    mat.fragment_operations.depth_operation.flags = DepthFlag.MaskEnabled | DepthFlag.TestEnabled
    shader = mat.fragment_shader
    shader.alpha_test.enabled, shader.alpha_test.cutoff = False, 0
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
    assert len(data) <= 0x80000
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(data)
    print(f'R4 {len(data)} bytes, {STOP} ticks, {len(model.meshes)} rigid parts')


if __name__ == '__main__':
    cli = argparse.ArgumentParser()
    cli.add_argument('tool', type=Path)
    cli.add_argument('--brand', type=Path, default=compact.HERE/'brand')
    cli.add_argument('--out', type=Path, default=ROOT/'app/r4.cgfx')
    opt = cli.parse_args()
    build(opt.tool.resolve(), opt.brand, opt.out)
