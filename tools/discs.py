#!/usr/bin/env python3
# Makes the images of a small CD in many formats:
#   python3 tools/discs.py folder [chdman]        all of them, with MAME's program as the judge of those that it can read
#   python3 tools/discs.py --tests [chdman]       what crates/media/tests/discs has: without the sound, which the test makes
# Three songs and a track with data: 23 sectors, then a gap of 5 that is stored, 30, 41, and 20 of data.
import pathlib, struct, subprocess, sys

SECTOR = 2352
GAP, LENS = 5, [23, 30, 41, 20]
TITLES = ["First Light", "Second Room", "Third"]
ALBUM, ARTIST, GUEST = "Open Rooms", "Nobody Inc", "Guest"


def sound(first, sectors, plain=False):
    out = bytearray()
    for n in range(first * 588, (first + sectors) * 588):
        for k in (512, 1536) if plain else (97, 61):
            v = n * k & 0xFFFF
            v = v - 16384 if v < 32768 else 49151 - v
            out += struct.pack("<h", v + (0 if plain else n * n * 31 >> 7 & 7))
    return bytes(out)


disc = sound(0, 23 + 5 + 30 + 41)
data = (b"\0" + b"\xff" * 10 + b"\0" + b"\0\2\0\1" + b"data" * 584) * 20
STARTS = [0, 28, 58, 99]  # sectors
END = 119
swap = lambda b: bytes(x for i in range(0, len(b), 2) for x in (b[i + 1], b[i]))
msf = lambda n: f"{n // 4500:02}:{n // 75 % 60:02}:{n % 75:02}"


def cue(files, kind="BINARY"):
    """`files`: name, and the tracks in it with their gaps and starts"""
    s = f'REM GENRE Test\r\nPERFORMER "{ARTIST}"\r\nTITLE "{ALBUM}"\r\n'
    for name, tracks in files:
        s += f'FILE "{name}" {kind}\r\n'
        for n, gap, start in tracks:
            s += f"  TRACK {n:02} {'AUDIO' if n < 4 else 'MODE1/2352'}\r\n"
            if n < 4:
                s += f'    TITLE "{TITLES[n - 1]}"\r\n' + (f'    PERFORMER "{GUEST}"\r\n' if n == 2 else "")
            s += (f"    INDEX 00 {msf(gap)}\r\n" if gap is not None else "") + f"    INDEX 01 {msf(start)}\r\n"
    return s.encode()


def packs(size):
    """CD-Text"""
    out, seq = b"", 0
    for kind, names in (0x80, [ALBUM] + TITLES), (0x81, [ARTIST, ARTIST, GUEST, ARTIST]):
        text = b"".join(n.encode() + b"\0" for n in names)
        for i in range(0, len(text), 12):
            track = text[:i].count(b"\0")
            out += (struct.pack("4B", kind, track, seq, 0) + text[i : i + 12].ljust(12, b"\0") + b"\0\0")[:size]
            seq += 1
    return out + (struct.pack("4B", 0x8F, 0, seq, 0) + bytes([0, 1, 4]).ljust(12, b"\0") + b"\0\0")[:size]


def ccd():
    s = "[CloneCD]\r\nVersion=3\r\n[Disc]\r\nTocEntries=7\r\nSessions=1\r\nDataTracksScrambled=0\r\nCDTextLength=0\r\n[Session 1]\r\nPreGapMode=0\r\n"
    points = [(0xA0, 0, 0), (0xA1, 0, 0), (0xA2, 4, END)] + [(i + 1, 4 * (i == 3), a) for i, a in enumerate(STARTS)]
    for i, (p, c, a) in enumerate(points):
        s += f"[Entry {i}]\r\nSession=1\r\nPoint=0x{p:02x}\r\nADR=0x01\r\nControl=0x{c:02x}\r\nPLBA={a}\r\n"
    for i, a in enumerate(STARTS):
        s += f"[TRACK {i + 1}]\r\nMODE={int(i == 3)}\r\n" + ("INDEX 0=23\r\n" if i == 1 else "") + f"INDEX 1={a}\r\n"
    p = packs(16)
    s += f"[CDText]\r\nEntries={len(p) // 16}\r\n"
    return s + "".join(f"Entry {i // 16}={p[i : i + 16].hex(' ')}\r\n" for i in range(0, len(p), 16))


