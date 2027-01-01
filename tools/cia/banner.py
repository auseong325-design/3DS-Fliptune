#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Reads a finished banner as 3dbrew describes it (CBMD, CGFX, BCWAV) and trusts nothing in it: a HOME menu that stumbles over a
banner does not start any more. banner.py app.bnr [picture.png]"""
import struct
import sys
import hashlib
import math
from pathlib import Path
from PIL import Image


def need(ok, what):
    if not ok:
        raise SystemExit(f"banner: {what}")


def u(d, o, form="I"):
    need(0 <= o <= len(d) - struct.calcsize(form), f"an offset leads out of the file ({o:#x})")
    return struct.unpack_from("<" + form, d, o)[0]


def unpack(d, o):
    """LZ11; the bytes, and where the packed ones end"""
    need(u(d, o, "B") == 0x11, "model is not packed as LZ11")
    size, o, out = u(d, o) >> 8, o + 4, bytearray()
    need(0 < size <= 0x80000, "model too large")
    while len(out) < size:
        flags, o = u(d, o, "B"), o + 1
        for bit in range(8):
            if len(out) >= size:
                break
            if not flags & 0x80 >> bit:
                out.append(u(d, o, "B"))
                o += 1
                continue
            a, b = u(d, o, "B"), u(d, o + 1, "B")
            if a >> 4 == 0:
                length, back, o = ((a & 15) << 4 | b >> 4) + 0x11, (b & 15) << 8 | u(d, o + 2, "B"), o + 3
            elif a >> 4 == 1:
                c = u(d, o + 2, "B")
                length, back, o = ((a & 15) << 12 | b << 4 | c >> 4) + 0x111, (c & 15) << 8 | u(d, o + 3, "B"), o + 4
            else:
                length, back, o = (a >> 4) + 1, (a & 15) << 8 | b, o + 2
            need(back < len(out), "packed model reaches back before its beginning")
            need(len(out) + length <= size, "model overruns its declared length")
            for _ in range(length):
                out.append(out[-back - 1])
    need(len(out) == size, "packed model is longer than it says")
    return bytes(out), o


def entries(d, at):
    """The names and places in one of the lists of a CGFX"""
    need(d[at:at + 4] == b"DICT", f"no list at {at:#x}")
    count = u(d, at + 8)
    need(u(d, at + 4) == 28 + 16 * count, "list with a wrong length")
    for i in range(1, count + 1):
        node = at + 12 + 16 * i
        need(u(d, node + 4, "H") <= count and u(d, node + 6, "H") <= count, "list points at an entry that is not there")
        name = node + 8 + u(d, node + 8)
        need(b"\0" in d[name:name + 64], "name without an end")
        yield d[name:d.index(b"\0", name)].decode("ascii"), node + 12 + u(d, node + 12)


def picture(d, t, image, width, height):
    need(d[t + 4:t + 8] == b"TXOB", "no texture")
    high, wide = u(d, t + 0x18), u(d, t + 0x1C)
    need((wide, high) == (width, height), f"picture of {wide}x{high}")
    need(u(d, t + 0x34) == 4 and u(d, t + 0x28) == 1, "picture is not RGBA4444 in one size")
    size, data = u(d, t + 0x44), t + 0x48 + u(d, t + 0x48)
    need(size == wide * high * 2 and data % 0x80 == 0 and image < data and data + size <= len(d), "bad image extent")
    im = Image.new("RGBA", (wide, high))
    to = im.load()
    for n in range(wide * high):
        tile, i = divmod(n, 64)
        x = tile % (wide // 8) * 8 + ((i & 1) | (i >> 1 & 2) | (i >> 2 & 4))
        y = tile // (wide // 8) * 8 + ((i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4))
        v = u(d, data + 2 * n, "H")
        to[x, y] = tuple((v >> s & 15) * 17 for s in (12, 8, 4, 0))
    return im


def ref(d, p):
    """CGFX references are signed, relative to the word containing them."""
    delta = u(d, p, "i")
    need(delta and 0 <= p + delta < len(d), "bad model reference")
    return p + delta


def check_tree(d, at):
    """Look up every serialized key, including the indices used on HOME."""
    keys = list(entries(d, at))
    need(len(keys) <= 64 and len({k for k, _ in keys}) == len(keys), "duplicate or excessive keys")
    nodes = [at+12+16*j for j in range(len(keys)+1)]
    need(u(d, nodes[0]) == 0xFFFFFFFF, "missing dictionary root")
    for i, (name, _) in enumerate(keys, 1):
        raw = name.encode("ascii")
        prior, current = 0, u(d, nodes[0]+4, "H")
        for _ in nodes:
            need(0 < current < len(nodes), "dictionary leads outside the entries")
            bit = u(d, nodes[current])
            if bit >= u(d, nodes[prior]):
                break
            need(bit < 512, "dictionary reads outside its key")
            byte = raw[bit//8] if bit//8 < len(raw) else 0
            branch = (byte >> (bit % 8)) & 1
            prior, current = current, u(d, nodes[current]+4+branch*2, "H")
        need(current == i, "stale name lookup")


def tracks(d, at):
    """One loop, including opening, four 45 rpm revolutions and rewind."""
    need(d[at:at+4] == b"CANM" and u(d, at+16) == 1 and u(d, at+20, "f") == 408, "wrong R3 loop")
    names = [f"View{i:02d}" for i in range(62)]
    bones = list(entries(d, ref(d, at+28)))
    need(u(d, at+24) == len(names) and [name for name, _ in bones] == names, "missing R3 pose")
    result = {}
    for j, (name, bone) in enumerate(bones):
        need(u(d, bone+16) == 5 and u(d, bone) == 0x3b80000, "expected scale-only motion")
        width = 2
        if j < 22:
            times = [0] if j == 0 else [2*j, 408-2*j]
        else:
            times = [44+2*(j-22)+80*k for k in range(4)]
            if j == 22:
                times.append(364)
        expected = sorted({0, 408, *times, *(t+width for t in times)})
        for axis in range(3):
            c = ref(d, bone+20+4*axis)
            need(struct.unpack_from("<ffIII", d, c) == (0, 408, 0, 0, 1), "bad curve")
            s = ref(d, c+20)
            need(struct.unpack_from("<ffI", d, s) == (0, 408, 192), "pose must switch in one step")
            n = u(d, s+12)
            need(n == len(expected) and s+20+n*8 <= len(d), "wrong key count")
            keys = [struct.unpack_from("<ff", d, s+20+8*k) for k in range(n)]
            for (frame, value), time in zip(keys, expected):
                visible = time % 408 in times
                need(frame == time and abs(value-(1. if visible else .001)) < 1e-7, "overlap or blank pose")
            result[name] = keys
    return result


def rig(d, cmdl, names):
    """A root billboard alone leaves the children turning with HOME."""
    skel = ref(d, cmdl+224)
    need(u(d, skel) == 0x2000000 and d[skel+4:skel+8] == b"SOBJ", "missing skeleton")
    nodes = list(entries(d, ref(d, skel+28)))
    need([name for name, _ in nodes] == ["Scene root", *names] and u(d, skel+24) == len(nodes), "wrong rig")
    root = nodes[0][1]
    need(ref(d, skel+32) == root and ref(d, root+20) == nodes[1][1], "wrong root")
    for j, (name, bone) in enumerate(nodes):
        need(u(d, bone+8) == j and u(d, bone+212) == 4 and u(d, bone+4) & 0x1c0 == 0x1c0,
             f"{name} would turn with HOME")
        need(not any(d[bone+44:bone+68]), "rotating or offset billboard pivot")
        expected = 1. if j in (0, 23) else .001
        need(all(abs(u(d, bone+32+i*4, "f")-expected) < 1e-7 for i in range(3)), "wrong resting pose")
        if j == 0:
            need(u(d, bone+12, "i") == -1 and not u(d, bone+16), "parent of root")
            continue
        need(u(d, bone+12) == 0 and ref(d, bone+16) == root and not u(d, bone+20), "nested pivot")
        need(not u(d, bone+4) & 9, "scale disabled")
        for neighbor, pos in [(j-1, bone+24), (j+1, bone+28)]:
            link = nodes[neighbor][1] - pos if 0 < neighbor < len(nodes) else 0
            need(u(d, pos, "i") == link, "wrong sibling")
    return nodes


def shapes(d, cmdl, names, image):
    """Read the shipped position, UV and index streams, including bone bindings."""
    count = len(names)
    need(u(d, cmdl+180) == u(d, cmdl+196) == count and u(d, cmdl+188) == 1, "wrong mesh count")
    mesh_table, shape_table = ref(d, cmdl+184), ref(d, cmdl+200)
    for j, name in enumerate(names):
        mesh = ref(d, mesh_table+4*j)
        shape = ref(d, shape_table+4*j)
        key = name.encode("ascii") + b"\0"
        node = ref(d, mesh+112)
        need(d[node:node+len(key)] == key, "missing or mismatched mesh node name")
        for obj in (mesh, shape):
            key = (name + "_R3").encode("ascii") + b"\0"
            label = ref(d, obj+12)
            need(d[label:label+len(key)] == key, "wrong mesh or shape name")
        need(u(d, mesh) == 0x1000000 and u(d, mesh+24) == j and u(d, mesh+28) == 0
             and ref(d, mesh+32) == cmdl and u(d, mesh+36, "B"), "wrong draw order")
        need(u(d, shape) == 0x10000001 and u(d, shape+44) == 1 and u(d, shape+56) == 3, "bad R3 shape")
        group = ref(d, ref(d, shape+48))
        need(u(d, group) == 1 and u(d, ref(d, group+4)) == j+1 and u(d, group+8) == 0 and
             u(d, group+12) == 1, "wrong pose binding")
        primitive = ref(d, ref(d, group+16))
        ix = ref(d, ref(d, primitive+4))
        need(u(d, primitive) == 1 and u(d, ix) == 0x1403 and u(d, ix+4) == 0x100, "wrong indices")
        length, data = u(d, ix+8), ref(d, ix+12)
        need(72 <= length <= 168 and length % 12 == 0 and data % 128 == 0 and image < data <= len(d)-length, "bad face buffer")
        n = length//3
        ids = tuple(k+i for k in range(0, n, 4) for i in (0, 1, 2, 0, 2, 3))
        need(struct.unpack_from(f"<{len(ids)}H", d, data) == ids, "bad triangle winding")
        attrs = ref(d, shape+60)
        streams = []
        for k, (usage, width) in enumerate([(0, 3), (1, 3), (4, 2)]):
            v = ref(d, attrs+4*k)
            size, start = u(d, v+20), ref(d, v+24)
            need(u(d, v) == 0x40000001 and u(d, v+4) == usage and u(d, v+36) == 0x1406 and
                 u(d, v+40) == width and size == n*width*4 and start % 128 == 0 and image < start <= len(d)-size, "bad vertex buffer")
            rows = list(struct.iter_unpack("<"+"f"*width, d[start:start+size]))
            need(all(math.isfinite(x) for row in rows for x in row), "bad coordinate")
            streams.append(rows)
        xyz, normals, uv = streams
        need(all(v == (0, 0, 1) for v in normals) and all(0 <= t <= 1 for p in uv for t in p), "bad surface")
        yield name, xyz, uv


def fit(points):
    # The full 400x240 rectangle is misleading. HOME clips the selection
    # banner to an oval. Leave a margin relative to the measured mask.
    # The disc has transparent corners. Bound its whole circle instead.
    circle = points[:4]
    # Only the always-occluded left part of the vinyl is omitted in the
    # texture. Recover the original disc centre from its full-height edge.
    cx, cy, z = (sum(axis)/4 for axis in zip(*circle))
    radius = math.dist(circle[0], circle[1])/2
    cx = circle[2][0] - radius
    hull = [(cx + radius*math.cos(i*math.pi/64), cy + radius*math.sin(i*math.pi/64), z) for i in range(128)]
    f = 120/math.tan(math.pi/12)
    for x, y, z in hull + points[4:]:
        need(0 < z < 3, "unsafe depth")
        sx, sy = f*x/(44.786-z), f*y/(44.786-z)
        need(math.hypot(sx/189, sy/97) <= 1, "HOME would crop the banner")


def motion(d, lists, image):
    need(len(d) <= 0x3e880 and (image+8) % 128 == 0, "unexpected R3 size or alignment")
    need(sorted(lists) == [0, 1, 2, 6, 8, 9] and lists[9][0][0] == "COMMON" and len(lists[9]) == 1, "wrong R3 resources")
    need([name for name, _ in lists[1]] == ["R3"], "wrong R3 sheet")
    trees = [p for p in range(0, image, 4) if d[p:p+4] == b"DICT"]
    need(len(trees) == 14, "wrong dictionary count")
    for tree in trees:
        check_tree(d, tree)
    names = list(tracks(d, lists[9][0][1]))
    cmdl = lists[0][0][1]
    rig(d, cmdl, names)
    for _, positions, _ in shapes(d, cmdl, names, image):
        fit(positions)
    page = picture(d, lists[1][0][1], image, 256, 256).transpose(Image.Transpose.FLIP_TOP_BOTTOM)
    need(hashlib.sha256(d).hexdigest() == R3 and d == (ROOT / "app/banner.cgfx").read_bytes(), "R3 model differs")
    return page


ROOT = Path(__file__).resolve().parents[2]
R3 = "644191c0372d0d3e411a802971e12669c768f59b24dd8bad1851e71764921bc4"


def model(d):
    """Read the recovery plate, a legacy R3 or the R4 transport."""
    need(d[:4] == b"CGFX" and u(d, 4, "H") == 0xFEFF and u(d, 6, "H") == 0x14, "no CGFX")
    need(u(d, 12) == len(d) and len(d) % 0x80 == 0 and len(d) <= 0x80000, "CGFX with a wrong length")
    need(u(d, 16) == 2 and d[0x14:0x18] == b"DATA", "CGFX without its two parts")
    image = 0x14 + u(d, 0x18)
    need(d[image:image + 4] == b"IMAG" and image + u(d, image + 4) == len(d), "the parts do not fill the CGFX")
    lists = {}
    for i in range(15):
        o = 0x1C + 8 * i
        if u(d, o):
            lists[i] = list(entries(d, o + 4 + u(d, o + 4)))
            need(len(lists[i]) == u(d, o), "list and count differ")
    need(len(lists.get(0, [])) == 1, "expected one model")
    (name, cmdl), = lists[0]
    need(name == "COMMON" and d[cmdl + 4:cmdl + 8] == b"CMDL", "the HOME menu looks for a model called COMMON")
    if 9 in lists:
        if [k for k, _ in lists.get(1, [])] == ['R4']:
            from r4check import checked
            return checked(d, lists, image)
        return motion(d, lists, image)
    need(sorted(lists) == [0, 1] and len(lists[1]) == 1, "more than one model and one picture")
    (name, t), = lists[1]
    need(name == "COMMON1" and d[t + 4:t + 8] == b"TXOB", "the plate wants a picture called COMMON1")
    # orders for the picture chip: mix, by the opacity of the picture, with what is behind
    need(struct.pack("<3I", 0xE40100, 0x803F0100, 0x76760000) in d, "the plate hides the background")
    size, data = u(d, t + 0x44), t + 0x48 + u(d, t + 0x48)
    need(data + size == len(d), "the points lie elsewhere")
    return picture(d, t, image, 256, 128)


def sound(d):
    """Seconds, channels and samples of a BCWAV that plays once"""
    need(d[:4] == b"CWAV" and u(d, 4, "H") == 0xFEFF and u(d, 6, "H") == 0x40 and u(d, 16, "H") == 2, "no CWAV")
    need(u(d, 12) == len(d), "CWAV with a wrong length")
    need(u(d, 0x14, "H") == 0x7000 and u(d, 0x20, "H") == 0x7001, "CWAV without its two parts")
    info, info_size, data, data_size = u(d, 0x18), u(d, 0x1C), u(d, 0x24), u(d, 0x28)
    need(d[info:info + 4] == b"INFO" and u(d, info + 4) == info_size and info % 32 == 0 and info + info_size == data, "INFO is wrong")
    need(d[data:data + 4] == b"DATA" and u(d, data + 4) == data_size and data % 32 == 0 and data + data_size == len(d), "DATA is wrong")
    need(u(d, info + 8, "B") == 1 and u(d, info + 9, "B") == 0, "sound is not PCM16 that plays once")
    rate, frames, table = u(d, info + 0xC), u(d, info + 0x14), info + 0x1C
    channels = u(d, table)
    need(channels in (1, 2) and frames <= 3 * rate and 8000 <= rate <= 48000, "too many channels, or longer than 3 seconds")
    need(frames > 0 and frames % 16 == 0 and data_size == 32 + 2 * frames * channels, "bad PCM extent")
    out = []
    for c in range(channels):
        need(u(d, table + 4 + 8 * c, "H") == 0x7100, "channel without a description")
        one = table + u(d, table + 8 + 8 * c)
        start = data + 8 + u(d, one + 4)
        need(u(d, one, "H") == 0x1F00 and start == data + 32 + 2 * frames * c, "bad PCM channel offset")
        out.append(struct.unpack_from(f"<{frames}h", d, start))
    return frames / rate, out


def read(d):
    need(d[:4] == b"CBMD" and u(d, 4) == 0 and u(d, 8) == 0x88, "no CBMD")
    need(not any(d[0x0C:0x84]), "pictures for single languages, or something where nothing belongs")
    plate, end = unpack(d, 0x88)
    wave = u(d, 0x84)
    need(wave % 16 == 0 and end <= wave < end + 16, "sound does not follow the model")
    return model(plate), *sound(d[wave:])


# Only these exact models are installable. The old 90-mesh R1 is excluded.
PLATE_SHA256 = "78aa5dd4e97a9b78dbaac23ad09b625e2325ff835c735208b2b73b283dbade2f"


def installed(data):
    import r4check
    need(0x8C <= len(data) <= 0x80000 and data[:4] == b"CBMD", "installed banner extent")
    need(u(data, 8) == 0x88 and u(data, 0x88) >> 8 in (71040, 0x3e880, r4check.MODEL_SIZE), "unapproved HOME model size")
    plate, end = unpack(data, 0x88)
    expected, size = (PLATE_SHA256, (256, 128)) if len(plate) == 71040 else (R3, (256, 256))
    if len(plate) == r4check.MODEL_SIZE:
        expected = r4check.MODEL
        need(hashlib.sha256(data).hexdigest() == r4check.BNR, "R4 selection sound or model differs")
    need(hashlib.sha256(plate).hexdigest() == expected, "unexpected HOME model or picture")
    need(not any(data[end:u(data, 0x84)]), "padding after HOME model")
    image, seconds, waves = read(data)
    need(image.size == size and len(waves) == 2 and 0 < seconds <= 3, "installed picture or sound")
    return image, seconds, waves


def main():
    with open(sys.argv[1], "rb") as f:
        data = f.read()
    picture, seconds, waves = installed(data)
    if len(sys.argv) > 2:
        picture.save(sys.argv[2])
    top = max(max(map(abs, w)) for w in waves)
    need(top < 32700 and all(abs(w[0]) < 64 and max(map(abs, w[-64:])) < 64 for w in waves), "sound begins or ends with a click")
    kind = "R3 loop, 62 meshes, 30 poses/s, 256x256" if picture.height == 256 else "recovery plate 256x128"
    if u(data, 0x88) >> 8 not in (71040, 0x3e880):
        kind = "R4, 9 rigid parts, 540 ticks, 256x256"
    print(f"banner: {len(data)} bytes, {kind}, {len(waves)} x {seconds:.2f} s, peak {top / 327.68:.0f} %")


if __name__ == "__main__":
    main()
