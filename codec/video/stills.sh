#!/bin/bash
# SPDX-License-Identifier: MIT
# The stills that the page of films would show of these files, as pictures: stills.sh OUT [old] FILE...
# After `codec/video/build.sh host`.
set -euo pipefail
source "$(dirname "$0")/../choice.sh"
t=$CARGO_TARGET_DIR/film-stills
mkdir -p "$t" "$1"
cat > "$t/Cargo.toml" <<END
[workspace]
[package]
name="film-stills"
version="0.1.0"
edition="2021"
[[bin]]
name="film-stills"
path="$PWD/codec/video/stills.rs"
[dependencies]
ft-base={path="$PWD/crates/base"}
ft-view={path="$PWD/crates/view"}
ft-table={path="$PWD/crates/table"}
END
RUSTFLAGS="-L native=$CARGO_TARGET_DIR/video/$FT_CODECS/host" cargo build -q --release --offline --manifest-path "$t/Cargo.toml" --target-dir "$t"
"$t/release/film-stills" "$@"