def nrg(wide, tao=False, songs=4):
    """What stands behind the sound"""
    at, body = END * SECTOR, b""
    chunk = lambda name, b: name + struct.pack(">I", len(b)) + b
    if tao:
        rows = [(a * SECTOR, (b - a) * SECTOR, 7 if i < 3 else 6, a, 0) for i, (a, b) in enumerate(zip(STARTS, STARTS[1:] + [END]))]
        body += chunk(b"ETN2", b"".join(struct.pack(">QQIIQ", *r) for r in rows)) if wide else chunk(b"ETNF", b"".join(struct.pack(">5I", *r) for r in rows))
    else:
        rows = b""
        for i, a in enumerate(STARTS[:songs]):
            end = (STARTS + [END])[i + 1] - (GAP if i == 0 else 0)
            gap = 23 if i == 1 else a
            rows += bytes(12) + struct.pack(">HBxxx", SECTOR, 7 if i < 3 else 5)
            rows += struct.pack(">QQQ" if wide else ">III", *(x * SECTOR for x in (gap, a, end)))
        size = len(rows) + 22
        body += chunk(b"DAOX" if wide else b"DAOI", struct.pack("<I", size) + bytes(14) + b"\0\1\1" + bytes([songs]) + rows)
        body += chunk(b"CDTX", packs(18))
    body += chunk(b"SINF", struct.pack(">I", 4)) + chunk(b"END!", b"")
    return body + (b"NER5" + struct.pack(">Q", at) if wide else b"\0" * 4 + b"NERO" + struct.pack(">I", at))


def mds():
    head = bytearray(88)
    head[:18] = b"MEDIA DESCRIPTOR\1\3"
    struct.pack_into("<HH", head, 18, 0, 1)
    struct.pack_into("<I", head, 80, 88)
    tracks, extra = 88 + 24, 88 + 24 + 7 * 80
    footer = extra + 4 * 8
    session = struct.pack("<iiHBBHHII", -150, END, 1, 7, 3, 1, 4, 0, tracks)
    blocks = b""
    for p in (0xA0, 0xA1, 0xA2):
        b = bytearray(80)
        b[4] = p
        blocks += b
    for i, a in enumerate(STARTS):
        b = bytearray(80)
        b[0], b[2], b[4] = 0xA9 if i < 3 else 0xAA, 0x10, i + 1
        struct.pack_into("<IH", b, 12, extra + 8 * i, SECTOR)
        struct.pack_into("<IQII", b, 36, a, a * SECTOR, 1, footer)
        blocks += b
    ends = [23, 58, 99, END]
    extras = b"".join(struct.pack("<II", 150 if i == 0 else GAP if i == 1 else 0, e - a) for i, (a, e) in enumerate(zip(STARTS, ends)))
    return bytes(head) + session + blocks + extras + struct.pack("<IIII", footer + 16, 0, 0, 0) + b"*.mdf\0"


def toc():
    s = f'CD_DA\n\nCD_TEXT {{\n  LANGUAGE_MAP {{\n    0 : EN\n  }}\n  LANGUAGE 0 {{\n    TITLE "{ALBUM}"\n    PERFORMER "{ARTIST}"\n  }}\n}}\n'
    for i, a in enumerate(STARTS[:3]):
        s += f'\n// Track {i + 1}\nTRACK AUDIO\nNO COPY\nTWO_CHANNEL_AUDIO\nCD_TEXT {{\n  LANGUAGE 0 {{\n    TITLE "{TITLES[i]}"\n'
        s += (f'    PERFORMER "{GUEST}"\n' if i == 1 else "") + "  }\n}\n"
        first, last = (23 if i == 1 else a), [23, 58, 99][i]
        s += f'FILE "a.bin" {msf(first)} {msf(last - first)}\n' + ("START 00:00:05\n" if i == 1 else "")
    return s.encode()


