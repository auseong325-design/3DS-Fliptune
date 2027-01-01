#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Non-musical test vectors for the two DOS FM tracker readers."""
import argparse
import ctypes as ct
from ctypes.util import find_library
from pathlib import Path
import struct
import subprocess

RATE = 32728
PATCH = bytes([33, 33, 63, 0, 240, 240, 15, 15, 0, 0, 0])


def fmt(patterns, orders, delays, rows, patch=PATCH):
    buf = bytearray(218)
    buf[:11] = b'FMTracker\1\1'
    buf[11:31] = b'FM Tracker'.ljust(20)
    buf[31:63] = b'Pr\x82cision'.ljust(32, b'\0')
    for c in range(8):
        start = 63 + 19 * c
        buf[start:start + 19] = b'Gate'.ljust(8) + patch
    buf[215:218] = bytes([rows - 1, len(orders) - 1, len(patterns) - 1])
    buf += bytes(orders) + bytes(delays) + bytes(patterns.keys())
    for events in patterns.values():
        for c in range(8):
            i = 0
            while i < rows:
                if (c, i) in events:
                    buf.append(events[c, i])
                    i += 1
                else:
                    n = 1
                    while n < 128 and i + n < rows and (c, i + n) not in events:
                        n += 1
                    buf.append(127 + n)
                    i += n
    return buf


def composer(patterns, orders, speed=2, patch=PATCH):
    b = bytearray(b'gf' + b' ' * 512)
    b.extend([speed, len(orders)])
    at = 0
    for k in range(128):
        b += struct.pack('<H', at)
        at += len(patterns[k]) if k < len(patterns) else 2
    b.extend(orders)
    # Convert an interleaved OPL patch to the two contiguous operator records.
    b.extend((patch[-1:] + patch[0:10:2] + patch[1:10:2]) * 64)
    for pat in patterns:
        b += bytes(pat)
    return b


def trigger(c, note=0x40, preset=0):
    return [0xfe, c, preset, c, note]


def good():
    yield 'single.fmt', fmt({0: {(0, 0): 49}}, [0], [1], 24)
    yield 'release.fmt', fmt({0: {(1, 0): 49, (1, 8): 1}}, [0], [2], 24)
    yield 'restart.fmt', fmt({1: {(7, 0): 49, (7, 3): 1, (7, 4): 49}}, [1], [4], 8)
    yield 'eight.fmt', fmt({0: {(c, 0): 49 for c in range(8)}}, [0], [1], 16)
    yield 'delay.fmt', fmt({3: {(0, 0): 49}, 1: {(0, 0): 1}}, [3, 1, 3], [2, 4, 1], 4)
    yield 'held.fmt', fmt({0: {(2, 0): 49}}, [0], [1], 256)
    yield 'sparse.fmt', fmt({2: {(0, 0): 49}}, [9, 2], [1, 2], 6)
    yield 'single.667', composer([trigger(0) + [255, 32]], [0])
    yield 'bank2.667', composer([trigger(17, preset=63) + [255, 0]], [0])
    yield 'pan.667', composer([trigger(0) + [255, 16] + trigger(17) + [255, 16]], [0])
    yield 'silent-right.667', composer([trigger(0) + trigger(17) + [253, 17, 63, 255, 32]], [0])
    yield 'level.667', composer([trigger(0) + [253, 0, 10, 255, 32]], [0])
    yield 'eighteen.667', composer([sum((trigger(c) for c in range(18)), []) + [255, 32]], [0], 1)
    yield 'break.667', composer([trigger(0) + [255, 7, 251, 255, 0], [255, 32]], [0, 1])
    yield 'jump.667', composer([trigger(0) + [255, 5, 252, 2, 255, 0], [255, 32], [255, 32]], [0, 1, 2])
    yield 'held.667', composer([trigger(0) + [255, 7, 253, 0, 59, 255, 24, 252, 0, 255, 0]], [0])
    yield 'carry.667', composer([trigger(0) + [255, 32], [0, 64, 255, 1, 253, 0, 40, 255, 3, 252, 1, 255, 0]], [0, 1])


def packet(name, data, mode=0xffffffff):
    header = struct.pack('<5I', 4, len(data), RATE, mode, 1)
    hint = ('song.' + name.rsplit('.', 1)[1]).encode()
    return header + data + struct.pack('<32sI', hint, 0)


