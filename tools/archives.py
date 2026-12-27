#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Packed files for crates/pack/src/archive.rs and crates/media/src/packed.rs, each with a list of what is in it.

  python3 tools/archives.py --tests <7z>            the small ones that are kept with the code
  python3 tools/archives.py --songs <7z>            small albums for the tests of the player
  python3 tools/archives.py <folder> <bsdtar>       lists for archives of other programs (RAR, LHA) that lie in a folder
"""
import bz2, gzip, io, pathlib, struct, subprocess, sys, tarfile, tempfile, zipfile, zlib


def tune(n, size):
    """Something like a song: it repeats itself, but not quite"""
    out, x = bytearray(), n * 7919 + 1
    while len(out) < size:
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out += bytes([n, x >> 16 & 7, len(out) >> 8 & 255, 60 + (len(out) // 64 % 12)]) * (1 + (x >> 20) % 3)
    return bytes(out[:size])


def wave(n, frames):
    pcm = b"".join(struct.pack("<hh", (i * (n + 3)) % 2000 - 1000, (i * (n + 5)) % 1800 - 900) for i in range(frames))
    return b"RIFF" + struct.pack("<I", 36 + len(pcm)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 2, 44100, 176400, 4, 16) + b"data" + struct.pack("<I", len(pcm)) + pcm


FILES = [("a/01 One.nsf", tune(1, 9000)), ("a/02 둘.nsf", tune(2, 12000)), ("03 Three.wav", wave(3, 1500)), ("empty.txt", b""), ("cover.jpg", tune(9, 3000))]


def listed(of, files):
    lines = [f"{len(d)}\t{zlib.crc32(d):08x}\t{n}" for n, d in files]
    pathlib.Path(f"{of}.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")


def iso(files):
    """ISO 9660 with a second list of whole names (Joliet), one folder deep"""
    sector = lambda b: b + bytes(-len(b) % 2048)
    both = lambda n: struct.pack("<I", n) + struct.pack(">I", n)

    def entry(name, at, size, folder):
        e = bytes(1) + both(at) + both(size) + bytes(7) + bytes([2 if folder else 0, 0, 0]) + struct.pack("<H", 1) + struct.pack(">H", 1) + bytes([len(name)]) + name
        e += bytes((len(e) + 1) % 2)
        return bytes([len(e) + 1]) + e

    folders = sorted({n.rsplit("/", 1)[0] for n, _ in files if "/" in n})
    out, first = [], 20 + 2 * (1 + len(folders))
    places = {}
    for n, d in files:
        places[n] = (first, len(d))
        first += (len(d) + 2047) // 2048
    lists, roots = [], []
    for wide in (False, True):
        base = 20 + (1 + len(folders)) * wide
        name = (lambda s: s.encode("utf-16-be")) if wide else (lambda s: s.encode("ascii", "replace").upper().replace(b"?", b"_") + b";1")
        for i, folder in enumerate([""] + folders):
            here = base + i
            b = entry(b"\0", here, 2048, True) + entry(b"\1", base, 2048, True)
            if not folder:
                for k, f in enumerate(folders):
                    b += entry(f.encode("utf-16-be") if wide else f.upper().encode(), base + 1 + k, 2048, True)
            for n, _ in files:
                head, _, leaf = n.rpartition("/")
                if head == folder:
                    b += entry(name(leaf), *places[n], False)
            lists.append(sector(b))
        roots.append(entry(b"\0", base, 2048, True))
    for kind, root in ((1, roots[0]), (2, roots[1])):
        d = bytearray(2048)
        d[0:7] = bytes([kind]) + b"CD001\1"
        if kind == 2:
            d[88:91] = b"%/E"
        d[156:156 + len(root)] = root
        out.append(bytes(d))
    end = bytes([255]) + b"CD001\1"
    return bytes(16 * 2048) + b"".join(out) + sector(end) + bytes(2048) + b"".join(lists) + b"".join(sector(d) for _, d in files)


def wide_zip(files):
    """As programs write it that do not know how much will come: every number is said to be too large"""
    full, out, rows = 0xFFFFFFFF, b"", b""
    for n, d in files:
        n, head = n.encode(), struct.pack("<HHHHH", 45, 0x800, 0, 0, 33)
        many = struct.pack("<HH", 0x5455, 5) + bytes(5) + struct.pack("<HHQQQ", 1, 24, len(d), len(d), len(out))
        rows += b"PK\1\2" + bytes([45, 0]) + head + struct.pack("<III", zlib.crc32(d), full, full) + struct.pack("<HHHHHII", len(n), len(many), 0, 0, 0, 0, full) + n + many
        out += b"PK\3\4" + head + struct.pack("<IIIHH", zlib.crc32(d), len(d), len(d), len(n), 0) + n + d
    end = b"PK\6\6" + struct.pack("<QHHIIQQQQ", 44, 45, 45, 0, 0, len(files), len(files), len(rows), len(out))
    sign = b"PK\6\7" + struct.pack("<IQI", 0, len(out) + len(rows), 1)
    return out + rows + end + sign + b"PK\5\6" + struct.pack("<HHHHIIH", 0, 0, 0xFFFF, 0xFFFF, full, full, 0)


def tests(seven):
    at = pathlib.Path("crates/pack/tests/archives")
    at.mkdir(parents=True, exist_ok=True)
    full = [f for f in FILES if f[1]]
    listed(at / "all", full)
    with tempfile.TemporaryDirectory() as tmp:
        for n, d in FILES:
            p = pathlib.Path(tmp, n)
            p.parent.mkdir(exist_ok=True)
            p.write_bytes(d)
        for name, args in {
            "lzma2.7z": [], "lzma.7z": ["-m0=lzma:d=64k", "-mhc=off"], "delta.7z": ["-mf=delta:4", "-ms=off"], "copy.7z": ["-mx=0"],
            "deflate.7z": ["-m0=deflate"], "bzip2.7z": ["-m0=bzip2", "-ms=off"], "ppmd.7z": ["-m0=ppmd"], "locked.7z": ["-psecret"], "hidden.7z": ["-psecret", "-mhe=on"],
        }.items():
            (at / name).unlink(missing_ok=True)
            subprocess.run([seven, "a", "-bd", "-mtm=off", "-mta=off", "-mtc=off", *args, at.resolve() / name, *[n for n, _ in FILES]], cwd=tmp, check=True, stdout=subprocess.DEVNULL)
        (at / "lzma.zip").unlink(missing_ok=True)
        subprocess.run([seven, "a", "-bd", "-tzip", "-mm=lzma", "-mtc=off", at.resolve() / "lzma.zip", *[n for n, _ in FILES]], cwd=tmp, check=True, stdout=subprocess.DEVNULL)
    for name, how in (("stored.zip", zipfile.ZIP_STORED), ("deflated.zip", zipfile.ZIP_DEFLATED), ("bzip2.zip", zipfile.ZIP_BZIP2)):
        with zipfile.ZipFile(at / name, "w", how) as z:
            for n, d in FILES:
                z.writestr(zipfile.ZipInfo(n), d, how)
            z.comment = b"a remark" * (how != zipfile.ZIP_STORED)
    (at / "wide.zip").write_bytes(wide_zip([f for f in FILES if f[1]]))
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w", format=tarfile.GNU_FORMAT) as t:
        for n, d in FILES:
            i = tarfile.TarInfo(n)
            i.size = len(d)
            t.addfile(i, io.BytesIO(d))
    (at / "gnu.tar").write_bytes(b.getvalue()[: 512 * (sum(1 + (len(d) + 511) // 512 for _, d in FILES) + 2)])
    (at / "a.tar.gz").write_bytes(gzip.compress(b.getvalue(), mtime=0))
    (at / "a.tar.bz2").write_bytes(bz2.compress(b.getvalue()))
    subprocess.run(["xz", "-k", "-c", "-T1"], input=b.getvalue(), stdout=open(at / "a.tar.xz", "wb"), check=True)
    (at / "one.gz").write_bytes(gzip.compress(FILES[0][1], mtime=0))
    (at / "a.iso").write_bytes(iso(FILES))


def songs(folder, seven):
    """Whole albums for crates/media/src/packed.rs: long ones that are small when packed, and a comic"""
    def long(n, frames=800_000):
        pcm = b"".join(struct.pack("<hh", (i % 500) * (n + 1) - 700, (i >> 14) + n) for i in range(frames))
        return b"RIFF" + struct.pack("<I", 36 + len(pcm)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 2, 44100, 176400, 4, 16) + b"data" + struct.pack("<I", len(pcm)) + pcm

    nsf = b"NESM\x1a\x01\x03\x01" + struct.pack("<HHH", 0x8000, 0x8000, 0x8003) + b"Chips".ljust(32, b"\0") + bytes(64)
    nsf = nsf.ljust(128, b"\0") + b"\x60" * 64
    row = lambda d: struct.pack(">I", len(d) - 4) + d + struct.pack(">I", zlib.crc32(d))
    png = b"\x89PNG\r\n\x1a\n" + row(b"IHDR" + struct.pack(">IIBBBBB", 64, 64, 8, 2, 0, 0, 0)) + row(b"IDAT" + zlib.compress((b"\0" + b"\x40\x80\xc0" * 64) * 64)) + row(b"IEND")
    files = [("Al/10 - Last.wav", long(3)), ("Al/2 - Two.wav", long(2)), ("Al/3 Chips.nsf", nsf), ("Al/song.psflib", b"library"), ("Al/front.png", png), ("read me.txt", b"hello")]
    folder.mkdir(parents=True, exist_ok=True)
    for old in folder.iterdir():
        old.unlink()
    with zipfile.ZipFile(folder / "album.zip", "w") as z:
        for n, d in files:
            z.writestr(zipfile.ZipInfo(n), d, zipfile.ZIP_DEFLATED, 9)
    with zipfile.ZipFile(folder / "comic.zip", "w") as z:
        for i in range(12):
            z.writestr(zipfile.ZipInfo(f"{i}.png"), png)
        z.writestr(zipfile.ZipInfo("theme.nsf"), nsf)
    with tempfile.TemporaryDirectory() as t:
        for n, d in files:
            f = pathlib.Path(t, n)
            f.parent.mkdir(exist_ok=True)
            f.write_bytes(d)
        # two songs with tags in one block, each longer than anybody looks
        def tag(title, more=0):
            text = lambda k, s: k + struct.pack(">IH", len(s) + 1, 0) + b"\3" + s.encode()
            pic = b"\0image/png\0\3\0" + png + bytes(more)
            body = text(b"TIT2", title) + text(b"TPE1", "Band") + text(b"TALB", "Record") + text(b"TYER", "1999") + b"APIC" + struct.pack(">IH", len(pic), 0) + pic
            n = len(body)
            return b"ID3\3\0\0" + bytes([n >> 21 & 127, n >> 14 & 127, n >> 7 & 127, n & 127]) + body
        frame = bytes([0xFF, 0xFB, 0x90, 0x64]) + bytes(413)
        for i, name in enumerate(["First", "Second one"]):
            pathlib.Path(t, f"0{i + 1} {name}.mp3").write_bytes(tag(name) + frame * 6000)
        subprocess.run([seven, "a", "-mx=5", "-mtm-", "-m0=lzma2", str((folder / "tagged.7z").resolve()), "01 First.mp3", "02 Second one.mp3"], cwd=t, check=True, stdout=subprocess.DEVNULL)
        for i, name in enumerate(["First", "Second one"]):
            pathlib.Path(t, f"0{i + 1} {name}.mp3").unlink()
        # eight in blocks of their own, each with a large picture in front
        songs = [f"{i} Song.mp3" for i in range(1, 9)]
        for i, name in enumerate(songs):
            pathlib.Path(t, name).write_bytes(tag(f"Number {i + 1}", 300_000) + frame * 6000)
        subprocess.run([seven, "a", "-mx=5", "-mtm-", "-m0=lzma2", "-ms=off", str((folder / "pictures.7z").resolve()), *songs], cwd=t, check=True, stdout=subprocess.DEVNULL)
        for name in songs:
            pathlib.Path(t, name).unlink()
        subprocess.run([seven, "a", "-mx=5", "-mtm-", "-m0=lzma2", str((folder / "album.7z").resolve()), "."], cwd=t, check=True, stdout=subprocess.DEVNULL)


def lists(folder, bsdtar):
    for p in sorted(pathlib.Path(folder).iterdir()):
        if p.suffix.lower() not in (".rar", ".rsn", ".lzh", ".lha", ".7z", ".zip"):
            continue
        with tempfile.TemporaryDirectory() as tmp:
            r = subprocess.run([bsdtar, "-xf", p.resolve(), "-C", tmp], capture_output=True)
            if r.returncode:
                print("left out:", p.name)
                continue
            all = [(str(f.relative_to(tmp)), f.read_bytes()) for f in sorted(pathlib.Path(tmp).rglob("*")) if f.is_file() and not f.is_symlink()]
            listed(p, [f for f in all if f[1]])


if __name__ == "__main__":
    if sys.argv[1] == "--songs":
        songs(pathlib.Path("crates/media/tests/packed"), sys.argv[2])
    else:
        tests(sys.argv[2]) if sys.argv[1] == "--tests" else lists(sys.argv[1], sys.argv[2])
