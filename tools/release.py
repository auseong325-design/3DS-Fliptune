#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Assemble only named files. Verify the extracted bytes and inspect the result."""
from hashlib import sha256
from pathlib import Path
import re
import sys
import struct
import tomllib
import zipfile

import rights


def version():
    value = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise ValueError("expected a numeric release version")
    return value


def bundle(files, archive, unpacked):
    names = sorted(files)
    if len({n.casefold() for n in names}) != len(names):
        raise ValueError("duplicate name on FAT")
    with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as z:
        for name in names:
            path = files[name]
            if path.is_symlink() or not path.is_file() or ".." in Path(name).parts or name.startswith("/"):
                raise ValueError(f"invalid input {name}")
            item = zipfile.ZipInfo(name, (2000, 1, 1, 0, 0, 0))
            item.external_attr = (0o100755 if path.stat().st_mode & 0o111 else 0o100644) << 16
            z.writestr(item, path.read_bytes(), compress_type=zipfile.ZIP_DEFLATED, compresslevel=6)
    unpacked.mkdir()
    with zipfile.ZipFile(archive) as z:
        if z.namelist() != names:
            raise ValueError("archive directory differs")
        z.extractall(unpacked)
    for name in names:
        if (unpacked / name).read_bytes() != files[name].read_bytes():
            raise ValueError(f"archive readback differs at {name}")
    problems = list(rights.public_tree(unpacked))
    if problems:
        raise ValueError("\n".join(problems))
    print(f"{archive.name}  {len(names)} files  {archive.stat().st_size} bytes verified")


def check_titles(path):
    """Verify the records in the actual Homebrew Launcher file."""
    from cia import boot
    data = path.read_bytes()
    start, size = struct.unpack_from("<II", data, 0x20)
    if data[:4] != b"3DSX" or size != 0x36C0:
        raise ValueError("missing launcher metadata")
    boot.card(data[start:start + size])


def documents(scratch):
    """Preserve the published guides verbatim and include their local references."""
    named = """README.md README.en.md CHANGELOG.md docs/images/opening.gif docs/GUIDE.ko.md docs/GUIDE.en.md docs/VIDEO.md docs/FORMATS.md
               docs/FORMATS-engine.txt docs/FONTS.md docs/HARDWARE.md probe/README.md tools/emu/README.md
               rust-toolchain.toml codec/README.md codec/render/README.md codec/render/hively/README.md
               codec/SOURCES.md codec/render/SOURCES.md
               codec/render/atari/README.md codec/render/atari/upstream/README.md codec/render/atari/upstream/COPYING
               codec/render/qsf/README.md codec/render/qsf/LICENSE.z80 codec/render/qsf/LICENSE.qsound
               codec/render/sega/README.md codec/render/sega/core/COPYING.txt codec/render/psf2/README.md
               codec/render/xmp/README.retro.md codec/render/xmp/libxmp/LICENSE codec/render/xmp/libxmp/LICENSE.openmpt
               codec/clips/expected.txt crates/table/tests/formats.rs app/app.rsf
               tools/new-only/README.md tools/count/README.md tools/usf/README.md""".split()
    files = {name: Path(name) for name in named}
    for path in [*Path("docs/images").glob("*/*.png"), *Path("tools/emu").glob("*.txt")]:
        files[path.as_posix()] = path

    # Keep the technical chapters. The preamble and worker instructions refer to private notes.
    name = "docs/ARCHITECTURE.md"
    text = Path(name).read_text(encoding="utf-8")
    public = text.splitlines()[0] + "\n\n" + text[text.index("## 1. "):].partition("## 7. ")[0]
    files[name] = scratch / "ARCHITECTURE.md"
    files[name].write_text(public.rstrip() + "\n", encoding="utf-8", newline="\n")
    return files


def check_links(files):
    import posixpath
    for name, path in files.items():
        if not name.endswith(".md"):
            continue
        for url in re.findall(r"\]\(([^)]+)\)", path.read_text(encoding="utf-8")):
            local = url.split("#", 1)[0]
            if not local or ":" in local:
                continue
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), local))
            if target not in files and not any(key.startswith(target + "/") for key in files):
                raise ValueError(f"missing link from {name} to {target}")


def readable(scratch):
    """Everything a person reads in the archive of the program. No link may lead out of it."""
    files = documents(scratch)
    for name in ("LICENSE", "NOTICES.md", "crates/toys/c/pocket/LICENSE"):
        files[name] = Path(name)
    for path in Path("licenses").iterdir():
        files[path.as_posix()] = path
    check_links(files)
    return files


def binary(stage):
    check_titles(Path("dist/fliptune.3dsx"))
    files = readable(stage)
    files["3ds/fliptune/fliptune.3dsx"] = Path("dist/fliptune.3dsx")
    files["fliptune.cia"] = Path("dist/fliptune.cia")
    bundle(files, stage / "out" / f"fliptune-3ds-{version()}.zip", stage / "binary")


def sums(folder):
    with (folder / "SHA256SUMS").open("x", encoding="ascii", newline="\n") as f:
        for path in sorted(folder.glob("*.zip")):
            print(sha256(path.read_bytes()).hexdigest(), " " + path.name, file=f)


if __name__ == "__main__":
    # links: tools/pub.sh asks at every hand-in, so that a page cannot stop a release hours later
    {"binary": binary, "sums": sums, "links": readable}[sys.argv[1]](Path(sys.argv[2]))
