#!/bin/bash
# The library of computed music, and its test program:   bash build.sh host|asan|arm [target of make]
#   bash build.sh share       makes it for all copies of the project on this PC (codec/rs/build.rs finds it there)
#   FLAGS                     more for the compiler
set -euo pipefail
cd "$(dirname "$0")"
mode=${1:?host, asan, arm or share}
if [ "$mode" = share ]; then
    # The callback layout changed. Leave older workspaces' host library in place.
    export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/ctr/build/t/render}
    bash build.sh host lib
    to=$HOME/ctr/codec/host/render-127-v2; mkdir -p "$to"
    cp "${CARGO_TARGET_DIR:?}/render/host/librender.a" "$to/new.a" && mv "$to/new.a" "$to/librender.a"
    exit
fi
export OUT="${OUT:-${CARGO_TARGET_DIR:-$HOME/ctr/build/t/render}/render/$mode}"
mkdir -p "$OUT"
exec make -s -j2 MODE="$mode" "${@:2}"
