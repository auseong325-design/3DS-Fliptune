#!/bin/bash
set -eu
export DEVKITPRO=/opt/devkitpro
export PATH="$DEVKITPRO/devkitARM/bin:$DEVKITPRO/tools/bin:$PATH"
cd "$(dirname "$0")"
export TMPDIR="$HOME/ctr/codec"
lib=$(bash build.sh arm)
arm-none-eabi-gcc -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -O2 \
 -specs=3dsx.specs -I"$lib/include" smoke.c -L"$lib/lib" -L"$DEVKITPRO/libctru/lib" \
 -ldec -lavcodec -lavutil -lopus -lctru -lm -Wl,-Map="$TMPDIR/smoke.map" -o "$TMPDIR/smoke.elf"
arm-none-eabi-size "$TMPDIR/smoke.elf"
3dsxtool "$TMPDIR/smoke.elf" "$TMPDIR/smoke.3dsx"
