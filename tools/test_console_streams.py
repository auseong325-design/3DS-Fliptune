# SPDX-License-Identifier: MIT
"""Compare 37 synthetic DS/DSi console files with an existing 3DS host record reader.

Requires Python 3, NumPy and the DS test sources. No toolchain or device is used.
    python3 tools/test_console_streams.py --ds-formats PATH --fixtures-only
    python3 tools/test_console_streams.py --ds-formats PATH --record PATH/record

The DS directory supplies test_more_streams.py and its two sibling modules. Only
samples() and the in-memory fixture builders are used. A comparison checks the
whole signed PCM16 stream, the 3DS loop/fade policy and fresh seeks to suffixes.
"""
import argparse
from contextlib import nullcontext
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


def sources(folder):
    for base in (folder, folder / "player/tests/formats", folder / "src/player/tests/formats"):
        if all((base / name).is_file() for name in ("test_more_streams.py", "test_stream.py", "common.py")):
            sys.path.insert(0, str(base))
            try:
                import test_more_streams
                return test_more_streams
            finally:
                sys.path.pop(0)
    raise ValueError(f"cannot find test_more_streams.py and its helpers in {folder}")


def ps_adpcm(raw):
    """Only PS ADPCM differs. DS rounds and clips the predictor history.
    The 3DS uses an arithmetic shift and clips the output to signed 16 bits.
    """
    previous = before = 0
    out = []
    for pos in range(0, len(raw), 16):
        head, flags = raw[pos:pos + 2]
        a, b = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)][head >> 4]
        shift = head & 15
        if shift > 12:
            shift = 9
        for i in range(28):
            nibble = (raw[pos + 2 + i // 2] >> (4 * (i % 2))) & 15
            signed = nibble - 16 if nibble >= 8 else nibble
            v = (signed * 4096 >> shift) + ((a * previous + b * before) >> 6)
            if flags & 15 == 7:
                v = 0
            previous, before = max(-2**31, min(2**31 - 1, v)), previous
            out.append(max(-32768, min(32767, v)))
    return out


def fixture(ds, make):
    import numpy as np

    # Keep the pre-interleave planes from this exact invocation of the builder.
    # DS returns just the first KTSS track. Check the other voices as well.
    with patch.object(ds, "psx", wraps=ds.psx) as ps, patch.object(ds, "material", wraps=ds.material) as material:
        raw, pcm, loop = make()
    if not raw or pcm.ndim != 2 or not len(pcm) or pcm.shape[1] not in (1, 2):
        raise ValueError("invalid fixture dimensions")
    if loop and not 0 <= loop[0] < loop[1] <= len(pcm):
        raise ValueError(f"invalid fixture loop {loop}")
    tracks = [pcm]
    if ps.called:
        # Only the fixture's PS decoder invokes psx(). Do not apply any error
        # tolerance to PS audio or to other codecs sharing the same extension.
        planes = [ps_adpcm(call.args[0]) for call in ps.call_args_list[:pcm.shape[1]]]
        tracks = [np.asarray(planes).T[:len(pcm)]]
    elif raw.startswith(b"KTSS"):
        count, channels = raw[40:42]
        if not count or channels != pcm.shape[1] or material.call_count != 1:
            raise ValueError("unexpected KTSS track layout")
        call = material.call_args
        full = ds.material(*call.args, **call.kwargs)[1]
        if not np.array_equal(pcm, full[:, :channels]):
            raise ValueError("KTSS first track differs from its source")
        tracks = np.split(full, count, axis=1)
    for t in tracks:
        if t.shape != pcm.shape or t.min() < -32768 or t.max() > 32767:
            raise ValueError("bad fixture samples")
    return raw, tracks, loop, ps.called


def playback(pcm, loop, rate):
    import numpy as np

    # Match stream/repeat.rs. The 3DS plays the marked region twice, then
    # repeats it under an eight-second linear fade with a 47-bit gain step.
    if not loop:
        return pcm.astype("<i2")
    start, end = loop
    period = end - start
    fade = end + period
    span = rate * 8
    at = np.arange(fade + span, dtype=np.int64)
    frames = np.where(at < end, at, start + (at - end) % period)
    out = pcm[frames].astype(np.int64)
    step = ((1 << 47) + span - 1) // span
    gain = (np.arange(span, 0, -1, dtype=np.int64) * step) >> 32
    out[fade:] = (out[fade:] * gain[:, None]) >> 15
    return out.astype("<i2")


def compare(reader, path, track, count, expected, loop):
    import numpy as np

    name = str(path) + (f"*{track}" if track > 1 else "")
    frames = len(expected)
    positions = {0, 113, 2137, frames - 1, frames}
    if loop:
        start, end = loop
        positions.update((start, end - 1, end + 3, end + (end - start) + 103))
    for at in sorted(n for n in positions if 0 <= n <= frames):
        result = subprocess.run([reader, name, str(at)], capture_output=True, timeout=15)
        context = f"track {track}, seek {at}"
        if result.returncode:
            error = result.stderr.decode(errors="replace").strip()
            raise ValueError(f"{context}, reader exited {result.returncode}: {error[:280]}")
        pieces = count if count > 1 else 0
        if f"{pieces} pieces".encode() not in result.stderr.splitlines():
            raise ValueError(f"{context}, expected {pieces} pieces, got {result.stderr[:120]!r}")
        want = expected[at:]
        if len(result.stdout) != want.nbytes:
            raise ValueError(f"{context}, {len(result.stdout)} bytes, expected {want.nbytes}")
        got = np.frombuffer(result.stdout, "<i2").reshape(want.shape)
        if not np.array_equal(got, want):
            row, ch = np.argwhere(got != want)[0]
            raise ValueError(f"{context}, frame {at + row}, channel {ch}: {got[row, ch]} != {want[row, ch]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ds-formats", required=True, type=Path, help="DS source root or player/tests/formats directory")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--fixtures-only", action="store_true", help="validate generated references without a reader")
    mode.add_argument("--record", type=Path, help="existing ft-media examples/record executable")
    args = parser.parse_args()
    reader = args.record.resolve() if args.record else None
    if reader and not reader.is_file():
        parser.error(f"missing reader {reader}")
    sys.dont_write_bytecode = True
    try:
        ds = sources(args.ds_formats.resolve())
    except (ImportError, ValueError) as exc:
        parser.error(str(exc))
    cases = ds.samples()
    if len(cases) != 37 or len({name for name, _ in cases}) != 37:
        parser.error("expected the 37 distinct test_more_streams fixtures")
    failures = voices = ps_files = 0
    with (TemporaryDirectory(prefix="ft-streams-") if reader else nullcontext(".")) as directory:
        for name, make in cases:
            try:
                if name != Path(name).name:
                    raise ValueError("expected a filename")
                raw, tracks, loop, ps = fixture(ds, make)
                ps_files += int(ps)
                voices += len(tracks)
                path = Path(directory) / name
                if reader:
                    path.write_bytes(raw)
                for i, pcm in enumerate(tracks, 1):
                    expected = playback(pcm, loop, ds.RATE)
                    if reader:
                        compare(reader, path, i, len(tracks), expected, loop)
                print(f"ok {name} (tracks={len(tracks)}, frames={len(expected)}{' / PS ADPCM' if ps else ''})")
            except (ValueError, OSError, subprocess.TimeoutExpired) as exc:
                failures += 1
                print(f"FAIL {name}: {exc}", file=sys.stderr)
    mode_name = "reader" if reader else "fixtures only"
    print(f"{mode_name}: {len(cases) - failures}/{len(cases)} files, {voices} fixture tracks, {ps_files} PS ADPCM files")
    if not failures and (voices, ps_files) != (40, 10):
        parser.error("expected 40 tracks across the fixtures, including 10 PS ADPCM files")
    return int(failures != 0)


if __name__ == "__main__":
    sys.exit(main())
