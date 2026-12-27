#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=$HOME/ctr/codec
gcc -O1 -g -fsanitize=address -Wall -Wextra damage.c -L"$(bash build.sh asan)/lib" -ldec -lavcodec -lavutil -lopus -lm -o "$root/asan/damage"
export ASAN_OPTIONS=quarantine_size_mb=16:detect_leaks=1
# N in front of the files: so many changes for each instead of 100000
trials=100000
if [[ ${1:-} =~ ^[0-9]+$ ]]; then trials=$1; shift; fi
for file in "$@"; do
    "$root/asan/damage" "$trials" < "$file"
done
