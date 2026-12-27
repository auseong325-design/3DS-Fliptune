#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# bash tools/count/openings.sh shots/open
set -euo pipefail
out=${1:-shots/open}
mkdir -p "$CARGO_TARGET_DIR/open/Books"
cp tools/desk/books/ko/text.txt "$CARGO_TARGET_DIR/open/Books/story.txt"
bash tools/count/run.sh "$out" play tools/count/openings.txt --empty-drawer --songs 24 --least 120 \
    --over "$CARGO_TARGET_DIR/open" --out "$out.desk"
python3 tools/count/peaks.py "$out"
