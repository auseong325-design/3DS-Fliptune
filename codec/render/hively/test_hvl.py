# SPDX-License-Identifier: GPL-3.0-only
"""Exercise AHX and HVL via codec/render/decode. Give an existing host or ASan executable.

The synthetic fixtures and reference checksums are shared with the DS/DSi
test_hvl.py. Everything is generated in a temporary folder. No downloaded
modules or external instruments are needed.
"""
import argparse
import re
import struct
import subprocess
import tempfile
import zlib
from pathlib import Path


def instrument(hvl, commands, length=3, speed=1, envelope=(1, 64, 1, 64, 255, 1, 64),
               vibrato=(0, 0, 0), width=(8, 48, 3), filt=(7, 54, 5)):
    """Command = (wave, base note, fx, value, fx2, value2, fixed)."""
    out = bytearray([64, length | ((filt[2] & 31) << 3), *envelope, 0, 0, 0,
                     filt[0] | ((filt[2] & 32) << 2), *vibrato, *width, filt[1], speed, len(commands)])
    for command in commands:
        wave, note, a, x, b, y, fixed = (*command, *([0] * (7 - len(command))))
        note |= fixed << 6
        if hvl:
            out.extend([a, (b << 3) | wave, note, x, y])
        else:
            code = {12: 6, 15: 7}
            out.extend([(code.get(b, b) << 5) | (code.get(a, a) << 2) | (wave >> 1),
                        ((wave & 1) << 7) | note, x, y])
    return out


def module(hvl, tracks, instruments, positions=None, subs=(), rows=8, speed=1,
           version=None, restart=0, skip_zero=True, title=b"Test oscillator", stereo=2, gain=76):
    """Track = {row: (note, instrument, fx, value, fx2, value2)}."""
    positions = positions or [[1, 0, 0, 0]]
    channels = len(positions[0])
    if version is None:
        version = 1 if hvl else 2
    head = bytearray(b"HVL" if hvl else b"THX")
    head.extend([version, 0, 0])
    head.extend(struct.pack(">HHBBBB", (skip_zero << 15) | ((speed - 1) << 13) | len(positions),
                            ((channels - 4) << 10) | restart, rows, len(tracks) - 1 + skip_zero,
                            len(instruments), len(subs)))
    if hvl:
        head.extend([gain, stereo])
    for pos in subs:
        head.extend(struct.pack(">H", pos))
    for position in positions:
        for index in position:
            track, transpose = index if isinstance(index, tuple) else (index, 0)
            head.extend([track, transpose & 255])
    for track in tracks:
        for i in range(rows):
            if hvl and i not in track:
                head.append(63)
                continue
            r = track.get(i, ())
            note, ins, a, x, b, y = (*r, *([0] * (6 - len(r))))
            if hvl:
                head.extend([note, ins, (a << 4) | b, x, y])
            else:
                head.extend([(note << 2) | (ins >> 4), ((ins & 15) << 4) | a, x])
    for ins in instruments:
        head.extend(ins)
    struct.pack_into(">H", head, 4, len(head))
    return bytes(head) + title + b"\0" + b"osc\0" * len(instruments)


def tone(hvl, **kwargs):
    events = {0: (37, 1), 7: (0, 0, 15, 0)}
    return module(hvl, [events], [instrument(hvl, [(1, 1)])], **kwargs)


def effects(hvl):
    """Independent fixed test tones, filter/pulse sweeps and noise."""
    tracks = [
        {0: (37, 1, 15, 5, 7, 128), 1: (0, 0, 10, 2), 2: (39, 0, 3, 3),
         3: (0, 0, 5, 16), 4: (0, 0, 14, 0x13), 6: (37, 1, 14, 0xd2),
         8: (0, 0, 4, 0x53), 10: (0, 0, 14, 0xc3), 12: (37, 1, 9, 0x19)},
        {0: (29, 2, 7, 127), 3: (0, 0, 1, 2), 4: (0, 0, 2, 2),
         6: (0, 0, 12, 38), 8: (0, 0, 14, 0x47), 11: (0, 0, 14, 0xb7)},
        {0: (25, 3), 5: (25, 3, 4, 19), 9: (25, 3, 14, 0xd1)},
        {0: (40, 4), 5: (40, 4, 12, 0xb0), 8: (40, 4, 14, 0x25)}]
    instruments = [
        instrument(hvl, [(3, 1, 3, 24, 4, 0x11), (0, 0, 0, 16)], length=4, vibrato=(2, 0xa4, 3)),
        instrument(hvl, [(2, 1, 0, 54), (0, 0, 1, 3), (0, 0, 2, 1), (0, 0, 5, 1)],
                   length=5, speed=3, envelope=(3, 64, 7, 38, 53, 8, 0)),
        instrument(hvl, [(4, 1, 0, 13, 4, 0x10)], length=2, envelope=(1, 35, 2, 18, 11, 8, 0)),
        instrument(hvl, [(1, 1, 7, 0x81, 9, 35), (0, 0, 8, 25), (0, 0, 7, 0), (0, 0, 5, 0)]
                   if hvl else [(1, 1, 12, 0x75), (2, 1, 15, 2), (0, 0, 5, 0)], speed=4)]
    return module(hvl, tracks, instruments, positions=[[1, 2, 3, 4], [(1, -2), 2, 3, 4]],
                  rows=16, speed=3, subs=(1,), title=b"AHX/HVL mix test")


