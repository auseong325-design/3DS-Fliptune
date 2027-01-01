# SPDX-License-Identifier: GPL-3.0-only
"""Read the actual rigid transforms, geometry and contact cues in HOME R4.
The build-time checks only require the same dependencies as banner.py.
"""
from hashlib import sha256
from math import dist, isfinite, pi
from pathlib import Path
from struct import iter_unpack, unpack_from

from PIL import Image
from banner import check_tree, entries, need, picture, ref, u

ROOT = Path(__file__).resolve().parents[2]
NODES = ('Scene root', 'Cassette', 'Takeup', 'Supply', 'Bank1', 'Bank2',
         'Bank3', 'Latch', 'Pressing', 'Label')
PARENTS = (-1, 0, 1, 1, 1, 1, 1, 1, 0, 8)
END = 540
CONTACTS = (9, 45, 57, 69)
MODEL_SIZE = 266880
MODEL = 'b566405aa41b94ae54563b71d3fc1e548c2c095176e0ff701f2ca34646627b2b'
BNR = '3d926db2eb138d49fc6a7d59b8326bfb7afd5567147cb82a8e1f22d43a44574a'


def skeleton(data, cmdl):
    s = ref(data, cmdl+224)
    bones = list(entries(data, ref(data, s+28)))
    need([name for name, _ in bones] == list(NODES) and u(data, s+24) == len(bones)
         and ref(data, s+32) == bones[0][1], 'R4 skeleton')
    result = {}
    for j, (name, offset) in enumerate(bones):
        parent = PARENTS[j]
        flags = u(data, offset+4)
        need(u(data, offset+8) == j and u(data, offset+12, 'i') == parent
             and not u(data, offset+212) and flags & 0x1c0 == 0x1c0, 'R4 joint')
        need(not j or (flags & 0x19 == 0x18 and unpack_from('<3f', data, offset+32) == (1, 1, 1)),
             'R4 scale or identity')
        links = [parent, next((k for k, n in enumerate(PARENTS) if n == j), -1),
                 next((k for k in range(j-1, -1, -1) if PARENTS[k] == parent), -1),
                 next((k for k, n in enumerate(PARENTS) if k > j and n == parent), -1)]
        for k, link in enumerate(links):
            pos = offset+16+4*k
            need(u(data, pos, 'i') == (bones[link][1]-pos if link >= 0 else 0), 'R4 family tree')
        rest = unpack_from('<42f', data, offset+44)
        need(all(isfinite(x) and abs(x) <= 32 for x in rest), 'R4 bind matrices')
        result[name] = rest[:6]
    return result


def curves(data, anim, rest):
    need(data[anim:anim+4] == b'CANM' and not u(data, anim+16)
         and u(data, anim+20, 'f') == END and u(data, anim+24) == 9, 'R4 clock')
    items = list(entries(data, ref(data, anim+28)))
    need([name for name, _ in items] == list(NODES[1:]), 'R4 channels')
    output = {}
    for name, at in items:
        mask = 0x70000 if name in ('Cassette', 'Pressing') else (0x3f0000 if name == 'Latch' else 0x3870000)
        need(u(data, at) == mask and u(data, at+16) == 5 and not any(data[at+20:at+32]), 'R4 track flags')
        axes = []
        for axis, delta in enumerate((32, 36, 40, 48, 52, 56)):
            if mask & (0x80000 << (axis + (axis >= 3))):
                need(not u(data, at+delta), 'R4 ignored track')
                axes.append([(0, rest[name][axis]), (END, rest[name][axis])])
                continue
            curve = ref(data, at+delta)
            need(unpack_from('<ffIII', data, curve) == (0, END, 0, 0, 1), 'R4 curve')
            segment = ref(data, curve+20)
            a, b, flags, count, speed = unpack_from('<ffIIf', data, segment)
            need((a, b, flags) == (0, END, 196) and 2 <= count <= 80 and abs(speed*END-1) < 1e-6,
                 'R4 linear timing')
            start = segment+20
            keys = list(iter_unpack('<ff', data[start:start+count*8]))
            need(len(keys) == count and keys[0][0] == 0 and keys[-1][0] == END and
                 all(t.is_integer() and abs(v) <= 32 for t, v in keys) and
                 all(t < s and (axis >= 3 or abs(w-v) < pi) for (t, v), (s, w) in zip(keys, keys[1:])),
                 'R4 discontinuity')
            axes.append(keys)
        output[name] = axes
    need(max(output['Latch'][3], key=lambda key: key[1])[0] == CONTACTS[0], 'R4 latch')
    for j, t in enumerate(CONTACTS[1:], 1):
        angle = output[f'Bank{j}'][0]
        need(next((f for f, x in angle if abs(x-pi) < 1e-5), None) == t, 'R4 flap')
    for name, direction in (('Takeup', 1), ('Supply', 1), ('Label', -1)):
        seq = output[name][2]
        need(all((b-a)*direction >= 0 for (_, a), (_, b) in zip(seq, seq[1:])), 'R4 spin reversal')
    need(abs(output['Label'][2][-1][1]+10*pi) < 1e-5, 'R4 revolutions')
    return output


