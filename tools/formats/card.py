#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""A card with one made song for every ending that the player knows, and a list of what is in them.

    python3 tools/formats/card.py ~/ctr/card-formats [ENDING...]

Beside the folder comes FOLDER.json: ending, path, title, seconds and seed of each. Recorded songs hold `tone(seed)`, a tone that
jumps to another pitch eight times a second, so that any second of it is found again in the original (check.py). Computed songs play
notes in an order of their own and are compared with themselves. Nothing in here is anybody's music. Needs ffmpeg, fdkaac and the
tests of the DSi edition (`release-054`); the encoders of three formats are taken from Ubuntu's packages into ~/ctr/build/t/<name>.
There is no free encoder for TAK and none for the low rates of WMA Pro: those are heard by tools/songs."""
import ctypes as C
import gzip
import inspect
import json
import os
import struct
import subprocess as sp
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
BUILD = Path(os.environ["CARGO_TARGET_DIR"]) / "formats"
sys.path.insert(0, str(HERE.parents[4] / "release-054/src/player/tests/formats"))
sys.dont_write_bytecode = True
os.environ["FORMAT_WORK"] = str(BUILD / "work")
(BUILD / "work").mkdir(parents=True, exist_ok=True)
FDK = Path.home() / "ctr/codec/tools/usr"


def tone(seed, seconds, rate):
    """Q15, two sides: the pitch changes every eighth of a second, the right side is softer."""
    t = np.arange(round(seconds * rate)) / rate
    pitch = np.random.default_rng(seed).uniform(np.log(450), np.log(2600), int(seconds * 8) + 2)
    x = np.sin(2 * np.pi * np.cumsum(np.exp(pitch)[(t * 8).astype(int)]) / rate)
    return np.round(np.stack([x * 13000, x * 8000], 1)).astype("<i2")


# ---- Encoders ----
def package(name, inside):
    """A file of an Ubuntu package that is not installed"""
    at = BUILD / "packages" / name
    if not at.exists():
        at.mkdir(parents=True)
        sp.run(["apt-get", "download", name], cwd=at, check=True, stdout=sp.DEVNULL)
        sp.run(["dpkg-deb", "-x", next(at.glob("*.deb")).name, "."], cwd=at, check=True)
    return next(at.glob(inside))


def own():
    lib = BUILD / "encode.so"
    source = HERE / "encode.c"
    if not lib.exists() or lib.stat().st_mtime < source.stat().st_mtime:
        sp.run(["gcc", "-O2", "-fwrapv", "-shared", "-fPIC", "-o", lib, source], check=True)
    lib = C.CDLL(str(lib))
    lib.ape.restype = C.c_long
    return lib


def ptr(x):
    return x.ctypes.data_as(C.c_void_p)


def ape(pcm, rate, level):
    pcm = np.ascontiguousarray(pcm)
    block = 73728 * (4 if level > 3000 else 1)
    count = -(-len(pcm) // block)
    out, starts = np.zeros(pcm.nbytes * 2 + 4096 * count, "u1"), np.zeros(count, "<u4")
    size = own().ape(ptr(pcm), len(pcm), level, block, ptr(out), ptr(starts))
    first = 52 + 24 + 4 * count
    head = b"MAC " + struct.pack("<HHIIIIIII", 3990, 0, 52, 24, 4 * count, 0, size, 0, 0) + bytes(16)
    head += struct.pack("<HHIIIHHI", level, 0x20, block, len(pcm) - (count - 1) * block, count, 16, 2, rate)
    return head + (starts + first).astype("<u4").tobytes() + out[:size].tobytes()


def dsd(pcm, rate, kind):
    assert rate == 44100
    sides = np.zeros((2, len(pcm) * 8 + 4096 * 2), "u1")
    for c in (0, 1):
        own().one_bit(ptr(np.ascontiguousarray(pcm[:, c])), len(pcm), ptr(sides[c]))
    n = len(pcm) * 8
    if kind == "dsf":
        low_first = np.packbits(np.unpackbits(sides, axis=1), axis=1, bitorder="little")
        size = -(-n // 4096) * 4096
        data = low_first[:, :size].reshape(2, -1, 4096).swapaxes(0, 1).tobytes()
        return (b"DSD " + struct.pack("<3Q", 28, 28 + 52 + 12 + len(data), 0) + b"fmt " + struct.pack("<Q6IQII", 52, 1, 0, 2, 2, 2822400, 1, n * 8, 4096, 0)
                + b"data" + struct.pack("<Q", 12 + len(data)) + data)
    chunk = lambda key, b: key + struct.pack(">Q", len(b)) + b
    prop = b"SND " + chunk(b"FS  ", struct.pack(">I", 2822400)) + chunk(b"CHNL", b"\0\2SLFTSRGT") + chunk(b"CMPR", b"DSD \x0enot compressed\0")
    return chunk(b"FRM8", b"DSD " + chunk(b"FVER", b"\1\5\0\0") + chunk(b"PROP", prop) + chunk(b"DSD ", sides[:, :n].T.tobytes()))


def ffmpeg(pcm, rate, path, args, tags):
    raw = ["-f", "s16le", "-ar", str(rate), "-ac", "2", "-i", "-"]
    words = args.replace("COVER", f"-i {cover()} -map 0 -map 1 -c:v copy -disposition:v attached_pic").split()
    meta = [w for k, v in tags.items() for w in ("-metadata", f"{k}={v}")]
    sp.run(["ffmpeg", "-v", "error", "-y", *raw, *words, "-threads", "1", "-strict", "-2", *meta, str(path)], input=pcm.tobytes(), check=True)


def cover():
    path = BUILD / "cover.jpg"
    if not path.exists():
        sp.run(f"ffmpeg -v error -y -f lavfi -i gradients=s=300x300:seed=7:n=4 -frames:v 1 {path}".split(), check=True)
    return path


def fdk(pcm, rate, path, profile):
    wav = sp.run(f"ffmpeg -v error -f s16le -ar {rate} -ac 2 -i - -f wav -".split(), input=pcm.tobytes(), capture_output=True, check=True).stdout
    env = dict(os.environ, LD_LIBRARY_PATH=f"{FDK}/lib/x86_64-linux-gnu:{FDK}/lib")
    sp.run([f"{FDK}/bin/fdkaac", "-S", "-I", "-p", profile, "-b", "48000", "-o", path, "-"], input=wav, check=True, env=env)


def layer1(pcm, rate, path):
    """The encoder of the DSi edition's tests, with this sound"""
    import test_mpa as m
    text = inspect.getsource(m.layer1).split("\n")
    at = next(i for i, line in enumerate(text) if line.strip().startswith("pcm ="))
    text[at] = "    pcm = SOUND"
    seconds = len(pcm) // rate
    room = dict(vars(m), SOUND=np.pad(pcm / 32768, ((0, 1024), (0, 0))).T)
    exec("\n".join(text), room)
    room["layer1"](path, rate, seconds=seconds)


