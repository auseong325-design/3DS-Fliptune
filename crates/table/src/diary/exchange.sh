#!/bin/bash
# bash crates/table/src/diary/exchange.sh
set -eu
d=$(realpath ../../../release-054/src/player)
b="$CARGO_TARGET_DIR/diary"
mkdir -p "$b"
cargo build -q --manifest-path "$d/rust/queue/Cargo.toml" --locked --release
gcc -O2 -I"$d/studio.twl" crates/table/src/diary/exchange.c "$d/studio.twl/pack.c" \
    "$CARGO_TARGET_DIR/release/libmusic_queue.a" -lm -ldl -lpthread -o "$b/exchange"
(cd "$b" && ./exchange)
FT_DIARY="$b" cargo test -q -p ft-table --lib diary::tests
(cd "$b" && ./exchange read)
