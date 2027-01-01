#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check local MPEG-H LC with generated noise, isolated impulses and silence.
Supply the upstream impeghe_testbench and impeghd_testbench executable paths,
then a fresh directory. VERIFY optionally names the ft-codec codec_verify example.
FT_MHAS_FIXTURES can point at the result for the Rust decoder tests.
"""
from pathlib import Path
import os, random, struct, subprocess as sp, sys, wave

CASES = (
    ("pulse", 1, 48000, 32000, 72),
    ("two", 2, 48000, 128000, 72),
    ("wide", 2, 48000, 256000, 72),
    ("six", 6, 48000, 384000, 72),
    ("cd", 2, 44100, 128000, 72),
    ("longone", 1, 48000, 64000, 630),
    ("longtwo", 2, 48000, 128000, 630),
    ("longsix", 6, 48000, 384000, 630),
    ("longcd", 2, 44100, 192000, 630),
)


def pcm_source(name, channels, rate, units):
    rng = random.Random(6325 + channels)
    source = Path(name + ".wav")
    with wave.open(str(source), "wb") as w:
        w.setparams((channels, 2, rate, 0, "NONE", "not compressed"))
        for unit in range(units):
            block = bytearray()
            for i in range(unit * 1024, (unit + 1) * 1024):
                for j in range(channels):
                    sample = 0
                    if name != "pulse" and i % 16000 < 14200:
                        sample = rng.randrange(-6500, 6501)
                    if i in (17 + j * 500, 36037 + j * 424, 51030 + j * 150):
                        sample = 25000
                    block.extend(struct.pack("<h", sample))
            w.writeframesraw(block)
    return source


def parity_packet(body, width):
    rem = (1 << width) - 1
    poly = (1 << width) | {16: 0x8021, 32: 0x04C11DB7}[width]
    for b in body:
        rem ^= b << (width - 8)
        for _ in range(8):
            rem <<= 1
            if rem & (1 << width):
                rem ^= poly
    tag = 0x48 if width == 16 else 0x68
    return bytes([0xe0, tag, width // 8]) + rem.to_bytes(width // 8, "big")


def protected(data):
    # The reference encoder's default CLI emits a sync, a configuration
    # and label-1 frames. Add a fresh sync/config at every independent frame
    # and alternate packet CRC widths using a separate polynomial divider.
    at = 3
    result = bytearray(data[:at])
    config = frames = None
    while at < len(data):
        h = int.from_bytes(data[at:at+2], "big")
        nxt = at + 2 + (h & 2047)
        body = data[at+2:nxt]
        assert nxt <= len(data) and h >> 11 in (5, 9)
        if h >> 11 == 5:
            assert config is None
            config = data[at:nxt] + parity_packet(body, 16)
            frames = 0
            result.extend(config)
        else:
            if frames and body[0] & 128:
                result.extend(data[:3] + config)
            result.extend(data[at:nxt])
            result.extend(parity_packet(body, 32 if frames % 2 == 0 else 16))
            frames += 1
        at = nxt
    return bytes(result)


def expect_error(verify, name, payload):
    source, out = Path(name + ".mhas"), Path(name + ".s32")
    source.write_bytes(payload)
    p = sp.run([verify, source, out], capture_output=True, timeout=10)
    assert p.returncode == 1, (name, p.stderr)
    return p.stderr


def run(encoder, decoder, verify, case):
    name, channels, rate, bitrate, units = case
    source = pcm_source(name, channels, rate, units)
    stream = Path(name + ".mhas")
    ref = Path(name + ".ref24.wav")
    for tool, args in ((encoder, [f"-ifile:{source}", f"-ofile:{stream}", f"-br:{bitrate}",
                                  "-op_fmt:1", f"-cicp:{channels}"]),
                       (decoder, [f"-ifile:{stream}", f"-ofile:{ref}", "-pcmsz:24", "-cicp:2"])):
        p = sp.run([tool, *args], capture_output=True, timeout=60, check=True)
        Path(f"{name}-{tool.name}-{'enc' if tool == encoder else 'dec'}.log").write_bytes(p.stdout + p.stderr)
    with wave.open(str(ref), "rb") as w:
        assert (w.getnchannels(), w.getsampwidth(), w.getframerate()) == (2, 3, rate)
        length = w.getnframes()
        assert length == units * 1024 - (496 if rate == 48000 else 256)
        raw = w.readframes(length)
    assert any(raw), name
    if not verify:
        return
    # Pack signed little-endian 24-bit values into the application's Q31 samples.
    expected = bytearray(length * 8)
    for channel_byte in range(3):
        expected[1+channel_byte::4] = raw[channel_byte::3]
    data = stream.read_bytes()
    checked = protected(data)
    tagged = Path(name + "-checked.mha")
    tagged.write_bytes(checked)
    for src, starts in [(stream, [0, 1, length // 3, 2 * length // 3 + 31, length - 37]),
                        (tagged, [0, 2 * length // 3])]:
        for seek in starts:
            out = Path(f"{src.stem}-{seek}.s32")
            p = sp.run([verify, src, out, str(seek)], capture_output=True, timeout=45)
            assert p.returncode == 0 and b"Mpegh " in p.stderr, (name, seek, p.stderr)
            assert out.read_bytes() == expected[8*seek:], (src, seek)
    p = sp.run([verify, stream, name + ".old"], env={**os.environ, "OLD_3DS":"1"},
               capture_output=True, timeout=15)
    assert p.returncode == 1 and b"TooHeavy" in p.stderr, (name,p.stderr)
    pos = data[4] + 5
    last = pos
    for _ in range(units - 1):
        last += 2 + (int.from_bytes(data[last:last+2], "big") & 2047)
    broken = checked[:-1] + bytes([checked[-1] ^ 1])
    assert b"MHAS CRC" in expect_error(verify, name + "-late-crc", broken)
    late_td = data[:last+2] + bytes([data[last+2] | 64]) + data[last+3:]
    assert b"time-domain" in expect_error(verify, name + "-late-td", late_td)
    for label, fail in {
        "profile": data[:5] + b"\x0f" + data[6:],
        "scene": data[:pos] + b"\x68\x01\x80" + data[pos:],
        "crc": data[:pos] + b"\xe0\x48\x02\x00\x00" + data[pos:],
        "prefix-crc": data[:3] + parity_packet(data[5:pos], 16) + data[3:],
        "global-crc": data[:pos] + b"\xe1\x08\x03\x01\x00\x00" + data[pos:],
        "wrong-label": data[:pos] + bytes([data[pos] ^ 8]) + data[pos+1:],
        "not-independent": data[:pos+2] + bytes([data[pos+2] & 127]) + data[pos+3:],
        "time-domain": data[:pos+2] + bytes([data[pos+2] | 64]) + data[pos+3:],
        "too-long": data[:pos] + b"\x4f\xfe" + data[pos+2:],
        "truncated": data[:-1],
    }.items():
        expect_error(verify, name + "-" + label, fail)
    print(name, "7 exact 24-bit starts with/without CRC, old hardware and 12 invalid inputs refused", flush=True)


def main():
    encoder, decoder = [Path(a).resolve(strict=True) for a in sys.argv[1:3]]
    verify = Path(os.environ["VERIFY"]).resolve(strict=True) if os.getenv("VERIFY") else None
    out = Path(sys.argv[3])
    out.mkdir(exist_ok=False)
    os.chdir(out)
    for case in CASES:
        run(encoder, decoder, verify, case)


if __name__ == "__main__":
    main()
