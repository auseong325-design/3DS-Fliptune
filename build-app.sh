#!/bin/bash
# Builds 3DS Fliptune from the sources to dist/fliptune.3dsx. Inside WSL or Linux:   ./build-app.sh [careful] [cia]
#   (nothing)   the one for people
#   careful     the same code with its checks on (a panic on overflow, on memory in the thread of the sound); dist/fliptune-careful.3dsx
#   cia         also the one to install, dist/fliptune.cia, from the very same program, pictures and files
# FT_RELEASE=1 requires a reviewed inventory and checks both output formats for private paths.
# Beside it: .elf with the names of all functions (for the numbers in trouble.log and in the reports of Luma3DS), .map, .sizes.
# Wants: devkitARM and libctru, OpenDSP built in $OPENDSP, the sources of the decoders (codec/fetch.sh); for cia also the
# programs of tools/cia/get.sh in $CTR_TOOLS/bin.
set -euo pipefail
export DEVKITPRO=${DEVKITPRO:-/opt/devkitpro} LC_ALL=C.UTF-8
export DEVKITARM=${DEVKITARM:-$DEVKITPRO/devkitARM}
export PATH=$HOME/.cargo/bin:$DEVKITPRO/tools/bin:$DEVKITARM/bin:$PATH
ROOT=$(cd "$(dirname "$0")" && pwd); cd "$ROOT"
source codec/choice.sh
KIND=app; NAME=fliptune; CIA=
for a in "$@"; do case $a in careful) KIND=careful; NAME=fliptune-careful;; cia) CIA=1;; *) echo "build-app.sh: what is $a?" >&2; exit 2;; esac; done
CTR_TOOLS=${CTR_TOOLS:-$HOME/ctr/tools}
OPENDSP=${OPENDSP:-$HOME/ctr/opendsp/library}
# The decoders for sound, once for every state of their sources: codec/build.sh
FT_CODEC_LIB=${FT_CODEC_LIB:-$(bash codec/build.sh arm)/lib}; export FT_CODEC_LIB
# The decoders for films, once for every state of their sources (the sources of FFmpeg are those of codec/)
FILM=$(cat codec/choice.sh codec/video/*.{c,h,sh,patch} codec/{quiet.h,small.c,fetch.sh} | sha256sum | cut -c1-12)
FT_VIDEO_LIB=${FT_VIDEO_LIB:-$HOME/ctr/codec/video-$FT_CODECS-$FILM}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
B=$CARGO_TARGET_DIR/3ds-$FT_CODECS-$KIND; OUT=$ROOT/dist
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p "$B" "$OUT"

# No names of folders of this computer in the result, so that every computer makes the same bytes.
SAME="-ffile-prefix-map=$ROOT=. -ffile-prefix-map=$B=. -ffile-prefix-map=$HOME=~ -ffile-prefix-map=$OPENDSP=opendsp"
export RUSTFLAGS="--remap-path-prefix=$ROOT=. --remap-path-prefix=$HOME=~"
# A staged build can have its own HOME while using the machine's toolchain.
# Apply the same prefix mapping as the offline source build, including core/alloc.
if [[ -n ${RUSTUP_HOME:-} ]]; then RUSTFLAGS+=" --remap-path-prefix=$RUSTUP_HOME=~/.rustup"; fi
if [[ -n ${CARGO_HOME:-} ]]; then RUSTFLAGS+=" --remap-path-prefix=$CARGO_HOME=~/.cargo"; fi
ARCH="-march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft"
CF="$ARCH $SAME -std=gnu11 -O2 -g -Wall -Wextra -Werror -mword-relocations -ffunction-sections -fdata-sections -D__3DS__"
# A pointer to bytes that becomes one to words lets the compiler join neighbours into one LDM or LDRD: a console stops there if the
# place does not suit them, no emulator does. Such a cast is an error; the few that are right go by way of `void *`.
CF="$CF -Wcast-align=strict -isystem $DEVKITPRO/libctru/include -I$OPENDSP/include -Iapp/csrc -I$B"
[ "$KIND" = app ] && CF="$CF -DNDEBUG"

if [ ! -f "$FT_VIDEO_LIB/libftvideo.a" ]; then
  echo "== decoders for films"
  bash codec/video/build.sh arm > "$B/video.log" 2>&1 || { tail -20 "$B/video.log" >&2; exit 1; }
  mkdir -p "$FT_VIDEO_LIB"
  cp "$CARGO_TARGET_DIR/video/$FT_CODECS/arm/ft-codecs" "$FT_VIDEO_LIB/"
  cp "$CARGO_TARGET_DIR/video/$FT_CODECS/arm/libftvideo.a" "$FT_VIDEO_LIB/tmp.$$"
  mv "$FT_VIDEO_LIB/tmp.$$" "$FT_VIDEO_LIB/libftvideo.a"
  # states that nobody has built in four days
  find "$HOME/ctr/codec" -maxdepth 1 -type d -name 'video-*' -mtime +4 -exec rm -rf {} +
fi

for lib in "$FT_VIDEO_LIB" "$FT_CODEC_LIB"; do
  [[ $(cat "$lib/ft-codecs") == "$FT_CODECS" ]] || { echo "Wrong FT_CODECS in $lib" >&2; exit 1; }
done
echo "== C"
python3 art/pc/measure.py > /dev/null                      # no key of the drawn consoles lies over another or over an edge
python3 tools/waits/check.py                            # nobody waits for what may never come: our own loops
# A missing glyph can fit perfectly as a placeholder. Check the resident
# fonts first, then draw every page to check the lengths of the translations.
if [ "${FT_RELEASE:-0}" = 1 ]; then
  env -u RUSTFLAGS cargo test -q --release -p ft-draw --lib text::tests::words_of_the_screens -- --exact
  env -u RUSTFLAGS bash tools/fits.sh
fi
picasso -o "$B/gfx.shbin" app/shaders/*.v.pica
python3 app/shaders/check.py "$B/gfx.shbin"             # what would stop a console, and no emulator
# ... and the same for every word that gfx.c writes for it. Wants the sources of both libraries, not only what is installed.
if [ -d "${CTR_LIBCTRU:-$HOME/ctr/libctru/libctru}/source" ] && [ -d "${CTR_CITRO3D:-$HOME/ctr/ref/citro3d}/source" ]; then cargo test -q -p ft-chip
else echo "tools/chip: left out, the sources of libctru and citro3d are not here (\$CTR_LIBCTRU, \$CTR_CITRO3D)"; fi
(cd "$B" && { bin2s -a 4 -H gfx_shbin.h gfx.shbin; echo; } > gfx_shbin.s && arm-none-eabi-gcc $ARCH -c gfx_shbin.s -o gfx_shbin.o)
for f in sys ear eye card out gfx; do arm-none-eabi-gcc $CF -c app/csrc/$f.c -o "$B/$f.o"; done
# libctru 2.7.0 keeps one mutex per CSND session. Use its driver with all three handles closed.
ctru=${CTR_LIBCTRU:-$HOME/ctr/libctru/libctru}
patch -s -F0 -o "$B/first_black.c" "$ctru/source/gfx.c" app/csrc/first-black.patch
# libctru 2.7.0 leaves gfxConfigScreen's immediate argument unused.
arm-none-eabi-gcc $CF -Wno-unused-parameter -c "$B/first_black.c" -o "$B/first_black.o"
patch -s -F0 -o "$B/csnd_handles.c" "$ctru/source/services/csnd.c" app/csrc/csnd-handles.patch
arm-none-eabi-gcc $CF -c "$B/csnd_handles.c" -o "$B/csnd_handles.o"
# Only a hardware check build holds NDM exclusive mode. Keep the ordinary binary and service list untouched.
near=()
features=()
if [ "${FT_WIRELESS:-0}" = 1 ]; then
  [ "$KIND" = careful ] && [ "${FT_RELEASE:-0}" != 1 ] || { echo "wireless needs a careful, non-release build" >&2; exit 1; }
  features=(--features wireless)
  patch -s -F0 -o "$B/uds_safe.c" "$ctru/source/services/uds.c" app/csrc/uds.patch
  arm-none-eabi-gcc $CF -c "$B/uds_safe.c" -o "$B/uds_safe.o"
  arm-none-eabi-gcc $CF -c app/csrc/near.c -o "$B/near.o"
  near=("$B/near.o" "$B/uds_safe.o")
  NAME=fliptune-wireless
fi
# OpenDSP's copy of the NDSP code with an end to every wait. Linked first, it takes the place of the library's.
patch -s -o "$B/ndsp_waits.c" "$OPENDSP/source/ndsp_bounded.c" app/csrc/ndsp-waits.patch
arm-none-eabi-gcc $CF -Wno-error -I"$OPENDSP/source" -c "$B/ndsp_waits.c" -o "$B/ndsp_waits.o"

echo "== PC link"
bash link/build.sh arm

echo "== computed music"
# written for the DSi, where the same casts are right: the test programs run under QEMU, which stops as the console does
OUT=$B/render FLAGS="$SAME -mword-relocations -D__3DS__" bash codec/render/build.sh arm lib
export FT_RENDER_LIB=$B/render

echo "== Rust"
# Compact core/alloc keeps the ARMv6K image within the original cap without
# changing the hot codec profiles. Forced LLVM machine outlining stalled on
# startup, before the first framebuffer, in both console modes.
cargo build -q -p fliptune-app "${features[@]}" --profile "$KIND" --target armv6k-nintendo-3ds -Z build-std=core,alloc -Z build-std-features=optimize_for_size

echo "== together"
rm -rf "$B/romfs"
# One by one in the order of the alphabet: 3dsxtool takes them as the disk names them, and that is the order in which they came.
# demo.* are made-up covers, for tests on the PC.
find assets -type f ! -name 'demo.*' | sort | while read -r f; do
  to=$B/romfs/${f/#assets\/fonts\//fonts/}; mkdir -p "${to%/*}"; cp "$f" "$to"
done
python3 tools/words.py pack "$B/romfs/words"
WRAP=-Wl,--wrap=linearAlloc,--wrap=linearMemAlign,--wrap=linearFree,--wrap=__system_allocateHeaps
WRAP=$WRAP,--wrap=GSPGPU_InvalidateDataCache        # with a second way, should gsp refuse
WRAP=$WRAP,--wrap=FSFILE_Close                      # also release a lost RomFS file on card removal
WRAP=$WRAP,--wrap=y2rInit,--wrap=y2rExit              # camera and film share a single conversion engine
WRAP=$WRAP,--wrap=gspWaitForEvent,--wrap=gspSetEventCallback,--wrap=gxCmdQueueWait   # every wait has an end: chapter 14 of docs/HARDWARE.md
# with checks: is it the memory of the chips that gsp, dsp and csnd are to clean?
[ "$KIND" = careful ] && WRAP=$WRAP,--wrap=GSPGPU_FlushDataCache,--wrap=DSP_FlushDataCache,--wrap=CSND_FlushDataCache
AUDIO_LIBS=()
if [[ $FT_CODECS == all ]]; then AUDIO_LIBS+=(-lextra -lxaac -lmpegh); fi
arm-none-eabi-gcc -specs=3dsx.specs -g $ARCH -Wl,--gc-sections,-Map,"$B/app.map" $WRAP -o "$B/app.elf" \
  "$B"/{sys,ear,eye,card,out,gfx,gfx_shbin,first_black,csnd_handles,ndsp_waits}.o "${near[@]}" "$CARGO_TARGET_DIR/armv6k-nintendo-3ds/$KIND/libfliptune_app.a" \
  -L"$CARGO_TARGET_DIR/link-arm" -lftlink -L"$FT_VIDEO_LIB" -lftvideo -L"$FT_CODEC_LIB" -ldec -lavcodec -lavutil -lopus "${AUDIO_LIBS[@]}" -L"$FT_RENDER_LIB" -lrender -L"$DEVKITPRO/portlibs/3ds/lib" -lz -L"$OPENDSP/lib" -lopendsp -L"$DEVKITPRO/libctru/lib" -lcitro3d -lctru -lm
python3 tools/build_paths.py "$B/app.elf"
python3 tools/stamp.py "$B/app.elf"                     # its name in the logs
python3 tools/waits/check.py "$B/app.elf"               # ... and all that was linked together
if [[ $FT_CODECS == free ]]; then python3 tools/codecs.py "$B/app.elf"; fi
check_rights() {
  if [ "${FT_RELEASE:-0}" = 1 ]; then
    python3 tools/rights.py --map "$OUT/$NAME.map" --romfs "$B/romfs"
  else
    python3 tools/rights.py --warn --map "$OUT/$NAME.map" --romfs "$B/romfs" || echo "rights: inventory check unavailable" >&2
  fi
}
ICONS="app/icon-48.png app/icon-24.png"; [ -f app/icon-48.png ] || ICONS="probe/assets/icon.png probe/assets/icon.png"
python3 app/smdh.py $ICONS "$VERSION" "$B/app.smdh"
3dsxtool "$B/app.elf" "$OUT/$NAME.3dsx" --smdh="$B/app.smdh" --romfs="$B/romfs"
python3 tools/cia/boot.py "$B/app.elf" "$OUT/$NAME.3dsx" "$B/app.smdh"
cp "$B/app.elf" "$OUT/$NAME.elf"; cp "$B/app.map" "$OUT/$NAME.map"
# What the program itself takes of the 64 MB of an old console, for as long as it runs: code, tables, variables. Grown by
# 1.5 MB since somebody last looked is a mistake nearly always: a second copy of a library, a table for what is never played.
SIZE=$(arm-none-eabi-size "$B/app.elf" | awk 'NR == 2 { print $4 }'); LIMIT=16000000
echo "the program takes $((SIZE / 1000)) KB, the limit is $((LIMIT / 1000)) KB"
if [ "$KIND" = app ] && [ "$SIZE" -gt "$LIMIT" ]; then
  echo "too large. python3 tools/mapsum.py $B/app.map says which library, python3 tools/mapsum.py $B/app.map NAME.a what in it." >&2
  echo "Make it smaller. If all of it is needed, raise LIMIT in build-app.sh and say why in the commit." >&2; exit 1
fi
{ arm-none-eabi-size "$B/app.elf"; python3 app/sizes.py "$B/app.elf" "$B/romfs"; } | tee "$OUT/$NAME.sizes"
sha256sum "$OUT/$NAME.3dsx"; ls -l "$OUT/$NAME.3dsx"

if [ -z "$CIA" ]; then check_rights; exit 0; fi
echo "== to install"
PATH=$CTR_TOOLS/bin:$PATH
for t in makerom bannertool ctrtool; do command -v $t > /dev/null || { echo "first: tools/cia/get.sh ($t is missing)" >&2; exit 1; }; done
# The public release label and the 6/6/4-bit HOME title fields have different ranges.
TITLE_FIELDS=$(python3 tools/cia/title_version.py "$VERSION")
read -r MAJOR MINOR MICRO <<< "$TITLE_FIELDS"
# R4 is the HOME transport. Recovery retains the original plate and its
# original cue, with the same executable and production title ID.
case "${FT_STATIC_BANNER:-0}" in
  0) bannertool makebanner -ci app/r4.cgfx -a app/r4.wav -o "$B/app.bnr" > /dev/null ;;
  1) bannertool makebanner -i app/banner.png -a app/banner.wav -o "$B/app.bnr" > /dev/null ;;
  *) echo "FT_STATIC_BANNER must be 0 or 1" >&2; exit 2 ;;
esac
python3 tools/cia/banner.py "$B/app.bnr"
python3 tools/cia/rsf.py app/app.rsf "$B/app.elf" "$B/app.rsf"
# The two numbers that makerom invents for ticket and content follow from the program, so that the same program makes the same file.
export SOURCE_DATE_EPOCH=$((16#$(sha256sum "$OUT/$NAME.3dsx" | cut -c1-8)))
makerom -f cia -target t -exefslogo -o "$OUT/$NAME.cia" -elf "$B/app.elf" -rsf "$B/app.rsf" -icon "$B/app.smdh" -banner "$B/app.bnr" \
  -major "$MAJOR" -minor "$MINOR" -micro "$MICRO" -DMAJOR="$MAJOR" -DROMFS="$B/romfs"
python3 tools/cia/check.py "$OUT/$NAME.cia" "$B" "$VERSION"
sha256sum "$OUT/$NAME.cia"; ls -l "$OUT/$NAME.cia"
check_rights
