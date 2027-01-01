#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Plain QSF diagnostics. No music, firmware, console memory dumps or drivers."""
from pathlib import Path
import argparse
import hashlib
import os
import re
import struct
import subprocess as sp
import tempfile
import zlib

RENDER = Path(__file__).resolve().parents[1]
RATE = 24038
ALL = 0xffffffff
LENGTH = 2
TAGS = b'title=Probe\nartist=Test\ngame=Diagnostic\nlength=2\nfade=0\n'


def section(kind, data, at=0):
    return kind + struct.pack('<II', at, len(data)) + data


def file(body=b'', tags=TAGS, version=0x41, reserved=b'', level=6):
    z = zlib.compress(body, level) if body else b''
    return b'PSF' + bytes([version]) + struct.pack('<III', len(reserved), len(z), zlib.crc32(z)) + reserved + z + (
        b'[TAG]' + tags if tags else b'')


def case(main, side=(), mode=ALL, rate=RATE):
    return struct.pack('<5I', 12, len(main), rate, mode, len(side)) + main + b''.join(
        struct.pack('<32sI', name.encode(), len(data)) + data for name, data in side)


def run_mode(blob, mode):
    return blob[:12] + struct.pack('<I', mode) + blob[16:]


def write(offset, byte):
    return bytes((0x3e, byte & 255, 0x32, offset, 0xd0))


def latch(address, data):
    # LD A,(D007h) / OR A / JR Z before each write. No arbitrary startup delay.
    return bytes.fromhex('3a 07 d0 b7 28 fa') + write(0, data >> 8) + write(1, data) + write(2, address)


def program(*, channels=1, page=0, mode2=False, pcm=True, adpcm=False, busy=False, irq=0, bank=None,
            echo=False, regs=(), prefixes=b''):
    z = bytearray(256)
    z[:4] = bytes.fromhex('f3 c3 00 01')  # DI / JP 0100
    z += bytes.fromhex('31 ff ff') + prefixes
    if mode2:
        z += latch(0xe3, 0x61a) + b'\x00' * 1100
    if echo:
        z += latch(0xd9, 0x555 + 31) + latch(0x93, 0x2424)
    if pcm:
        for ch in range(channels):
            z += latch((ch - 1) % 16 * 8, 0x8000 + page)
            for reg, data in [(1, ch * 7), (2, 0x1000 + ch * 15), (3, 0), (4, 1009), (5, 1009),
                              (6, 0x1400 if channels == 1 else 0x400)]:
                z += latch(ch * 8 + reg, data)
            z += latch(0x80 + ch, 0x120 if channels == 1 else 0x110 + 2 * ch)
            if echo:
                z += latch(0xba + ch, 0x1181)
    if adpcm:
        for ch in range(3):
            for reg, data in [(0xca, ch * 11), (0xcb, 5801), (0xcc, 0x8000 + page), (0xcd, 0x6100)]:
                z += latch(reg + ch * 4, data)
            z += latch(0x90 + ch, 0x118 + 8 * ch) + latch(0xd6 + ch, 1)
    for reg, value in regs:
        z += latch(reg, value)
    if irq:
        # Toggle high byte of the PCM volume on each interrupt. Exercise both RAM banks.
        handler = bytes.fromhex('f5 3a 00 c0 ee 10 32 00 c0 32 00 d0') + write(1, 8) + write(2, 6)
        handler += bytes.fromhex('f1 fb ed 4d')   # POP AF / EI / RETI
        z[0x38:0x38 + len(handler)] = handler
        if irq == 2:
            z += bytes.fromhex('3e 20 ed 47 ed 5e')  # LD I,20h / IM 2
        elif irq == 1:
            z += bytes.fromhex('ed 56')
        z += bytes.fromhex('fb 76 18 fd')   # EI / HALT / JR HALT
        if irq == 2:
            z.extend(bytes(0x20ff - len(z)) + b'\x38\x00')
    elif busy:
        z += bytes.fromhex('00 04 0c 18 fb')
    else:
        z += b'\x76'
    if bank is not None:
        # Select a packed 16 KiB page. Run the same setup there.
        slot = 0x8000 + (bank & 15) * 0x4000
        z = bytearray(write(3, bank) + bytes.fromhex('c3 00 80')).ljust(slot, b'\0') + z[256:]
    return bytes(z)


