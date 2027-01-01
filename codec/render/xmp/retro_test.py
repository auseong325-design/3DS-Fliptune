#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Synthetic, non-musical tracker tests. Give the path to render/test.
For OXM link the recorded codec library as in packed_samples.sh. Only
deterministic noise bursts generated here are sent to the local encoder.
"""
from pathlib import Path
from array import array
from math import sqrt
import argparse
import os
import random
import functools
import operator
import subprocess
from struct import pack

title = b"Fliptune noise"
rng = random.Random(127)
noise = bytes((rng.randrange(-90, 91) & 255) if i % 256 < 107 else 0 for i in range(4096))


def instrument(n):
    return pack(">22sHBBHH", b"noise", len(noise) // 2, 0, 64, 0, len(noise) // 2) + bytes(30 * (n - 1))


def mod(ext="mod"):
    count = 15 if ext in ("m15", "stk") else 31
    raw = pack("20s", title) + instrument(count)
    event = bytes([1, 172, 16, 0])
    if ext in ("ice", "st26"):
        return raw + bytes([1, 2, 0, 1, 1, 1]) + bytes(508) + (b"IT10" if ext == "ice" else b"MTN\0") + event + bytes(508) + noise
    return raw + bytes([1, 120, 0]) + bytes(127) + (b"M.K." if count == 31 else b"") + event + bytes(1020) + noise


def sfx(n, magic):
    return (pack(">I", len(noise)) + bytes((n - 1) * 4) + magic + pack(">H", 14215) + bytes(14)
            + instrument(n) + bytes([1]) + bytes(129) + (bytes(4) if magic == b"SO31" else b"")
            + bytes([1, 172, 16, 0]) + bytes(1020) + noise)


def pt36(payload, tempo=125):
    def chunk(name, data, first=False):
        return name + pack(">I", len(data) + (12 if first else 8)) + data
    info = pack(">32s6H", title, 1, 1, 1, 64, tempo, 256) + bytes(20)
    body = b"MODL" + chunk(b"VERS", b"    PT3.6\0", True) + chunk(b"INFO", info) + chunk(b"PTDT", payload)
    return b"FORM" + pack(">I", len(body)) + body


def xm(compress, wide, stereo=False):
    pcm = b"".join(pack("<H", b << 8) for b in noise)
    if stereo:
        pcm = b"".join(pcm[i:i+2] + pcm[-i-2:len(pcm)-i] for i in range(0, len(pcm), 2))
    w = 2 if wide else 1
    channels = 2 if stereo else 1
    length = w * len(noise) * channels
    if compress:
        cmd = ["ffmpeg", "-v", "error", "-f", "s16le", "-ar", "22050", "-ac", str(channels), "-i", "pipe:0",
               "-c:a", "libvorbis", "-q:a", "7", "-f", "ogg", "pipe:1"]
        sample = pack("<I", length) + subprocess.check_output(cmd, input=pcm, timeout=10)
    else:
        sample = b""
        for c in range(channels):
            plane = noise[::-1] if c else noise
            diff = bytes((b - a) & 255 for a, b in zip(bytes(1) + plane, plane))
            sample += b"".join(bytes([0, b]) for b in diff) if wide else diff
    head = pack("<17s20sB20sHI8H", b"Extended Module: ", title, 26, b"FastTracker v2.00", 0x104,
                276, 1, 0, 1, 1, 1, 1, 6, 125) + bytes(256)
    pattern = bytes([49, 1, 0, 0, 0]) + bytes([128]) * 15
    ins = pack("<I22sBHI", 263, b"Noise", 0, 1, 40) + bytes(230)
    sh = pack("<IIIBbBBbB22s", len(sample), 0, length, 64, 0, 1 + wide * 16 + stereo * 32,
              128, 0, 0, b"Probe")
    return head + pack("<IBHH", 9, 0, 16, len(pattern)) + pattern + ins + sh + sample


def mmcmp(raw, kind=0):
    data = raw
    table = b""
    width = 7
    if kind == 1:
        table = bytes(sorted(set(data)))
        assert len(table) < 248
        data = bytes(table.index(x) for x in raw)
    elif kind & 4:
        width = 15
        encoded = bytearray()
        pos = 0
        for i in range(0, len(raw), 2):
            v = int.from_bytes(raw[i:i+2], "little", signed=True)
            x = (v << 1) ^ (v >> 15)
            n = 16
            if x >= 65520:
                x = 65535 | ((x - 65520) << 16)
                n = 21 if x == 0xfffff else 20
            while len(encoded)*8 < pos+n:
                encoded.append(0)
            for j in range(n):
                encoded[(pos+j) // 8] |= ((x >> j) & 1) << ((pos+j) & 7)
            pos += n
        data = bytes(encoded)
    return (pack("<8sHHHII2BI", b"ziRCONia", 14, 0x1310, 1, len(raw), 24, 0, 0, 28)
            + pack("<III4HII", len(raw), len(data) + len(table), 0, 1, kind, len(table), width, 0, len(raw))
            + table + data)


def pp20(raw):
    count = len(raw) - 1
    bits = "0" + "11" * (count // 3) + f"{count % 3:02b}" + "".join(f"{v:08b}" for v in raw[::-1])
    pad = -len(bits) % 32
    bits = "0" * pad + bits
    coded = bytes(int(bits[i:i+8][::-1], 2) for i in range(0, len(bits), 8))[::-1]
    return b"PP20" + bytes([9, 10, 12, 13]) + coded + pack(">I", len(raw) * 256 + pad)


def ice(raw):
    assert 270 <= len(raw) < 33038
    bits = "1" * 17 + f"{len(raw)-270:015b}" + "0"
    data = raw + bytes(int(bits[i:i+8], 2) for i in range(1, 33, 8))[::-1] + bytes([192])
    return pack(">4sII", b"ICE!", 12 + len(data), len(raw)) + data


def xpk(raw):
    def chunk(payload, kind, size):
        s = 0
        for i, v in enumerate(payload):
            s ^= v << (8 if i % 2 == 0 else 0)
        h = bytearray(pack(">BBHHH", kind, 0, s, len(payload), size))
        h[1] = functools.reduce(operator.xor, h)
        return bytes(h) + payload + bytes(-len(payload) % 4)
    # First part is a real SQSH delta block. The rest is an uncompressed block.
    bits = "".join(f"0{(a-b)&255:08b}" for a, b in zip(raw[:7], raw[1:8]))
    first = pack(">H", 8) + raw[:1] + int(bits + "0", 2).to_bytes(8, "big")
    data = chunk(first, 1, 8) + chunk(raw[8:], 0, len(raw)-8) + chunk(b"", 15, 0)
    h = bytearray(pack(">4sI4sI16s4B", b"XPKF", len(data) + 28, b"SQSH", len(raw), raw[:16], 0, 0, 0, 0))
    h[33] = functools.reduce(operator.xor, h)
    return bytes(h) + data


def cba():
    head = pack("<4s32sBH6B32s255s", b"CBA\xf9", title, 26, 0, 1, 0, 1, 1, 6, 125, b"\x40", b"")
    sh = pack("<32sBBHIII", b"Test", 8, 64, 8363, len(noise), 0, len(noise))
    patt = bytes([1, 49, 65, 0x20, 125]) + bytes(315)
    return head + sh + patt + bytes((b-a) & 255 for a, b in zip(b"\0" + noise, noise))


def etx():
    head = pack("<14sBBIIII", b"EASYTRAX 1.0\x01", 125, 0, 32, 1056, 2080, 6176)
    order = bytes([0, 255]) + bytes(1022)
    patt = bytes([24, 127, 0, 0]) + bytes(508) + bytes([254, 1, 0, 0]) + bytes(492) + b"\xff" + bytes(15)
    sh = pack("<13s4I3B", b"Probe", 0, len(noise), 0, 8363, 0, 0, 0)
    return head + order + patt + sh + bytes(127 * 32) + bytes(x ^ 128 for x in noise)


def gmc():
    sh = pack(">IHBBIHH", 0, len(noise) // 2, 0, 64, 0, len(noise) // 2, 0)
    return sh + bytes(227) + b"\x01" + bytes(200) + bytes([1, 172, 24, 6]) + bytes(1020) + noise


def xmf(version, wide=False):
    data = b"".join(bytes([0, b]) for b in noise) if wide else noise
    sh = b"".join(v.to_bytes(3, "little") for v in (0, len(noise)-1, 0, len(data)))
    sh += pack("<BBH", 255, 8 + wide * 4, 8363)
    order = bytes([0, 255]) + bytes(254)
    patt = bytes([25, 1, 12, 17, 0, 252]) + bytes(378)
    return bytes([version]) + sh + bytes(255 * 16) + order + bytes([0, 0, 8]) + patt + data

def gtk(version):
    wide = version in (2, 4)
    data = b"".join(bytes([b, 0]) for b in noise) if wide else noise
    head = pack(">3sB32s160s5H", b"GTK", version, title, b"", 1, 64, 1, 1, 0)
    sh = pack("32s" if version == 1 else "28s", b"Probe")
    if version >= 3:
        sh += bytes(14) + pack(">H", 2048)
    if version >= 2:
        sh += pack(">HH", 2 if wide else 1, 8363)
    sh += pack(">IIIHh", len(data), 0, len(data), 256, -1)
    stride = 5 if version == 4 else 4
    patt = bytes([48, 1, 0x40, 128, 240][:stride]) + bytes(63 * stride)
    return head + sh + bytes(512) + patt + data

def bitpack(fields):
    data = bytearray()
    hold = used = 0
    for v, n in fields:
        assert 0 <= v < (1 << n)
        hold |= v << used
        used += n
        while used >= 8:
            data.append(hold & 255)
            used -= 8
            hold >>= 8
    if used:
        data.append(hold)
    return bytes(data) + bytes(-len(data) % 4)


def dsym_lzw(raw):
    # Independent string-to-code emitter. Test repeated strings, a dictionary
    # reset and the transition from 9-bit to wider codes.
    dictionary = {bytes([i]): i for i in range(256)}
    fields = [(256, 9)]
    width = 9
    phrase = b""
    new = 258
    for c in raw:
        candidate = phrase + bytes([c])
        if candidate in dictionary:
            phrase = candidate
            continue
        fields.append((dictionary[phrase], width))
        dictionary[candidate] = new
        if new == (1 << width):
            width += 1
        new += 1
        phrase = bytes([c])
    fields.extend([(dictionary[phrase], width), (257, width)])
    return bitpack(fields)


def dsym_sigma(raw):
    width, left = 8, 255
    fields = [(raw[0], width)]
    for a, b in zip(raw, raw[1:]):
        diff = (b - a + 128) % 256 - 128
        value = 2 * diff if diff > 0 else 1 - 2 * diff
        while value >= (1 << width):
            fields.append((0, width))
            width += 1
            left = 255
        fields.append((value, width))
        left = 255 if value & (1 << (width - 1)) else left - 1
        if not left:
            width = max(1, width - 1)
            left = 255
    return b"\xff" + bitpack(fields)


def dsym(method):
    little = lambda v: v.to_bytes(3, "little")
    chunk = lambda raw: b"\x01" + dsym_lzw(raw) if method & 1 else b"\0" + raw
    head = pack("<8sBBHH", b"\x02\x01\x13\x13\x14\x12\x01\x0b", method & 1, 1, 1, 1) + little(4)
    names = bytes([4]) + little(len(noise) // 2) + bytes([128]) * 62
    song = bytes([len(title)]) + title + bytes([255]) * 8
    order = chunk(bytes(2))
    patt = chunk(bytes([13 | 64, 0, 0, 0]) + bytes(252))
    sh = b"Test" + little(0) + little(len(noise) // 2) + bytes([64, 0, method])
    if method == 1:
        data = dsym_lzw(bytes((b-a) & 255 for a, b in zip(b"\0" + noise, noise)))
    elif method == 3:
        data = b"".join(bytes([0, b]) for b in noise)
    elif method in [4, 5]:
        data = dsym_sigma(bytes(b ^ 128 for b in noise))
    else:
        data = noise
    return head + names + song + order + patt + sh + data + chunk(b"Test")

def itp(version=0x103, wide=False, external=False):
    title_block = pack("<4sII", b"pti.", version, len(title)) + title + bytes(4)
    settings = pack("<7I", 0x20010, 256, 48, 6, 125, 1, 0)
    channel = pack("<6I", 128, 0, 64, 0, 0, int(external))
    paths = pack("<I", 8) if external or version <= 0x102 else b""
    if external:
        paths += b"none.iti"
    orders = pack("<IB", 1, 0)
    pattern = pack("<5I", 1, 0, 0, 6, 64) + bytes([61, 1, 1, 16, 64, 6]) + bytes(378)
    flags = 17 + wide * 2
    sample = b"".join(bytes([0, b]) for b in noise) if wide else noise
    if version == 0x103:
        diff = [(b-a) & 255 for a, b in zip(b"\x00" + noise, noise)]
        encoded = bitpack((b * (256 if wide else 1), 17 if wide else 9) for b in diff)
        sample = pack("<H", len(encoded)) + encoded
        flags += 8
    sh = pack("<4s12s4B26sBB7I4B", b"IMPS", b"noise", 0, 64, flags, 64, b"Sample", 1, 32,
              len(noise), 0, len(noise), 8363, 0, 0, 0, 0, 0, 0, 0)
    return (title_block + settings + channel + paths + orders + pattern + pack("<3I", 1, 1, 1)
            + sh + pack("<I", len(sample)) + sample)

def puma(synth=False):
    # One unpitched noise burst per fixed interval. Alternate an optional
    # oscillator used for exercising the wave-switch and snapshot path.
    order = bytes(3) + bytes([127, 0, 0]) * 3 + bytes([6, 0])
    track = b"patt" + bytes([98, 1, 0, 8]) * 4 + b"patt"
    vol = bytes([192, 0, 0, 0, 160, 64, 8, 6])
    if synth:
        vol += bytes([192, 10, 1, 8, 160, 12, 1, 4, 176, 12, 0, 0])
    else:
        vol += bytes([176, 4, 0, 0])
    pitch = bytes([208, 0, 0, 1, 160, 0, 2, 4, 176, 0, 0, 0])
    prog = b"inst" + vol + b"insf" + pitch + b"inst"
    data = order * 3 + track + prog
    head = pack(">12s4HI", title, 2, 1, 1, 0, 80 + len(data)) + bytes(36)
    return head + pack(">H", len(noise) // 2) + bytes(18) + data + noise

def ftm(script=False, bad=False):
    h = pack(">4sBBHH6B32s32sBB", b"FTMN", 3, 1, 2, 14209, 0, 255, 63, 1, 6, 16,
             title, b"Fliptune", int(script), 0)
    effects = b""
    if script:
        sequence = [(27, 0, 0, 48), (44, 160, 24, 5), (1, 0, 0, 6), (29, 0, 0, 8),
                    (3, 0, 32, 2), (28, 0, 0, 24), (5, 0, 0, 0)]
        if bad:
            sequence = [(2, 0, 0, 0)]
        effects = pack(">HH", len(sequence), 0) + b"".join(bytes(x) for x in sequence)
    data = pack(">7H", 0xa04d, 0xb000 if script else 0, 0xf003, 0xc08e, 0xf00a, 0x004d, 0xd080)
    stream = pack(">HI", 0, len(data)) + data
    loop = pack(">HIHHH", 0, 6, 0xe080, 0xf010, 0xe000)
    return h + pack("32s", b"Noise") + effects + stream + loop + bytes(6*6) + pack(">HH", 0, len(noise) // 2) + noise

def packet(ext, raw, pieces=0):
    return pack("<5I", 1, len(raw), 32728, pieces, 1) + raw + pack("<32sI", ("song." + ext).encode(), 0)


def cases(vorbis):
    raw = mod()
    yield "mod", raw, None
    for ext in ["m15", "stk", "ice", "st26"]:
        yield ext, mod(ext), None
    yield "sfx", sfx(15, b"SONG"), None
    yield "sfx2", sfx(31, b"SO31"), None
    yield "sfx2", sfx(31, b"SONG"), None
    yield "mms", sfx(31, b"SO31"), None
    yield "pt36", pt36(raw), raw
    for kind in [0, 1, 0x205]:
        yield "mmcmp", mmcmp(raw, kind), raw
    yield "pp", pp20(raw), raw
    yield "pp20", pp20(raw), raw
    yield "xpk", xpk(raw), raw
    yield "ice", ice(raw), raw
    yield "ice", b"Ice!" + ice(raw)[4:], raw
    yield "cba", cba(), None
    yield "etx", etx(), None
    yield "gmc", gmc(), None
    for version in [2, 3, 4]:
        yield "xmf", xmf(version, version == 4), None
    for version in range(1, 5):
        yield "gtk", gtk(version), None
    for mode in range(6):
        yield "dsym", dsym(mode), None
    for version in range(0x100, 0x104):
        yield "itp", itp(version), None
    yield "itp", itp(0x103, True), None
    for synth in [False, True]:
        yield "puma", puma(synth), None
    for script in [False, True]:
        yield "ftm", ftm(script), None
    yield "xm", xm(False, True), None
    if vorbis:
        for wide, two in [(False, False), (True, False), (True, True)]:
            yield "oxm", xm(True, wide, two), None

def rejects():
    raw = mod()
    yield "mmcmp", mmcmp(pp20(raw))
    yield "pp", pp20(ice(raw))
    yield "pp", b"PX20" + pp20(raw)[4:]
    yield "pp20", pp20(raw)[:-1] + bytes([32])
    yield "xpk", xpk(raw)[:8] + b"NUKE" + xpk(raw)[12:]
    yield "xpk", xpk(raw)[:48] + bytes([xpk(raw)[48] ^ 8]) + xpk(raw)[49:]
    yield "ice", ice(raw)[:8] + bytes([127]) * 4 + ice(raw)[12:]
    yield "ice", b"ICE!" + bytes(7000)
    yield "m15", bytes(5720)
    yield "pt36", pt36(raw)[:16] + bytes([255]) * 4 + pt36(raw)[20:]
    yield "xmf", b"XMF_2.00" + bytes(4800)
    yield "itp", itp(external=True)
    yield "ftm", b"FamiTracker Module" + bytes(900)
    yield "ftm", ftm(True, True)
    yield "ftm", ftm()[:13] + bytes(1) + ftm()[14:]
    yield "puma", puma().replace(bytes([176, 4, 0, 0]), bytes([176, 8, 0, 0]))


def similarity(a, b):
    # First 15,000 stereo frames, no gain adjustment or alignment.
    x, y = array("i", a[:120000]), array("i", b[:120000])
    return sum(a*b for a, b in zip(x, y)) / sqrt(sum(i*i for i in x) * sum(j*j for j in y))


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("test", type=Path)
    parser.add_argument("--vorbis", action="store_true")
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--damage", type=int, default=0)
    args = parser.parse_args()

    def hear(ext, data, pieces=0):
        return subprocess.run([args.test], input=packet(ext, data, pieces), timeout=20, capture_output=True)
    failed, original, losses = [], {}, []
    count = refused = baseline = 0

    def reject(ext, data):
        nonlocal refused
        result = hear(ext, data, 1)
        assert result.returncode == 2, (ext, len(data), result.returncode, result.stderr[:600])
        refused += 1
    for ext, data in rejects():
        reject(ext, data)
    for ext, data, bare in cases(args.vorbis):
        count += 1
        result = hear(ext, data)
        print(ext, len(data), "rc", result.returncode, result.stderr.decode(errors="replace").strip(), flush=True)
        if result.returncode or not result.stdout:
            failed.append(ext)
            continue
        if bare is not None:
            a = hear(ext, data, 0xffffffff)
            b = hear("mod", bare, 0xffffffff)
            assert not a.returncode and not b.returncode and a.stdout == b.stdout, ext
        if ext not in ("mod", "sfx", "xm"):
            reject(ext, data[:-4])
        if args.baseline:
            prev = subprocess.run([args.baseline], input=packet(ext, data, 0xffffffff),
                                  timeout=20, capture_output=True)
            if not prev.returncode:
                baseline += 1
                assert prev.stdout == hear(ext, data, 0xffffffff).stdout, ("baseline", ext)
            else:
                assert prev.returncode == 2, (ext, prev.returncode)
        if ext in ("itp", "dsym", "xmf"):
            check = ext != "dsym" or data in (dsym(1), dsym(2), dsym(3), dsym(4))
            if check:
                sound = hear(ext, data, 0xffffffff).stdout
                assert original.setdefault(ext, sound) == sound, ext
        if ext == "oxm":
            reject(ext, data[:-1] + bytes([data[-1] ^ 1]))
            wide, stereo = [(False, False), (True, False), (True, True)][len(losses)]
            a = hear("xm", xm(False, wide, stereo), 0xffffffff)
            b = hear(ext, data, 0xffffffff)
            correlation = similarity(a.stdout, b.stdout)
            assert len(a.stdout) == len(b.stdout) and correlation >= 0.97, (ext, correlation)
            losses.append(round(correlation, 5))
        if args.damage:
            subprocess.run([args.test], input=packet(ext, data), env={**os.environ, "DAMAGE": str(args.damage)},
                           check=True, timeout=180, stdout=subprocess.DEVNULL)
    if failed:
        raise SystemExit(f"Failed {failed}")
    print(f"{count} positive cases passed, {refused} rejected, {baseline} unchanged, OXM similarities {losses}")


if __name__ == "__main__":
    run()
