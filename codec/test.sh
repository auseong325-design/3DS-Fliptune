#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
source choice.sh
export PATH=/opt/devkitpro/devkitARM/bin:$PATH
export TMPDIR="$HOME/ctr/codec"
host=$(bash build.sh host); asan=$(bash build.sh asan); arm=$(bash build.sh arm)
libs=(-ldec -lavcodec -lavutil -lopus -lm)
mkdir -p "$TMPDIR"/{host,asan,arm}
gcc -O2 test.c -L"$host/lib" "${libs[@]}" -o "$TMPDIR/host/test"
gcc -O1 -g -DMUTATE -fsanitize=address test.c -L"$asan/lib" "${libs[@]}" -o "$TMPDIR/asan/test"
gcc -O1 -g -fsanitize=address -I"$asan/include" unit.c -L"$asan/lib" "${libs[@]}" -o "$TMPDIR/asan/unit"
"$TMPDIR/asan/unit"
arm-none-eabi-gcc -O2 -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm \
 -nostartfiles -specs=nosys.specs -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000 \
 test.c -L"$arm/lib" "${libs[@]}" -o "$TMPDIR/arm/test"
if [[ ${1:-} == --verify ]]; then python3 verify.py; else python3 clips/make.py "$@"; fi
