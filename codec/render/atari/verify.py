#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-or-later
"""Generate one-shot diagnostic gates in memory, then run the native tests."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
import tempfile


def module(size, base=0x4000):
    data = bytearray(size)
    struct.pack_into('<HHH', data, 0, 65535, base, base + size - 7)
    return data


def pointer(data, at, pos, high=None):
    base, = struct.unpack_from('<H', data, 2)
    addr = pos + base - 6
    data[at] = addr & 255
    data[at + 1 if high is None else high] = addr >> 8


def cmc():
    b = module(0x506)
    b[0x19] = 1
    pointer(b, 0x1a, 0x450, 0x5a)
    b[0x9a:0xa0] = bytes([0, 0xa0, 0, 0, 0, 0])
    b[0x136] = 15
    b[0x206:0x305] = b'\xff' * 255
    for pos in (0, 2):
        for k in range(3):
            b[0x206 + 85 * k + pos] = 0
        b[0x206 + pos + 1] = 0x8f if pos else 0xef
    b[0x306:0x405] = b[0x206:0x305]
    b[0x450:0x454] = bytes([0, 0x40 | 24, 0xbf, 0xc0])
    return b


def dlt():
    b = module(0x2c06, 0x2000)
    b[0x2006:0x2406] = b'\x40' * 1024
    b[0x2006] = b[0x2008] = 0
    b[6] = 128 | 24
    b[6 + 8 * 2 + 1] = 128
    b[0x2406 + 15] = 0xaf
    return b


def mpt(base=0x4000):
    b = module(0x270, base)
    for ch in range(4):
        pos = 0x1d0 + ch * 8
        pointer(b, 0x1c6 + ch, pos, 0x1ca + ch)
        b[pos:pos + 8] = bytes([0, 0, 254, 0] * 2)
    b[0x1ce] = 64
    b[0x1cf] = 1
    pointer(b, 6, 0x1f0)
    pointer(b, 0x46, 0x230)
    b[0x1f0] = 0xaf
    b[0x230:0x234] = bytes([0x40, 24, 0xbf, 0xfe])
    return b


def side():
    sample = bytearray(288)
    sample[0] = 0x80
    sample[16] = 0x81
    sample[32:] = b'\x88' * 256
    sample[32] = 0xf0
    return sample


def rmt(width=4):
    b = module(0x110 + width * 4)
    b[6:14] = b'RMT' + bytes([ord('0') + width, 16, 2, 1, 1])
    for k, offset in enumerate((22, 0x96, 0x97, 0x110, 0xa0)):
        pointer(b, 14 + 2 * k, offset)
    pointer(b, 0x96, 0xf0, 0x97)
    b[0xa0:0xa4] = bytes([12, 12, 34, 31])
    b[0xad:0xb0] = bytes([0xff, 0x0a, 0])
    b[0xf0:0xf4] = bytes([0xc0 | 24, 3, 0x3e, 64])
    for index in (0, 2):
        pos = 0x110 + width * index
        b[pos:pos + width] = bytes([0, 255, 255, 255] * (width // 4))
        b[pos + width:pos + width + 2] = bytes([254, index])
        pointer(b, pos + width + 2, pos)
    title = b'Probe\0'
    end, = struct.unpack_from('<H', b, 4)
    b.extend(struct.pack('<HH', end + 1, end + len(title)) + title)
    return b


def theta(v2=False):
    b = module(0x460 if v2 else 0x300)
    b[0x24] = b[0x25] = 1
    if v2:
        b[0x1f:0x24] = bytes([1, 16, 20, 0, 4])
        b[0x3a8 + 8:0x3a8 + 10] = bytes([6, 3])
        b[0x3a8 + 19] = 0xaf
        for at in (0x27, 0x47, 0x67):
            b[at:at + 30] = b'Probe'.ljust(30)
        pointer(b, 0x86, 0x3a8, 0x306)
        pointer(b, 0x106, 0x400, 0x206)
        b[918] = 16
        b[0x400:0x403] = bytes([24, 0, 0xff])
    else:
        b[6:36] = b'Probe'.ljust(30)
        b[437 + 16] = b[436 + 16] = 128
        pointer(b, 0x26, 0x1d6, 0x66)
        pointer(b, 0xa6, 0x250, 0x126)
        b[0x1d6] = 0xaf
        b[0x250:0x254] = bytes([128, 24, 0, 0xff])
    return b


def vectors():
    for ext in ('cmc', 'cm3', 'cmr', 'cms', 'dmc'):
        yield 'gate.' + ext, cmc(), None
    yield 'gate.dlt', dlt(), None
    for ext in ('mpt', 'mpd', 'md1', 'md2'):
        extra = {'md1': 'd15', 'md2': 'd8'}.get(ext)
        b = mpt()
        if ext == 'md1':
            b[0x230:0x232] = bytes([0x5f, 1])
        yield 'gate.' + ext, b, extra
    yield 'gate.rmt', rmt(), None
    yield 'stereo.rmt', rmt(8), None
    yield 'gate.tmc', theta(), None
    yield 'gate.tm8', theta(), None
    yield 'gate.tm2', theta(True), None

    fallback = mpt()
    fallback[0x230:0x232] = bytes([0x5f, 1])
    yield 'fallback.MD1', fallback, 'D8'
    yield 'relocate.mpt', mpt(0x800), None
    long = cmc()
    long[0x19] = 16
    yield 'checkpoints.cms', long, None
    low = cmc()
    low[:2] = bytes(2)
    yield 'zero.cmc', low, None
    padded = mpt()
    pointer(padded, 0x1c9, 0x1e6, 0x1cd)
    pointer(padded, 6, 0x1ec)
    pointer(padded, 0x46, 0x22c)
    pointer(padded, 4, len(padded) - 5)
    yield 'padded.mpt', padded, None
    fast = theta()
    fast[0x25] = 2
    yield 'fast.tmc', fast, None
    mono = theta(True)
    mono[0x1f] = 0
    mono[0x25] = 2
    yield 'mono.tm2', mono, None
    fast = rmt(8)
    fast[0x0c] = 2
    fast[0xb0:0xb3] = bytes([0xff, 0x0a, 0])
    yield 'fast.rmt', fast, None


def compile_test(temp, args):
    render = Path(__file__).resolve().parents[1]
    cc = [args.cc, '-I.', '-std=gnu11', '-fwrapv', '-g', '-Wall', '-Wextra',
          '-Wno-unused-parameter', '-Werror']
    cc += (['-O1', '-fsanitize=address,undefined', '-fno-sanitize-recover=all',
            '-fno-omit-frame-pointer', '-no-pie'] if args.sanitize else ['-O2'])
    objects = []
    for src in ('atari/test.c', 'load.c'):
        obj = temp / (Path(src).stem + '.o')
        subprocess.run(cc + ['-DTEST_PHASE', '-include', 'alloc.h', '-c', src, '-o', obj], cwd=render, check=True)
        objects.append(obj)
    if args.reference:
        src = args.reference.resolve()
        for name, sha in (
            ('asap.c', '08a7227cfd8d35ae2d508bde26b193049f54519838630071c389761d5863ab72'),
            ('asap.h', '5fccbfba765bb309a7d090f2d77a868398fbee2efc120b27c6399ee0aa12116f'),
        ):
            if hashlib.sha256((src / name).read_bytes()).hexdigest() != sha:
                raise ValueError(f'Expected ASAP 8.0.1 at 466f966, wrong checksum for {name}')
        obj = temp / 'oracle.o'
        subprocess.run([args.cc, '-O2', '-fwrapv', '-c', src / 'asap.c', '-o', obj], check=True)
        cc += ['-I', src, '-DREFERENCE']
        objects.append(obj)
    exe = temp / 'verify'
    subprocess.run(cc + ['atari/test.c', *objects, '-lm', '-lz', '-o', exe], cwd=render, check=True)
    reference = temp / 'tables.bin'
    subprocess.run([sys.executable, '-B', render / 'atari/mktables.py',
                    '--check', '--reference', reference], check=True)
    subprocess.run([exe, reference], check=True, timeout=30)
    return exe


def verify(exe, root):
    root.mkdir(parents=True, exist_ok=True)
    manifest = []
    passed = rejected = frames = peak = 0
    elapsed = 0.0

    def run(path, extra, track=0, code=0, cap=600000):
        nonlocal passed, rejected, frames, elapsed, peak
        test = [exe, path, extra or '-', path.name, str(track), str(code), str(cap)]
        result = subprocess.run(test, stdout=subprocess.PIPE, text=True, timeout=30, check=True)
        if code:
            rejected += 1
            return
        passed += 1
        row = result.stdout.split()
        assert int(row[7]) > 0 and int(row[8]) > 0, row
        frames += int(row[6])
        peak = max(peak, int(row[9]))
        elapsed += float(row[11])
        return int(row[2]), int(row[4]), int(row[10])

    for name, data, extension in vectors():
        path = root / name
        path.write_bytes(data)
        companion = path.with_suffix('.' + extension) if extension else None
        if companion:
            companion.write_bytes(side())
        count, total, opens = run(path, companion, cap=2400000 if name.startswith('checkpoints') else 600000)
        assert opens == (4 if name.startswith('fallback') else 2 if companion else 0)
        manifest.append(f'{name} 1 {count} {total}')
        for song in range(2, count + 1):
            same, length, _ = run(path, companion, track=song)
            assert same == count
            manifest.append(f'{name} {song} {count} {length}')
        run(path, companion, track=count + 1, code=1)
        run(path, companion, code=3)
        run(path, companion, code=4)
        if companion:
            run(path, None, code=2)
            companion.write_bytes(side()[:100])
            run(path, companion, code=1)
            bad_end = side()
            bad_end[16] += 1
            companion.write_bytes(bad_end)
            run(path, companion, code=1)
            companion.write_bytes(side())
            if extension == 'd8':
                run(path, path.with_suffix('.d15'), code=2)
        truncated = root / ('cut-' + name)
        truncated.write_bytes(data[:-1])
        run(truncated, companion, code=1)
        manifest.append(f'{truncated.name} 0 0 0')
        other = root / ('bad-' + name)
        other.write_bytes(b'??' + data[2:])
        run(other, companion, code=1)
        manifest.append(f'{other.name} 0 0 0')
    for name, data in (('wrong.rmt', cmc()), ('wrong.mpt', rmt()), ('file.d8', side()),
                       ('empty.cmc', module(0x306)), ('empty.dlt', module(0x2c06, 0x2000)), ('long.cmc', bytes(65001))):
        path = root / name
        path.write_bytes(data)
        run(path, None, code=1)
        manifest.append(f'{name} 0 0 0')
    (root / 'manifest.txt').write_text('\n'.join(manifest) + '\n')
    print(f'{passed} playable, {rejected} rejected, each in memory and streamed')
    print(f'{frames} stereo frames per mode, {peak} bytes peak incl. decoder/IO')
    print(f'{frames / 44100:.2f} s in {elapsed / 1000:.3f} CPU s (host memory mode, sequential only)')


def verify_arm(test_dir, qemu):
    """Use the project's unmodified renderer protocol and binaries."""
    total = peak = 0
    for name, data, extension in vectors():
        suffix = name.rsplit('.', 1)[1]
        payload = struct.pack('<5I', 11, len(data), 44100, 0xffffffff, 1 + bool(extension)) + data
        payload += struct.pack('<32sI', ('song.' + suffix).encode(), 0)
        if extension:
            sample = side()
            payload += struct.pack('<32sI', ('song.' + extension).encode(), len(sample)) + sample
        host = subprocess.run([test_dir / 'host/test'], input=payload, capture_output=True, check=True, timeout=30)
        arm = subprocess.run([qemu, '-cpu', 'arm11mpcore', test_dir / 'arm/test'],
                             input=payload, capture_output=True, check=True, timeout=60)
        memory, frames = struct.unpack('<2I', arm.stderr[-8:])
        assert host.stdout == arm.stdout and len(arm.stdout) == frames * 8 and frames > 0, name
        peak = max(peak, memory)
        total += frames
    print(f'{total} Q31 stereo frames match ARM11 QEMU, {peak} bytes peak per test process')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cc', default='cc')
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument('--reference', type=Path, help='directory containing upstream asap.c and asap.h')
    modes.add_argument('--sanitize', action='store_true', help='run with ASan/UBSan')
    parser.add_argument('--vectors', type=Path, help='also write gates and a manifest for the Rust scanner')
    parser.add_argument('--renderer-tests', type=Path, help='directory containing host/test and arm/test')
    parser.add_argument('--qemu', default='qemu-arm')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='atari-test-') as work:
        temp = Path(work)
        verify(compile_test(temp, args), args.vectors or temp / 'data')
        if args.renderer_tests:
            verify_arm(args.renderer_tests, args.qemu)


if __name__ == '__main__':
    main()
