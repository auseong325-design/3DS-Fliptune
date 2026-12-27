#!/bin/bash
# Run at the project root with CARGO_TARGET_DIR set.
set -eu
src=${1:-../../../release-054/src/player/toys.twl}
b=${CARGO_TARGET_DIR:?}
gcc -std=c11 -fwrapv -ffp-contract=off -O2 -shared -fPIC "$src"/phys*.c -lm -o "$b/libtoys.so"
gcc -std=c11 -O2 -ffp-contract=off -I"$src" tools/toys/trace.c -L"$b" -ltoys -Wl,-rpath,"$b" -o "$b/trace"
"$b/trace" > "$b/phys.bin"
if [ "${2:-}" = record ]; then cp "$b/phys.bin" crates/toys/tests/phys.bin; fi
cmp "$b/phys.bin" crates/toys/tests/phys.bin
cargo test -q -p ft-toys --test diff
