#!/bin/bash
# The whole player, and every list it draws read word by word as the picture chip of a console gets it (src/list.rs).
#   bash tools/chip/tour.sh
# Every page in every theme on both consoles, every toy, two owners in a hurry; each page for one eye and for two.
set -uo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
OUT=$CARGO_TARGET_DIR/chip-tour; mkdir -p "$OUT"
cargo test -q -p ft-chip && cargo build -q --profile desk -p ft-desk --features chip || exit 1
bad=0
go() { "$CARGO_TARGET_DIR/desk/ft-desk" "$@" --out "$OUT" > "$OUT/said.txt" 2>&1 || { bad=1; echo "== $*"; grep -a -A6 "^[A-Z][A-Za-z]*: [0-9]* times\|panicked" "$OUT/said.txt" | head -40; }; }
go pictures --old; go pictures --new; go play tools/desk/scripts/drawer.txt
go monkey --storm --old --hours 0.2 --seed 11; go monkey --storm --new --hours 0.2 --seed 12
rm -rf "$OUT"
[ $bad = 0 ] && echo "the picture chip: nothing that a console would not take"
exit $bad
