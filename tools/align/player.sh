#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The whole player (tools/desk) as an ARM11 program, optimised as for the console, under QEMU, which stops at a wrong alignment.
#   bash tools/align/player.sh [desk options]        without any: a walk through everything
# Only the end of a panic differs from the console: the desk switches a console off by unwinding its threads.
set -euo pipefail
t=arm-unknown-linux-musleabihf
export RUSTFLAGS="-C target-cpu=mpcore -C target-feature=-strict-align -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld"
cargo build -q --offline -p ft-desk --profile app --target $t --config 'profile.app.panic="unwind"'
[ $# -gt 0 ] || set -- play tools/desk/scripts/every.txt --old --seed 5 --songs 24
qemu-arm -cpu arm11mpcore "$CARGO_TARGET_DIR/$t/app/ft-desk" "$@"
