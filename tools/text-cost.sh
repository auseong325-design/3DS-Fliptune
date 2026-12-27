#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# How many ARM instructions searching and sorting take for a name.   bash tools/text-cost.sh
# At 2.5 cycles for an instruction an old 3DS does 107 of them in a microsecond (estimated).
set -euo pipefail
t=${CARGO_TARGET_DIR:?see tools/in.sh}; a=arm-unknown-linux-musleabihf
gcc -O2 -o "$t/count" tools/ears/cost.c
RUSTFLAGS="-C target-cpu=mpcore -C linker=rust-lld" cargo build -q --release --target $a -p ft-text --example cost
run() { { qemu-arm -cpu arm11mpcore -d in_asm,exec,nochain "$t/$a/release/examples/cost" "$@" 2>&1 >/dev/null || true; } | "$t/count"; }
one() {
    local none no all; none=$(run "${1%-*}-none"); no=$(run "$@" no); all=$(run "$@")
    echo "$1 $2: $(((no - none) / 1000)) thousand for the question and its tables, $(((all - no) / 2000)) for a name"
}
work=${1:-all}
if [ "$work" != sort ]; then
    for q in zhoujielun z; do one zh-find $q; done
    one ja-find なつ; one ja-find natsu; one en-find love; one en-find natsu; one en-find にじ; one en-find 봄
fi
if [ "$work" != find ]; then
    one en-sort en; one en-sort cs; one zh-sort zh-Hans; one ja-sort ja
fi
