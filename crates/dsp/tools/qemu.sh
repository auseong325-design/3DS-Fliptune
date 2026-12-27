#!/bin/bash
# SPDX-License-Identifier: MIT
# bash crates/dsp/tools/qemu.sh [count]
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
d=${CARGO_TARGET_DIR:?}/proof
mkdir -p "$d"
cat > "$d/Cargo.toml" <<EOF
[package]
name = "proof"
version = "0.0.0"
edition = "2021"
[lib]
crate-type = ["staticlib"]
path = "$here/tools/proof.rs"
[dependencies]
libm = "0.2"
[profile.release]
panic = "abort"
EOF
target=armv6k-nintendo-3ds
cargo rustc -q --offline --release --target "$target" -Zbuild-std=core --manifest-path "$d/Cargo.toml" -- --cfg dsp_proof --check-cfg 'cfg(dsp_proof)'
arm-none-eabi-gcc -march=armv6k -mtune=mpcore -mfpu=vfp -mfloat-abi=hard -mtp=soft -marm \
    -nostartfiles -specs=nosys.specs -Wl,--wrap=ft_fir,-z,noexecstack,--gc-sections,-e,_start,-Ttext-segment=0x10000 \
    "$here/arm/kernels.S" "$CARGO_TARGET_DIR/$target/release/libproof.a" -o "$d/test"
qemu-arm -cpu arm11mpcore "$d/test"
echo 'FIR, biquads, PCM in/out, FPSCR, d8-d15: OK (4 signals x 3 initial modes)'
if [ "${1:-}" = count ]; then
    # Each trace line executes one translated block. Restrict logs to our ARM text.
    range=$(arm-none-eabi-nm -Sn "$d/test" | awk '/ T ft_/ {if(!a)a=$1; b=$1; n=$2} END {print "0x"a, "0x"b, "0x"n}')
    read -r first last size <<< "$range"
    trap 'rm -f "$d/trace"' EXIT
    qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain -dfilter "$first..$((last+size-1))" -D "$d/trace" "$d/test"
    python3 "$here/tools/count.py" "$d/trace"
fi
