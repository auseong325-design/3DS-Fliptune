#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Build standalone MP4/M4A vectors from mhas_vectors.py's generated WAVs.
Pass the Ittiam encoder, decoder and existing fixture directory. Writes a new
iso/ child. VERIFY names the application's codec_verify host executable.
"""
from pathlib import Path
import os, struct, subprocess as sp, sys, wave
from mhas_vectors import CASES, parity_packet


def u32(data, at):
    return int.from_bytes(data[at:at+4], "big")


def set32(data, at, value):
    return data[:at] + struct.pack(">I", value) + data[at+4:]


def flip(data, at, bit):
    return data[:at] + bytes([data[at] ^ bit]) + data[at+1:]


def checked(data, n):
    # The reference encoder writes one chunk per sample and a final mdat.
    # Add CRCs and repeated in-band configurations to a legitimate mhm1.
    sizes = data.index(b"stsz") + 16
    offsets = data.index(b"stco") + 12
    body = data.index(b"mdat") + 4
    prefix = bytearray(data[:body])
    assert u32(data, sizes-4) == u32(data, offsets-4) == n
    hdr = data[body:body+5+data[body+4]]
    assert hdr.startswith(b"\xc0\x01\xa5\x28")
    for i in range(n):
        start = u32(data, offsets+4*i)
        raw = data[start:start+u32(data, sizes+4*i)]
        if not i:
            raw = raw[len(hdr):]
        assert u32(raw, 0) >> 27 == 9
        frame = raw + parity_packet(raw[2:], 32 if i % 2 else 16)
        if raw[2] & 128:
            frame = hdr + parity_packet(hdr[5:], 16) + frame
        struct.pack_into(">I", prefix, sizes+4*i, len(frame))
        struct.pack_into(">I", prefix, offsets+4*i, len(prefix))
        prefix.extend(frame)
    struct.pack_into(">I", prefix, body-8, len(prefix)-body+8)
    return bytes(prefix)


def samples(path):
    with wave.open(str(path)) as f:
        assert (f.getnchannels(), f.getsampwidth()) == (2, 3)
        return f.getframerate(), f.readframes(f.getnframes())


def verify_file(verify, src, expected, starts):
    for at in starts:
        out = src.with_suffix(f".{at}.s32")
        p = sp.run([verify, src, out, str(at)], capture_output=True, timeout=45)
        assert p.returncode == 0 and b"Mpegh " in p.stderr and b"new_only=true" in p.stderr, (src, p.stderr)
        assert out.read_bytes() == expected[8*at:], (src, at)
        out.unlink()


def refuse(verify, src, payload, problem=None):
    src.write_bytes(payload)
    out = src.with_suffix(".s32")
    p = sp.run([verify, src, out], capture_output=True, timeout=20)
    assert p.returncode == 1 and (problem is None or problem in p.stderr), (src, p.stderr)
    out.unlink(missing_ok=True)


def run(encoder, decoder, verify, case, mode):
    name, ch, rate, bitrate, units = case
    framed = mode == 3
    tag, ext = ("mhm1", "mp4") if framed else ("mha1", "m4a")
    label = f"{name}-{tag}"
    src = Path(f"{label}.{ext}")
    ref = Path(f"{label}.ref24.wav")
    for tool, args in ((encoder, [f"-ifile:../{name}.wav", f"-ofile:{src}", f"-br:{bitrate}",
                                   f"-op_fmt:{mode}", f"-cicp:{ch}"]),
                       (decoder, [f"-ifile:{src}", f"-ofile:{ref}", "-pcmsz:24", "-cicp:2"])):
        proc = sp.run([tool, *args], capture_output=True, timeout=90, check=True)
        Path(f"{label}-{'enc' if tool == encoder else 'dec'}.log").write_bytes(proc.stdout+proc.stderr)
    hz, pcm = samples(ref)
    assert hz == rate and (hz, pcm) == samples(Path("..") / f"{name}.ref24.wav")
    frames = len(pcm)//6
    expected = bytearray(frames*8)
    for i in range(3):
        expected[1+i::4] = pcm[i::3]
    verify_file(verify, src, expected, (0, 1, frames//3, 2*frames//3+31, frames-37))
    p = sp.run([verify, src, label+".old"], env={**os.environ, "OLD_3DS":"1"}, capture_output=True, timeout=10)
    assert p.returncode == 1 and b"TooHeavy" in p.stderr, (label, p.stderr)

    data = src.read_bytes()
    desc = data.index(b"mhaC")
    sz = data.index(b"stsz")+16
    co = data.index(b"stco")+12
    first = u32(data, co)
    assert data[first-4:first] == b"mdat"
    last = u32(data, co+4*(units-1))
    start = first + (5 + data[first+4] + 2 if framed else 0)
    bad = {
        "config": flip(data, desc+5, 1),
        "version": flip(data, desc+4, 1),
        "layout": flip(data, desc+6, 64),
        "config-length": flip(data, desc+8, 1),
        "changed-index": set32(data, data.index(b"stsc")+20, 2),
        "multiple-entries": set32(data, data.index(b"stsd")+8, 2),
        "timing": set32(data, data.index(b"stts")+16, 512),
        "short": data[:-1],
        "offset": set32(data, co, len(data)),
        "late-offset": set32(data, co+4*(units-1), first-8),
        "outside-media": data[:first-4] + b"free" + data[first:],
        "truncated-box": set32(data, first-8, len(data)+10),
        "sample-count": set32(data, sz-4, units-1),
        "chunk-count": set32(data, data.index(b"stsc")+8, 2),
        "zero-size": set32(data, sz, 0),
        "limit": set32(data, sz, 2048),
        "dependent": flip(data, start, 128),
        "late-time-domain": flip(data, last+(2 if framed else 0), 64),
        "fragmented": data.replace(b"edts", b"mvex", 1),
        "edit": set32(data, data.index(b"elst")+16, 987),
    }
    absent = data[:desc] + b"free" + data[desc+4:]
    if framed:
        variant = Path(label+"-inband.m4a")
        variant.write_bytes(absent)
        verify_file(verify, variant, expected, (0, frames//2))
        tagged = checked(absent, units)
        variant = Path(label+"-crc.mp4")
        variant.write_bytes(tagged)
        verify_file(verify, variant, expected, (0, 2*frames//3))
        bad["changed-config"] = flip(data, first+5, 1)
        bad["different-label"] = flip(data, start-2, 8)
        bad["extra-frame"] = set32(data, sz, u32(data, sz)+1)
        bad["late-crc"] = flip(tagged, len(tagged)-1, 1)
    else:
        bad["no-config"] = absent
    for problem, payload in bad.items():
        err = {"late-crc": b"MHAS CRC", "late-time-domain": b"time-domain", "limit": b"TooHeavy"}.get(problem)
        refuse(verify, Path(f"{label}-{problem}.{ext}"), payload, err)
    print(label, "exact", 9 if framed else 5, "old refused, invalid refused", len(bad), flush=True)


def main():
    encoder, decoder, fixtures = [Path(p).resolve(strict=True) for p in sys.argv[1:4]]
    verify = Path(os.environ["VERIFY"]).resolve(strict=True)
    out = fixtures/"iso"
    out.mkdir(exist_ok=False)
    os.chdir(out)
    for case in CASES:
        for mode in (2, 3):
            run(encoder, decoder, verify, case, mode)


if __name__ == "__main__":
    main()
