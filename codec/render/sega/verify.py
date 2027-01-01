#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Saturn SSF and Dreamcast DSF diagnostics. No music, firmware, console memory dumps or drivers."""
from pathlib import Path
import argparse
import hashlib
import os
import re
import struct
from struct import pack, unpack
import subprocess as sp
import tempfile
import zlib

RENDER = Path(__file__).resolve().parents[1]
RATE = 44100
ALL = 0xffffffff
LENGTH = 2
TAGS = b'title=Probe\nartist=Test\ngame=Diagnostic\nlength=2\nfade=0\n'


def file(body=b'', tags=TAGS, version=0x11, reserved=b'', level=6):
    z = zlib.compress(body, level) if body else b''
    return b'PSF' + bytes([version]) + struct.pack('<III', len(reserved), len(z), zlib.crc32(z)) + reserved + z + (
        b'[TAG]' + tags if tags else b'')


def case(dc, main, side=(), mode=ALL, rate=RATE):
    return struct.pack('<5I', 13 + dc, len(main), rate, mode, len(side)) + main + b''.join(
        struct.pack('<32sI', name.encode(), len(data)) + data for name, data in side)


def run_mode(blob, mode):
    return blob[:12] + struct.pack('<I', mode) + blob[16:]


def saturn(events):
    # Reset stack, reset vector. MOVE.W #value,abs.l for each register.
    code = bytearray(pack(">II", 0x7fff0, 8))
    for event in events:
        if event is None:
            # Four passes of MOVE.W #65535,D0 / DBRA D0,here.
            code += pack(">HHHH", 0x303c, 65535, 0x51c8, 0xfffe) * 4
        else:
            addr, value = event
            code += pack(">HHI", 0x33fc, value, 0x100000 + addr)
    return code + pack(">H", 0x60fe)


def dreamcast(events):
    # R0 points at the list. Load address and data, store to AICA.
    # Address zero means SUBS/BNE delay, then read the next pair.
    code = [0xe28f001c, 0xe8b00006, 0xe3510000, 0x15812000, 0x1afffffb,
            0xe2522001, 0x1afffffd, 0xeafffff8, 0xeafffffe]
    for event in events:
        if event is None:
            code.extend((0, 350000))
        else:
            addr, value = event
            code.extend((0x800000 + addr, value))
    code.extend((0, 0x10000000))
    return pack("<%dI" % len(code), *code)


def song(dc, case):
    # Unpacked program at address zero. All instructions are generated here.
    voices = (8, 16, 32)[case]
    events = [(0x2800 if dc else 0x400, 15)]
    stride = 128 if dc else 32
    for i in range(voices):
        regs = ([(4, 0x6000), (12, 256), (16, 31), (36, 0xf00),
                 (40, 0x20), (0, 0xc200)] if dc else
                [(2, 0x6000), (6, 256), (8, 31), (22, 0xe000), (0, 0x1820)])
        events.extend((i * stride + a, v) for a, v in regs)
    for step in range(12):
        for i in range(voices):
            pitch = (i * 37 + step * (43 + case * 36)) % 1024
            events.append((i * stride + (24 if dc else 16), pitch))
        events.append(None)
    code = dreamcast(events) if dc else saturn(events)
    assert len(code) < 0x6000
    wave = [(128 - 2 * abs(128 - i)) * 6 for i in range(256)]
    samples = pack(("<" if dc else ">") + "256h", *wave)
    image = code.ljust(0x6000, b"\0") + samples
    return pack("<II", 2 if dc else 1, 0) + image.ljust(32764, b"\0")


