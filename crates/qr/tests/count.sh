#!/bin/bash
set -euo pipefail
t=arm-unknown-linux-musleabihf
export RUSTFLAGS="-C target-cpu=mpcore -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld"
cargo build -q -p ft-qr --example meter --profile app --target "$t"
app=$CARGO_TARGET_DIR/$t/app/examples/meter
tmp=$CARGO_TARGET_DIR/meter
gcc -O2 -o "$tmp" tools/count/count.c
nm -Cn --defined-only "$app" > "$tmp.sym"
for size in small big; do
 qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain -dfilter 0x10000..0xffffff -D /dev/stderr "$app" "$size" 2>&1 | "$tmp" "$tmp.sym" > "shots/qr/$size.steps"
 tail -1 "shots/qr/$size.steps" | cut -c1-180
 sort -nrk4 "shots/qr/$size.steps" | head -6 | cut -c1-120
done
