#!/bin/bash
# The DSi edition reads the lyrics that were timed here, and the other way round. From the project root:
#   bash crates/table/tests/words_exchange.sh
set -euo pipefail
s=$(realpath ../../../release-054/src/player/arm9/source/studio)
b="$CARGO_TARGET_DIR/words"
rm -rf "$b"; mkdir -p "$b"
export FT_WORDS="$b"
run() { cargo test -q -p ft-table --lib the_other_edition_reads_the_times 2>&1 | grep 'result\|panicked\|left\|right'; }
run
gcc -O2 -I"$s" crates/table/tests/words_exchange.c "$s/sync_list.twl.c" -o "$b/read"
(cd "$b" && ./read)
run