def extended(dc,voices,fx=0,lfo=False,adpcm=False,envelope=False,ring=False,busy=False,pan=False,
             memory=0, bus=False, echo=False, change=False, noise=False):
    regs=[(0x2800 if dc else 0x400,15)]
    if echo:
        regs.append((0x2804, 64) if dc else (0x402, 16))
    for i in range(voices):
        base=i*(128 if dc else 32)
        att=i%14 | ((i&1)*16) if pan else 0
        if dc:
            block=[(4,0x6000),(12,256),(16,31), (36,0xf00|att), (40,0x20)]
            if envelope: block.extend([(16,31|(8<<6)),(20,31<<5)])
            if lfo:block.append((28,(0x5f61 if noise else 0x192b)))
            if fx:block.append((32, 0xe0 | (i%4)))
            block.append((0,0xc300 if adpcm else 0xc200))
        else:
            block=[(2,0x6000),(6,256),(8,31),(22,0xe000 | (att<<8) | (0x80 if fx and i==0 else 0))]
            if envelope:block.extend([(8,31|(8<<6)),(10,31<<5)])
            if lfo:block.append((18,(0x5f61 if noise else 0x192b)))
            if fx:block.append((20, 7 | (i%4)<<3))
            if ring and i%2:block.append((14, (8<<12)|63))
            block.append((0,0x1820))
        regs.extend((base+a,v) for a,v in block)
    if fx:
        if dc: regs.append((0x2000,0x800))
        for i in range(fx):
            # Each instruction reads the next bus input, scales it and
            # accumulates into the effect, also writing the previous result.
            op=(1<<47)|(1<<45)|((32+i%4)<<(39 if dc else 38))
            op|=(1<<17) if i==0 else (1<<16)
            if echo and i == 1: op |= 1 << 30
            if echo and i == 3: op |= 1 << 29
            if i+1==fx: op|=1<<28
            if not dc:op|=(i%64)<<9
            regs.append(((0x3000+i*4) if dc else (0x700+(i%64)*2),0x800 if i%2==0 else 0xfe00))
            for k in range(4):
                x=op>>(48-16*k)&65535
                if x: regs.append(((0x3400+i*16+k*4) if dc else (0x800+i*8+k*2),x))
    if memory:
        # Exercise the rollback path both with a checkpoint and above its page allowance.
        for page in range(memory):
            regs.append((0x30000 + page * 4096 - (0x800000 if dc else 0x100000), 1 + page))
    for step in range(8):
        if change:
            # Change pan, level, LFO waveform, a coefficient and the DSP input
            # selector as the program runs. Keep inactive slots unchanged.
            for i in range(step % 4, voices, 4):
                base = i * (128 if dc else 32)
                level = (step * 19 + i * 3) % 57
                pan_value = ((step ^ i) & 7) | ((step & 1) << 4)
                if dc:
                    regs += [(base + 40, (level << 8) | 0x20),
                             (base + 36, 0xf00 | pan_value),
                             (base + 28, 0x1003 | ((step % 3) << 8))]
                else:
                    regs += [(base + 12, level), (base + 22, 0xe000 | (pan_value << 8) |
                                                  (0x80 if not i else 0)),
                             (base + 18, 0x1003 | ((step % 3) << 8))]
            regs.append((0x3000 if dc else 0x700, (step + 1) * 0x100))
            regs.append((0x3404 if dc else 0x802, 0xa000 | ((32 + step % 4) << (7 if dc else 6))))
        if memory:
            for j in range(16):
                addr = 0x6000 + 4 * (j + step) - (0x800000 if dc else 0x100000)
                regs.append((addr, (0x20b + step * 31 + j * 23) & 0x7fff))
            regs.append((0x70000 + step * 4096 - (0x800000 if dc else 0x100000), step + 27))
        for i in range(voices):
            if i%3==step%3:
                regs.append((i*(128 if dc else 32)+(24 if dc else 16),(i*37+step*53)%1024))
        regs.append(None)
    code=dreamcast(regs) if dc else saturn(regs)
    if bus:
        # A mixed arithmetic / memory loop interleaved with the register updates.
        if dc:
            # mov r5,#0x10000; ldr; eor; add; str; subs; bhi; b next event
            loop = [0xe3a05801, 0xe5954000, 0xe0244002, 0xe284400d,
                    0xe5854000, 0xe2522009, 0x8afffff9, 0xeafffff3]
            code = pack('<I', 0xe28f002c) + code[4:20] + pack('<8I', *loop) + code[36:]
        else:
            # addq.w #1,$10000; dbra d0,repeat
            code = code.replace(pack('>HHHH', 0x303c, 65535, 0x51c8, 0xfffe),
                                pack('>HHHIHH', 0x303c, 20000, 0x5279, 0x10000, 0x51c8, 0xfff8))
    if busy:
        if dc:
            # ADD r3, r3, #7 then B -3 in place of SUBS/BNE.
            code=code[:20]+pack('<II',0xe2833007,0xeafffffd)+code[28:]
        else:
            code=code.replace(pack('>HHHH',0x303c,65535,0x51c8,0xfffe),pack('>HHHH',0x5243,0x60fc,0x4e71,0x4e71))
    assert len(code) < 0x6000
    xs=[0]*256
    for i in range(2,234,11): xs[i] = (i*137)%1501 - 750
    if adpcm:xs=[(i*703)%65001-32500 for i in range(256)]
    samples=pack(('<' if dc else '>')+'256h',*xs)
    return pack('<II',2 if dc else 1,0)+(code.ljust(0x6000,b'\0')+samples).ljust(32764,b'\0')

