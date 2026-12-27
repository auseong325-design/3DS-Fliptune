#!/bin/bash
# The divider and the filters of rare.h and rare.S, on this processor and on an ARM11 (QEMU)
set -eu
cd "$(dirname "$0")"
export PATH=/opt/devkitpro/devkitARM/bin:$PATH
out=$(mktemp -d); trap 'rm -r "$out"' EXIT
gcc -O2 -Wall -Wextra -fsanitize=undefined -fno-sanitize-recover -fno-sanitize=signed-integer-overflow rare_test.c -o "$out/host"
"$out/host"
arm-none-eabi-gcc -O2 -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -marm -w \
    -nostartfiles -specs=nosys.specs -Wl,-e,_start,-Ttext-segment=0x10000 rare_test.c rare.S -o "$out/arm"
qemu-arm -cpu arm11mpcore "$out/arm"
echo "divider and filters are right"
