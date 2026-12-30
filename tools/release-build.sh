#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Inside tools/w.sh. No old target, no unstaged files, no changes to the checkout.
set -euo pipefail
export FT_RELEASE=1
source codec/choice.sh
stage=$(realpath "${1:?stage}")
base=$(realpath ..)
if [[ $(basename "$base") == w ]]; then base=$(dirname "$base"); fi
cache=${CARGO_TARGET_DIR:?}
job=$(mktemp -d "$cache/release.XXXXXXXX")
trap 'rm -rf -- "$job"' EXIT
mkdir "$job/src"
tar -xf "$stage/tree.tar" -C "$job/src"
cd "$job/src"
export FT_PRIVATE_ACCOUNT=${HOME##*/}
case ${2:?build} in
first)
    export CARGO_TARGET_DIR=$job/target FT_RELEASE=1
    mkdir "$CARGO_TARGET_DIR"
    cp "$cache/mbedtls-3.6.8.tar.bz2" "$CARGO_TARGET_DIR/"
    unset FT_RENDER_LIB FT_CODEC_ROOT FT_CODEC_LIB FT_VIDEO_LIB FT_SURVEY FT_ONLY CARGO_ENCODED_RUSTFLAGS
    bash build-app.sh cia
    python3 tools/release.py binary "$stage"
    cp dist/fliptune.elf "$stage/app.elf"
    ;;
second)
    # These two pinned inputs are not installed by the SDK. source.py checks both hashes.
    if [[ ! -f $cache/3dsx_crt0.s ]]; then
        curl -fsSL --retry 3 https://raw.githubusercontent.com/devkitPro/devkitarm-crtls/v1.2.6/3dsx_crt0.s -o "$job/3dsx_crt0.s"
        mv "$job/3dsx_crt0.s" "$cache/"
    fi
    if [[ ! -f $cache/zlib-1.3.1.tar.gz ]]; then
        curl -fsSL --retry 3 https://zlib.net/fossils/zlib-1.3.1.tar.gz -o "$job/zlib-1.3.1.tar.gz"
        mv "$job/zlib-1.3.1.tar.gz" "$cache/"
    fi
    python3 tools/source.py "$stage" "$base" "$cache" "$job"
    cd "$job/source/w/fliptune"
    bash tools/rebuild.sh
    cp dist/fliptune.{cia,3dsx} "$stage/"
    ;;
*) exit 2 ;;
esac