variants={
    'base':{}, 'noise':dict(lfo=True, noise=True, ring=True),
    'change':dict(fx=16, envelope=True, change=True, pan=True, lfo=True), 'memory':dict(memory=1), 'many':dict(memory=53),
    'bus':dict(bus=True), 'echo':dict(fx=16,echo=True), 'lfo':dict(lfo=True), 'env':dict(envelope=True), 'adpcm':dict(adpcm=True),
    'ring':dict(ring=True), 'dsp2':dict(fx=2), 'dsp8':dict(fx=8), 'dsp16':dict(fx=16),
    'dsp32':dict(fx=32), 'dsp64':dict(fx=64), 'dsp128':dict(fx=128),
    'busy':dict(busy=True), 'pan':dict(pan=True),
    'combined':dict(pan=True,envelope=True,lfo=True,fx=16)
}


def interrupt(dc, enabled):
    # One diagnostic channel. Timer A periodically changes pitch through the
    # sound CPU's normal FIQ / level-1 path and acknowledges the timer.
    code = bytearray(0x100)
    mask = 64 if enabled else 0
    if dc:
        struct.pack_into('<I', code, 0, 0xea00003e)       # reset -> 0x100
        struct.pack_into('<I', code, 28, 0xea000007)      # FIQ -> 0x40
        # Banked registers. Update slot 0, clear the timer and return from FIQ.
        handler = [0xe59f801c, 0xe2899049, 0xe20990ff, 0xe5889018,
                   0xe59f8010, 0xe3a0a040, 0xe588a0a4, 0xe588a504,
                   0xe25ef004, 0x800000, 0x802800]
        struct.pack_into('<11I', code, 0x40, *handler)
        code += dreamcast([(0x289c, 0), (0x2800, 15), (4, 0x6000), (12, 256),
                           (16, 31), (36, 0xf00), (40, 0x20), (0, 0xc200),
                           (0x28a8, 0x40), (0x28ac, 0), (0x28b0, 0),
                           (0x2890, 0x200), (0x289c, mask)])
    else:
        struct.pack_into('>II', code, 0, 0x7fff0, 0x100)
        struct.pack_into('>I', code, 25 * 4, 0x80)
        # ADDI.W / ANDI.W / two writes / RTE.
        handler = bytes.fromhex('0641 0049 0241 00ff 33c1 00100010 33fc 0040 00100422 4e73')
        code[0x80:0x80 + len(handler)] = handler
        code += saturn([(0x400, 15), (2, 0x6000), (6, 256), (8, 31),
                        (22, 0xe000), (0, 0x1820), (0x424, 64),
                        (0x418, 0x200), (0x41e, mask)])[8:-2]
        code += bytes.fromhex('46fc 2000 60fe')   # unmask level 1, idle
    samples = [((i * 1001) % 16001 - 8000) if i % 29 == 0 else 0 for i in range(256)]
    data = pack(('<' if dc else '>') + '256h', *samples)
    vector = code.ljust(0x6000, b'\0') + data
    return pack('<II', 1 + dc, 0) + vector.ljust(32764, b'\0')