class Reference:
    def __init__(self):
        self.dll = ct.CDLL(find_library('openmpt') or 'libopenmpt.so.0')

        def fn(name, out, *args):
            f = getattr(self.dll, 'openmpt_module_' + name)
            f.restype, f.argtypes = out, list(args)
            return f

        ptr = ct.c_void_p
        self.open = fn('create_from_memory2', ptr, ptr, ct.c_size_t, *([ptr] * 7))
        self.channels = fn('get_num_channels', ct.c_int32, ptr)
        self.duration = fn('get_duration_seconds', ct.c_double, ptr)
        self.read = fn('read_interleaved_float_stereo', ct.c_size_t, ptr, ct.c_int32, ct.c_size_t, ptr)
        self.close = fn('destroy', None, ptr)

    def render(self, data):
        import numpy as np
        raw = bytes(data)
        mod = self.open(raw, len(raw), *([None] * 7))
        assert mod
        try:
            count = self.channels(mod)
            seconds = self.duration(mod)
            out = np.zeros((2 * RATE, 2), dtype=np.float32)
            got = self.read(mod, RATE, len(out), out.ctypes.data)
            return count, seconds, out[:got].copy()
        finally:
            self.close(mod)


def run(exe, data):
    result = subprocess.run(exe, input=data, capture_output=True, timeout=45)
    if result.returncode:
        raise ValueError(f'{exe} returned {result.returncode}, {result.stderr[:600]!r}')
    return result


def bad():
    primary = dict(good())
    f = primary['single.fmt']
    g = primary['single.667']
    for suffix, b, faults in (
        ('fmt', f, [(9, 2), (10, 0), (79, 4), (80, 4), (81, 16), (219, 0), (219, 9)]),
        ('667', g, [(0, 88), (1, 88), (2, 31), (514, 0), (514, 16), (515, 0), (515, 129),
                    (518, 0), (772, 128), (1478, 18), (1479, 64), (1480, 18), (1481, 124)]),
    ):
        for k, (at, value) in enumerate(faults):
            b2 = b.copy()
            b2[at] = value
            yield f'bad{k}.{suffix}', b2
        for length in (10, 217, len(b) - 2, len(b) - 1):
            yield f'cut{length}.{suffix}', b[:length]
    yield 'blank.fmt', fmt({0: {}}, [0], [1], 32)
    yield 'silent.667', composer([[0, 64, 255, 32]], [0])
    yield 'invalid-order.667', composer([trigger(0) + [255, 32]], [0, 2])
    yield 'jump-cut.667', composer([trigger(0) + [252]], [0])
    yield 'no-patch.667', composer([[0, 64, 255, 3, 254, 0, 0, 255, 29]], [0])
    duplicate = fmt({0: {(1, 1): 49}, 1: {}}, [0], [1], 32)
    duplicate[221] = 0
    yield 'duplicate.fmt', duplicate
    yield 'length.fmt', fmt({0: {(1, 1): 49}}, [0] * 256, [8] * 256, 256)


def reference_checks(ref, name, data, pcm):
    import numpy as np
    channels, seconds, expected = ref.render(data)
    is_fmt = name.endswith('.fmt')
    assert channels == (8 if is_fmt else 18), (name, channels)
    # Compare one pass. Only backward jumps add the second pass and fade.
    extra = {'held.667': 8 + 32 / 30, 'carry.667': 8 + 5 / 30}.get(name, 0)
    error = abs(len(pcm) / RATE - extra - seconds)
    assert error < 0.0002 * seconds + 0.00004, (name, error)
    out = np.frombuffer(pcm, dtype='<i4').reshape(-1, 2) / 2**31
    assert 0.001 < np.max(abs(out)) < 1, name

    def peak(samples, t, c=0):
        return np.max(np.abs(samples[int(t * RATE):int((t + 0.035) * RATE), c]))

    for wave in (expected, out):
        if name == 'release.fmt':
            assert peak(wave, 0.75) > 0.05 and peak(wave, 1.1) < 0.005
        if name == 'restart.fmt':
            assert peak(wave, 0.75) < 0.005 and peak(wave, 1.05) > 0.05
        if name == 'delay.fmt':
            assert peak(wave, 0.47) > 0.05 and peak(wave, 0.63) < 0.005
            assert peak(wave, 1.18) < 0.005 and peak(wave, 1.30) > 0.05
        if name == 'pan.667':
            assert peak(wave, 0.2, 0) > 0.05 and peak(wave, 0.2, 1) < 0.002
            assert peak(wave, 0.75, 1) > 0.05
        if name == 'silent-right.667':
            assert peak(wave, 0.2, 1) < peak(wave, 0.2, 0) / 100

    def frequency(wave):
        w = wave[:min(len(out), len(expected)), 0]
        spectrum = abs(np.fft.rfft(w * np.hanning(len(w)), 256 * 1024))
        return np.argmax(spectrum) * RATE / (256 * 1024)

    pitch_error = abs(frequency(expected) - frequency(out))
    assert pitch_error < 0.4, (name, pitch_error)
    return error, pitch_error


