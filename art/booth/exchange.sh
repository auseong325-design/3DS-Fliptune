#!/bin/bash
# Host only. Run from the project root on Linux. Neither edition writes to the other's tree.
set -euo pipefail
d=$(realpath ../../../release-054/src/player)
b="$CARGO_TARGET_DIR/booth"
mkdir -p "$b"
cargo build -q --manifest-path "$d/rust/queue/Cargo.toml" --locked --release
gcc -O2 -ffunction-sections -Wl,--gc-sections -I"$d/studio.twl" -I"$d/arm9/source" -I"$d/tests/nds_mock" \
  art/booth/exchange.c "$d/studio.twl/pack.c" "$CARGO_TARGET_DIR/release/libmusic_queue.a" -lm -ldl -lpthread -o "$b/read"
(cd "$b" && ./read make)
FT_BOOTH="$b" cargo test -q -p ft-table --lib booth::tests::exchange
(cd "$b" && ./read)