def diagnostic(dc):
    for index, voices in enumerate((8, 16, 32)):
        yield str(voices), song(dc, index)
    for name in ('adpcm' if dc else 'ring', 'combined', 'dsp128', 'busy', 'memory', 'many', 'bus', 'echo',
                 'noise', 'change'):
        yield name, extended(dc, 16, **variants[name])
    yield 'dense', extended(dc, 64 if dc else 32, **variants['combined'])
    yield 'timer-off', interrupt(dc, False)
    yield 'timer-on', interrupt(dc, True)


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
    names = set(re.findall(r'&([a-zA-Z_0-9]+_ops)\b', (RENDER / 'render.c').read_text())) - {'ssf_ops', 'dreamcast_ops'}
    stubs.write_text('#include "formats.h"\nconst decoder_ops_t ' + ', '.join(sorted(names)) + ';\n')
    objects = []
    for src in ('render.c', 'load.c', 'tags.c', 'sjis.c', 'psf/container.c', 'psf/unpack.c', 'sega/sega.c',
                'sega/core/arm.c', 'sega/core/dcsound.c', 'sega/core/satsound.c', 'sega/core/yam.c',
                'sega/core/c68k/c68k.c', 'sega/core/c68k/c68kexec.c', stubs):
        obj = out / (Path(src).stem + '.o')
        check = ['-Wall', '-Wextra', '-Werror', '-fstack-usage'] if src == 'sega/sega.c' else []
        sp.run(cc + check + ['-include', 'alloc.h', '-c', src, '-o', obj], cwd=RENDER, check=True)
        objects.append(obj)
    sp.run(cc + link + ['-include', 'stdbool.h', 'test.c', *objects, '-lm', '-o', out / 'test'],
           cwd=RENDER, check=True)
    if not arm:
        sp.run(cc + link + ['-Wall', '-Wextra', '-Werror', '-Wno-unused-parameter',
                             'sega/test.c', *objects[1:], '-lm', '-o', out / 'probe'],
               cwd=RENDER, check=True)
    return (['qemu-arm', '-cpu', 'arm11mpcore'] if arm else []) + [out / 'test']


def execute(cmd, packet, code=0, **opts):
    p = sp.run(cmd, input=packet, capture_output=True, timeout=30, **opts)
    if p.returncode != code:
        raise AssertionError(f'{cmd} returned {p.returncode} (expected {code})\n{p.stderr[:1400]!r}')
    return p


# SHA-256 of the stereo signed Q31 results generated with upstream 2998a4b.
REFERENCE = {
    'ssf-8': '1171412acfac7c38dd14ba7c1acbbe4d0b62a46e1329abaa3e1ceb6b6ad452fc',
    'ssf-16': 'aa48fc705f611e255c16cd344f8dfcff8ecd2bf2c8dc295b64909594d86f7e1c',
    'ssf-32': 'a05eb56cbab141d3687909d3c235b5412b58f78e87f8533efbed7b16b4ff4ad1',
    'ssf-ring': '790506d803ff43d5cb8d23e3de81c4195b027bb958e0287929f85731135c52fb',
    'ssf-combined': '5a969abcbb4dc95be2f0f9f4aca7645a2bcdd5e12002fef60a1e128a8af9ce1c',
    'ssf-dsp128': '840d904767426ac83fb608c0cb9ccc8b226b9466b78a99d347ae9ecf78f7d4ec',
    'ssf-busy': 'ec61b79ec6fb1ef295bd2d18f4dd55ad9f833447f7d5a05a01c11cb099d4e4b5',
    'ssf-memory': 'a0aaf810c095a661e003af54c090dfb8f16e6ab477aaa2ce8002a09b5db1101b',
    'ssf-many': '0d521fc248a5d696747a116dfa684de24135ded405b1870f817e7c77b4dd4023',
    'ssf-bus': 'caea82a4be0e92b5eda4d285e6b58c6164a734c4b0b80868d3097efe72a9628c',
    'ssf-echo': 'c24d4c0160b10594bfbb12d8e1d347eeb0461e4f33c7052abb43c3d26fabbaa3',
    'ssf-noise': 'b2861e64b83786396416835381965f2905da2eae935ed0d8d82299a0cb37ec67',
    'ssf-change': 'cbbc338c5c3c9853d23e5a4f03261728b7e1fccecdc644583d29040131c3a23f',
    'ssf-dense': 'fb992b6960c364cceef92c318539c97ecfd306efbbdac7b55df12e120ab83001',
    'ssf-timer-off': 'da64207e574310af1466d9b3e45913342b0d2821c35225e77a01c0b3eca78d88',
    'ssf-timer-on': '1b15685738e135849db2c41fa496f8a7417f9451548dd7fb485d202328d3f5e0',
    'dsf-8': '7d3eee6427677aafaf453a12841fca8d21a82f7333da15777ee2de89a5ac1db6',
    'dsf-16': '0e05dda71b562e9a4a1763874fae1822e1daa1a84511168116d982bb113d50ef',
    'dsf-32': '3b5ba2884fbb4ce102c41e13f5a80b8a348b5a892c08e8b291e3c034668bf120',
    'dsf-adpcm': '41bd0b33be4110b50c7b67aefde5522401120ccdcc8af8c358738c1b61e06e95',
    'dsf-combined': '4390f6e895424fafab7a165faca5cb4bce58358809e514aa6b0ad14844c33842',
    'dsf-dsp128': '47a99420ea4aed36fcfa52a1f0d92ac272db2b6b545937431efdb676e5bbf21e',
    'dsf-busy': 'a69a05dd8a716f0c6f0a2334aa889c61956f2b66e9f5d457019f810045fc5912',
    'dsf-memory': '912b9f3ce66b9bcc685ec45603c106443c961ba0b51a8e6d75bf84032398035b',
    'dsf-many': 'fb574dd5ff36300506bfcd86cdec898f9a1babd9195bd508c72a1be55c61af7e',
    'dsf-bus': '6c2f3a47dc7168322b5550aa646ea106aa15d733239ab2285ec52aa262b53a83',
    'dsf-echo': '12fd37beef30102ee17e5a58dfeed2071851b623b770f8698698cd687e4453ce',
    'dsf-noise': 'dae1f801f431435dbed0ca74f7369268ae3f10e3e63e8988b27101cfab017da6',
    'dsf-change': 'f4698cb6649cddfcf4ddaf7ea837cf3c867a3f136ee46eae5f3bb74d1c04a2c8',
    'dsf-dense': '05b6636732be0a20efd01b2a6ef80f810035584100d6f020788202076b382b82',
    'dsf-timer-off': 'da64207e574310af1466d9b3e45913342b0d2821c35225e77a01c0b3eca78d88',
    'dsf-timer-on': '1b15685738e135849db2c41fa496f8a7417f9451548dd7fb485d202328d3f5e0',
}


