#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Firmware-free PSF2 diagnostics. Generates a tiny IRX, not an SDK or game image.
Only deterministic sparse ADPCM pulses. The two-bank reference uses direct
register writes so it can also check the IOP's libsd and file layer.
"""
import argparse
import os
from pathlib import Path
import random
import struct
import subprocess
import zlib
from tempfile import TemporaryDirectory

def u32(*x):
    return struct.pack("<" + "I" * len(x), *(v & 0xffffffff for v in x))

def pad(x, n=4):
    return x + bytes(-len(x) % n)

def disk(tree):
    data = bytearray()
    def put(files):
        start = len(data)
        data.extend(u32(len(files)) + bytes(len(files) * 48))
        for i, (name, file) in enumerate(files.items()):
            at = start + 4 + 48*i
            name = name.encode("ascii")
            assert 0 < len(name) <= 36
            data[at:at+len(name)] = name
            if isinstance(file, dict):
                data[at+36:at+40] = u32(len(data))
                put(file)
            elif file:
                block = 511
                data[at+36:at+48] = u32(len(data), len(file), block)
                parts = [zlib.compress(file[j:j+block]) for j in range(0, len(file), block)]
                data.extend(u32(*map(len, parts)) + b"".join(parts))
    put(tree)
    return bytes(data)

def psf2(tree, tags="", *, seconds="0.80", hz=60):
    raw = disk(tree) if isinstance(tree, dict) else tree
    txt = f"title=Impulse test\nlength={seconds}\nfade=0\n_refresh={hz}\n{tags}"
    return b"PSF\x02" + u32(len(raw), 0, 0) + raw + b"[TAG]" + txt.encode("ascii")

def packet(main, side=None, *, mode=0, rate=48000):
    files = side or {}
    return u32(15, len(main), rate, mode, len(files)) + main + b"".join(
        struct.pack("<32sI", name.encode("ascii"), len(data)) + data for name, data in files.items())

def pulses(count=97, seed=916):
    rand = random.Random(seed)
    blocks = []
    for i in range(count):
        x = bytearray(16)
        x[0] = 1
        x[1] = (4 if i == 0 else 0) | (3 if i == count - 1 else 0)
        if rand.randrange(3) == 0 or i in (0, 1, count - 1):
            x[rand.randrange(3, 16)] = rand.choice((2, 7, 9, 11, 15)) << (4 * rand.randrange(2))
        blocks.append(bytes(x))
    return b"".join(blocks)

class IRX:
    def __init__(self):
        self.buf = bytearray()
        self.labels = {}
        self.rels = []
        self.stubs = {}

    def mark(self, name):
        assert name not in self.labels
        self.labels[name] = len(self.buf)

    def emit(self, *words):
        self.buf.extend(u32(*words))

    def ref(self, name, kind, op):
        self.rels.append((len(self.buf), name, kind))
        self.emit(op)

    def li(self, reg, value):
        if isinstance(value, str):
            self.ref(value, 5, 0x3c000000 | reg << 16)
            self.ref(value, 6, 0x24000000 | reg << 21 | reg << 16)
        elif isinstance(value, tuple):
            self.mov(reg, value[0])
        elif 0 <= value < 65536:
            self.emit(0x34000000 | reg << 16 | value)
        else:
            self.emit(0x3c000000 | reg << 16 | (value >> 16 & 65535),
                      0x34000000 | reg << 21 | reg << 16 | (value & 65535))

    def mov(self, dst, src):
        self.emit(src << 21 | dst << 11 | 0x21)

    def call(self, lib, fn, *args):
        for i, arg in enumerate(args):
            if i < 4:
                self.li(4+i, arg)
            else:
                self.li(8, arg)
                self.emit(0xafa80000 | (4*i))
        name = f"{lib}:{fn}"
        self.stubs.setdefault(lib, {})[name] = fn
        self.ref(name, 4, 0x0c000000)
        self.emit(0)

    def done(self, back=23, result=0):
        self.li(2, result)
        self.emit(back << 21 | 8, 0)

    def direct(self, off, value, size=2):
        self.li(8, value)
        self.emit((0xa5a80000 if size == 2 else 0xada80000) | off)

    def raw(self, name, data):
        self.mark(name)
        self.buf.extend(pad(data))

    def finish(self, *, kind=0xff80, version=0, bad_reloc=False, exports=False):
        for lib, ids in self.stubs.items():
            self.emit(0x41e00000, 0, 0x101)
            self.buf.extend(struct.pack("<8s", lib.encode()))
            for name, ordinal in ids.items():
                self.mark(name)
                self.emit(0x03e00008, 0x24000000 | ordinal)
            self.emit(0, 0)
        text = len(self.buf)
        if exports:
            self.mark("export")
            self.emit(0x41c00000, 0, 0x101)
            self.buf.extend(b"pulse\0\0\0")
            for _ in range(5):
                self.ref("exported", 2, 0)
            self.emit(0)
        records = bytearray()
        for at, ref, op in self.rels:
            address = self.labels[ref]
            v, = struct.unpack_from("<I", self.buf, at)
            if op == 2: v |= address
            elif op == 4: v |= address >> 2
            elif op == 5: v |= (address + 0x8000) >> 16
            elif op == 6: v |= address & 65535
            self.buf[at:at+4] = u32(v)
            records.extend(u32(at, op))
        if bad_reloc:
            records.extend(u32(0x1ffffc, 2))
        meta = pad(u32(0xffffffff, 0, 0, text, len(self.buf)-text, 256) + b"\x01\x01diagnostic\0")
        ph, entry, moff = 52, 0, 52+64
        start = moff + len(meta)
        rel = start + len(self.buf)
        sh = rel + len(records)
        header = struct.pack("<16sHHIIIIIHHHHHH", b"\x7fELF\1\1\1", kind, 8, 1, entry, ph, sh,
                             0x1000 | version, 52, 32, 2, 40, 4, 0)
        hdrs = u32(0x70000080, moff, 0, 0, len(meta), len(meta), 4, 4)
        hdrs += u32(1, start, 0, 0, len(self.buf), len(self.buf)+256, 7, 4)
        sections = bytes(40) + u32(0, 1, 6, 0, start, len(self.buf), 0, 0, 4, 0)
        sections += u32(0, 9, 0, 0, rel, len(records), 0, 1, 4, 8)
        sections += u32(0, 0x70000080, 0, 0, moff, len(meta), 0, 0, 4, 0)
        return header + hdrs + meta + self.buf + records + sections

def driver(*, voices=2, direct=False, mode="", kind=0xff80, delay=0, pitch=4096,
           bad_reloc=False, seed=916, use_lib=False):
    assert 1 <= voices <= 48
    x = IRX()
    x.mov(23, 31)
    if mode == "spin": x.emit(0x1000ffff, 0)
    if mode == "unknown": x.call("noexist", 79)
    if mode == "badopcode": x.emit(0xffffffff)
    if mode == "skipped": x.emit(0x10000002, 0, 0xffffffff)
    if mode == "badmem": x.call("sysclib", 14, 0x1ffffc, 0, 8)
    if mode == "badlen": x.call("sysclib", 14, 0, 0, 0xffffffff)
    if mode == "silent": x.done()
    if mode in ("submodule", "export"):
        x.call("modload", 7, "name", 0, 0, 0)
        if mode == "export": x.call("pulse", 4)
        x.done()
        x.raw("name", b"hefile:/sub.irx\0")
        return x.finish()
    if mode == "provider":
        x.call("loadcore", 6, "export")
        x.done()
        x.mark("exported")
    if mode == "timer":
        x.call("timrman",4,1,32,1)
        x.mov(16,2)
        x.call("timrman",16,(16,))
        x.mov(17,2)
        x.call("intrman",4,(17,),1,"alarm",0)
        x.call("timrman",11,(16,),368640)
        x.call("timrman",7,(16,),0x58)
        x.call("intrman",6,(17,))
        x.done()
        x.mark("alarm")
    if mode in ("signal","event"):
        event = mode == "event"
        x.call("thevent" if event else "thsemap",4,"flag")
        x.mov(18,2)
        x.call("thbase",4,"attrs")
        x.call("thbase",6,(2,),(18,))
        if event: x.call("thevent",10,(18,),4,1,0)
        else: x.call("thsemap",8,(18,))
    if mode == "thread":
        x.call("thbase", 4, "attrs")
        x.call("thbase", 6, (2,), 0)
        x.done()
        x.mark("task")
    if mode == "alarm":
        x.call("thbase", 39, 10000, "clock")
        x.call("thbase", 35, "clock", "alarm", 0)
        x.done()
        x.mark("alarm")
    if mode == "vblank":
        x.call("vblank", 8, 0, 32, "alarm", 0)
        x.done()
        x.mark("alarm")
    if mode in ("thread", "vblank", "alarm", "timer"): x.mov(23, 31)
    if mode == "provider": x.mov(22, 31)
    if delay: x.call("thbase", 33, delay)
    wave = pulses(seed=seed)
    if mode == "badfilter": wave = b"\xc0" + wave[1:]
    sound = 0x6000
    if not direct: x.call("libsd", 4, 0)
    if use_lib:
        if mode=="heap":
            x.call("heaplib",4,256,1)
            x.mov(19,2)
            x.call("heaplib",6,(19,),128)
            x.mov(20,2)
            x.call("sysclib",19,(20,),"format","folder","file")
            x.call("ioman",4,(20,),1,0)
        else:
            x.call("ioman", 4, "name", 1, 0)
        x.mov(16, 2)
        if mode=="heap": x.call("heaplib",6,(19,),len(wave))
        else: x.call("sysmem", 4, 0, len(wave), 0)
        x.mov(17, 2)
        x.call("ioman", 6, (16,), (17,), len(wave))
        x.call("ioman", 5, (16,))
        source = (17,)
    else:
        source = "blocks"
    if direct:
        x.li(13, 0x1f900000)
        x.direct(0x1a8, 0)
        x.direct(0x1aa, sound // 2)
        x.li(13, 0x1f800000)
        x.direct(0x10c0, source, 4)
        x.direct(0x10c4, 1 << 16 | len(wave) // 4, 4)
        x.direct(0x10c8, 0x01000201, 4)
        x.li(13, 0x1f900000)
    elif mode == "dmac":
        x.call("libsd",9,0x1e01,sound)
        x.call("dmacman",28,7,source,len(wave)//4,1,1)
        x.call("dmacman",32,7)
    else:
        x.call("libsd", 17, 0, 0, source, sound, len(wave))
        x.call("libsd", 19, 0, 1)
    if mode=="heap":
        x.call("heaplib",7,(19,),(17,))
        x.call("heaplib",5,(19,))
    for k in (0, 1):
        for side in (0, 1):
            if direct: x.direct(0x760 + 40*k + 2*side, 0x3fff)
            else: x.call("libsd", 5, 0x980 + 256*side + k, 0x3fff)
    masks = [0, 0]
    for z in range(voices):
        k, i = z % 2, z // 2
        selected = k | (i << 1)
        # Independent paths are easy to distinguish; later voices have
        # unrelated non-integer playback rates for the stress case.
        vol = 0x1800 if voices <= 2 else 0x140
        vel = [vol, 0] if k == 0 else [0, vol]
        pitch_here = pitch if voices <= 2 else 1024 + (z * 313 % 6144)
        if mode == "rapid": pitch_here = 0x3fff
        params = vel + [pitch_here, 15, 0x1fc0]
        off = 0x400 * k
        if direct:
            for a, v in enumerate(params): x.direct(off + 16 * i + a * 2, v)
            x.direct(off + 0x1c0 + i * 12, 0)
            x.direct(off + 0x1c2 + i * 12, sound // 2)
        else:
            for a, v in enumerate(params): x.call("libsd", 5, (a << 8) | selected, v)
            x.call("libsd", 9, 0x2000 | selected, sound)
        masks[k] |= 1 << i
    effects = {"room":1,"studio":2,"hall":5,"echo":7,"delayfx":8,"unavailable":6}
    if mode in effects:
        x.call("libsd",5,0x801,0x100)
        x.call("libsd",23,1,"attr")
        x.call("libsd",11,3,1)
    if mode == "note":
        for cmd, args, val in ((13,(60,0,60,0),4096),(13,(60,0,72,0),8192),
                               (13,(60,0,48,0),2048),(14,(60,0,8192),72*256)):
            x.call("libsd",cmd,*args)
            x.li(8,val)
            x.emit(0x10480002,0,0xffffffff)
    if mode in ("maxfx","stress","constfx"):
        cores = (0,1) if mode!="constfx" else (1,)
        for k in cores:
            x.call("libsd",23,k,"stressattr")
            x.call("libsd",11,2+k,1)
            if mode=="stress":
                x.call("libsd",7,0x1300|k,0xfffffe)
    if mode == "noise":
        x.call("libsd",11,9,60)
        x.call("libsd",7,0x1401,1)
    if mode in ("many_sweeps","overload"):
        for z in range(voices):
            x.call("libsd",5, ((z&1)<<8)|z,0x802c if mode=="overload" else 0x8038)
    if mode == "sweep": x.call("libsd",5,0x101,0xa038)
    if mode == "main_sweep": x.call("libsd",5,0xa81,0xa038)
    if mode == "pmon": x.call("libsd",7,0x1301,2)
    if mode in ("reverb", "badwork"):
        # Only the wet right channel of core 1. One low pass, two
        # independent two- and three-sample all-pass delay lines.
        x.call("libsd",5,0x801,0x100)
        x.call("libsd",5,0xc81,0x4000)
        x.call("libsd",9,0x1c01,0x1fe000)
        x.li(13,0x1f900000)
        if mode == "badwork": x.direct(0x73c,0)
        for a,word in ((0x2e4,2),(0x2e8,3),(0x2ec,0x110),(0x2f0,0x100),
                       (0x2f8,0x100),(0x30c,0x150),(0x310,0x140),
                       (0x32c,0x210),(0x330,0x200),(0x334,0x310),(0x338,0x300)):
            x.direct(0x400+a+2,word)
        for a in (0x774,0x776,0x786): x.direct(40+a,0x4000)
        x.call("libsd",11,3,1)
    if mode == "stream": x.call("libsd",18,0,0,0,1)
    if mode == "preset": x.call("libsd",23,0,0)
    for k, mask in enumerate(masks):
        if not mask: continue
        if direct:
            x.direct(k * 0x400 + 0x1a0, mask, 4)
        else:
            x.call("libsd", 7, 0x1500 | k, mask)
    if mode == "effect":
        x.call("libsd", 5, 0xb80, 0x7fff)
        x.call("libsd", 11, 2, 1)
    if mode == "late":
        x.call("thbase", 33, 500000)
        x.call("noexist", 100)
    if mode == "koff":
        x.call("thbase", 33, 250000)
        x.call("libsd", 7, 0x1600, 1)
    if mode == "paused":
        x.call("thbase", 24)
    x.done(back=22 if mode == "provider" else 23)
    if mode == "skipped": x.call("unused", 17)
    if mode=="heap":
        x.raw("format", b"hefile:/%s/%s.a\0")
        x.raw("folder", b"BANKS\0")
        x.raw("file", b"impulse\0")
    if mode in ("signal","event"):
        x.mark("task")
        x.mov(23,31)
        x.mov(16,4)
        x.call("thbase",33,10000)
        if mode=="signal": x.call("thsemap",6,(16,))
        else: x.call("thevent",6,(16,),4)
        x.done()
        x.raw("flag",u32(0,0,0,1))
    if use_lib: x.raw("name", b"hefile:/BANKS\\impulse.a\0")
    else: x.raw("blocks", wave)
    if mode in ("thread","signal","event"):
        x.mark("attrs")
        x.emit(0, 0)
        x.ref("task", 2, 0)
        x.emit(4096, 32)
    if mode in ("maxfx","stress","constfx"):
        x.raw("stressattr",u32(0,0x105,0x10001000,0,0))
    if mode in effects:
        x.raw("attr",u32(1,effects[mode] | 0x100,0x40000000,16,8 if mode=="echo" else 0))
    if mode == "alarm":
        x.raw("clock", bytes(8))
    return x.finish(kind=kind, exports=mode=="provider", bad_reloc=bad_reloc)

def basic(**opts):
    return psf2({"psf2.irx":driver(**opts)})

def mini():
    shared = psf2({"PSF2.IRX":driver(use_lib=True), "banks":{"impulse.a":pulses(seed=201)}})
    again  = psf2({"BANKS":{"impulse.a":pulses(seed=301)}}, "_lib=common.psf2lib\n")
    main   = psf2({"Banks":{"impulse.A":pulses()}}, "_lib=common.psf2lib\n_lib2=later.psf2lib\n")
    return main, {"common.psf2lib":shared, "later.psf2lib":again}

def expected(frames=38400, mode=""):
    # Independent scalar reference at pitch 0x1000, ADPCM filter 0. The
    # phase-zero coefficients are the four documented Gaussian tap values.
    data = pulses()
    raw = []
    for i in range(0, len(data), 16):
        for packed in data[i+2:i+16]:
            for q in (packed & 15, packed >> 4):
                raw.append((q if q < 8 else q-16) << 11)
    pcm = bytearray()
    lfsr = 0
    wet = []
    for i in range(frames):
        v = sum(k * raw[(i-j) % len(raw)] for j,k in enumerate((-1,4871,22963,4807)) if i >= j)
        mono = (((v * 16383) >> 16) * 0x1800 >> 16) * 32
        right = mono * 0x3fff >> 14
        left = ((right * 0x7fff >> 15) * 0x3fff) >> 14
        if mode == "sweep":
            gain = max(0,0x1800 - 4*((i+1)//8))
            right = (((v * 16383) >> 16) * gain >> 16) * 32 * 0x3fff >> 14
        if mode == "main_sweep":
            right = mono * max(0,0x3fff - 4*((i+1)//8)) >> 14
        if mode == "noise":
            bit = (lfsr & 0x9c00).bit_count() % 2 ^ 1
            lfsr = ((lfsr * 2) & 65535) | bit
            y = lfsr if lfsr < 32768 else lfsr - 65536
            gain = min(32767,14336*(i+1)) >> 1
            right = (((y*gain) >> 1) * 0x1800 >> 16) * 32 * 0x3fff >> 14
        if mode=="reverb": wet.append(mono >> 16)
        pcm.extend(struct.pack("<ii",left,right))
    if mode != "reverb": return bytes(pcm)
    # All 39 FIR taps, evaluated as a causal convolution outside the C
    # implementation. The two all-pass stages have zero gain, hence five
    # positions of pure delay in the 24 kHz feedback path.
    half = [-1,0,2,0,-10,0,35,0,-103,0,266,0,-616,0,1332,0,-2960,0,10246]
    taps = half + [16384] + half[::-1]
    def fir(buf, i):
        return sum(coef*buf[i-j] for j,coef in enumerate(taps) if j <= i)
    room = [0]*frames
    old = 0
    for i in range(1,frames-10,2):
        src = fir(wet,i) >> 16
        old += (src-old) >> 1
        room[i+10] = old >> 1
    return b"".join(struct.pack("<ii",0,((fir(room,i)>>14)*32768*16383)>>14) for i in range(frames))

def trials():
    ref = expected()
    def delayed(n):
        return bytes(n * 8) + ref[:-n*8]
    def positive(name, data, output=ref):
        return name, packet(data), output
    yield positive("PSF2",basic())
    yield positive("IRX2",basic(kind=0xff81))
    yield positive("dma4",basic(direct=True))
    yield positive("thread",basic(mode="thread"))
    yield positive("paused",basic(mode="paused"))
    yield positive("skipped",basic(mode="skipped"))
    yield positive("alarm",basic(mode="alarm"),delayed(480))
    for mode in ("timer","signal","event"):
        yield positive(mode,basic(mode=mode),delayed(480))
    yield positive("dmac",basic(mode="dmac"))
    yield positive("heap", psf2({"PSF2.IRX":driver(mode="heap",use_lib=True),"banks":{"Impulse.A":pulses()}}))
    yield positive("vblank60",basic(mode="vblank"),delayed(800))
    yield positive("vblank50",psf2({"psf2.irx":driver(mode="vblank")},hz=50),delayed(960))
    yield positive("delay",basic(delay=100000),delayed(4800))
    yield positive("koff",basic(mode="koff"),None)
    yield positive("48voice",basic(voices=48),None)
    yield positive("fx48",basic(voices=48,mode="maxfx"),None)
    yield positive("sw48",basic(voices=48,mode="many_sweeps"),None)
    yield positive("rapid48",basic(voices=48,mode="rapid"),None)
    yield positive("modfx8",basic(voices=8,mode="stress"),None)
    yield positive("modfx48",basic(voices=48,mode="stress"),None)
    yield positive("pitch",basic(pitch=0x17fd),None)
    for mode in ("noise","sweep","main_sweep","reverb"):
        yield positive(mode,basic(mode=mode),expected(mode=mode))
    yield positive("pmon",basic(mode="pmon",voices=4),None)
    yield positive("note",basic(mode="note"))
    for mode in ("room","studio","hall","echo","delayfx"):
        yield positive(mode,basic(mode=mode),None)
    yield positive("module",psf2({"psf2.irx":driver(mode="submodule"),"sub.irx":driver()}))
    yield positive("exports",psf2({"psf2.irx":driver(mode="export"),"sub.irx":driver(mode="provider")}))
    yield "miniPSF2", packet(*mini()), ref
    child = psf2({}, "_lib=shared.psf2lib\n")
    top = psf2({}, "_lib=set/driver.psf2lib\n")
    yield "nested", packet(top,{"set/driver.psf2lib":child,"set/shared.psf2lib":basic()}), ref
    yield positive("ioman",psf2({"PSF2.IRX":driver(use_lib=True),"banks":{"Impulse.A":pulses()}}))

def rejects():
    for mode in ("spin","silent","unknown","badmem","badlen","badfilter","badopcode","stream","badwork","preset","unavailable"):
        yield mode, packet(basic(mode=mode)), 2
    yield "overload", packet(basic(voices=48,mode="overload")), 2
    yield "late", packet(basic(mode="late"),mode=-1), 3
    yield "rel", packet(basic(bad_reloc=True)), 2
    yield "badtype", packet(basic(kind=2)), 2
    yield "noroot", packet(psf2({"data":b"test"})), 2
    yield "mixdup", packet(psf2({"psf2.irx":driver(),"PsF2.irx":driver()})), 2
    yield "dotdot", packet(psf2({"..":{"a":b"x"},"psf2.irx":driver()})), 2
    yield "missing", packet(mini()[0]), 2
    yield "path", packet(psf2({},"_lib=../outside.psf2lib\n"),{"../outside.psf2lib":basic()}), 2
    loop = psf2({},"_lib=loop.psf2lib\n")
    yield "recursive", packet(loop,{"loop.psf2lib":loop}), 2
    root = disk({"psf2.irx":driver()})
    for name, at, value in (("dircount",0,0xffffffff), ("offset",40,4), ("oversize",44,0xffffff00),
                            ("block",48,0), ("zlen",52,0xfffffffe)):
        yield name, packet(psf2(root[:at]+u32(value)+root[at+4:])), 2
    yield "zlib", packet(psf2(root[:-1]+bytes([root[-1]^1]))), 2
    yield "short", packet(psf2(root[:-1])), 2
    yield "truncated", packet(basic()[:61]), 2
    yield "program", packet(basic()[:8]+u32(1)+basic()[12:]), 2
    yield "otherpsf",packet(b"PSF\x01"+basic()[4:]),2

def verify(programs):
    for name,b,reference in trials():
        first = None
        for exe in programs:
            for playback in (False,True):
                data = b[:12]+u32(-1)+b[16:] if playback else b
                p = subprocess.run(exe, input=data, capture_output=True, timeout=20)
                assert p.returncode == 0, (name,exe,playback,p.returncode,p.stderr[:500])
                if not playback:
                    if len(exe) == 1:
                        assert b"off by 0 and 0" in p.stderr,(name,exe,p.stderr)
                    continue
                pcm = p.stdout
                assert len(pcm) == 38400*8 and any(pcm), (name,len(pcm))
                if first is not None: assert pcm==first, (name,exe,"mismatch")
                if reference is not None:
                    assert pcm == reference, (name,exe,"reference",next(i//8 for i,z in enumerate(zip(pcm,reference)) if z[0]!=z[1]))
                if name in ("room","studio","hall","echo","delayfx"):
                    assert not any(l for l,r in struct.iter_unpack("<ii",pcm))
                    assert any(r for l,r in struct.iter_unpack("<ii",pcm))
                if name=="sw48": assert zlib.crc32(pcm)==0x0217ce30
                if name=="modfx48": assert zlib.crc32(pcm)==0xb5699083
                if name=="koff":
                    assert not any(l for l,r in struct.iter_unpack("<ii",pcm[12032*8:]))
                    assert any(r for l,r in struct.iter_unpack("<ii",pcm[12032*8:]))
                first = pcm
        print(f"{name}: {len(first)//8} frames, crc {zlib.crc32(first):08x}, seeks exact", flush=True)
    bad=list(rejects())
    for name,b,rc in bad:
        for exe in programs:
            p = subprocess.run(exe, input=b, capture_output=True, timeout=20)
            assert p.returncode==rc,(name,exe,p.returncode,rc,p.stderr[:500])
    print(f"{len(bad)} rejection/error cases across {len(programs)} target(s)",flush=True)

def check_app(exe):
    checked = 0
    for label,b,ref in trials():
        if label == "nested":
            name = "nested.minipsf2"
            main = psf2({}, "_lib=set/driver.psf2lib\n")
            libs = {"set/driver.psf2lib":psf2({}, "_lib=shared.psf2lib\n"), "set/shared.psf2lib":basic()}
        elif label == "miniPSF2":
            name = "driver.minipsf2"
            main,libs = mini()
        else:
            name = label + ".psf2"
            assert struct.unpack_from("<I",b,16)[0] == 0
            main,libs = b[20:], {}
        with TemporaryDirectory() as td:
            d=Path(td)
            src=d/name
            src.write_bytes(main)
            for k,v in libs.items():
                (d/k).parent.mkdir(parents=True, exist_ok=True)
                (d/k).write_bytes(v)
            for n in (0, 1, 13913, 37777):
                out=d/f"start-{n}"
                p=subprocess.run([exe,src,out,str(n)],capture_output=True,timeout=30)
                assert p.returncode==0 and b"new_only=true" in p.stderr, (src,p.stderr)
                data = out.read_bytes()
                if ref is None:
                    assert n == 0 and len(data) == 38400*8 and any(data), name
                    ref = data
                assert data == ref[n*8:], (name,n)
            p=subprocess.run([exe,src,d/"old"],capture_output=True,timeout=30,env={**os.environ,"OLD_3DS":"1"})
            assert p.returncode != 0 and b"TooHeavy" in p.stderr, (name,p.stderr)
            if libs:
                (d/("set/shared.psf2lib" if label=="nested" else "common.psf2lib")).unlink()
                p=subprocess.run([exe,src,d/"missing"],capture_output=True,timeout=30)
                assert p.returncode != 0, (name,p.stderr)
        checked += 1
    print(f"{checked} application probe/read + 3 seeks match, Old gate and missing library rejected")
    refused=0
    with TemporaryDirectory() as td:
        d=Path(td)
        for name,b,_ in rejects():
            total=struct.unpack_from("<I",b,4)[0]
            src=d/(name+".psf2")
            src.write_bytes(b[20:20+total])
            p=subprocess.run([exe,src,d/(name+".raw")],capture_output=True,timeout=30)
            assert p.returncode != 0, (name,p.stderr)
            refused+=1
    print(f"Application rejected all {refused} damaged, unsupported or over-budget inputs")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", type=Path, action="append", default=[], help="host or ASan codec/render/test")
    parser.add_argument("--arm",type=Path,help="ARM codec/render/test")
    parser.add_argument("--qemu",default="qemu-arm")
    parser.add_argument("--write",type=Path,help="new destination for codec/render/test packets")
    parser.add_argument("--verify",type=Path,help="ft-codec example codec_verify")
    args=parser.parse_args()
    if args.write:
        args.write.mkdir(parents=True,exist_ok=False)
        for name,b,_ in list(trials())+list(rejects()):
            (args.write/name).write_bytes(b)
    commands = [[str(p.resolve())] for p in args.test]
    if args.arm: commands.append([args.qemu,"-cpu","arm11mpcore",str(args.arm.resolve())])
    if commands: verify(commands)
    if args.verify: check_app(args.verify.resolve())
    if not commands and not args.verify and not args.write: parser.error("select a renderer or a destination")
