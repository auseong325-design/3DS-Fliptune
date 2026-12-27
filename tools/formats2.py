# SPDX-License-Identifier: MIT
"""Run with CARGO_TARGET_DIR set to the absolute target directory."""
import json
import math
import os
from pathlib import Path
import struct
import subprocess as sp

root = Path(os.environ["CARGO_TARGET_DIR"]) / "formats2"
root.mkdir(exist_ok=True)
# Fixed, non-musical integer test data. No recordings required.
raw = bytes(range(256)) * 2100

def vector(name, codec, rate=44100, channels=2, seconds="1.19", pcm=False, options=()):
    path = root / name
    sp.run(["ffmpeg", "-y", "-v", "error", "-f", "s16le", "-ar", str(rate), "-ac", str(channels),
            "-i", "-", "-t", seconds, "-threads", "1", "-strict", "-2", "-c:a", codec,
            *options, "-metadata", "title=Packets", str(path)], input=raw, check=True)
    if pcm:
        data = sp.check_output(["ffmpeg", "-v", "error", "-i", str(path), "-f", "s16le", "-"])
        Path(str(path) + ".pcm").write_bytes(data)
        return
    packets = json.loads(sp.check_output(["ffprobe", "-v", "error", "-show_packets", "-show_data",
                                         "-select_streams", "a:0", "-of", "json", str(path)]))["packets"]
    with open(str(path) + ".packets", "wb") as out:
        for p in packets:
            data = bytes.fromhex("".join(line[10:49] for line in p["data"].splitlines() if line))
            assert len(data) == int(p["size"])
            out.write(struct.pack("<I", len(data)) + data)

vector("a.tta", "tta")
vector("b.wv", "wavpack")
vector("c.wv", "wavpack", 32000, 6)
vector("d.ac3", "ac3")
vector("e.eac3", "eac3", 48000, 6)
vector("f.dts", "dca", 48000)
vector("g.wma", "wmav1", 22050, 1)
vector("h.wma", "wmav2", 44100, 2, "3.0")
vector("i.spx", "libspeex", 16000, 1, "3.0")
vector("j.wav", "adpcm_ima_wav", pcm=True)
vector("k.wav", "adpcm_ms", pcm=True)
vector("l.aiff", "adpcm_ima_qt", pcm=True)
vector("m.w64", "pcm_s16le", pcm=True)
vector("n.wav", "adpcm_ima_wav", 22050, 1, pcm=True)
vector("o.wav", "adpcm_ms", 22050, 1, pcm=True)
vector("p.au", "pcm_mulaw", 8000, 1, pcm=True)
vector("q.au", "pcm_alaw", 8000, 2, pcm=True)
vector("r.voc", "pcm_s16le", 22050, 2, pcm=True)
vector("s.caf", "pcm_s16be", pcm=True)
vector("t.caf", "alac")
vector("u.caf", "adpcm_ima_qt", pcm=True)


# Non-encoded container fixtures. Packet or PCM bytes are known by construction.
def fixture(name, b, *packets, pcm=None):
    path = root / ("z-" + name)
    path.write_bytes(b)
    if pcm is not None:
        Path(str(path) + ".pcm").write_bytes(pcm)
    else:
        Path(str(path) + ".packets").write_bytes(
            b"".join(struct.pack("<I", len(p)) + p for p in packets))


def le(fmt, *values):
    return struct.pack("<" + fmt, *values)


def be(fmt, *values):
    return struct.pack(">" + fmt, *values)


for kind, size in [(b"#!AMR\n", 13), (b"#!AMR-WB\n", 18)]:
    frame = b"\x04" + bytes(size - 1)
    fixture("nb.amr" if size == 13 else "wb.awb", kind + frame * 4, *([frame] * 4))