def check_dispatch(src):
    # Exhaustively compare the compact C68K map against the pinned C switch.
    # Re-expand address helpers and fixed cycle costs before the comparison.
    path = RENDER / 'sega/core/c68k'
    data = (path / 'opcode_map.inc').read_text()
    tables = re.findall(r' = \{(.*?)\};', data, re.S)
    page, column, opmap, descriptors = [
        [int(s, 0) for s in re.findall(r'0x[0-9a-f]+|\d+', block)] for block in tables]
    addr = (path / 'addresses.inc').read_text()
    forms = {int(i): body for i, body in re.findall(r'case (\d+):\n(.*?)\n +break;', addr, re.S)}
    ops = (path / 'operations.inc').read_text()
    handlers = {int(i): body for i, body in re.findall(
        r'^case (\d+):\n(.*?)(?=^// \w+\ncase |\Z)', ops, re.M | re.S)}

    def simplify(body):
        # Idle-loop folding is local to BRA.S and DBF. Their ordinary
        # single-iteration semantics and cycle charges must still match.
        body = re.sub(r'if \(\(s16\)FETCH_WORD == -2 && CCnt > 10\).*?\}', '', body, flags=re.S)
        body = re.sub(r'if \(\(s8\)Opcode == -2 && CCnt > 10\).*?;', '', body)
        body = re.sub(r'//[^\n]*', '', body)
        # Unsigned shift literals and the zero-extended DIVU intermediates
        # preserve the original bit operations while avoiding host-width issues.
        compact = re.sub(r'\s+', '', body).replace('1u<<', '1<<')
        return compact.replace('((s64)dst/src)', 'dst/src').replace('((s64)dst%src)', 'dst%src')

    expanded = [None]
    for desc in descriptors[1:]:
        body = handlers[desc & 1023].replace('RET(desc >> 20)', f'RET({desc >> 20})')
        for shift in (10, 15):
            index = desc >> shift & 31
            if index:
                body = body.replace(f'adr = ea(CPU, &PC, Opcode, (desc >> {shift}) & 31);', forms[index])
        expanded.append(simplify(body))
    old = '\n'.join((src / f'c68k/c68k_op{k:X}.inc').read_text() for k in range(16))
    groups = re.split(r'((?:(?:case 0x[0-9A-F]{4}:|//[^\n]*)\s*)+)(?=\{)', old)
    original = [None] * 65536
    for i in range(1, len(groups), 2):
        body = simplify(groups[i + 1])
        for code in re.findall(r'case 0x([0-9A-F]{4}):', groups[i]):
            original[int(code, 16)] = body
    assert sum(x is not None for x in original) == 54600
    for opcode, body in enumerate(original):
        compact = expanded[opmap[25 * page[opcode >> 6] + column[opcode & 63]]]
        assert compact == body, (hex(opcode), body, compact)
    print('C68K: all 65536 dispatch entries match', flush=True)

