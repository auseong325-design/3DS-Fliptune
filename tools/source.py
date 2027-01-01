#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Build from a git archive of the release commit. No untracked project files."""
from hashlib import sha256
from pathlib import Path
import os
import re
import subprocess
import sys
import tarfile
from offline import crates

from release import bundle, documents, version

SDK = {
    "opendsp": ("opendsp", "7302b7a75719ccf7ef915547a0d2a41a9becc17b"),
    "libctru": ("libctru", "36fe1ada5b7ebe53ba4decda36d764a55f8fefb6"),
    "citro3d": ("ref/citro3d", "9f21cf7b380ce6f9e01a0420f19f0763e5443ca7"),
}
ROOT_FILES = """Cargo.toml Cargo.lock rust-toolchain.toml rustfmt.toml build-app.sh
LICENSE NOTICES.md README.md README.en.md .gitattributes .gitignore""".split()
DOCS = "GUIDE.ko.md GUIDE.en.md VIDEO.md FORMATS.md ARCHITECTURE.md".split()


def project(path):
    name = path.as_posix()
    if name in ROOT_FILES:
        return True
    if len(path.parts) < 2 or "__pycache__" in path.parts:
        return False
    group, leaf = path.parts[:2]
    if group == "docs":
        return leaf in DOCS or name == "docs/images/opening.gif" or (leaf == "images" and path.suffix == ".png")
    if group == "lang":
        return path.suffix == ".tsv"
    if group == "art":
        return "card" not in path.parts
    if group == "tools":
        if leaf in {"mine.sh", "pub.sh", "both.py", "clean.sh", "public.py"}:
            return False
        if name == "tools/cldr.mjs":
            return True
        if leaf == "desk" and len(path.parts) > 2 and path.parts[2] not in ("src", "Cargo.toml", "build.rs", "drawer.py"):
            return False
        # Keep workspace members, build gates, data generators and licence records.
        return (len(path.parts) == 2 and path.suffix in {".py", ".sh", ".tsv", ".txt"} or
                leaf in "art soft desk hostile ears songs chip pages cia waits emu codecs".split()
                or name == "tools/clips/Cargo.lock")
    if name in {"crates/media/src/stream/bank/nw/tests/jaudio.rs", "crates/video/tests/made/mod.rs", "crates/books/tests/data/hwp-copy.hwp",
                "crates/books/tests/data/hwp-password.hwp"}:
        return True
    if group == "crates":
        if path.name.lower() in {"resume.md", "status.md", "check.md"}:
            return False
        if "tests" in path.parts and leaf != "draw":
            return False
    return group in "app assets codec core crates licenses link probe".split()


def require(path, digest):
    if sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError("input differs: " + path.name)
    return path


def reading_fonts(folder):
    """The separate OFL artwork builds from the three outlines in docs/FONTS.md."""
    if not folder.exists():
        print("Reading outlines absent. See docs/FONTS.md for the files to put in fonts/reading.", file=sys.stderr)
        return {}
    from batang import FACES
    return {"fonts/reading/" + name: require(folder / name, digest) for name, digest in FACES}


def samples():
    # The release text checks open these synthetic books and drawings. Never take
    # an arbitrary card from the same location, even if someone added it to git.
    for folder, digest in (
        ("tools/desk/drawer", "c53ee3cbb2eaa1a36e41bf643c8284b50ccf9b2b5487ba57ef93ee747182bbcb"),
        ("tools/desk/books", "556e34755b71c423a21fede74f828fe00c6ab2662584208647b3986c32d2b57c"),
    ):
        files = {p.as_posix(): p for p in Path(folder).rglob("*") if p.is_file()}
        total = sha256()
        for name in sorted(files):
            total.update(name.encode() + bytes([0]) + sha256(files[name].read_bytes()).digest())
        if total.hexdigest() != digest:
            raise ValueError("review test inputs in " + folder)
        yield from files.items()


def sdk(folder):
    for name, (repo, commit) in SDK.items():
        archive = folder / (name + ".tar")
        cmd = ["git", "-C", str(Path.home() / "ctr" / repo), "archive", "--prefix=" + repo + "/", commit]
        if name == "opendsp":
            # The sample application, test recordings and unrelated training data are not part of the library.
            cmd += ["LICENSE", "README.md", "docs/BUILDING.md", "firmware", "library", "tools", "toolchain", "third_party",
                    ":(exclude)third_party/opus/dnn/torch", ":(exclude)third_party/libogg/doc"]
        with archive.open("wb") as f:
            subprocess.run(cmd, stdout=f, check=True)
        with tarfile.open(archive) as tar:
            for entry in tar:
                if entry.isdir():
                    continue
                if not entry.isfile() or ".git" in Path(entry.name).parts:
                    raise ValueError(entry.name)
                data = tar.extractfile(entry).read().lower()
                if any(pattern in data for pattern in (b"/" + b"home/", b"/mnt/" + b"c/", b"users" + bytes([92]))):
                    raise ValueError("inspect upstream path " + entry.name)
        yield archive