fixture("v7.mpc", b"MP+\x07" + le("I", 1) + bytes(16) + le("I", 64), le("II", 28, 64))
fixture("v8.mpc", b"MPCKSH\x0d" + bytes(4) + b"\x08\x89\x00\x00\x01\x10AP\x06abcSE\x03", b"abc")
fixture("new.ape", b"MAC " + le("HH7I", 3990, 0, 52, 24, 8, 0, 12, 0, 0) + bytes(16)
        + le("HHIIIHHIII", 2000, 0, 100, 12, 2, 16, 2, 44100, 84, 89) + b"abcdefghijkl",
        le("II", 100, 0) + b"abcdefgh", le("II", 12, 1) + b"efghijkl")
fixture("old.ape", b"MAC " + le("4H6I", 3950, 2000, 32, 2, 44100, 0, 0, 1, 32, 36) + b"abcd",
        le("II", 32, 0) + b"abcd")


def crc24(data):
    crc = 0xb704ce
    for byte in data:
        crc ^= byte << 16
        for _ in range(8):
            crc = (crc << 1) ^ (0x1864cfb if crc & 0x800000 else 0)
    return crc.to_bytes(3, "little")


meta = (2 | (7 << 10) | (512 << 14) | (38100 << 52) | (8 << 70) | (1 << 75)).to_bytes(10, "little")
frame = bytes.fromhex("ffa0010000ff01")
frame += crc24(frame) + bytes(8)
fixture("a.tak", b"tBaK\x01\x0d\0\0" + meta + crc24(meta) + bytes(4) + frame, frame)
fixture("a.dsf", b"DSD " + le("3Q", 28, 116, 0) + b"fmt "
        + le("Q6IQII", 52, 1, 0, 2, 2, 2822400, 1, 80, 4, 0)
        + b"data" + le("Q", 28 + 8) + b"abcdefghijklmnopef--gh--", b"abcdefgh", b"ijklmnop", b"efgh")


def chunk(key, data):
    return key + be("Q", len(data)) + data


prop = b"SND " + chunk(b"FS  ", be("I", 5644800)) + chunk(b"CHNL", be("H", 2) + b"SLFTSRGT")
fixture("a.dff", chunk(b"FRM8", b"DSD " + chunk(b"PROP", prop) + chunk(b"DSD ", b"abcdef")), b"abcdef")
desc = be("d4s5I", 44100, b"aac ", 0, 0, 1024, 2, 0)
fixture("aac.caf", b"caff\0\1\0\0" + chunk(b"desc", desc) + chunk(b"kuki", b"\x05\2\x12\x10")
        + chunk(b"pakt", be("QQII", 2, 2048, 0, 0) + b"\3\4")
        + chunk(b"data", bytes(4) + b"abcdefg"), b"abc", b"defg")

# Header references, endian changes, byte strides and nonzero signed samples.
left = (256, -1, 0, 1000)
right = (-256, 1, 32767, -32768)
stereo = le("8h", *(x for pair in zip(left, right) for x in pair))
planes = le("8h", *left, *right)
fixture("a.swav", b"SWAV" + bytes(12) + b"DATA" + bytes(4) + le("BBHHHI", 1, 1, 32000, 0, 1, 1)
        + planes[:8], pcm=planes[:8])
fixture("a.strm", b"STRM" + bytes(12) + b"HEAD" + bytes(4) + le("4BHH7I", 1, 1, 2, 0, 32000, 0, 2, 4, 60, 1, 8, 4, 8)
        + planes, pcm=stereo)
fixture("a.ast", b"STRG" + be("I4H4I", 48, 1, 16, 2, 0, 32000, 4, 0, 4) + bytes(32)
        + b"BLCK" + be("I", 8) + bytes(24) + be("8h", *left, *right), pcm=stereo)
fixture("a.vag", b"VAGp" + be("4I", 32, 0, 16, 32000) + bytes(28)
        + bytes([12, 1]) + b"\xf1" * 14, pcm=le("hh", 1, -1) * 14)
fixture("a.adx", be("HH4BIIHBB", 32768, 28, 2, 18, 4, 1, 32000, 32, 500, 3, 0) + bytes(6) + b"(c)CRI"
        + bytes(2) + b"\x1f" * 16, pcm=le("hh", 1, -1) * 16)