def compare_keys(ref, host):
    """One isolated constant oscillator per input, no sequence of pitches."""
    import numpy as np

    def measure(x):
        samples = x[:RATE // 2]
        power = abs(np.fft.rfft(samples * np.hanning(len(samples)), 131072))
        k = np.argmax(power)
        assert 0 < k < len(power) - 1
        frac = (power[k - 1] - power[k + 1]) / (power[k - 1] - 2 * power[k] + power[k + 1])
        return (k + 0.5 * frac) * RATE / 131072

    for ending in ('fmt', '667'):
        max_hz = max_cents = 0.0
        for k in range(96):
            if ending == 'fmt':
                data = fmt({0: {(0, 0): k + 2}}, [0], [1], 11)
            else:
                data = composer([trigger(0, k // 12 * 16 + k % 12) + [255, 32]], [0], 1)
            test = run(host, packet('key.' + ending, data))
            actual = measure(np.frombuffer(test.stdout, dtype='<i4').reshape(-1, 2)[:, 0])
            expected = measure(ref.render(data)[2][:, 0])
            max_hz = max(max_hz, abs(actual - expected))
            max_cents = max(max_cents, abs(1200 * np.log2(actual / expected)))
        print(f'{ending} 96 isolated keys, maximum difference {max_hz:.4f} Hz, {max_cents:.3f} cents')
        assert max_cents < 1.1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path, help='renderer test root containing host/test')
    parser.add_argument('--arm', action='store_true')
    parser.add_argument('--asan', action='store_true')
    parser.add_argument('--reference', action='store_true', help='needs NumPy and installed libopenmpt with 667/FMT')
    parser.add_argument('--keys', action='store_true', help='compare all 96 pitches per format, implies --reference')
    parser.add_argument('--vectors', type=Path, help='also save scanner fixtures')
    parser.add_argument('--qemu', default='qemu-arm')
    args = parser.parse_args()
    args.reference |= args.keys
    root = args.directory
    host = [root / 'host/test']
    arm = [args.qemu, '-cpu', 'arm11mpcore', root / 'arm/test']
    sanitized = [root / 'asan/test']
    ref = Reference() if args.reference else None
    if args.vectors:
        args.vectors.mkdir(exist_ok=True, parents=True)
    manifest = []
    frames = cases = failed = memory = 0
    max_pitch = max_time = 0.0
    for name, data in good():
        result = run(host, packet(name, data))
        if name.endswith('.fmt'):
            assert 'Précision' in result.stderr.decode()
        seek = run(host, packet(name, data, 0))
        if args.arm:
            other = run(arm, packet(name, data))
            peak, count = struct.unpack('<II', other.stderr[-8:])
            assert other.stdout == result.stdout and len(other.stdout) == 8 * count, name
            memory = max(memory, peak)
            assert seek.stdout == run(arm, packet(name, data, 0)).stdout, name
        if args.asan:
            assert result.stdout == run(sanitized, packet(name, data)).stdout, name
            assert seek.stdout == run(sanitized, packet(name, data, 0)).stdout, name
        count = len(result.stdout) // 8
        if args.reference:
            elapsed, pitch = reference_checks(ref, name, data, memoryview(result.stdout).cast('q'))
            max_pitch = max(max_pitch, pitch)
            max_time = max(max_time, elapsed)
        if args.vectors:
            (args.vectors / name).write_bytes(data)
            manifest.append(f'{name} {count}')
        frames += count
        cases += 1
    for name, data in bad():
        for exe in [host] + ([sanitized] if args.asan else []) + ([arm] if args.arm else []):
            result = subprocess.run(exe, input=packet(name, data), capture_output=True, timeout=15)
            assert result.returncode == 2, (name, result.returncode, result.stderr[:350])
        if args.vectors:
            (args.vectors / name).write_bytes(data)
            manifest.append(f'{name} 0')
        failed += 1
    if args.vectors:
        (args.vectors / 'manifest.txt').write_text('\n'.join(manifest) + '\n')
    print(f'{cases} positive tests, {failed} negative tests and {frames} Q31 stereo frames')
    if args.reference:
        print(f'libopenmpt, maximum pitch difference {max_pitch:.3f} Hz, duration difference {max_time:.6f} s')
    if args.keys:
        compare_keys(ref, host)
    if args.arm:
        print(f'Host/ARM11 QEMU identical, peak heap {memory} bytes')


if __name__ == '__main__':
    main()