def check_upstream(out, src):
    # Only the original CPU/mixer source at the pinned revision is used.
    files = ['arm.c', 'arm.h', 'dcsound.c', 'dcsound.h', 'emuconfig.h', 'satsound.c', 'satsound.h',
             'sega.c', 'sega.h', 'yam.c', 'yam.h', 'c68k/core.h', 'c68k/c68k.c', 'c68k/c68k.h',
             'c68k/c68kexec.c', 'c68k/c68kmac.inc', 'c68k/c68k_ini.inc']
    files += [f'c68k/c68k_op{h:X}.inc' for h in range(16)]
    digest = hashlib.sha256()
    for name in sorted(files):
        digest.update((src / name).read_bytes().replace(b'\r\n', b'\n'))
    if digest.hexdigest() != 'e32f36c9c96c43421f32a90f57c7236d288abb90b3845d4bb3483c7c10362eb1':
        raise ValueError('Expected the unmodified Core directory of Highly Theoretical 2998a4b')
    check_dispatch(src)
    # Two build-only adaptations for devkitARM. Keep source inputs untouched.
    sat = (src / 'satsound.c').read_text()
    sat = re.sub(r'(C68k_Set_Fetch.*), RAMBYTEPTR\);', r'\1, (pointer)RAMBYTEPTR);', sat)
    yam = (src / 'yam.c').read_text()
    yam = re.sub(r'^#define __fastcall .*', '#undef __fastcall\n#define __fastcall', yam, flags=re.M)
    (out / 'satsound.c').write_text(sat)
    (out / 'yam.c').write_text(yam)
    oracle = out / 'reference'
    cmd = ['arm-none-eabi-gcc', '-O2', '-fno-strict-aliasing', '-fwrapv', '-ffunction-sections',
           '-fdata-sections', '-march=armv6k', '-mtune=mpcore', '-mfloat-abi=hard', '-mfpu=vfp',
           '-mtp=soft', '-marm', '-nostartfiles', '-specs=nosys.specs',
           '-Wl,-e,_start,-Ttext-segment=0x10000,--gc-sections', '-DEMU_COMPILE', '-DEMU_LITTLE_ENDIAN',
           '-DC68K_NO_JUMP_TABLE', '-DUPSTREAM', '-I', src, out / 'satsound.c', out / 'yam.c']
    cmd += [src / p for p in ('sega.c', 'dcsound.c', 'arm.c', 'c68k/c68k.c', 'c68k/c68kexec.c')]
    sp.run(cmd + ['sega/test.c', '-lm', '-o', oracle], cwd=RENDER, check=True)
    for dc in (0, 1):
        for name, image in diagnostic(dc):
            raw = execute(['qemu-arm', '-cpu', 'arm11mpcore', oracle], image).stdout
            assert len(raw) == RATE * LENGTH * 4 and any(raw)
            q31 = bytearray(len(raw) * 2)
            q31[2::4] = raw[0::2]
            q31[3::4] = raw[1::2]
            key = ('dsf-' if dc else 'ssf-') + name
            assert hashlib.sha256(q31).hexdigest() == REFERENCE[key], key
    print(f'upstream: {len(REFERENCE)} independent diagnostic programs match', flush=True)