fixture("a.dsp", be("III", 14, 16, 32000) + bytes(84) + b"\x00" + b"\x1f" * 7, pcm=le("hh", 1, -1) * 7)
fixture("ima.swav", b"SWAV" + bytes(12) + b"DATA" + bytes(4) + le("BBHHHI", 2, 0, 32000, 0, 0, 2)
        + bytes(4) + b"\x91" * 4, pcm=le("hh", 1, 0) * 4)
b = bytearray(168)
b[:4] = b"BWAV"
b[14] = 2
for c in range(2):
    off = 16 + 76 * c
    b[off+4:off+16] = le("III", 32000, 4, 4)
    b[off+52:off+56] = le("I", 168 + c * 8)
fixture("a.bwav", b + planes, pcm=stereo)

for key, ext in [(b"FSTM", "bfstm"), (b"CSTM", "bcstm"), (b"RSTM", "brstm"),
                 (b"FWAV", "bfwav"), (b"CWAV", "bcwav"), (b"RWAV", "brwav")]:
    rev = key.startswith(b"R")
    wave = key.endswith(b"WAV")
    pack = le if key.startswith(b"C") else be
    b = bytearray(264)
    b[:4] = key
    b[4:6] = pack("H", 0xfeff)
    if rev:
        b[16:28] = pack("III", 64, 192, 256)
    else:
        b[16:18] = pack("H", 2)
        b[20:44] = pack("HHIIHHII", 0x7000 if wave else 0x4000, 0, 64, 192,
                         0x7001 if wave else 0x4002, 0, 256, 24)
    b[64:68] = b"HEAD" if key == b"RSTM" else b"INFO"
    b[256:260] = b"DATA"
    p = 72 if wave else 104
    b[p:p+4] = bytes([1, 1, 2, 0])
    b[p+4:p+8] = be("HH", 32000, 0) if rev else pack("I", 32000)
    b[p+8:p+16] = pack("II", 2, 4)
    if not wave:
        b[76:80] = pack("I", 32)
        if rev:
            b[p+16:p+20] = pack("I", 264)
        q = p + (4 if rev else 0)
        b[q+16:q+40] = pack("6I", 1, 8, 4, 8, 4, 8)
    elif rev:
        b[88:92] = be("I", 48)
        b[120:128] = be("II", 64, 80)
        b[152:156] = be("I", 8)
    else:
        b[92:96] = pack("I", 2)
        b[100:104] = pack("I", 40)
        b[108:112] = pack("I", 72)
        b[168:172] = pack("I", 8)
    fixture("a." + ext, b + pack("8h", *left, *right), pcm=stereo)

vector("v.wv", "wavpack", options=("-sample_fmt", "fltp"))
vector("w.wv", "wavpack", options=("-sample_fmt", "s32p"))
vector("x.adx", "adpcm_adx", 32000, 2, "0.256", pcm=True)


def cri(path):
    """What CRI's own decoder makes of an ADX: the scale is one more than written, which FFmpeg leaves out."""
    b = path.read_bytes()
    at, channels, (rate, total, cut) = struct.unpack(">H", b[2:4])[0] + 4, b[7], struct.unpack(">IIH", b[8:18])
    x, y = math.sqrt(2) - math.cos(2 * math.pi * cut / rate), math.sqrt(2) - 1
    c = (x - math.sqrt((x + y) * (x - y))) / y
    k = int(c * 8192), int(c * c * -4096)
    out = [[0, 0] for _ in range(channels)]
    for frame in range(0, total, 32):
        for one in out:
            scale = struct.unpack(">H", b[at:at + 2])[0] + 1
            for i in range(32):
                q = b[at + 2 + i // 2] >> (0 if i % 2 else 4) & 15
                # each part is cut by itself in version 3, which FFmpeg writes
                v = (q - 16 if q > 7 else q) * scale + (k[0] * one[-1] >> 12) + (k[1] * one[-2] >> 12)
                one.append(max(-32768, min(32767, v)))
            at += 18
    return struct.pack(f"<{total * channels}h", *(v for pair in zip(*(one[2:2 + total] for one in out)) for v in pair))


Path(root / "x.adx.pcm").write_bytes(cri(root / "x.adx"))