def geometry(data, cmdl, image, tex, lut):
    need(u(data, cmdl+180) == u(data, cmdl+196) == 9 and u(data, cmdl+188) == 1, 'R4 mesh table')
    all_buffers = [(ref(data, tex+72), u(data, tex+68))]
    (_, sampler), = entries(data, ref(data, lut+28))
    need(u(data, sampler+12) == 0x410, "R4 lookup table")
    all_buffers.append((ref(data, sampler+16), 0x410))
    parts = {}
    for j, name in enumerate(NODES[1:]):
        mesh, shape = [ref(data, ref(data, cmdl+k)+4*j) for k in (184, 200)]
        node = ref(data, mesh+112)
        need(data[node:node+len(name)+1] == name.encode()+b'\0', 'R4 mesh name')
        for obj in (mesh, shape):
            start = ref(data, obj+12)
            need(data[start:start+len(name)+4] == name.encode()+b'_R4\0', 'R4 shape name')
        need(u(data, mesh) == 0x1000000 and u(data, mesh+24) == j and not u(data, mesh+28)
             and ref(data, mesh+32) == cmdl and u(data, mesh+36, 'B') and
             u(data, shape) == 0x10000001 and u(data, shape+44) == 1 and u(data, shape+56) == 3,
             'R4 mesh')
        group = ref(data, ref(data, shape+48))
        need(u(data, group) == 1 and u(data, ref(data, group+4)) == j+1 and not u(data, group+8)
             and u(data, group+12) == 1, 'R4 rigid binding')
        prim = ref(data, ref(data, group+16))
        ix = ref(data, ref(data, prim+4))
        size, first = u(data, ix+8), ref(data, ix+12)
        need(u(data, prim) == 1 and u(data, ix) == 0x1403 and u(data, ix+4) == 0x100
             and 6 <= size <= 12288 and not size % 6 and first <= len(data)-size, 'R4 index stream')
        faces = list(iter_unpack('<HHH', data[first:first+size]))
        all_buffers.append((first, size))
        streams = []
        for k, (usage, width) in enumerate(((0, 3), (1, 3), (4, 2))):
            v = ref(data, ref(data, shape+60)+4*k)
            size, start = u(data, v+20), ref(data, v+24)
            need(u(data, v) == 0x40000001 and u(data, v+4) == usage and u(data, v+36) == 0x1406 and
                 u(data, v+40) == width and 0 < size <= width*4*2048 and size % (4*width) == 0 and
                 start <= len(data)-size, 'R4 vertex stream')
            all_buffers.append((start, size))
            rows = list(iter_unpack('<'+'f'*width, data[start:start+size]))
            need(all(isfinite(x) and abs(x) <= 10 for row in rows for x in row), 'R4 vertex bounds')
            streams.append(rows)
        xyz, normals, uv = streams
        need(len(xyz) == len(normals) == len(uv) and all(abs(dist(n, (0, 0, 0))-1) < 1e-5 for n in normals)
             and all(0 <= t <= 1 for p in uv for t in p) and
             all(len(set(f)) == 3 and max(f) < len(xyz) for f in faces), 'R4 indices, UV or normals')
        parts[name] = xyz, normals, uv, faces
    end = image+8
    for start, size in sorted(set(all_buffers)):
        need(start >= end and start % 128 == 0 and start+size <= len(data), 'R4 GPU range')
        end = start+size
    need(len(data)-end < 128, 'R4 final buffer')
    return parts


def parse(data, lists, image):
    need(len(data) == MODEL_SIZE and (image+8) % 128 == 0 and sorted(lists) == [0, 1, 2, 6, 8, 9]
         and [x[0] for x in lists[1]] == ['R4'] and [x[0] for x in lists[9]] == ['COMMON'], 'R4 resources')
    trees = [p for p in range(0, image, 4) if data[p:p+4] == b'DICT']
    need(len(trees) == 14, 'R4 dictionaries')
    for tree in trees:
        check_tree(data, tree)
    cmdl = lists[0][0][1]
    tex = lists[1][0][1]
    tracks = curves(data, lists[9][0][1], skeleton(data, cmdl))
    parts = geometry(data, cmdl, image, tex, lists[2][0][1])
    page = picture(data, tex, image, 256, 256).transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    need(page.getchannel('A').getextrema() == (255, 255), 'R4 alpha')
    return parts, tracks, page


def checked(data, lists, image):
    _, _, page = parse(data, lists, image)
    need(sha256(data).hexdigest() == MODEL and data == (ROOT/'app/r4.cgfx').read_bytes(), 'R4 model differs')
    return page
