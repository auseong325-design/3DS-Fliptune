#!/bin/bash
# art, layout of the code, build, pictures: bash art/savers/go.sh [saver]
cd "$(dirname "$0")/../.." || exit 1; name=$(basename "$PWD")
export PYTHONIOENCODING=utf-8
"${FT_PYTHON:-$(bash tools/art-python.sh)}" art/savers/make.py | tail -1 || exit 1
# Format only the screen saver sources.
bash tools/w.sh "$name" bash -c 'rustfmt --edition 2021 crates/view/src/scene/saver.rs crates/view/src/scene/saver/*.rs crates/view/examples/savers.rs' 2>&1 | grep -i error
bash tools/w.sh "$name" cargo run -q -p ft-view --example savers "$@" 2>&1 | grep -v "unused_workspace\|ft-codec\|^ *|$\|^ *=\|^help\|Cargo.toml:24"
