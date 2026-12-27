#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Reads a finished banner as 3dbrew describes it (CBMD, CGFX, BCWAV) and trusts nothing in it: a HOME menu that stumbles over a
banner does not start any more. banner.py app.bnr [picture.png]"""
import struct
import sys
from PIL import Image


def need(ok, what):
    if not ok:
        raise SystemExit(f"banner: {what}")


def u(d, o, form="I"):
    need(0 <= o <= len(d) - struct.calcsize(form), f"an offset leads out of the file ({o:#x})")
    return struct.unpack_from("<" + form, d, o)[0]


def unpack(d, o):
    """LZ11; the bytes, and where the packed ones end"""
    need(d[o] == 0x11, "model is not packed as LZ11")
    size, o, out = u(d, o) >> 8, o + 4, bytearray()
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


def model(d):
    """One model on one plate with one picture; gives the picture back"""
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
    need(sorted(lists) == [0, 1] and [len(v) for v in lists.values()] == [1, 1], "more than one model and one picture")
    (name, cmdl), = lists[0]
    need(name == "COMMON" and d[cmdl + 4:cmdl + 8] == b"CMDL", "the HOME menu looks for a model called COMMON")
    (name, t), = lists[1]
    need(name == "COMMON1" and d[t + 4:t + 8] == b"TXOB", "the plate wants a picture called COMMON1")
    high, wide = u(d, t + 0x18), u(d, t + 0x1C)
    need((wide, high) == (256, 128), f"picture of {wide}x{high}")
    need(u(d, t + 0x34) == 4 and u(d, t + 0x28) == 1, "picture is not RGBA4444 in one size")
    # orders for the picture chip: mix, by the opacity of the picture, with what is behind
    need(struct.pack("<3I", 0xE40100, 0x803F0100, 0x76760000) in d, "the plate hides the background")
    size, data = u(d, t + 0x44), t + 0x48 + u(d, t + 0x48)
    need(size == wide * high * 2 and data % 0x80 == 0 and image < data and data + size == len(d), "the points lie elsewhere")
    im = Image.new("RGBA", (wide, high))
    to = im.load()
    for n in range(wide * high):
        tile, i = divmod(n, 64)
        x = tile % (wide // 8) * 8 + ((i & 1) | (i >> 1 & 2) | (i >> 2 & 4))
        y = tile // (wide // 8) * 8 + ((i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4))
        v = u(d, data + 2 * n, "H")
        to[x, y] = tuple((v >> s & 15) * 17 for s in (12, 8, 4, 0))
    return im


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
    out = []
    for c in range(channels):
        need(u(d, table + 4 + 8 * c, "H") == 0x7100, "channel without a description")
        one = table + u(d, table + 8 + 8 * c)
        start = data + 8 + u(d, one + 4)
        need(u(d, one, "H") == 0x1F00 and start % 32 == 0 and start + 2 * frames <= len(d), "samples lie outside or crooked")
        out.append(struct.unpack_from(f"<{frames}h", d, start))
    return frames / rate, out


def read(d):
    need(d[:4] == b"CBMD" and u(d, 4) == 0 and u(d, 8) == 0x88, "no CBMD")
    need(not any(d[0x0C:0x84]), "pictures for single languages, or something where nothing belongs")
    plate, end = unpack(d, 0x88)
    wave = u(d, 0x84)
    need(wave % 16 == 0 and end <= wave < end + 16, "sound does not follow the model")
    return model(plate), *sound(d[wave:])


def main():
    with open(sys.argv[1], "rb") as f:
        data = f.read()
    picture, seconds, waves = read(data)
    if len(sys.argv) > 2:
        picture.save(sys.argv[2])
    top = max(max(map(abs, w)) for w in waves)
    need(top < 32700 and all(abs(w[0]) < 64 and max(map(abs, w[-64:])) < 64 for w in waves), "sound begins or ends with a click")
    print(f"banner: {len(data)} bytes, plate 256x128, {len(waves)} x {seconds:.2f} s, peak {top / 327.68:.0f} %")


if __name__ == "__main__":
    main()
