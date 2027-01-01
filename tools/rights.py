#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Check the inventory against an actual link. Python 3.11+, no network.

python tools/rights.py [--map dist/fliptune.map] [--romfs DIR]
Use --warn during development. A release must run without it.
"""
import argparse
import hashlib
import os
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOADS = set("""
3dsx_crt0.o crti.o crtbegin.o sys.o ear.o eye.o card.o out.o gfx.o gfx_shbin.o ndsp_waits.o
libfliptune_app.a libftlink.a libftvideo.a libdec.a libavcodec.a libavutil.a libopus.a librender.a
libz.a libopendsp.a libcitro3d.a libctru.a libm.a libgcc.a libg.a libc.a libsysbase.a crtend.o crtn.o
""".split())
FONTS = "batang body bold more-body more-pen more-small more-title pen small title".split()
SILENT = set("chart crates mix photos thumbs sticky note diary records".split())
# art/pc makes a file for each console besides its own
POCKETS = "ctr spr n3ds ftr red jan".split()
INTERNAL = set("demo new new-toy".split())
EXTRA = {"face/brand", "things/pic"}
SOURCES = ("art/savers/stars.py art/savers/hyg.csv crates/view/src/scene/saver/stars.rs codec/choice.sh codec/choice.rs codec/free.py tools/codecs.py "
           "codec/fetch.sh codec/build.sh codec/arm.sh codec/wma.sh codec/wma.patch codec/qmf.S "
           "crates/image/native/j40.h crates/image/native/jxl.c "
           "crates/image/native/dav1d/src/decode.c crates/image/native/avif.c crates/image/native/room.c "
           "crates/media/src/umx.rs crates/media/src/old.rs codec/render/old_compare.py codec/render/compressed.c codec/render/compressed.h codec/render/packed_samples.sh codec/render/sega_trial.sh codec/render/xmp/libxmp/loaders/symmod_load.c codec/render/xmp/libxmp/loaders/j2b_load.c codec/render/xmp/libxmp/loaders/dosmod_load.c codec/render/xmp/libxmp/loaders/mo3_load.c codec/render/xmp/libxmp/loaders/ims_load.c codec/render/xmp/libxmp/loaders/digi_load.c codec/render/xmp/libxmp/loaders/dt_load.c "
           "crates/image/native/openjp2/openjpeg.c crates/image/native/still.c crates/image/build.rs "
           "codec/render/vgm/atari.c codec/render/st_compare.py codec/render/emu68/assert68.h codec/render/emu68/cc68.h codec/render/emu68/emu68.h codec/render/emu68/emu68_api.h codec/render/emu68/emu68_private.h codec/render/emu68/error68.h codec/render/emu68/excep68.h codec/render/emu68/getea68.c codec/render/emu68/inl68_arithmetic.h codec/render/emu68/inl68_bcd.h codec/render/emu68/inl68_bitmanip.h codec/render/emu68/inl68_datamove.h codec/render/emu68/inl68_exception.h codec/render/emu68/inl68_logic.h codec/render/emu68/inl68_progctrl.h codec/render/emu68/inl68_shifting.h codec/render/emu68/inl68_systctrl.h codec/render/emu68/inst68.c codec/render/emu68/inst68.h codec/render/emu68/ioplug68.h codec/render/emu68/lines/line0.inc codec/render/emu68/lines/line1.inc codec/render/emu68/lines/line2.inc codec/render/emu68/lines/line3.inc codec/render/emu68/lines/line4.inc codec/render/emu68/lines/line5.inc codec/render/emu68/lines/line6.inc codec/render/emu68/lines/line7.inc codec/render/emu68/lines/line8.inc codec/render/emu68/lines/line9.inc codec/render/emu68/lines/lineA.inc codec/render/emu68/lines/lineB.inc codec/render/emu68/lines/lineC.inc codec/render/emu68/lines/lineD.inc codec/render/emu68/lines/lineE.inc codec/render/emu68/lines/lineF.inc codec/render/emu68/lines/table.inc codec/render/emu68/lines68.c codec/render/emu68/lines68.h codec/render/emu68/macro68.h codec/render/emu68/mem68.h codec/render/emu68/port.h codec/render/emu68/srdef68.h codec/render/emu68/struct68.h codec/render/emu68/type68.h "
           "codec/taps.S codec/more.sh codec/rare.h codec/rare.S codec/rare.patch codec/opus-exact.sed codec/render/build.sh codec/render/gme/sap.cpp codec/render/midi/dos.c codec/render/midi/xmi.c codec/render/midi/seq.h "
           "codec/render/midi/xmi_3ds.py codec/render/s98_3ds.py codec/render/mdx_3ds.py codec/render/hively/test_hvl.py "
           "tools/test_console_streams.py codec/render/midi/sf2.c codec/render/midi/midi.c codec/render/midi/msynth.h codec/render/tfmx.c codec/render/hippel.c codec/render/smod.h codec/render/hively.c "
           "codec/render/hively/replay.c codec/render/hively/waves.c codec/render/hively/hvl.h codec/render/hively/periods.h "
           "codec/render/hively/tables.h codec/render/hively/LICENSE codec/render/gme/parts.c codec/render/vgm/log.c codec/render/vgm/log.h codec/render/vgm/mdx.c codec/render/vgm/ym.c codec/render/vgm/spectrum.c codec/render/vgm/zx_tables.h codec/render/zx_tables.py codec/render/zx_compare.py codec/render/zx_fixtures.py codec/render/vgm/opl.c codec/render/vgm/rad.cpp codec/render/vgm/lds.cpp codec/render/vgm/admod.cpp codec/render/vgm/rol.c codec/render/vgm/rol_pitch.h codec/render/vgm/d00.cpp codec/render/vgm/rix.cpp codec/render/vgm/xad.c codec/render/ad_compare.py codec/render/ad_fixtures.py codec/render/vgm/cmf.c codec/video/build.sh "
           "codec/small.sh codec/small.c codec/quiet.h codec/video/small.sh codec/video/room.h "
           "app/csrc/ndsp-waits.patch app/csrc/csnd-handles.patch app/csrc/first-black.patch tools/cia/get.sh tools/cia/makerom.patch "
           "crates/toys/c/pocket/LICENSE LICENSE app/icon-24.png app/icon-48.png app/banner.png app/banner.wav app/banner.cgfx "
           "app/r4.cgfx app/r4.wav art/face/compact.py art/face/home_r4.py art/face/selection_r4.py art/face/transport.py "
           "art/face/brand/pressing.png art/face/brand/smoke90.png")
TEXTS = """lazyusf2 lazyusf2-GPL-2.0 lazyusf2-CC0-1.0 Reading-OFL HYG-CC-BY-SA CC0 HivelyTracker Codec-notices FFmpeg-LGPL-2.1 Fliptune-MIT FusionPixel-OFL GCC-exception Galmuri-OFL MPL-2.0
WTFPL WorldFonts-OFL Wuffs bannertool citro3d compiler-builtins libctru libm libogg libxmp makerom newlib opusfile
MbedTLS Mechvibes MilkyTracker Hayro OpenJPEG J40 jxl-oxide dav1d NanumPen-OFL OpenDSP OpenMPT Opus Rust Tremor Unicode Unifont-OFL
picasso qrcodegen ymfm zlib""".split()


def read(p):
    return p.read_text(encoding="utf-8")


def entries(notices, kind):
    return {item for row in re.findall(r"`" + kind + r": ([^\n`]+)`", notices) for item in row.split()}


# Only these private examples may be present in the development tree.
# Keep even their filenames out of public notices and diagnostics.
PRIVATE_EXAMPLES = {
    "0d284c2298cc364e2d6cf1407fbb9224293a7a9e198dbc57fce08957626bb000",
    "913a4afe4201d6b34894ecd0e411369158dd64507870ccbfb60fffe3361a1e07",
    "e0b4258ea6a54fcaddbd0aaf078aee6ec8f43c11a917f513493aae0c518ae893",
}


def private_example(name, data):
    return hashlib.sha256(name.encode() + bytes(1) + hashlib.sha256(data).digest()).hexdigest() in PRIVATE_EXAMPLES


AUDIO_NOTICES = {
    "render/qsf/LICENSE.qsound": "QSound-BSD3.txt",
    "render/qsf/LICENSE.z80": "Z80-MIT.txt",
    "render/atari/upstream/COPYING": "ASAP-GPL2.txt",
    "render/sega/core/COPYING.txt": "Highly-Theoretical-GPL3.txt",
    "extras/liblc3/LICENSE": "liblc3-Apache2.txt",
    "extras/libxaac/LICENSE": "libxaac-Apache2.txt",
    "extras/libxaac/NOTICE": "libxaac-NOTICE.txt",
    "extras/wavpack/license.txt": "WavPack-BSD3.txt",
    "extras/libmpegh/LICENSE": "libmpegh-LICENSE.txt",
    "extras/libmpegh/LICENSE2": "libmpegh-LICENSE2.txt",
    "extras/libmpegh/README.md": "libmpegh-README.txt",
    "extras/libmpegh/NOTICE.md": "libmpegh-NOTICE.txt"
}


def inventory(root, notices):
    manifest = root / "licenses/Codec-127.md"
    index = read(manifest) if manifest.is_file() else ""
    if not index or "licenses/Codec-127.md" not in notices:
        yield "missing licence or reference Codec-127.md"
    for source, name in AUDIO_NOTICES.items():
        src, dest = root / "codec" / source, root / "licenses" / name
        if name not in index or not src.is_file() or not dest.is_file() or src.read_bytes() != dest.read_bytes():
            yield "check additional audio notice " + name
    for file in SOURCES.split():
        if not (root / file).is_file():
            yield "missing input " + file
    usf = root / "codec/render/usf/core"
    for required in ("port.patch", "core.c", "fliptune.h", "limits.h.in", "build.sh", "NOTICE.txt"):
        if not (usf / required).is_file():
            yield "missing lazyusf2 source or input " + required
    notice, copy = usf / "NOTICE.txt", root / "licenses/lazyusf2.txt"
    if notice.is_file() and copy.is_file() and notice.read_bytes() != copy.read_bytes():
        yield "lazyusf2 notice differs from the source"
    notice = root / "codec/render/hively/LICENSE"
    copy = root / "licenses/HivelyTracker.txt"
    if notice.is_file() and copy.is_file() and read(notice) != read(copy):
        yield "HivelyTracker licence differs from the source notice"
    for name in [f"{s}.txt" for s in TEXTS] + ["Inputs.md", "MuseScore_General.md"]:
        path = root / "licenses" / name
        if name not in notices or not path.is_file() or path.stat().st_size < 300:
            yield "missing licence or reference " + name
    settings = read(root / "crates/view/src/sheets.rs")
    for key in ("Hai Nguyen", "Mechvibes", "CC BY 4.0", "LGPL-2.1+", "Nintendo", "GPL-3.0-only", "CLDR", "HYG 4.4", "AdPlug", "dav1d", "HivelyTracker", "emu68", "OpenJPEG", "J40",
                "FFmpeg", "APE", "Opus", "libxmp", "Game_Music_Emu", "ymfm", "jsSID", "MuseScore_General",
                "Pete Gordon", "AHX", "HVL", "SAP", "ASAP", "MDX", "S98", "lazyusf2", "Mupen64Plus", "XMI", "KTSS", "IDSP", "vgmstream",
                "C68K", "Highly Theoretical", "Z80", "QSound HLE", "liblc3", "WavPack", "libxaac", "libmpegh"):
        if key not in notices or key not in settings:
            yield "credit missing in notices or settings for " + key
    for lock in (root / "Cargo.lock", root / "tools/clips/Cargo.lock"):
        for pkg in tomllib.loads(read(lock))["package"]:
            name = pkg["name"]
            if not re.search(r"(?<![\w-])" + re.escape(name) + r"(?![\w-])", notices):
                yield "unlisted crate " + name
            elif "source" in pkg and (name + " " + pkg["version"] not in notices
                                      or pkg["source"] != "registry+https://github.com/rust-lang/crates.io-index"):
                yield "check crate version and source " + name
    groups = entries(notices, "art")
    dirs = {p.relative_to(root / "art").as_posix() for p in (root / "art").rglob("*")
            if p.is_dir() and "__pycache__" not in p.parts}
    for name in sorted(dirs.copy()):
        if name.split("/")[1:2] == ["card"]:
            dirs.remove(name)
    for group in sorted(dirs ^ (groups | EXTRA)):
        yield "check art directory " + group
    inputs = read(root / "licenses/Inputs.md")
    for path in root.glob("art/*/card/**/*"):
        if path.is_file():
            name = path.relative_to(root).as_posix()
            data = path.read_bytes()
            if not private_example(name, data) and f"| `{name}` | {hashlib.sha256(data).hexdigest()} |" not in inputs:
                yield "unreviewed PC example in " + path.parts[len(root.parts)+1]
    for loader in ("dsm", "mt2"):
        name = f"codec/render/xmp/libxmp/loaders/{loader}_load.c"
        if not (root / name).is_file() or f"| `{name}` | {hashlib.sha256((root/name).read_bytes()).hexdigest()} |" not in inputs:
            yield "review adapted loader " + name
    for name in ("rad.cpp", "lds.cpp", "admod.cpp", "d00.cpp", "rix.cpp", "rol.c"):
        path = root / "codec/render/vgm" / name
        if path.is_file() and "Modified by Fliptune, 2026-12-26" not in read(path):
            yield "missing dated AdPlug change notice " + name
    for group in sorted(groups - INTERNAL):
        folder = root / "art" / group
        if group in SILENT:
            continue
        script = folder / "sounds.py"
        if not script.is_file():
            yield "missing sound source " + group
            continue
        # IDs can occur in a list as well as in cut(). Lower numbers are frequencies.
        for number in set(re.findall(r"\b[1-9]\d{4,5}\b", read(script))):
            if int(number) >= 50000 and not re.search(r"\[" + number + r"\].*\b" + group + r"\b", inputs):
                yield f"check recording {number} in {group}"
    for path in (root / "art").rglob("NOTICE.md"):
        if path.parent.name not in INTERNAL:
            for number in re.findall(r"/sounds/(\d+)/", read(path)):
                if f"[{number}]" not in inputs:
                    yield f"unlisted recording {number}"
    for path in [root / "codec/build.sh", root / "codec/video/build.sh"]:
        if re.search(r"--enable-(gpl|nonfree|version3)\b", read(path)):
            yield "review FFmpeg configuration in " + path.relative_to(root).as_posix()


def assets(root, notices, romfs):
    # records draws into existing atlases and the separate panels listed below.
    groups = entries(notices, "art") - INTERNAL - {"records"}
    panels = entries(notices, "panels")
    # made by crates/text/tables/han.py
    expected = {"assets/midi.bank", "assets/han.bin", "assets/kana.bin", "assets/strokes.bin"} | {f"fonts/{font}.ftf" for font in FONTS}
    expected |= {f"assets/{s}.ftg" for s in groups | panels}
    expected |= {f"assets/pocket_{s}.ftg" for s in POCKETS if "pc" in groups}
    expected |= {f"assets/{s}.fts" for s in groups - SILENT}
    expected |= {f"assets/credits/{name}.mp3" for name in "ABCDEF"}
    actual = set()
    for path in (root / "assets").rglob("*"):
        if path.is_file() and not path.name.startswith("demo."):
            actual.add(path.relative_to(root).as_posix().replace("assets/fonts/", "fonts/", 1))
    for file in sorted(expected ^ actual):
        yield "check asset " + file
    if romfs is not None:
        built = {p.relative_to(romfs).as_posix() for p in romfs.rglob("*") if p.is_file()}
        # our own words of the screens, made by the build from lang/
        languages = entries(notices, "words")
        if languages:
            expected.add("words/all.txt")
            expected.update(f"words/{code}.ftw" for code in languages)
            index = romfs / "words/all.txt"
            if index.is_file() and sorted(read(index).splitlines()) != sorted(languages | {"en", "ko"}):
                yield "check language index"
        for file in sorted(expected ^ built):
            yield "check packaged RomFS file " + file


def link(root, notices, path):
    data = read(path)
    loads = {Path(x.strip()).name for x in re.findall(r"^LOAD (.+)$", data, re.M)} - {"linker stubs"}
    # Older maps use the unmodified libctru drivers.
    full = os.environ.get("FT_CODECS", "free") == "all"
    inputs = LOADS | ({"libextra.a", "libxaac.a", "libmpegh.a"} if full else set())
    for name in sorted((loads - {"csnd_handles.o", "first_black.o"}) ^ inputs):
        yield "check linker input " + name
    reviewed = set()
    members = read(root / "tools/rights-objects.txt") + "\n" + read(root / "codec/rights-objects.txt")
    for row in members.splitlines():
        if row and not row.startswith("#"):
            if row.endswith(".a"):
                archive = row
            else:
                reviewed.update((archive, obj) for obj in row.split())
    for lib, obj in sorted(set(re.findall(r"([\w.-]+\.a)\(([^()\n]+)\)", data)) - reviewed):
        if lib == "libfliptune_app.a" and re.fullmatch(r"(?:fliptune_app|compiler_builtins)-[\da-f]+\..+\.rcgu\.o", obj):
            continue
        yield f"unreviewed archive member {lib}({obj})"
    # Only symbols with assigned addresses. Discarded sections can also contain decoder names.
    symbols = set(re.findall(r"^\s*0x[\da-fA-F]+\s+(\w+_decoder)\s*$", data, re.M))
    expected = {f"ff_{s}_decoder" for s in entries(notices, "audio")}
    expected |= {f"ftv_ff_{s}_decoder" for s in entries(notices, "video")}
    choice = os.environ.get("FT_CODECS", "free")
    if choice in ("audio", "all"):
        expected |= {f"ff_{s}_decoder" for s in entries(notices, "audio-extended")}
    if choice == "all":
        expected |= {f"ff_{s}_decoder" for s in entries(notices, "audio-all")}
        expected |= {f"ftv_ff_{s}_decoder" for s in entries(notices, "video-all")}
    helpers = {"ftv_ff_init_cabac_decoder", "ftv_ff_vpx_init_range_decoder", "avcodec_find_decoder",
               "av_codec_is_decoder", "validate_celt_decoder", "silk_reset_decoder", "silk_init_decoder",
               "silk_shell_decoder"}
    helpers |= {"opj_j2k_setup_decoder", "opj_jp2_setup_decoder", "opj_setup_decoder"}
    helpers |= {"ftv_av_codec_is_decoder", "ftv_avcodec_find_decoder"}
    helpers |= {f"wuffs_{s}__decoder__func_ptrs_for__wuffs_base__image_decoder" for s in ("webp", "png", "vp8", "gif")}
    if full:
        helpers.add("lc3_hr_setup_decoder")
    mapped = set(re.findall(r"^\s*0x[\da-fA-F]+\s+(\w+)\s*$", data, re.M))
    for symbol in sorted({"atari_ops", "qsf_ops", "ssf_ops", "dreamcast_ops", "psf2_ops"} - mapped):
        yield "check additional renderer " + symbol
    for symbol in ("ft_lc3_decode", "ft_wvc_decode", "ft_xaac_frame", "ft_mpegh_frame", "ft_dst_unpack"):
        if (symbol in mapped) != full:
            yield "check full-profile audio input " + symbol
    for symbol in sorted((symbols - helpers) ^ expected):
        yield "check decoder " + symbol
    if re.search(r"(?i)\b(?:helix|rpsl|libfdk)|\b(?:MP3InitDecoder|AACInitDecoder)\b", data):
        yield "check prohibited codec in map"


def private_paths(data):
    """Look in byte strings and unaligned UTF-16 strings without printing private data."""
    # Preserve Benjamin Gerard's literal upstream author URL in the emu68 licence headers.
    lower = data.lower().replace(b"http://sourceforge.net/" + b"users/benjihan", b"")
    account = os.getenv("FT_PRIVATE_ACCOUNT", "").lower()
    if account and (account.encode() in lower or account.encode("utf-16-le") in lower):
        return True
    for part in ("users" + chr(92), "/" + "users/", "/" + "home/", "/" + "mnt/" + "c/", "ai-" + "projects/",
                 "." + "local/ctr-", "." + "local/film", "." + "local/toys", "docs/" + "dsi-music/"):
        if part.encode() in lower or part.encode("utf-16-le") in lower:
            return True
    return False


def public_tree(root):
    """Inspect an unpacked, allowlisted export. Never upload it as evidence."""
    if not root.is_dir():
        yield "missing export directory"
        return
    # A standalone binary archive must reproduce the original MIT grant as well.
    if any(root.rglob("*.3dsx")) or any(root.rglob("*.cia")):
        for file in ("LICENSE", "NOTICES.md", "crates/toys/c/pocket/LICENSE"):
            if not (root / file).is_file() or (root / file).read_bytes() != (ROOT / file).read_bytes():
                yield "missing or altered notice " + file
        for file in (ROOT / "licenses").iterdir():
            exported = root / "licenses" / file.name
            if file.is_file() and (not exported.is_file() or exported.read_bytes() != file.read_bytes()):
                yield "missing or altered licence " + file.name
    for path in root.rglob("*"):
        rel = path.relative_to(root)
        if any(group == "art" and toy != "viewer" and folder == "card"
               for group, toy, folder in zip(rel.parts, rel.parts[1:], rel.parts[2:])):
            yield "private example card in export"
        if private_paths(rel.as_posix().encode()):
            yield "private name in export"
        if path.is_symlink() or path.name.lower() in {
            ".git", ".local", "taste.md", "status.md", "check.md", "shots", "target", "__pycache__", "reports"
        } or path.suffix.lower() in {".elf", ".map", ".log", ".dmp", ".sav"}:
            yield f"exclude private item at depth {len(rel.parts)} ({path.suffix or 'directory'})"
        elif path.is_file():
            if private_paths(path.read_bytes()):
                yield f"private build path in export file {rel}"
            if path.suffix.lower() in {".png", ".jpg", ".jpeg", ".webp", ".gif", ".bmp", ".tif", ".tiff"}:
                from PIL import Image
                with Image.open(path) as image:
                    tags = set(image.getexif())
                    if image.format == "TIFF":
                        # TIFF also uses the EXIF directory for ordinary image dimensions and strips.
                        tags &= {270, 271, 272, 305, 306, 315, 700, 33432, 34665, 34853, 37510}
                    if tags or any(k.lower() not in {
                        "jfif", "jfif_version", "jfif_unit", "jfif_density", "dpi", "transparency",
                        "background", "version", "loop", "duration", "extension", "gamma", "srgb",
                        "compression", "resolution", "chromaticity", "interlace", "progression", "progressive", "adobe", "adobe_transform"
                    } for k in image.info):
                        yield f"review image metadata in {rel}"


def check(args):
    notices = read(ROOT / "NOTICES.md")
    yield from inventory(ROOT, notices)
    yield from assets(ROOT, notices, args.romfs)
    if not args.map.is_file():
        yield "missing linker map, build first or supply --map"
    else:
        yield from link(ROOT, notices, args.map)
        for ext in (".elf", ".3dsx", ".cia"):
            binary = args.map.with_suffix(ext)
            if binary.is_file() and private_paths(binary.read_bytes()):
                yield f"private path in {ext} (check library build flags)"
    if args.public:
        yield from public_tree(args.public)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--warn", action="store_true")
    p.add_argument("--map", type=Path, default=ROOT / "dist/fliptune.map")
    p.add_argument("--romfs", type=Path)
    p.add_argument("--public", type=Path, help="also check an unpacked export (requires Pillow)")
    args = p.parse_args()
    try:
        problems = list(check(args))
    except (OSError, ValueError, ImportError) as e:
        problems = [f"cannot read inventory ({type(e).__name__})"]
    for item in problems:
        print("rights:", item, file=sys.stderr)
    if not problems:
        print("rights: credits, inputs, assets and link inventory match")
    return int(bool(problems) and not args.warn)


if __name__ == "__main__":
    sys.exit(main())
