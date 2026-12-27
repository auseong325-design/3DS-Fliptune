#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# How many ARM instructions the player takes for each frame and each step: tools/desk in an ARM build under QEMU.
#   bash tools/count/run.sh OUT [desk options ...]      e.g. OUT = shots/count, play script.txt
# Leaves OUT.steps (see count.c) and OUT.frames: one line `frame MS TOP BOTTOM CORNERS ORDERS REST PAGE THING` (255 for no thing) for each step of kind 3.
# Needs: rustup target add arm-unknown-linux-musleabihf. The decoders are not in it (codec/profile.py counts those).
set -euo pipefail
out=$1; shift
t=arm-unknown-linux-musleabihf; mkdir -p "$(dirname "$out")"
export RUSTFLAGS="-C target-cpu=mpcore -C relocation-model=static -C link-self-contained=yes -C linker=rust-lld"
cargo build -q -p ft-desk --profile app --target $t --config 'profile.app.strip=false'
app=$CARGO_TARGET_DIR/$t/app/ft-desk; tmp=$CARGO_TARGET_DIR/count
gcc -O2 -o "$tmp" tools/count/count.c
nm -Cn --defined-only "$app" > "$tmp.sym"
# The made-up sound and the rest of the desk are left out of the trace, or it would take ten times as long.
only=$(awk '$2 !~ /[tTwW]/ || $3 ~ /^\$/ {next}
    {mine = ($0 ~ /ft_desk|ft_soft/ || $3 == "round") && $3 !~ /^count_/; if (!mine && !on) from=$1; if (mine && on) printf "%s0x%s..0x%s", n++ ? "," : "", from, $1; on=!mine; last=$1}
    END {if (on) printf ",0x%s..0x%s", from, last}' "$tmp.sym")
rm -f "$tmp.fifo"; mkfifo "$tmp.fifo"; trap 'rm -f "$tmp.fifo"' EXIT
"$tmp" "$tmp.sym" < "$tmp.fifo" > "$out.steps" & counter=$!
qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain -dfilter "$only" -D "$tmp.fifo" "$app" "$@" 2> "$out.frames" > "$out.log" || tail -3 "$out.log"
wait $counter
