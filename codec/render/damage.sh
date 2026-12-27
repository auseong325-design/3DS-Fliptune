#!/bin/bash
# Damaged files, too little memory and programs that try to break out, with the sanitizers.
#   damage.sh sid sdat hostile       names of tests of fixtures.py, or all programs of game consoles that mean harm
set -euo pipefail
cd "$(dirname "$0")"
root="${CARGO_TARGET_DIR:-$HOME/ctr/build/t/render}/render"
export FORMAT_WORK="$root/fixtures" PYTHONDONTWRITEBYTECODE=1
bash build.sh asan
[[ " $* " != *" hostile "* ]] || { export HOSTILE="$root/hostile"; rm -rf "$HOSTILE"; }
python3 fixtures.py
export ASAN_OPTIONS=quarantine_size_mb=16:allocator_may_return_null=1
for name in "$@"; do
    if [[ $name == hostile ]]; then
        for file in "$HOSTILE"/*; do
            echo "${file##*/}"
            timeout 120 "$root/asan/test" < "$file" > /dev/null
        done
    else
        echo "$name"
        DAMAGE=${DAMAGE:-100000} timeout 600 "$root/asan/test" < "$FORMAT_WORK/$name"
    fi
done
