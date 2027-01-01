# Distribution source · 1.1.27

This is the offline console source package for **3DS Fliptune 1.1.27**. It includes 36 themes, 58 menu languages and the `FT_CODECS=free` decoder profile. Start with the complete archive, including `inputs/` and `w/`. The Windows player is built from `fliptune-3ds-windows-1.1.27-source.zip`.

본체 소스 ZIP은 `inputs/`와 `w/`를 포함해 전부 풀어 주세요. 도구를 준비한 뒤 `w/fliptune/`에서 `FT_CODECS=free bash tools/rebuild.sh`를 실행하면 본체용 두 파일이 만들어집니다.

# Rebuilding 3DS Fliptune

## Cover view, clocks, record shelves and spectrum screens

The release includes the finished assets. For a normal rebuild keep the complete assets directory, including the five rack_*.ftg files. No new toolchain is required. To redraw the screens, first generate the regular theme packs. Then run python3 -B art/records/make.py from w/fliptune with tex3ds on PATH, NumPy and Pillow installed. This regenerates the shelves, spectrograms and two cover margins per theme along with their Rust definitions. Both 80×240 strips fit on the existing 512×512 sheet.

The optional clock redraw uses the included fonts under fonts/ and requires NumPy, Pillow and SciPy. Run python3 -B art/savers/make.py from w/fliptune to regenerate assets/savers.ftg. The ten numeral outlines are in art/savers/figures.py. The two halves of a flip numeral share one 50×84 mask. Rebuild the application after changing them.

Host test sources are included. The headless PC adapter fixture expects the matching Windows LinkTests executable. It uses an isolated card and does not contact a console.

## 2027 Edition

Dawn 2027 (year2027) · Snowfall 2027 (year2027n). Both themes are in the source and the asset packs. Keep the paths under w/fliptune together. The two illustration generators and control sounds are in tools/art/edition. The inputs and rendering code are local to this tree.

Extract the whole ZIP under Linux, to a path without spaces. Use the versions of devkitARM, libctru, citro3d, 3ds-zlib, picasso, 3dstools and general-tools in w/fliptune/NOTICES.md under /opt/devkitpro. Install the nightly and rust-src in rust-toolchain.toml with rustup. You also need Bash, GCC and G++, Python 3.12+ with Pillow and NumPy, GNU make, pkg-config, CMake, patch, Perl, xz, curl and standard GNU tools.

    cd w/fliptune
    bash tools/rebuild.sh

This archive contains the free decoder profile only. Run the command above with FT_CODECS unset or set to `free`. It checks the linked ELF with tools/codecs.py and writes the player to dist/fliptune.3dsx and dist/fliptune.cia. To use the static recovery banner, run `FT_STATIC_BANNER=1 bash tools/rebuild.sh` in a separate fresh extraction. The recovery CIA uses the same title ID and replaces the installed app.

이 소스에는 배포판용 디코더만 들어 있다. FT_CODECS를 지정하지 않거나 `free`로 설정한 후 위 명령을 실행한다. 결과는 dist/fliptune.3dsx와 dist/fliptune.cia에 저장된다. 정적 배너 복구판을 만들려면 별도의 빈 폴더에 다시 압축을 풀고 `FT_STATIC_BANNER=1 bash tools/rebuild.sh`를 실행한다. 복구판 CIA는 타이틀 ID가 같아 일반판을 대체한다.

This builds offline. The first build should start in a fresh extraction. The script prepares the bundled libraries and compiles the OpenDSP ARM library with the upstream banked firmware. Installation of dist/fliptune.3dsx and dist/fliptune.cia is described in README.en.md and README.md. Both use the same program. You may modify the libraries and relink. For instance, to replace OpenDSP, extract inputs/opendsp.tar, change the source, repack with the same paths and run the command in a fresh copy. See opendsp/docs/BUILDING.md for firmware builds and the separate Teak compiler. The default firmware target is unbanked. Keep the corresponding library configuration when changing firmware. For FFmpeg and Opus see codec/fetch.sh and codec/SOURCES.md. Update the corresponding hash for any changed input. The installed SDK provides the ordinary system libraries. Matching libctru, citro3d, zlib and startup sources are included.