def source(stage, base, cache, scratch):
    home = Path.home()
    os.environ.setdefault("FT_PRIVATE_ACCOUNT", home.name)
    old = base.parent / "release-054/src/player"
    recordings = base.parent / "toys-070/touch/sources"
    inputs = Path("licenses/Inputs.md").read_text()
    files = {"w/fliptune/" + p.as_posix(): p for p in Path(".").rglob("*") if p.is_file() and project(p)}
    files.update({"w/fliptune/" + name: path for name, path in documents(scratch).items()})
    files.update({"w/fliptune/" + name: path for name, path in samples()})
    # Pocket art is MIT. Its 3DS text is edited directly in gen/text.h.
    files["w/fliptune/crates/toys/c/pocket/make/art.py"] = require(
        old / "pocket/make/art.py", "41533a8173ceae9ab773e48488e8923021e521cafb4ebfc2d84e10640acb8c6b")
    files["w/fliptune/crates/toys/c/pocket/pack/basic/dims.json"] = require(
        old / "pocket/pack/basic/dims.json", "7141ca67a4eecd002d9a28a02beabfeac96aa4da3fb8efb376e5967e8ac6bb9b")
    files["BUILD.md"] = Path("tools/BUILD.md")
    for archive in sdk(scratch):
        files["inputs/" + archive.name] = archive
    for name, digest in [
        ("3dsx_crt0.s", "0cd0169dd5b711a2adf5efefe57134afff22a70b54e51cc4a87e608fd11071a8"),
        ("zlib-1.3.1.tar.gz", "9a93b2b7dfdac77ceba5a558a580e74667dd6fede4585b91eefb60f03b72df23")
    ]:
        files["inputs/" + name] = require(cache / name, digest)
    tls = cache / "mbedtls-3.6.8.tar.bz2"
    if sha256(tls.read_bytes()).hexdigest() not in Path("link/fetch.sh").read_text():
        raise ValueError(tls.name)
    files["inputs/" + tls.name] = tls
    for name, where, script in [
        ("ffmpeg-9.1.tar.xz", "codec", "codec/fetch.sh"), ("opus-1.6.1.tar.gz", "codec", "codec/fetch.sh"),
        ("makerom-0.19.0.tar.gz", "tools", "tools/cia/get.sh"), ("bannertool-1.2.3.tar.gz", "tools", "tools/cia/get.sh")
    ]:
        path = home / "ctr" / where / name
        if sha256(path.read_bytes()).hexdigest() not in Path(script).read_text():
            raise ValueError(name)
        files["inputs/" + name] = path
    files.update(crates(scratch))
    for name in ("wuffs-v0.4.inc", "LICENSE-MIT"):
        files["inputs/wuffs/" + name] = old / "codecs/wuffs" / name
    require(files["inputs/wuffs/wuffs-v0.4.inc"], "5b2475dcc2488cace29dc9e62d94b509c2176b8a5e0529387c8c4d369784ad6b")
    maker = require(old / "formats.twl/midi/tools/gen_bank.py",
                    "417e4e156d5fbfc8bed9ada4c9753f0670927e6c3e4bd438965ae72d0cf1429e").read_text()
    maker = re.sub("^TARGETS = .*", 'TARGETS = (Target("midi.bank", 3450 * 1024, 3.7, 32728, 32, False),)',
                   maker, flags=re.M)
    maker = maker.replace("#!/usr/bin/env python3\n", "#!/usr/bin/env python3\n"
                          "# SPDX-License-Identifier: GPL-3.0-only\n"
                          "# Fliptune contributors. Single 3DS bank target, 2026-12-27. See licenses/Inputs.md.\n", 1)
    (scratch / "gen_bank.py").write_text(maker, encoding="utf-8", newline="\n")
    files["inputs/midi/gen_bank.py"] = scratch / "gen_bank.py"
    files["inputs/midi/MuseScore_General.sf2"] = require(
        home / ".cache/codec065/samples/midi/musescore/MuseScore_General.sf2",
        "ee51d2c4b1525e70f19a45909c4fd7a2e26d91d115fa89dbf5a6bc413d8b9bf3")
    for number, digest in re.findall(r"^\| \[(\d+)\].*? ([0-9a-f]{64}) \|$", inputs, re.M):
        name = "fsd/" + number + ".wav"
        files["inputs/audio/" + name] = require(recordings / name, digest)
    for name, digest in re.findall(r"^\| ([\w.-]+) \| ([0-9a-f]{64}) \|$", inputs, re.M):
        if name.endswith(".ttf"):
            files["fonts/" + name] = require(base / "fonts" / name, digest)
        elif name == "book.wav":
            files["inputs/audio/new/book.wav"] = require(recordings / "new/book.wav", digest)
        else:
            colour, ext = name.split(".")
            name = f"mech/cherrymx-{colour}-pbt"
            files[f"inputs/audio/{name}.{ext}"] = require(recordings / f"{name}.{ext}", digest)
    if sum(name.startswith("inputs/audio/") for name in files) != 31:
        raise ValueError("check sound inventory")
    for line in Path("tools/fonts.sh").read_text().splitlines():
        if line.startswith("fetch "):
            _, url, digest, *rename = line.split()
            name = rename[0] if rename else url.split("/")[-1]
            files["fonts/more/" + name] = require(base / "fonts/more" / name, digest)
    files.update(reading_fonts(base / "fonts/reading"))
    with tarfile.open(files["fonts/more/ucs-fonts.tar.gz"]) as archive:
        for name in ("6x13.bdf", "8x13.bdf"):
            digest = sha256(archive.extractfile(name).read()).hexdigest()
            files["fonts/more/" + name] = require(base / "fonts/more" / name, digest)
    bundle(files, stage / "out" / f"fliptune-3ds-{version()}-source.zip", scratch / "source")


if __name__ == "__main__":
    source(*map(Path, sys.argv[1:]))
