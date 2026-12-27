#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
root="${CARGO_TARGET_DIR:-$HOME/ctr/build/t/render}/render"
export FORMAT_WORK="$root/fixtures" PYTHONDONTWRITEBYTECODE=1
for mode in host arm asan; do bash build.sh "$mode"; done
python3 fixtures.py
for f in "$FORMAT_WORK"/*; do
    [[ -f $f ]] || continue
    echo "${f##*/}"
    "$root/host/test" <"$f" >"$root/sample"
    qemu-arm -cpu arm11mpcore "$root/arm/test" <"$f" | cmp "$root/sample" -
    "$root/asan/test" <"$f" | cmp "$root/sample" -
done
# The same sequence with its instruments beside it and out of an archive
"$root/host/test" <"$FORMAT_WORK/sseq" >"$root/sample"
"$root/host/test" <"$FORMAT_WORK/sseqloose" | cmp "$root/sample" -
