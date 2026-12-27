#!/bin/bash
# SPDX-License-Identifier: MIT
# Run scans.py first. Count the whole path, including program startup and PDF indexing.
set -euo pipefail
t=arm-unknown-linux-musleabihf
export RUSTFLAGS="-C target-cpu=mpcore -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld"
cargo build -q -p ft-books --example scan --profile app --target "$t"
exe=$CARGO_TARGET_DIR/$t/app/examples/scan
gcc -O2 codec/count.c -o "$CARGO_TARGET_DIR/scan-count"
for file in shots/scans/a4-2480-{g4,generic}.pdf; do
    qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain "$exe" --screen "$file" 2>&1 >/dev/null |
        "$CARGO_TARGET_DIR/scan-count" |
        awk -v f="$file" '{n+=$1} END{print f, n, "instructions, estimated seconds old", n*2.4/268e6, "New", n*2.4/804e6}'
done
