#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# From a source ZIP unpacked on a Linux filesystem. No checkout or network.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
in=$root/../../inputs
export DEVKITPRO=${DEVKITPRO:-/opt/devkitpro}
export DEVKITARM=${DEVKITARM:-$DEVKITPRO/devkitARM}
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export PATH="$HOME/.cargo/bin:$DEVKITPRO/tools/bin:$DEVKITARM/bin:$PATH"
# Keep installed Python packages visible after isolating the build home.
export PYTHONPATH="$(python3 -m site --user-site)${PYTHONPATH:+:$PYTHONPATH}"
export HOME=$root/target/rebuild
export CARGO_HOME=$HOME/cargo CARGO_NET_OFFLINE=true CARGO_TARGET_DIR=$HOME/target
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export CTR_TOOLS=$HOME/ctr/tools CTR_LIBCTRU=$HOME/ctr/libctru/libctru CTR_CITRO3D=$HOME/ctr/ref/citro3d
export OPENDSP=$HOME/ctr/opendsp/library
unset FT_RENDER_LIB FT_CODEC_ROOT FT_CODEC_LIB FT_VIDEO_LIB FT_SURVEY FT_ONLY
mkdir -p "$CARGO_TARGET_DIR" "$HOME/ctr/codec" "$CTR_TOOLS" "$CARGO_HOME"
# A missing archive is an error, never a request to fetch an unreviewed input.
export USF_ARCHIVE="$in/lazyusf2-421f00bcaa1988b8e1825e91780129f24fbd1aa0.tar.gz"
test -s "$USF_ARCHIVE"
cp "$in/mbedtls-3.6.8.tar.bz2" "$CARGO_TARGET_DIR/"
cp "$in"/{ffmpeg-9.1.tar.xz,opus-1.6.1.tar.gz} "$HOME/ctr/codec/"
cp "$in"/{makerom-0.19.0,bannertool-1.2.3}.tar.gz "$CTR_TOOLS/"
for lib in libctru citro3d opendsp; do tar xf "$in/$lib.tar" -C "$HOME/ctr"; done
cp -R "$in/registry" "$CARGO_HOME/"
arm-none-eabi-gcc -march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft -c "$in/3dsx_crt0.s" -o "$HOME/3dsx_crt0.o"
cmp "$DEVKITARM/arm-none-eabi/lib/armv6k/fpu/3dsx_crt0.o" "$HOME/3dsx_crt0.o"
bash codec/fetch.sh
make -s -C "$OPENDSP" -j2
bash tools/cia/get.sh
# build-app maps HOME, but rustup is deliberately outside the isolated home.
# Match normal Cargo and rustup paths, also in panic strings, without changing the SDK.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$root=."$'\x1f'"--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$RUSTUP_HOME=~/.rustup"$'\x1f'"--remap-path-prefix=$CARGO_HOME=~/.cargo"
source codec/choice.sh
if [[ $FT_CODECS == free ]]; then export FT_RELEASE=1; fi
bash build-app.sh cia