The player builds offline with the supplied assets. Regenerating the artwork is optional. The separate reading font uses three OFL outlines. If fonts/reading is absent, see w/fliptune/docs/FONTS.md for the original files and names. From w/fliptune run `python3 tools/batang.py ../../fonts/reading` with fc-query, Pillow and NumPy. The generator checks the three SHA-256 values.

Run scripts from w/fliptune. tools/font.py uses ../../fonts. art/*/make.py and art/*/sounds.py may also need SciPy, fontTools, FreeType and tex3ds. The original and decoded contact sounds are in ../../inputs/audio. The release checks use synthetic books, film and drawer contents. The original Pocket pictures and their header can be regenerated with python3 crates/toys/c/pocket/make/art.py. The 3DS words are edited in gen/text.h. Run python3 crates/photo/native/modules.py to regenerate the selected Wuffs source. With FluidSynth 2.6.4, GCC 15.2.0 and NumPy 2.5.3 (see w/fliptune/licenses/Inputs.md), the MIDI bank recipe is

    mkdir -p target
    python3 ../../inputs/midi/gen_bank.py ../../inputs/midi/MuseScore_General.sf2 target/bank --jobs 2 --out assets

This source package omits project history, private reports, unrelated test media and PC sample cards. It targets the player build and its release checks. Some other PC tests require the internal test fixtures. tools/release.sh is the maintainers' packaging procedure, which runs from their checkout in Git Bash.

## Unified 1.1.27

Use 3ds/fliptune/fliptune.3dsx for all 36 themes.

## HOME update

HOME R4 uses app/r4.cgfx and app/r4.wav. A normal build needs no extra tools.
FT_STATIC_BANNER=1 bash tools/rebuild.sh uses the original single plate and
its original sound with the same title ID. R3 remains a regression fixture.

Only to regenerate the checked-in R4 assets, use Python 3.12 with numpy 2.5.3,
scipy 1.18.1, Pillow 13.0.0, gltflib 1.0.13 and skyfloogle/pycgfx 6c2e0cd5.
Run these in w/fliptune and compare the outputs with the checked-in assets.

    python -B art/face/home_r4.py /path/to/pycgfx
    python -B art/face/selection_r4.py

Run python3 -m unittest discover -s tools/cia with the built packaging tools on PATH.
The TCP worker also has a standalone host regression test. On Linux, run
cc -std=c11 -O2 -Wall -Wextra -Werror tools/test_dial.c -o /tmp/fliptune-dial
from w/fliptune, then run /tmp/fliptune-dial.

The CIA and the embedded
3DSX metadata have the same English title in all 16 slots. The console selection
feature is described in docs/GUIDE.en.md and docs/GUIDE.ko.md. The patch under
checks records the new tests against the full development tree. Like the earlier
source ZIP this archive omits unrelated host test fixtures. Building the app does
not require applying that patch. All player changes are already included.

The complete turntable and arm are in assets/encore.ftg. To regenerate the
art group with NumPy, Pillow and tex3ds installed, run
python3 -B art/encore/make.py inside w/fliptune. The LP label comes from
the existing counter.npz. Only the record and the arm are drawn rotated.

## New Nintendo 3DS USF playback

The New-only decoder and the matching library changes are already in w/fliptune.
For all models, rebuild as above. The USF core uses the source archive under
inputs, verified by SHA-256 and patched at build time. No separate download
or game files are required for a build or for the synthetic checks.

After extraction, see w/fliptune/tools/usf/README.md for host, sanitized and
ARM tests, and w/fliptune/codec/render/SOURCES.md for source and license details.
Use the complete ZIP when rebuilding. The short renderer tests do not depend
on the full development tree. The application source package still omits
unrelated host fixtures. checks/usf-shell-test.patch records the change to
the legacy index test in that development tree. Do not apply it for a build.

## The README opening

From `w/fliptune` run `bash tools/opening-gif.sh` with FFmpeg on your PATH. An optional first argument selects a different output file. The Rust example uses the same opening scene as the player and draws the box and lettering on one canvas. The 78 frames run once, in silence. The default output is `docs/images/opening.gif`.

## Application and installation versions

The application reports **1.1.27**. The CIA version field has only four bits for the last component. `tools/cia/title_version.py` maps this release to **1088 (1.4.0)**, above the previously installed 1.3.7 preview (1079). Test the mapping with `python3 -m unittest discover -s tools/cia`.