def stimulus():
    # Sparse bipolar impulses plus a short deterministic ADPCM input stream.
    s = bytearray(8192)
    for i, x in [(19, 121), (213, -118), (643, 81), (647, -96), (830, 37)]:
        s[i] = x & 255
    for i in range(1200, 5750):
        s[i] = (i * 129 + i // 3 + i * i // 32) & 255
    return bytes(s)


def pair(z80, smp, page=0):
    return section(b'Z80', z80) + section(b'SMP', smp, page * 65536)


def compile_one(directory, mode):
    out = directory / mode
    out.mkdir(exist_ok=True)
    arm = mode == 'arm'
    cc = ['arm-none-eabi-gcc' if arm else 'gcc', '-I.', '-std=gnu11', '-O2', '-fwrapv',
          '-fno-strict-aliasing', '-ffunction-sections', '-fdata-sections']
    link = ['-Wl,--gc-sections']
    if arm:
        devkit = Path(os.environ.get('DEVKITPRO', '/opt/devkitpro')) / 'portlibs/3ds/include'
        cc += ['-I', devkit, '-marm', '-march=armv6k', '-mtune=mpcore', '-mfloat-abi=hard',
               '-mfpu=vfp', '-mtp=soft']
        link += ['-Wl,-e,_start,-Ttext-segment=0x10000', '-nostartfiles', '-specs=nosys.specs']
    if mode == 'sanitize':
        cc += ['-O1', '-fsanitize=address,undefined', '-fno-sanitize-recover=all',
               '-fno-omit-frame-pointer', '-no-pie', '-g']
    stubs = out / 'stubs.c'
    names = set(re.findall(r'&([a-zA-Z_0-9]+_ops)\b', (RENDER / 'render.c').read_text())) - {'qsf_ops'}
    stubs.write_text('#include "formats.h"\nconst decoder_ops_t ' + ', '.join(sorted(names)) + ';\n')
    objects = []
    for src in ('render.c', 'load.c', 'tags.c', 'sjis.c', 'psf/container.c', 'psf/unpack.c', 'qsf/qsf.c', stubs):
        obj = out / (Path(src).stem + '.o')
        check = ['-Wall', '-Wextra', '-Werror', '-fstack-usage'] if src == 'qsf/qsf.c' else []
        sp.run(cc + check + ['-include', 'alloc.h', '-c', src, '-o', obj], cwd=RENDER, check=True)
        objects.append(obj)
    sp.run(cc + link + ['-include', 'stdbool.h', 'test.c', *objects, '-lm', '-o', out / 'test'],
           cwd=RENDER, check=True)
    if not arm:
        sp.run(cc + link + ['-Wall', '-Wextra', '-Werror', '-Wno-unused-parameter',
                             'qsf/test.c', *objects[1:], '-lm', '-o', out / 'probe'],
               cwd=RENDER, check=True)
    return (['qemu-arm', '-cpu', 'arm11mpcore'] if arm else []) + [out / 'test']


def build_reference(out, src):
    pins = {
        'z80/z80.c': 'd82e99d025b4ec0d0d0dac29ef83e4bb41c7d2fc15592e13be4057bbf17f0698',
        'z80/z80.h': 'd27e46daf7d3c661ace78918fe5315632bc82c79e351126709c541b80e01f5aa',
        'qsound-hle/qsound.c': 'd3f60b342cdedad77f9d50fc40e0aadd364e5130cd0ed2ded9964974a38fec2e',
        'qsound-hle/qsound.h': 'ebd8b6b54b464d61eae9cc3b144b502713ce4255369134ae3c044d64c4a3af56',
    }
    for name, pin in pins.items():
        if hashlib.sha256((src / name).read_bytes()).hexdigest() != pin:
            raise ValueError('Unexpected reference version at ' + name)
    ref = out / 'reference'
    sp.run(['gcc', '-std=gnu11', '-O2', '-fwrapv', '-include', 'stdlib.h', '-DUPSTREAM',
            '-I', src / 'z80', '-I', src / 'qsound-hle', RENDER / 'qsf/test.c',
            src / 'z80/z80.c', src / 'qsound-hle/qsound.c', '-o', ref], check=True)
    return ref


def compare_reference(oracle, z, smp, page, actual):
    data = struct.pack('<4I', len(z), page * 65536, len(smp), len(actual) // 8) + z + smp
    result = sp.run([oracle], input=data, capture_output=True, timeout=15, check=True)
    if result.stdout != actual:
        offset = next(i for i, (a, b) in enumerate(zip(result.stdout, actual)) if a != b)
        raise AssertionError(f'first mismatch at frame {offset // 8}')


def programs():
    yield 'normal', {}
    yield 'dense', dict(channels=16, adpcm=True, echo=True)
    yield 'adpcm', dict(pcm=False, adpcm=True)
    yield 'mode2', dict(mode2=True)
    yield 'dense2', dict(mode2=True, channels=16, adpcm=True)
    yield 'irq', dict(irq=1)
    yield 'im2', dict(irq=2)
    yield 'loop', dict(busy=True)
    yield 'bank', dict(bank=15)
    yield 'page', dict(page=255)
    yield 'prefix', dict(prefixes=bytes.fromhex('dd fd dd 21 00 c0 dd 36 01 09'))
    yield 'linear', dict(regs=[(0x80, 0x142)])


def valid(z, smp):
    body = pair(z, smp)
    for name, opts in programs():
        code = program(**opts)
        page = opts.get('page', 0)
        yield name, case(file(pair(code, smp, page))), (code, page)
    # The main file replaces an entire section in its library. _lib2 overlays
    # it again. The IRQ program and sample data must both come from the last file.
    base = file(pair(program(busy=True), bytes(len(smp))))
    patch = file(section(b'SMP', smp))
    libname = b'_lib=common.qsflib\n'
    yield 'library', case(file(tags=TAGS + libname), [('common.qsflib', file(body))]), 'normal'
    yield 'overlay', case(file(body, TAGS + libname), [('common.qsflib', base)]), 'normal'
    yield 'extra', case(file(pair(program(irq=1), bytes(len(smp))), TAGS + libname + b'_lib2=patch.qsflib\n'),
                        [('common.qsflib', base), ('patch.qsflib', patch)]), 'irq'
    nested = file(section(b'Z80', z), b'_lib=base.qsflib\n')
    yield 'nested', case(file(tags=TAGS + b'_lib=parts/a.qsflib\n'),
                         [('base.qsflib', patch), ('parts/a.qsflib', nested)]), 'normal'
    yield 'stored', case(file(body, level=0)), 'normal'
    yield 'resample', case(file(body), rate=32728), None
    yield 'volume', case(file(body, TAGS + b'volume=0.5\n')), None
    yield 'fade', case(file(body, TAGS.replace(b'fade=0', b'fade=0.375'))), None
    yield 'ram', case(file(pair(program(irq=3), smp))), 'irq'
    # Header byte splits in DEFLATE windows. The sample spans a page boundary.
    for split in range(1, 11):
        code = program(page=1)
        padding = 32768 - split - 11
        over = section(b'Z80', code.ljust(padding, b'\0')) + section(b'SMP', bytes(41) + smp, 65536 - 41)
        yield f'split{split}', case(file(over)), 'normal'


def invalid(z, s):
    body = pair(z, s)
    single = file(body)
    yield 'short', case(single[:15]), 0
    yield 'packed-cut', case(single[:48]), 0
    yield 'crc', case(single[:12] + bytes(x ^ 0x40 for x in single[12:16]) + single[16:]), 0
    yield 'version', case(file(body, version=1)), 3
    yield 'reserved', case(file(body, reserved=b'\0')), 3
    yield 'other-section', case(file(body + section(b'XYZ', b'x'))), 3
    yield 'bad-start', case(file(section(b'Z80', z, 1) + section(b'SMP', s))), 0
    yield 'bad-program-size', case(file(body + section(b'Z80', b'xx', 0x47fff))), 0
    yield 'bad-sample-size', case(file(body + section(b'SMP', b'xx', 0xffffff))), 0
    yield 'range-overflow', case(file(body + section(b'Z80', b'xx', 0xffffffff))), 0
    yield 'huge-length', case(file(body + b'SMP' + struct.pack('<II', 0, 0xffffffff))), 0
    yield 'empty', case(file()), 0
    yield 'zero-count', case(file(body + section(b'SMP', b''))), 0
    yield 'missing-z80', case(file(section(b'SMP', s))), 0
    yield 'missing-smp', case(file(section(b'Z80', z))), 0
    yield 'truncated-patch', case(file(body + section(b'Z80', z)[:-1])), 0
    yield 'prefix-overrun', case(file(pair(b'\xfd\xdd' * 1024, s))), 0
    yield 'too-many-sections', case(file(body + section(b'SMP', b'x') * 65536)), 0
    yield 'lib-missing', case(file(tags=TAGS + b'_lib=absent.qsflib\n')), 2
    yield 'lib-type', case(file(tags=TAGS + b'_lib=a\n'), [('a', file(body, version=1))]), 3
    yield 'lib-bad-part', case(file(body[-3:], TAGS + b'_lib=a\n'), [('a', file(body[:-3]))]), 0
    yield 'lib-cycle', case(file(tags=TAGS + b'_lib=a\n'), [('a', file(body, b'_lib=a\n'))]), 0
    yield 'lib-unsupported', case(file(body, TAGS + b'_lib2=a\n'), [('a', file(section(b'XYZ', b'x')))]), 3
    for i, name in enumerate((b'../a', b'/a', b'\\a', b'X:a', b'*bank', b'a/../b', b'a\\..\\b')):
        yield f'bad-name{i}', case(file(body, TAGS + b'_lib=' + name + b'\n')), 0
    for i in range(1, 11):
        yield f'cut{i}', case(file(body + b'SMP'[:i].ljust(i, b'\0'))), 0


def execute(cmd, packet, code=0, **opts):
    p = sp.run(cmd, input=packet, capture_output=True, timeout=30, **opts)
    if p.returncode != code:
        raise AssertionError(f'{cmd} returned {p.returncode} (expected {code})\n{p.stderr[:1400]!r}')
    return p


def check(out, mode, oracle, known, vectors):
    cmd = compile_one(out, mode)
    z, s = program(), stimulus()
    arm = mode == 'arm'
    positive = negative = frames = peak = ref_frames = 0
    results = {}
    probe = out / mode / 'probe'

    def test(packet, reason=-1, song=0, cancel=0, budget=0, expected=RATE * LENGTH):
        run = execute([probe, str(reason), str(song), str(cancel), str(budget), str(expected)], packet)
        return int(run.stdout)

    for name, packet, reference in valid(z, s):
        try:
            if vectors:
                (vectors / name).write_bytes(packet)
            run = execute(cmd, packet)
            hz, = struct.unpack_from('<I', packet, 8)
            n = hz * LENGTH + (hz * 375 // 1000 if name == 'fade' else 0)
            assert len(run.stdout) == n * 8 and any(run.stdout)
            if arm:
                memory, made = struct.unpack('<II', run.stderr[-8:])
                assert made == n
            else:
                memory = test(packet, song=1, expected=n)
            peak = max(peak, memory)
            digest = hashlib.sha256(run.stdout).digest()
            assert known.setdefault(name, digest) == digest
            results[name] = digest
            if isinstance(reference, str):
                assert digest == results[reference]
            elif reference and oracle:
                code, page = reference
                compare_reference(oracle, code, s, page, run.stdout)
                ref_frames += n
            if name == 'normal':
                normal = run.stdout
            if name == 'volume':
                for (v,), (u,) in zip(struct.iter_unpack('<i', run.stdout), struct.iter_unpack('<i', normal)):
                    assert v == (u >> 17) * 65536
            if name == 'fade':
                assert run.stdout[:len(normal)] == normal
                assert not any(run.stdout[-32:])
            if name in {'normal', 'dense', 'extra', 'irq', 'split5', 'resample', 'fade'}:
                seek = execute(cmd, run_mode(packet, 0))
                if not arm:
                    assert b'off by 0 and 0 parts' in seek.stderr
            positive += 1
            frames += n
        except Exception as e:
            raise RuntimeError(f'{mode} failed on {name}') from e
    assert results['normal'] != results['irq']
    for name, packet, reason in invalid(z, s):
        try:
            execute(cmd, packet, code=2)
            if not arm:
                test(packet, reason)
            negative += 1
        except Exception as e:
            raise RuntimeError(f'{mode} failed on {name}') from e
    if not arm:
        normal = case(file(pair(z, s)))
        test(normal, 0, song=2)
        test(normal, 1, budget=240000)
        test(normal, 0, cancel=1)
        test(normal, 0, cancel=4)
        test(case(file(pair(bytes(128) + b'\xdd' * 64, s))), -2)
        no_length = TAGS.split(b'length=')[0]
        test(case(file(pair(z, s), no_length)), -3, expected=158 * RATE)
        test(case(file(pair(z, s), TAGS + b'fade=121\n')), -3, expected=122 * RATE)
        test(case(file(pair(z, s), no_length)), -3, budget=460000, expected=158 * RATE)
        for packet in (normal, next(p for name, p, _ in valid(z, s) if name == 'extra')):
            execute(cmd, packet, env={**os.environ, 'DAMAGE': '400'})
    print(f'{mode}: {positive} accepted, {negative} rejected, {frames} stereo frames, '
          f'{ref_frames} upstream, peak {peak} bytes', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--arm', action='store_true', help='also compile and run under ARM11 QEMU')
    parser.add_argument('--sanitize', action='store_true', help='also run ASan + UBSan')
    parser.add_argument('--reference', type=Path, help='folder holding z80/ and qsound-hle/ source files')
    parser.add_argument('--vectors', type=Path, help='save generated diagnostics for cost.py')
    args = parser.parse_args()
    if args.vectors:
        args.vectors.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as work:
        out = Path(work)
        oracle = build_reference(out, args.reference.resolve()) if args.reference else None
        known = {}
        check(out, 'host', oracle, known, args.vectors)
        if args.sanitize:
            check(out, 'sanitize', None, known, None)
        if args.arm:
            check(out, 'arm', None, known, None)


if __name__ == '__main__':
    main()