def gdi():
    rows = [f"{i + 1} {a} {4 * (i == 3)} {SECTOR} track0{i + 1}.{'bin' if i == 3 else 'raw'} 0" for i, a in enumerate(STARTS)]
    return ("4\n" + "\n".join(rows) + "\n").encode()


def cdi():
    mark = bytes([0, 0, 1, 0, 0, 0, 255, 255, 255, 255])
    b = struct.pack("<HH", 1, 4)
    first = [0, 23, 58, 99]
    for i, a in enumerate(STARTS):
        gap, len_ = a - first[i], (STARTS + [END])[i + 1] - a - (GAP if i == 0 else 0)
        b += bytes(4) + mark + mark + bytes(4) + b"\5a.cdi" + bytes(19) + bytes(4) + bytes(2) + struct.pack("<II", gap, len_)
        b += bytes(6) + struct.pack("<I", int(i == 3)) + bytes(12) + struct.pack("<II", a, gap + len_) + bytes(16)
        b += struct.pack("<I", 2) + bytes(29) + bytes(5) + struct.pack("<I", 0)
    b += bytes(13)
    return b + struct.pack("<II", 0x80000006, len(b) + 8)


DESCRIBED = {
    "one.cue": cue([("one.bin", [(1, None, 0), (2, 23, 28), (3, None, 58), (4, None, 99)])]),
    "many.cue": cue([("1.bin", [(1, None, 0)]), ("2.bin", [(2, 0, 5)]), ("3.bin", [(3, None, 0)]), ("4.bin", [(4, None, 0)])]),
    "c.ccd": ccd().encode(),
    "a.toc": toc(),
    "m.mds": mds(),
    "g.gdi": gdi(),
    "wide.nrg": nrg(True),
    "old.nrg": nrg(False),
    "tao.nrg": nrg(True, True),
    "songs.nrg": nrg(True, songs=3),
    "d.cdi": cdi(),
}


def write(at):
    raw = disc + data
    for name, b in DESCRIBED.items():
        (at / name).write_bytes(raw + b if name[-3:] in ("nrg", "cdi") else b)
    cut = lambda a, b: raw[a * SECTOR : b * SECTOR]
    for name, b in {
        "one.bin": raw, "1.bin": cut(0, 23), "2.bin": cut(23, 58), "3.bin": cut(58, 99), "4.bin": cut(99, 119),
        "c.img": raw, "a.bin": swap(disc), "m.mdf": raw, "track01.raw": cut(0, 28), "track02.raw": cut(28, 58),
        "track03.raw": cut(58, 99), "track04.bin": cut(99, 119),
    }.items():
        (at / name).write_bytes(b)


def pack(tool, at, to, sources):
    for source, name, codecs in sources:
        out = to / f"{name}.chd"
        r = subprocess.run([tool, "createcd", "-f", "-i", at / source, "-o", out, "-c", codecs], capture_output=True, text=True)
        assert r.returncode == 0, (source, r.stderr[-300:])


if __name__ == "__main__":
    small = sys.argv[1] == "--tests"
    tests = pathlib.Path(__file__).parent.parent / "crates/media/tests/discs"
    at = pathlib.Path("/tmp/ft-discs") if small else pathlib.Path(sys.argv[1])
    at.mkdir(exist_ok=True, parents=True)
    write(at)
    (at / "plain.bin").write_bytes(sound(0, 99, True) + data)
    (at / "plain.cue").write_bytes(DESCRIBED["one.cue"].replace(b"one.bin", b"plain.bin"))
    chdman = sys.argv[2] if len(sys.argv) > 2 else "chdman"
    every = [("one.cue", c, c) for c in ("cdfl", "cdlz", "cdzl", "cdzs", "none", "lzma", "zlib", "zstd")]
    if small:
        tests.mkdir(exist_ok=True)
        for name, b in DESCRIBED.items():
            (tests / name).write_bytes(b)
        pack(chdman, at, tests, every[:1] + [("plain.cue", c, c) for _, c, _ in every[1:4]])
    else:
        read = [(n, n.replace(".", "-"), "cdlz,cdzl,cdfl") for n in ("many.cue", "a.toc", "g.gdi", "songs.nrg")]
        pack(chdman, at, at, every + read)
