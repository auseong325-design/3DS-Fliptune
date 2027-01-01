# Building 3DS Fliptune

Use a Linux filesystem, including under WSL, and a path without spaces. Run the commands from the root of a fresh clone.

Install the [devkitPro packages](NOTICES.md) under `/opt/devkitpro`. The versions used here are devkitARM r68-1, devkitarm-crtls 1.2.6-1, libctru 2.7.0-1, citro3d 1.7.1-2, 3ds-zlib 1.3.1-1, picasso 2.7.2-3, 3dstools 1.3.1-3 and general-tools 1.4.4-1.
You also need rustup, Git, Bash, GCC and G++, the zlib development headers, GNU make, pkg-config, CMake, patch, Perl, xz, bzip2, curl and Python 3.12 or later with Pillow and NumPy.

## Prepare the libraries

Use an empty `~/ctr` for these checkouts. The build patches one driver from libctru and tests the graphics commands against both libraries. OpenDSP includes its firmware.

```sh
rustup toolchain install nightly-2026-12-04 --component rust-src
export DEVKITPRO=/opt/devkitpro
export DEVKITARM="$DEVKITPRO/devkitARM"
export PATH="$DEVKITPRO/tools/bin:$DEVKITARM/bin:$PATH"
mkdir -p ~/ctr/ref
git clone https://github.com/devkitPro/libctru.git ~/ctr/libctru
git -C ~/ctr/libctru checkout 36fe1ada5b7ebe53ba4decda36d764a55f8fefb6
git clone https://github.com/devkitPro/citro3d.git ~/ctr/ref/citro3d
git -C ~/ctr/ref/citro3d checkout 9f21cf7b380ce6f9e01a0420f19f0763e5443ca7
git clone https://github.com/Cellenseres/OpenDSP.git ~/ctr/opendsp
git -C ~/ctr/opendsp checkout 7302b7a75719ccf7ef915547a0d2a41a9becc17b
make -C ~/ctr/opendsp/library -j2
bash codec/fetch.sh
```

## Pinned USF input

The New 3DS audio backend needs lazyusf2 revision `421f00bcaa1988b8e1825e91780129f24fbd1aa0`. Extract the matching `fliptune-3ds-1.1.27-source.zip` from the [release](https://github.com/auseong325-design/3DS-Fliptune/releases) to `$HOME/fliptune-source`. This is the offline source ZIP with `inputs/` at the top level. GitHub's automatic code archive only contains the checkout.

```sh
export USF_ARCHIVE="$HOME/fliptune-source/inputs/lazyusf2-421f00bcaa1988b8e1825e91780129f24fbd1aa0.tar.gz"
echo "05bcfdcb28b6d63ff77773253849bdae40f38a5c9b998f9edf2a2696918526b4  $USF_ARCHIVE" | sha256sum -c -
```

If you prefer to build entirely from the offline ZIP, follow its top-level `BUILD.md`. It includes the pinned input archives used by `tools/rebuild.sh`.

## Test and build

The distribution uses `FT_CODECS=free`. Keep this selection for the checked-in sources. See [music formats](docs/FORMATS.md#public-and-full-builds) for model-specific limits.

```sh
export FT_CODECS=free
python3 -B tools/tests.py
./build-app.sh
bash tools/cia/get.sh
./build-app.sh cia
```

If rustup or Cargo stores its files outside your home directory, use these lines after the host tests and before either build. This keeps local paths out of diagnostic strings in the program.

```bash
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$PWD=."$'\x1f'"--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$(rustup show home)=~/.rustup"$'\x1f'"--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=~/.cargo"
```

Cargo uses [Cargo.lock](Cargo.lock). The scripts verify the archives for FFmpeg 9.1 and Opus 1.6.1 (`codec/fetch.sh`), Mbed TLS 3.6.8 (`link/fetch.sh`, called during the build), makerom 0.19.0, ctrtool 1.3.0 and bannertool 1.2.3 (`tools/cia/get.sh`). The last two commands are optional.

See [Installing](README.en.md#installing) for `dist/fliptune.3dsx` and `dist/fliptune.cia`. Keep the matching `dist/fliptune.elf` to interpret addresses in error reports. The fonts, pictures and sounds in `assets/` are ready to build. The release source ZIP also contains the original inputs for regenerating them and instructions for building offline.

For extra tests that write scratch files, set `export CARGO_TARGET_DIR="$PWD/target"` first. The optional DSi compatibility tests need a separate DSi source checkout. Some artwork and measurement scripts use local Windows and WSL helpers that are omitted from the clone. The tests and builds above run without those helpers. [Test data](licenses/Tests.md) lists the generated inputs and where they came from.

## The README opening

From the project root run `bash tools/opening-gif.sh` with FFmpeg on your PATH. An optional first argument selects a different output file. The Rust example uses the same opening scene as the player and draws the box and lettering on one canvas. The 78 frames run once, in silence. The default output is `docs/images/opening.gif`.

## Application and installation versions

The application reports **1.1.27**. The CIA version field has only four bits for the last component. `tools/cia/title_version.py` maps this release to **1088 (1.4.0)**, above the previously installed 1.3.7 preview (1079). Test the mapping with `python3 -m unittest discover -s tools/cia`.
