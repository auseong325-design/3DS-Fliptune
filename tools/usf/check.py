# SPDX-License-Identifier: GPL-3.0-only
"""Verify the Fliptune renderer with generated USF files, with optional ARM cross-checks."""
import argparse
from array import array
from pathlib import Path
from struct import pack, unpack
import subprocess
import sys
from tempfile import TemporaryDirectory

from fixtures import SEED, suite, words

USF = 10
FULL_PCM = 0xFFFFFFFF
MIB = 1 << 20
MAX_FRAME_MS = 10000   # Longer examples check metadata without rendering hours of data.


def run(*args, packet=None, code=0):
    result = subprocess.run(list(map(str, args)), input=packet, capture_output=True, timeout=40)
    if result.returncode != code:
        raise AssertionError((args, result.returncode, result.stderr[:500], result.stdout[:120]))
    return result


def check_pcm(label, pcm, reference):
    if pcm == reference:
        return
    assert len(pcm) == len(reference), (label, "frames", len(pcm) // 8, len(reference) // 8)
    for i, (actual, expected) in enumerate(zip(memoryview(pcm).cast("i"), memoryview(reference).cast("i"))):
        if actual != expected:
            raise AssertionError((label, "frame", i // 2, "LR"[i % 2], actual, expected))


def samples(s):
    """Expected samples from the equations, independent of the emulator."""
    def ramp(i):
        phase = s.step * (i + 1) + (SEED if s.sparse else 0)
        a = (((phase + 32768) & 65535) - 32768) >> s.shift
        b = (((phase * 2 + 32768) & 65535) - 32768) >> s.shift
        return a, b

    filters = [0] * s.filters
    out = array("i")
    for i in range(s.frames):
        if s.voices:
            k = i % 256 + 1
            left = (k // s.voices) * s.voices
            right = (-k // s.voices) * s.voices
        elif s.shape == "vector":
            left = right = (i % 512 - 255) * 8
        elif s.shape == "dma":
            k = i % 512
            if 128 <= k < 256:
                left = right = 0
            elif k >= 448:
                left, right = -500 - (k - 448), 1001 + (k - 448)
            else:
                left, right = k * 23 % 4096 - 2048, k * 19 % 4096 - 2048
        elif s.shape in ("fifo", "burst"):
            left, right = (64, 32) if s.shape == "burst" and 512 <= i < 1024 else (96, 48)
        elif s.shape == "switch" and i >= 512:
            left, right = ramp(512 + 2 * (i - 512))
        elif s.shape == "slow" and i >= 512:
            k = 512 + (i - 512) // 2
            a, b = ramp(k)
            c, d = ramp(k + i % 2)
            out.extend(((a + c) * 32768, (b + d) * 32768))
            continue
        else:
            left, right = ramp(i)
            for j, previous in enumerate(filters):
                filters[j] = right = previous + ((right - previous) >> 2)
        for sample in (left, right):
            q = max(-2147483648, min(2147483647, sample * s.gain * 16))
            if i > s.body:
                distance = (s.frames - i) * 65536 // (s.frames - s.body)
                q = (q * (distance ** 2 // 2)) >> 31
            out.append(q)
    return out


def converted(native, samples, rate):
    # Absolute source coordinates for each output frame, including a possible
    # final hold shorter than one input sample. Q30 interpolation in render.c.
    if native == rate:
        return samples.tobytes()
    n = len(samples) // 2
    dst = array("i")
    inv = (1 << 44) // rate
    for t in range((n * rate + native - 1) // native):
        i, remainder = divmod(t * native, rate)
        j = min(i + 1, n - 1)
        weight = (remainder * inv) >> 14
        for ch in (0, 1):
            a = samples[i * 2 + ch]
            b = samples[j * 2 + ch]
            dst.append(a + ((b - a) * weight >> 30))
    return dst.tobytes()


def packet(file, rate):
    data = file.read_bytes()
    side = sorted(file.parent.glob("*.usflib"))
    msg = words(USF, len(data), rate, FULL_PCM, len(side)) + data
    for lib in side:
        name = lib.name.encode()
        blob = lib.read_bytes()
        assert len(name) < 32
        msg += pack("<32sI", name, len(blob)) + blob
    return msg


def values(line):
    return dict(pair.split("=", 1) for pair in line.split())


def info(decode, file, spec):
    lines = run(decode, "info", file).stdout.decode().splitlines()
    header = values(lines[0])
    assert header["codec"] == "USF" and header["channels"] == "2", (file, header)
    assert int(header["rate"]) == spec.rate and int(header["frames"]) == spec.frames, (file, header)
    tags = dict(line.split("=", 1) for line in lines[1:])
    assert tags["songs"] == "1"
    if file.stem in ("Alpha", "Bravo", "Charlie", "nested"):
        expected = ("한글 Δ", "USF Overlays") if file.stem == "nested" else (file.stem, "USF Signals")
        assert (tags["title"], tags["album"]) == expected and tags["artist"] == "Fliptune QA", (file, tags)


def render(decode, file, spec, pcm, output):
    reference = array("i", (min(32767, (v + 32768) >> 16) << 16 for v in pcm)).tobytes()
    run(decode, "raw", file, output)
    check_pcm((file, "native"), output.read_bytes(), reference)
    # Explicit boundary positions complement 24 deterministic random steps
    # that exercise repeated rewinds on the very same decoder.
    for at in (min(spec.frames - 1, 511), spec.frames - 1, spec.frames + 7):
        run(decode, "seek", file, at, 257, output)
        check_pcm((file, "seek", at), output.read_bytes(), reference[at * 8:(at + 257) * 8])
    stats = values(run(decode, "stress", file, 10).stdout.decode())
    assert int(stats["frames"]) == spec.frames and int(stats["compared"]) > 0, (file, stats)
    assert int(stats["moved"]) == 0 and float(stats["worst"]) == float(stats["ratio"]) == 0, (file, stats)


def guard(decode, file, budget=0, stage="run", fault=0, rate=32728, reopen=None):
    extra = [reopen] if reopen else []
    result = run(decode, "guard", file, budget, stage, fault, rate, *extra)
    rows = [{k: int(v) for k, v in values(line).items()} for line in result.stdout.decode().splitlines()]
    assert len(rows) == 1 + len(extra)
    for row in rows:
        assert row["live"] == 0 and row["peak"] <= 48 * MIB, (file, row)
    if reopen:
        assert healthy(rows[1]), (file, reopen, rows[1])
    return rows[0]


def healthy(t):
    return (t["opened"], t["first"], t["seek"], t["back"], t["after"], t["stopped"]) == (1, 4096, 0, 0, 512, 0)


def interruptions(decode, folder):
    good = folder / "good"
    a, b = good / "Alpha.usf", good / "Bravo.miniusf"
    for rate in (32006, 32728, 48000):
        for stage in ("open", "read", "partial", "seek"):
            t = guard(decode, a, stage=stage, rate=rate, reopen=b)
            assert t["stopped"] and t["opened"] == (stage != "open"), (stage, rate, t)
            if stage != "open":
                assert t["after"] == -1, (stage, t)
            if stage == "seek":
                assert t["first"] == 4096 and t["seek"] == -1, t
            if stage in ("read", "partial"):
                assert t["first"] == -1 and (t["mark"] > 0) == (stage == "partial"), t
        t = guard(decode, b, stage="resume", rate=rate)
        assert healthy(t) and 4096 < t["mark"] < 4 * rate, t
        for stage in ("run", "jump"):
            t = guard(decode, folder / "stall.usf", stage=stage, rate=rate, reopen=b)
            assert t["opened"] and t["after"] == -1 and t["stopped"] == 0, t
            assert t["first" if stage == "run" else "seek"] == -1, t
    for budget in (1, 8192, 8 * MIB):
        t = guard(decode, a, budget=budget, reopen=b)
        assert not t["opened"] and t["why"] == 1 and t["peak"] <= budget, t
    t = guard(decode, good / "split.usf", stage="load", reopen=b)
    assert not t["opened"] and t["stopped"] and t["peak"] > MIB, t
    t = guard(decode, folder / "many-pages.usf", reopen=b)
    assert not t["opened"] and t["why"] == 1, t
    print(f"Over-budget cartridge rejected at {t['peak']} bytes, next song played")
    faults = peak = 0
    for name in ("nested.miniusf", "dma.usf", "voices.usf"):
        file = good / name
        ok = guard(decode, file)
        assert healthy(ok), (file, ok)
        peak = max(peak, ok["peak"])
        for kth in range(1, ok["allocations"] + 1):
            t = guard(decode, file, fault=kth, reopen=a)
            assert t["allocations"] >= kth and not healthy(t), (file, kth, t)
            if not t["opened"]:
                assert t["why"] == 1, (file, kth, t)
            faults += 1
    print(f"{faults} allocation failures, 3 memory limits, interruption and recovery at 3 rates, peak {peak} bytes")


def verify(args, folder):
    cases, errors = suite(folder)
    good = folder / "good"
    qemu = [args.qemu, "-cpu", "arm11mpcore", args.arm_test]
    count = frames = q31_frames = peak = 0
    for name, spec in cases.items():
        file = good / name
        info(args.decode, file, spec)
        long_track = spec.duration > MAX_FRAME_MS
        if long_track and not (args.long and name == "defaults.usf"):
            continue
        pcm = samples(spec)
        if not long_track:
            render(args.decode, file, spec, pcm, folder / "native.pcm")
            frames += spec.frames
            count += 1
        if args.host_test or args.arm_test:
            for rate in ([32728] if long_track else [spec.rate, 32728, 48000]):
                output = converted(spec.rate, pcm, rate)
                message = packet(file, rate)
                q31_frames += len(output) // 8
                if args.host_test:
                    check_pcm((file, "host", rate), run(args.host_test, packet=message).stdout, output)
                if args.arm_test:
                    result = run(*qemu, packet=message)
                    check_pcm((file, "ARM", rate), result.stdout, output)
                    used, actual = unpack("<II", result.stderr)
                    assert 0 < used <= 52 * MIB and actual == len(output) // 8, (file, rate, used, actual)
                    peak = max(peak, used)
        print(f"{name} {spec.rate} Hz, {spec.frames} stereo frames", flush=True)
    for name in errors:
        file = folder / "bad" / name
        t = guard(args.decode, file, reopen=good / "Alpha.usf")
        assert not t["opened"], (file, t)
        expected = 2 if name == "missing.miniusf" else 3 if name in ("version.usf", "wrong-lib.miniusf") else 0
        assert t["why"] == expected, (file, t)
        if args.arm_test:
            run(*qemu, packet=packet(file, 32728), code=2)
    interruptions(args.decode, folder)
    print(f"{len(cases)} metadata, {count} full tracks ({frames} native frames), {24 * count} repeated seeks, "
          f"{len(errors)} rejected inputs, {q31_frames} Q31 frames per test binary, ARM peak heap {peak} bytes")


if __name__ == "__main__":
    if not __debug__ or sys.byteorder != "little":
        sys.exit("Use a little-endian host with Python assertions enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("decode", help="host codec/render/decode executable")
    parser.add_argument("--host-test", help="host codec/render/test executable")
    parser.add_argument("--arm-test", help="ARM codec/render/test executable")
    parser.add_argument("--qemu", default="qemu-arm", help="qemu-arm path for --arm-test")
    parser.add_argument("--long", action="store_true", help="check all 158 s of the untagged file at 32728 Hz")
    options = parser.parse_args()
    if options.long and not (options.host_test or options.arm_test):
        parser.error("--long needs --host-test or --arm-test")
    with TemporaryDirectory(prefix="fliptune-usf-") as folder:
        verify(options, Path(folder))
