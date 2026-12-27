#!/bin/bash
# Run on Linux. SAN=1 adds address and undefined behaviour checks.
set -euo pipefail
cd "$(dirname "$0")/../../crates/toys"
bin=${CARGO_TARGET_DIR:?}
flags=(-O2 -std=c11 -fwrapv -Wall -Wextra)
if [ "${SAN:-0}" = 1 ]; then flags+=(-g -fsanitize=address,undefined -fno-sanitize-recover=all -no-pie); fi
core=(c/pocket/core/pocket.c c/pocket/games/plane.c)
cc "${flags[@]}" c/tests/test_pocket.c "${core[@]}" c/pocket/skin/small.c -o "$bin/test-pocket"
"$bin/test-pocket"
cc "${flags[@]}" c/tests/handsets.c "${core[@]}" c/{bridge,fold,typing,phone_text,lcd}.c c/pocket/skin/small.c -o "$bin/test-handsets"
"$bin/test-handsets"
