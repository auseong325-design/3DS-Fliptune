#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Use the same model, lettering and timing as the program. No camera, ROM or audio input.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-docs/images/opening.gif}
mkdir -p "$(dirname "$out")"
tmp=$(mktemp -d)
trap 'rm -f -- "$tmp/opening.rgb" "$tmp/opening.gif"; rmdir -- "$tmp"' EXIT
cargo run --locked --release -p ft-view --example intro > "$tmp/opening.rgb"
test "$(wc -c < "$tmp/opening.rgb")" -eq $((78 * 512 * 336 * 3))
ffmpeg -v error -nostdin -f rawvideo -pixel_format rgb24 -video_size 512x336 -framerate 30 -i "$tmp/opening.rgb" \
    -filter_complex_threads 1 -filter_complex \
    'split[colors][scene];[colors]palettegen=stats_mode=full:reserve_transparent=1[palette];[scene][palette]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle' \
    -loop -1 "$tmp/opening.gif"
ffmpeg -v error -xerror -nostdin -i "$tmp/opening.gif" -f null -
cp "$tmp/opening.gif" "$out"
