#!/bin/bash
# SPDX-License-Identifier: MIT
# ARM estimate for a batch of synthetic files, in argument order.
set -euo pipefail
t=arm-unknown-linux-musleabihf
p=$CARGO_TARGET_DIR/points
mkdir -p "$p"
export RUSTFLAGS="-C target-cpu=mpcore -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld"
cargo build -q --offline --profile app --target "$t" -p ft-photo --example points
app=$CARGO_TARGET_DIR/$t/app/examples/points
size "$app"
if [ $# -gt 0 ]; then
    gcc -O2 tools/count/count.c -o "$p/count"
    nm -Cn --defined-only "$app" >"$p/sym"
    rm -f "$p/fifo"
    mkfifo "$p/fifo"
    trap 'rm -f "$p/fifo"' EXIT
    "$p/count" "$p/sym" <"$p/fifo" >"$p/steps" & counter=$!
    qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain -D "$p/fifo" "$app" "$@"
    wait "$counter"
    awk '$1=="step" {c=$4*2.5+$5*45; printf "%d %d insns, %.2f / %.2f ms\n",$3,$4,c/268000,c/804000}' "$p/steps"
fi