def wide(channels, speed, positions=1):
    ins = instrument(True, [(3, 1, 3, 32, 4, 0x11), (0, 0, 7, 35, 5, 1)],
                     length=5, filt=(1, 63, 0))
    events = {0: (37, 1)}
    if positions == 1:
        events[5] = (0, 0, 15, 0)
    return module(True, [events], [ins], positions=[[1] * channels] * positions, speed=speed)


# CRCs of interleaved s16 samples from the upstream BSD replayer on effects().
# The reference calls hvl_play_irq and hvl_mixchunk with a carried fraction
# of a sample. No rounded-down frame duration or Fliptune fade in these CRCs.
REFERENCE = {
    (47605, False): (0xfb8d9e75, 0x7d5474ec), (32728, False): (0x8a70d261, 0x1f4707e9),
    (47605, True): (0x67b4e403, 0x381c7b42), (32728, True): (0xa1a3fbf1, 0xf03fd206),
}


def verify(tool, folder):
    output = folder / "test.raw"

    def run(*args, expected=0):
        proc = subprocess.run([tool, *args], capture_output=True, text=True, timeout=20)
        if proc.returncode != expected:
            raise AssertionError(f"{args} exited {proc.returncode}, expected {expected}: {proc.stderr[-500:]}")
        return dict(re.findall(r"(\w+)=(\S*)", proc.stdout))

    def read(name, frames):
        run("raw", name, output)
        pcm = output.read_bytes()
        assert len(pcm) == frames * 8 and any(pcm), (name, len(pcm), frames)
        return pcm

    def seek(name):
        r = run("stress", name, "16")
        assert float(r["worst"]) == int(r["moved"]) == 0 and int(r["compared"]) > 50000, r

    for hvl in (False, True):
        path = folder / ("test.hvl" if hvl else "test.ahx")
        for version in range(2 if hvl else 3):
            speed = 4 if hvl else version + 1
            path.write_bytes(tone(hvl, version=version, speed=speed))
            fields = run("probe", path)
            rate = int(fields["rate"])
            assert fields["codec"] == ("HVL" if hvl else "AHX") and fields["channels"] == "2", fields
            assert fields["songs"] == "1" and fields["loops"] == "0", fields
            assert int(fields["frames"]) == 42 * rate // (50 * speed), fields
            read(path, int(fields["frames"]))

        data = effects(hvl)
        # Borrowed input can carry metadata beyond the DS loader's 80 KiB buffer.
        path.write_bytes(data + bytes(96 * 1024))
        assert run("probe", path)["songs"] == "2"
        path.write_bytes(data)
        for song, ticks in enumerate((320, 240), 1):
            name = str(path) + ("*2" if song == 2 else "")
            fields = run("probe", name)
            rate = int(fields["rate"])
            assert fields["track"] == str(song) and fields["songs"] == "2" and fields["loops"] == "1", fields
            body = ticks * rate // 150
            frames = body + rate * 8
            assert int(fields["frames"]) == frames, fields
            pcm = read(name, frames)
            # decode stores each signed 16-bit sample in the upper half of a little-endian Q31 word.
            samples = bytearray(body * 4)
            samples[::2], samples[1::2] = pcm[2:8*body:4], pcm[3:8*body:4]
            crc = zlib.crc32(samples)
            assert crc == REFERENCE[rate, hvl][song - 1], (name, rate, hex(crc))
            assert not any(pcm[-8:]), name
            seek(name)
        run("info", str(path) + "*3", expected=2)
        title = int.from_bytes(data[4:6], "big")
        for broken in (data[:title], data[:title + 1], data[:3] + b"\xff" + data[4:],
                       data[:10] + b"\x41" + data[11:], tone(hvl, subs=(1,)), tone(hvl, restart=1)):
            path.write_bytes(broken)
            run("probe", path, expected=2)

    for speed in range(1, 5):
        path.write_bytes(wide(16, speed))
        fields = run("info", path)
        assert int(fields["frames"]) == 30 * int(fields["rate"]) // (50 * speed), fields
        read(path, int(fields["frames"]))
        path.write_bytes(wide(17, speed))
        run("info", path, expected=2)
    # Fill the optional seek history and rewind across multiple snapshots.
    path.write_bytes(wide(16, 4, positions=32))
    seek(path)


def suite_check():
    from common import SAN
    with tempfile.TemporaryDirectory() as work:
        verify(Path(SAN).resolve(strict=True), Path(work))
    return "effect PCM, seek, limits, subsongs and damaged modules"


def cases():
    return [("AHX and HVL", suite_check)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("decode", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        verify(args.decode.resolve(strict=True), Path(work))
    print("AHX/HVL: versions, timing, subsongs, effect PCM, seeking, bounds and invalid files passed")