def valid(dc):
    version = 0x11 + dc
    lib = 'driver.dsflib' if dc else 'driver.ssflib'
    link = b'_lib=' + lib.encode() + b'\n'
    prefix = 'dsf-' if dc else 'ssf-'
    for name, image in diagnostic(dc):
        yield prefix + name, case(dc, file(image[4:], version=version)), None
    raw = song(dc, 0)[4:]
    base = file(raw, version=version)
    main = file(tags=TAGS + link, version=version)
    expect = prefix + '8'
    yield prefix + 'mini', case(dc, main, [(lib, base)]), expect
    yield prefix + 'stored', case(dc, file(raw, version=version, level=0)), expect
    yield prefix + 'resample', case(dc, base, rate=48000), None
    yield prefix + 'volume', case(dc, file(raw, TAGS + b'volume=0.5\n', version)), None
    yield prefix + 'fade', case(dc, file(raw, TAGS + b'fade=0.375\n', version)), None
    # Write to an odd address in the main file, then overlay the final library.
    region = 0x6001
    patch = pack('<I', region) + raw[4 + region:4 + region + 197]
    overlay = file(pack('<I', region) + bytes(197), TAGS + link + b'_lib2=last\n', version)
    blank = raw[:4 + region] + bytes(197) + raw[4 + region + 197:]
    yield prefix + 'overlay', case(dc, overlay, [
        (lib, file(blank, version=version)), ('last', file(patch, version=version))]), expect
    nested = file(patch, b'_lib=folder/base\n', version)
    yield prefix + 'nested', case(dc, main, [
        (lib, nested), ('folder/base', file(blank, version=version))]), expect
    # Cross multiple 32 KiB inflater windows and finish on the last legal RAM byte.
    size = 0x800000 if dc else 0x80000
    yield prefix + 'full', case(dc, file(raw.ljust(4 + size, b'\x01'), version=version)), expect
    for n in (1, 3, 7):
        split = file(pack('<I', n) + raw[n + 4:], TAGS + link, version)
        yield prefix + 'split' + str(n), case(dc, split, [
            (lib, file(raw[:4 + n], version=version))]), expect


def invalid(dc):
    version = 0x11 + dc
    size = 0x800000 if dc else 0x80000
    raw = song(dc, 0)[4:]
    base = file(raw, version=version)
    yield 'short', case(dc, base[:15]), 0
    yield 'truncated', case(dc, base[:45]), 0
    yield 'wrong-signature', case(dc, b'DSD ' + base[4:]), 0
    yield 'crc', case(dc, base[:12] + bytes(x ^ 0x40 for x in base[12:16]) + base[16:]), 0
    yield 'wrong-system', case(dc, file(raw, version=0x12 - dc)), 3
    yield 'reserved', case(dc, file(raw, version=version, reserved=b'\x01')), 3
    yield 'missing', case(dc, file(version=version)), 0
    yield 'overflow', case(dc, file(pack('<I', 0xffffffff) + b'\x01', version=version)), 0
    yield 'end', case(dc, file(pack('<I', size) + b'\x01', version=version)), 0
    yield 'last', case(dc, file(pack('<I', size - 1) + b'\x01\x02', version=version)), 0
    for count in range(1, 5):
        yield 'partial' + str(count), case(dc, file(bytes(count), version=version)), 0
    pc = pack('<I', 0xea200000) if dc else pack('>II', 0x70000, size)
    yield 'bad-pc', case(dc, file(pack('<I', 0) + pc, version=version)), 0
    mini = file(tags=TAGS + b'_lib=a\n', version=version)
    yield 'missing-library', case(dc, mini), 2
    yield 'wrong-library', case(dc, mini, [('a', file(raw, version=1))]), 3
    yield 'lib-loop', case(dc, mini, [('a', mini)]), 0
    yield 'lib-cut', case(dc, mini, [('a', base[:19])]), 0
    for i, name in enumerate((b'../a', b'/a', b'\\a', b'X:a', b'*bank', b'a/../b', b'a\\..\\b')):
        bad = file(raw, TAGS + b'_lib=' + name + b'\n', version)
        yield f'bad-name{i}', case(dc, bad), 0


