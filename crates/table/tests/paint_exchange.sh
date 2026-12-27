#!/bin/bash
# The drawings of the DSi edition look the same here. From the project root:
#   bash crates/table/tests/paint_exchange.sh
set -euo pipefail
s=$(realpath ../../../release-054/src/player/studio.twl)
b="$CARGO_TARGET_DIR/paint"
mkdir -p "$b"
gcc -O2 -I"$s" crates/table/tests/paint_exchange.c "$s"/{canvas,trail}.c -o "$b/draw"
(cd "$b" && ./draw)
FT_PAINT="$b" cargo test -q -p ft-table --lib the_drawings_of_the_other_edition 2>&1 | grep 'result\|panicked\|differ'