def speech(pcm, path, wide):
    x = np.ascontiguousarray(pcm[:, 0])
    out = np.zeros(80, "u1")
    if wide:
        lib = C.CDLL(str(package("libvo-amrwbenc0", "usr/lib/*/libvo-amrwbenc.so.0")))
        lib.E_IF_init.restype = C.c_void_p
        state, step, data = C.c_void_p(lib.E_IF_init()), 320, b"#!AMR-WB\n"
        code = lambda p: lib.E_IF_encode(state, 8, p, ptr(out), 0)
    else:
        lib = C.CDLL(str(package("libopencore-amrnb0", "usr/lib/*/libopencore-amrnb.so.0")))
        lib.Encoder_Interface_init.restype = C.c_void_p
        state, step, data = C.c_void_p(lib.Encoder_Interface_init(0)), 160, b"#!AMR\n"
        code = lambda p: lib.Encoder_Interface_Encode(state, 7, p, ptr(out), 0)
    for at in range(0, len(x) - step + 1, step):
        data += out[:code(ptr(np.ascontiguousarray(x[at:at + step])))].tobytes()
    path.write_bytes(data)


def musepack(pcm, rate, path, tags):
    wav = BUILD / "mpc.wav"
    ffmpeg(pcm, rate, wav, "", {})
    out = BUILD / "out.mpc"
    out.unlink(missing_ok=True)
    tool = package("musepack-tools", "usr/bin/mpcenc")
    sp.run([tool, "--silent", "--artist", tags["artist"], "--title", tags["title"], wav, out], check=True, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    path.write_bytes(out.read_bytes())


def streams(ending, pcm, rate):
    """The files of consoles, by the writers of the DSi edition's tests: they ask `material` for the sound."""
    import test_stream as s
    heard = np.zeros_like(pcm)

    def material(codec, big, channels, samples, seed=1):
        parts, coefs = [], [s.COEF[0]] * 2
        for c in range(2):
            x = np.ascontiguousarray(pcm[:, c])
            if codec == 2:
                out, back = np.zeros(-(-samples // 14) * 8, "u1"), np.zeros(samples, "<i2")
                own().dsp(ptr(x), samples, ptr(np.array(coefs[c], "<i2")), ptr(out), ptr(back))
                parts.append(out[:-(-samples // 14) * 8].tobytes())
                heard[:, c] = back
            else:
                parts.append(x.astype(">i2" if big else "<i2").tobytes())
                heard[:, c] = x
        return parts, heard.astype(int), coefs

    s.material = material
    n = len(pcm)
    if ending == "strm":
        block = 0x200
        s_rng = [x for x in (pcm[:, 0], pcm[:, 1])]
        old = np.random.default_rng
        # `strm` and `swav` draw their noise themselves
        class Mine:
            def __init__(self, seed): self.x = s_rng[seed - 60]
            def integers(self, *_): return self.x
        np.random.default_rng = Mine
        try:
            return s.strm(1, 2, n, rate, None, block)[0]
        finally:
            np.random.default_rng = old
    if ending == "swav":
        head = struct.pack("<BBHHHI", 1, 0, rate, 16756991 // rate, 0, n // 2)
        return s.swav_file(head + pcm[:n // 2 * 2, 0].astype("<i2").tobytes())
    if ending == "vag":
        out = np.zeros(-(-n // 28) * 16, "u1")
        own().psx(ptr(np.ascontiguousarray(pcm[:, 0])), n, ptr(out))
        data = bytes(16) + out.tobytes() + b"\0\7" + b"\x77" * 14
        return b"VAGp" + struct.pack(">IIII", 0x20, 0, len(data), rate) + bytes(12) + b"Format vag".ljust(16, b"\0") + data
    return {"brstm": lambda: s.rstm(2, 2, n, rate, None)[0], "bcstm": lambda: s.cstm(b"CSTM", False, 0x2000000, 2, 2, n, rate, None)[0],
            "bfstm": lambda: s.cstm(b"FSTM", True, 0x40000, 2, 2, n, rate, None)[0], "brwav": lambda: s.rwav(2, 2, n, rate, None)[0],
            "bcwav": lambda: s.cwav(b"CWAV", False, 2, 2, n, rate, None)[0], "bfwav": lambda: s.cwav(b"FWAV", True, 2, 2, n, rate, None)[0],
            "bwav": lambda: s.bwav(1, 2, n, rate, None)[0], "ast": lambda: s.ast(2, n, rate, None)[0],
            "dsp": lambda: s.gc_dsp("sdk16384", n, rate, None)[0][0]}[ending]()


# ---- Recorded songs: folder, ending, rate, how ----
TAGGED = "COVER -id3v2_version 3 "
RECORDED = [
    ("MPEG", "mp3", 44100, TAGGED + "-c:a libmp3lame -b:a 192k"), ("MPEG", "mp2", 48000, "-c:a mp2 -b:a 256k -f mp2"),
    ("MPEG", "mpa", 44100, "-c:a mp2 -b:a 192k -f mp2"), ("MPEG", "m2a", 32000, "-c:a mp2 -b:a 128k -f mp2"),
    ("MPEG", "mp1", 44100, layer1), ("MPEG", "m1a", 48000, layer1),
    ("AAC", "m4a", 44100, "COVER -c:a aac -b:a 192k -f ipod"), ("AAC", "m4b", 44100, lambda p, r, to: fdk(p, r, to, "5")),
    ("AAC", "m4r", 44100, "-c:a aac -b:a 128k -f ipod"), ("AAC", "mp4", 48000, lambda p, r, to: fdk(p, r, to, "29")),
    ("AAC", "mov", 44100, "-c:a aac -b:a 128k -f mov"), ("AAC", "aac", 44100, "-c:a aac -b:a 128k -f adts"),
    ("AAC", "adts", 48000, "-c:a aac -b:a 128k -f adts"),
    ("Ogg", "ogg", 44100, "-c:a libvorbis -q:a 5"), ("Ogg", "oga", 44100, "-c:a flac -f ogg"), ("Ogg", "opus", 48000, "-c:a libopus -b:a 128k"),
    ("Ogg", "spx", 32000, "-c:a libspeex"),
    ("Windows Media", "wma", 44100, "-c:a wmav2 -b:a 128k"), ("Windows Media", "asf", 44100, "-c:a wmav1 -b:a 128k -f asf"),
    ("Windows Media", "wmv", 44100, "-c:a wmav2 -b:a 160k -f asf"),
    ("Lossless", "flac", 44100, "COVER -c:a flac"), ("Lossless", "alac", 44100, "-c:a alac -f ipod"), ("Lossless", "tta", 44100, "-c:a tta"),
    ("Lossless", "wv", 44100, "-c:a wavpack"), ("Lossless", "ape", 44100, 2000), ("Lossless", "mac", 44100, 1000),
    ("Musepack", "mpc", 44100, musepack), ("Musepack", "mpp", 48000, musepack), ("Musepack", "mp+", 44100, musepack),
    ("DSD", "dsf", 44100, dsd), ("DSD", "dff", 44100, dsd),
    ("PCM", "wav", 44100, "-c:a pcm_s16le"), ("PCM", "wave", 96000, "-c:a pcm_s24le -f wav"), ("PCM", "w64", 44100, "-c:a adpcm_ima_wav -f w64"),
    ("PCM", "aif", 44100, "-c:a pcm_s16be -f aiff"), ("PCM", "aiff", 48000, "-c:a pcm_s24be"), ("PCM", "aifc", 44100, "-c:a adpcm_ima_qt -f aiff"),
    ("PCM", "au", 32000, "-c:a pcm_mulaw"), ("PCM", "snd", 44100, "-c:a pcm_s16be -f au"), ("PCM", "caf", 44100, "-c:a alac"),
    ("PCM", "voc", 44100, "-c:a pcm_s16le"),
    ("Film sound", "ac3", 48000, "-c:a ac3 -b:a 192k"), ("Film sound", "eac3", 48000, "-c:a eac3 -b:a 192k"),
    ("Film sound", "ec3", 44100, "-c:a eac3 -b:a 192k -f eac3"), ("Film sound", "amr", 8000, speech), ("Film sound", "awb", 16000, speech),
    ("Matroska", "mka", 44100, "-c:a flac"), ("Matroska", "mkv", 48000, "-c:a libopus -b:a 128k"), ("Matroska", "webm", 44100, "-c:a libvorbis"),
    ("Matroska", "weba", 48000, "-c:a libopus -b:a 96k -f webm"),
    *(("Consoles", e, 32000, streams) for e in "brstm bcstm bfstm brwav bcwav bfwav bwav dsp strm swav vag ast".split()),
    ("Consoles", "adx", 32000, "-c:a adpcm_adx"),
]
ONE_SIDE = {"amr", "awb", "spx", "swav", "vag"}


def recorded(ending, seed, seconds, rate, how, path, tags):
    pcm = tone(seed, seconds, rate)
    if ending in ONE_SIDE:
        pcm[:, 1] = pcm[:, 0]
    if ending == "spx":
        how += " -ac 1"
    if isinstance(how, str):
        ffmpeg(pcm, rate, path, how, tags)
    elif isinstance(how, int):
        path.write_bytes(ape(pcm, rate, how) + apev2(tags))
    elif how is dsd:
        path.write_bytes(dsd(pcm, rate, ending))
    elif how is speech:
        speech(pcm, path, ending == "awb")
    elif how is musepack:
        musepack(pcm, rate, path, tags)
    elif how is streams:
        path.write_bytes(streams(ending, pcm, rate))
    else:
        how(pcm, rate, path)


def apev2(tags):
    items = b"".join(struct.pack("<II", len(v.encode()), 0) + k.title().encode() + b"\0" + v.encode() for k, v in tags.items())
    foot = lambda flags: b"APETAGEX" + struct.pack("<IIII", 2000, len(items) + 32, len(tags), flags) + bytes(8)
    return foot(0xA0000000) + items + foot(0x80000000)


# ---- Computed songs ----
def notes(seed, n):
    """Half tones above the lowest note, never the same twice in a row"""
    steps = np.random.default_rng(seed).integers(1, 24, n)
    return np.cumsum(steps) % 24


STEP = 10          # Pictures (1/60 s) for a note
COUNT = 160        # Notes in a song: 27 seconds


def tracker(kind):
    import test_xmp as x

    def song(seed, title):
        wide = kind in ("xm", "it", "s3m", "umx", "uni")
        rows, order = 64, [0, 1, 2, 3]
        play = notes(seed, 128)
        patterns = [(rows, {(r, 0): (48 + int(play[p * 32 + r // 2]), 1, 64, 0, 0) for r in range(0, rows, 2)}) for p in order]
        t = x.song({}, title=title, order=order, patterns=patterns)
        samples = [x.Sample(x.sine(32, 64, wide), loop=(0, 2048))]
        # speeds other than 6 are not written everywhere
        write = {**x.WRITERS, "nst": x.mod, "wow": lambda *a: x.mod(*a)}
        return x.umx(x.it(t, samples)) if kind == "umx" else write[kind](t, samples)
    return song


def midi(kind):
    import test_midi as m

    def song(seed, title):
        if kind in ("rcp", "r36", "g36", "g18"):
            events = [m.NOTE(16, 48 + int(k), 14) for k in notes(seed, COUNT)]
            path = m.recomposer(kind, [(0, events, {})], title=title.encode(), **{"rcp": {}, "r36": {"most": 36}, "g36": {"wide": True}, "g18": {"wide": True, "most": 18}}[kind])
        else:
            events = [(0, m.meta(3, title.encode()))]
            for i, k in enumerate(notes(seed, COUNT)):
                events += [(160 * i, m.on(48 + int(k))), (160 * i + 159, m.off(48 + int(k)))]
            path = m.smf("made", m.track(events))
        data = path.read_bytes()
        path.unlink()
        return b"RIFF" + struct.pack("<I", len(data) + 12) + b"RMIDdata" + struct.pack("<I", len(data)) + data if kind == "rmi" else data
    return song


def chip(kind):
    import test_gme as g
    note = {"nsf": g.apu, "nsfe": g.apu, "gbs": g.dmg, "hes": g.huc, "ay": g.spectrum, "sap": g.pokey, "kss": g.psg}

    def song(seed, title):
        hz = [220 * 2 ** (k / 12) for k in notes(seed, COUNT)]
        if kind == "spc":
            out = [(0, r, v) for r, v in g.dsp_setup()]
            for f in hz:
                out += [(20 * (i == 0), r, v) for i, (r, v) in enumerate(g.dsp_note(f))]
            return g.spc([*out, (20, 0x5C, 255)], g.waves(), length="26", fade="1000", title=title)
        # the wave of the PC Engine is written once: there is room for 8 KB
        played = lambda i, f: [w for w in note[kind](f) if kind != "hes" or i == 0 or w[0] in (0x800, 0x802, 0x803)]
        log = g.song(COUNT * STEP + 400, *((1 + i * STEP, played(i, f)) for i, f in enumerate(hz)), (COUNT * STEP, [(a, 0) for a in SILENT.get(kind, [])]))
        if kind == "nsfe":
            head = g.nsf([log], name=title)
            order = b"".join(struct.pack("<I", len(b)) + k + b for k, b in (("tlbl".encode(), title.encode() + b"\0"), (b"time", struct.pack("<I", 27000)), (b"fade", struct.pack("<I", 1000))))
            info = head[8:14] + bytes([head[0x7A], head[0x7B], 1, 0])
            return b"NSFE" + struct.pack("<I", len(info)) + b"INFO" + info + order + struct.pack("<I", len(head) - 128) + b"DATA" + head[128:] + bytes(4) + b"NEND"
        if kind == "nsf":
            return g.nsf([log], name=title)
        if kind == "ay":
            return g.ay([log], names=(title,), length=COUNT * STEP * 50 // 60, fade=50)
        return {"gbs": g.gbs, "hes": g.hes, "sap": g.sap, "kss": g.kss}[kind]([log])
    return song


SILENT = {"nsf": [0x4015], "gbs": [0xFF26]}


def registers(kind):
    import test_vgm as v

    def song(seed, title):
        s = v.Vgm("sn")
        for d in (0x9F, 0xBF, 0xDF, 0xFF):
            s.cmd(0x50, d)
        gym = bytearray()
        for k in notes(seed, COUNT):
            n = round(3579545 / 32 / (220 * 2 ** (k / 12)))
            for d in (0x80 | n & 15, n >> 4, 0x90):
                s.cmd(0x50, d)
                gym += bytes([3, d])
            s.wait(44100 // 60 * STEP)
            gym += bytes(STEP)
        s.cmd(0x50, 0x9F)
        gym += bytes([3, 0x9F, 0])
        if kind == "gym":
            texts = b"".join(t.encode().ljust(32, b"\0") for t in (title, "Game", "Someone", "emulator", "me"))
            return b"GYMX" + texts + b"".ljust(256, b"\0") + struct.pack("<II", 0, 0) + bytes(gym)
        data = s.bytes()
        return gzip.compress(data, mtime=0) if kind == "vgz" else data
    return song


def commodore(kind):
    import test_sid as s

    def song(seed, title):
        frames = COUNT * STEP * 50 // 60
        log = [[] for _ in range(frames + 100)]
        for i, k in enumerate(notes(seed, COUNT)):
            log[1 + i * STEP * 50 // 60] = s.note(220 * 2 ** (k / 12))
        log[frames] = [(0xD404, 0)]
        tags = dict(tags=(title, "Somebody", "2025"))
        if kind == "rsid":
            raster = [":start", 0x78, *s.vector(0x314, "irq"), *s.poke(0xdc0d, 0x7f), *s.poke(0xd01a, 1), *s.poke(0xd012, 100), *s.poke(0xd011, 0x1b),
                      0xa9, 0, 0x20, "init", 0x58, 0x60, ":irq", 0xee, 0x19, 0xd0, 0x20, "play", 0x4c, 0x81, 0xea]
            return s.rsid([log], *raster, **tags)
        return s.psid([log], **tags)
    return song


def nintendo(kind):
    import test_sdat as n

    def song(seed, title, path):
        items = [n.program(1), *(n.note(48 + int(k), 100, 16) for k in notes(seed, COUNT)), n.cmd(0xff)]
        seq, bank, waves = n.sseq(items), n.sbnk([None, (1, n.params())]), n.swar([n.wave(1, SINE, 512, 0)])
        archive = n.sdat([(seq, 0, 127, 64, 0)], [(bank, [0])], [waves], names=[title.replace(" ", "_")])
        tags = f"title={title}\nartist=Somebody\ngame=Game\n"
        if kind == "sdat":
            return archive
        if kind == "sseq":
            path.with_suffix(".sbnk").write_bytes(bank)
            path.with_suffix(".swar").write_bytes(waves)
            return seq
        card = bytes(8192) + archive
        whole = {"ncsf": archive, "2sf": struct.pack("<II", 0, len(card)) + card}[kind.replace("mini", "")]
        code = 0x25 if "ncsf" in kind else 0x24
        if not kind.startswith("mini"):
            return n.psf(code, whole, struct.pack("<I", 0) if code == 0x25 else b"", tags)
        shared = path.with_suffix("." + kind[4:] + "lib")
        shared.write_bytes(n.psf(code, whole))
        return n.psf(code, b"", struct.pack("<I", 0) if code == 0x25 else b"", tags + f"_lib={shared.name}\n")
    return song


SINE = 12000 * np.sin(np.arange(4096) * 2 * np.pi / 64)


def program(kind):
    """The usual driver of the Game Boy Advance, and one of the tests' own for the PlayStation"""
    def song(seed, title, path):
        play = notes(seed, COUNT)
        tags = f"length=27\nfade=1\ntitle={title}\nartist=Somebody\n"
        if "gsf" in kind:
            import test_gsf as a
            sounds, _ = a.scale()
            out = a.song("made.gsf", sounds, [(i * STEP, 0, 0, int(8000 * 2 ** (k / 12)), 60, 50, 255, 250, 200, 200, 0, 0) for i, k in enumerate(play)], tags)[0]
            version = 0x22
        else:
            import test_psf as a
            a.driver_song("made.psf", tags)
            # its table of 32 notes, and how it begins again
            code = a.SONG_CACHE["code"]
            before, rest = code.split("scale: .half ")
            a.SONG_CACHE["code"] = before + "scale: .half " + ", ".join(str(int(0x500 * 2 ** (k / 12))) for k in play[:32]) + "\n" + rest.split("\n", 1)[1]
            out = a.driver_song("made.psf", tags)
            a.SONG_CACHE.clear()
            version = 1
        data = Path(out).read_bytes()
        Path(out).unlink()
        if not kind.startswith("mini"):
            return data
        head, body = data.split(b"[TAG]")
        shared = path.with_suffix("." + kind[4:] + "lib")
        shared.write_bytes(head)
        return a.psf(version, None, f"_lib={shared.name}\n" + body.decode()) if version == 0x22 else a.psf(None, f"_lib={shared.name}\n" + body.decode())
    return song


COMPUTED = [
    *(("Trackers", e, tracker) for e in "mod xm s3m it mtm stm 669 uni dsm umx nst".split()),
    *(("MIDI", e, midi) for e in "mid midi rmi kar rcp r36 g36 g18".split()),
    *(("Chips", e, chip) for e in "nsf nsfe gbs spc hes ay sap kss".split()),
    *(("Chips", e, registers) for e in "vgm vgz gym".split()),
    *(("Chips", e, commodore) for e in "sid psid rsid".split()),
    *(("Consoles", e, nintendo) for e in "sdat sseq ncsf minincsf 2sf mini2sf".split()),
    *(("Consoles", e, program) for e in "gsf minigsf psf minipsf".split()),
]


def main():
    root, only = Path(sys.argv[1]).expanduser(), sys.argv[2:]
    songs = [(f, e, r, h) for f, e, r, h in RECORDED] + [(f, e, 0, h) for f, e, h in COMPUTED]
    known = Path(f"{root}.json")
    every = {s["ending"]: s for s in json.loads(known.read_text())} if known.exists() else {}
    for seed, (folder, ending, rate, how) in enumerate(songs, 1):
        if only and ending not in only:
            continue
        path = root / "Music" / folder / f"{ending}.{ending}"
        path.parent.mkdir(parents=True, exist_ok=True)
        title, seconds = f"Format {ending}", 20 + seed * 0.137
        try:
            if rate:
                if how is layer1:
                    seconds = 20
                recorded(ending, seed, seconds, rate, how, path, {"title": title, "artist": "Somebody", "album": folder})
            else:
                make = how(ending)
                path.write_bytes(make(seed, title, path) if how in (nintendo, program) else make(seed, title))
        except (sp.CalledProcessError, StopIteration, KeyError, IndexError, ValueError, OSError, AttributeError, TypeError, struct.error, AssertionError) as e:
            print(f"{ending}: {type(e).__name__} {e}")
            continue
        every[ending] = dict(ending=ending, path=str(path.relative_to(root)), title=title, seed=seed, seconds=seconds if rate else None, rate=rate)
        known.write_text(json.dumps(list(every.values()), indent=1))
    print(len(every), "endings")


if __name__ == "__main__":
    main()
