#!/bin/bash
# SPDX-License-Identifier: MIT
# After crates/video/tests.py, which makes the films.
set -euo pipefail
t=$CARGO_TARGET_DIR/film-audio
mkdir -p "$t"
cat > "$t/Cargo.toml" <<END
[workspace]
[package]
name="film-audio"
version="0.1.0"
edition="2021"
[[bin]]
name="film-audio"
path="$PWD/codec/video/audio.rs"
[dependencies]
ft-video={path="$PWD/crates/video"}
ft-codec={path="$PWD/codec/rs"}
ft-engine={path="$PWD/crates/engine"}
ft-media={path="$PWD/crates/media"}
END
cargo build -q --offline --manifest-path "$t/Cargo.toml"
[[ -d $CARGO_TARGET_DIR/films ]] || exit 0
cd "$CARGO_TARGET_DIR/films"
../debug/film-audio tone-*