def check(out, mode, known, vectors):
    cmd = compile_one(out, mode)
    arm = mode == 'arm'
    peak = [0, 0]
    positives = negatives = frames = verified = 0
    probe = out / mode / 'probe'

    def test(packet, reason=-1, song=0, cancel=0, budget=0, expected=RATE * LENGTH):
        p = execute([probe, str(reason), str(song), str(cancel), str(budget), str(expected)], packet)
        return int(p.stdout)

    for dc in (0, 1):
        prefix = 'dsf-' if dc else 'ssf-'
        for name, packet, target in valid(dc):
            try:
                if vectors:
                    (vectors / name).write_bytes(packet)
                run = execute(cmd, packet)
                hz, = struct.unpack_from('<I', packet, 8)
                n = hz * LENGTH + (hz * 375 // 1000 if name.endswith('-fade') else 0)
                assert len(run.stdout) == n * 8 and any(run.stdout)
                if arm:
                    memory, made = unpack('<II', run.stderr[-8:])
                    assert made == n
                else:
                    memory = test(packet, song=1, expected=n)
                peak[dc] = max(peak[dc], memory)
                digest = hashlib.sha256(run.stdout).hexdigest()
                assert known.setdefault(name, digest) == digest
                if target or name in REFERENCE:
                    assert digest == REFERENCE[target or name]
                    if not target:
                        verified += n
                if name == prefix + 'timer-off':
                    unmodulated = run.stdout
                if name == prefix + 'timer-on':
                    first = next(i // 8 for i, (x, y) in enumerate(zip(unmodulated, run.stdout)) if x != y)
                    assert first == 1025
                if name == prefix + '8':
                    normal = run.stdout
                if name.endswith('-volume'):
                    for (v,), (u,) in zip(struct.iter_unpack('<i', run.stdout), struct.iter_unpack('<i', normal)):
                        assert v == (u >> 17) * 65536
                if name.endswith('-fade'):
                    assert run.stdout[:len(normal)] == normal
                    assert not any(run.stdout[-32:])
                if name.removeprefix(prefix) in {'8', 'memory', 'many', 'echo', 'bus', 'overlay', 'resample', 'fade',
                                                   'timer-on', 'change', 'noise'}:
                    saved = execute(cmd, run_mode(packet, 0))
                    if not arm:
                        assert b'off by 0 and 0 parts' in saved.stderr
                positives += 1
                frames += n
            except Exception as exc:
                raise RuntimeError(f'{mode} failed on {name}') from exc
        for name, packet, reason in invalid(dc):
            try:
                execute(cmd, packet, code=2)
                if not arm:
                    test(packet, reason)
                negatives += 1
            except Exception as exc:
                raise RuntimeError(f'{mode} failed on {prefix}{name}') from exc
        if not arm:
            raw = song(dc, 0)[4:]
            normal = case(dc, file(raw, version=0x11 + dc))
            test(normal, 0, song=2)
            test(normal, 1, budget=240000)
            test(normal, 0, cancel=1)
            test(normal, 0, cancel=4)
            no_length = TAGS.split(b'length=')[0]
            test(case(dc, file(raw, no_length, 0x11 + dc)), -3, expected=158 * RATE)
            test(case(dc, file(raw, TAGS + b'fade=121\n', 0x11 + dc)), -3, expected=122 * RATE)
            test(normal, budget=8650000 if dc else 790000)
            for packet in (normal, next(p for name, p, _ in valid(dc) if name == prefix + 'overlay')):
                execute(cmd, packet, env={**os.environ, 'DAMAGE': '200'})
    print(f'{mode}: {positives} accepted, {negatives} rejected, {frames} stereo frames, '
          f'{verified} upstream, SSF / DSF peak bytes {peak}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--arm', action='store_true', help='also compile and run under ARM11 QEMU')
    parser.add_argument('--sanitize', action='store_true', help='also run ASan + UBSan')
    parser.add_argument('--reference', type=Path, help='local upstream Core directory at 2998a4b')
    parser.add_argument('--vectors', type=Path, help='save diagnostics for cost.py')
    args = parser.parse_args()
    if args.vectors:
        args.vectors.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as work:
        out = Path(work)
        if args.reference:
            check_upstream(out, args.reference.resolve())
        known = {}
        check(out, 'host', known, args.vectors)
        if args.sanitize:
            check(out, 'sanitize', known, None)
        if args.arm:
            check(out, 'arm', known, None)


if __name__ == '__main__':
    main()
