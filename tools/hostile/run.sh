#!/bin/bash
# Builds the tool with the checks of Rust on, and with the decoders of `codec/build.sh asan` if asked for, and runs it:
#   bash tools/hostile/run.sh host|asan songs ~/ctr/clips ~/ctr/clips/mka --count 5000
set -euo pipefail
kind=${1:?host or asan}; shift
export CARGO_PROFILE_DESK_OVERFLOW_CHECKS=true CARGO_PROFILE_DESK_DEBUG_ASSERTIONS=true FT_CODEC_LIB
FT_CODEC_LIB=$(bash codec/build.sh "$kind")/lib
dir=${CARGO_TARGET_DIR:?see tools/in.sh}/hostile-$kind
# the checker has to stand before all other libraries, which is where rustc does not put it
[ "$kind" = asan ] && export RUSTFLAGS="-C link-arg=-fsanitize=address -C link-arg=-lasan"
CARGO_TARGET_DIR=$dir cargo build -q -p ft-hostile --profile desk --target x86_64-unknown-linux-gnu
export ASAN_OPTIONS=${ASAN_OPTIONS:-detect_leaks=0:quarantine_size_mb=16:allocator_may_return_null=1}
[ "$kind" = asan ] && export LD_PRELOAD=$(gcc -print-file-name=libasan.so)
[ $# = 0 ] || exec "$dir/x86_64-unknown-linux-gnu/desk/ft-hostile" "$@" --out "$dir/out"
