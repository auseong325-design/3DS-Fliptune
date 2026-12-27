#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The decoders of the console build under QEMU, which stops at a wrong alignment as ARM11 does (see decoders.c). Each file twice, with
# fresh memory that is empty and that is not: the sound must be the same.
#   bash tools/align/decoders.sh [rounds] [file.fpk ...]
set -euo pipefail
rounds=${1:-3000}; shift || true
[ $# -gt 0 ] || set -- codec/clips/*.fpk
lib=${FT_CODEC_LIB:-$(bash codec/build.sh arm)/lib}; to=$CARGO_TARGET_DIR/decoders
for fresh in 0 0x7F; do arm-none-eabi-gcc -O2 -Wall -Wextra -DROUNDS="$rounds" -DFRESH=$fresh -Icodec -march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft -marm \
  -nostartfiles -specs=nosys.specs -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000,--no-warnings \
  tools/align/decoders.c -L"$lib" -ldec -lavcodec -lavutil -lopus -lm -o "$to.$fresh"; done
bad=0
for f in "$@"; do
  for fresh in 0 0x7F; do rc=0; qemu-arm -cpu arm11mpcore "$to.$fresh" < "$f" > "$to.sum.$fresh" 2> "$to.err" || rc=$?; [ $rc = 0 ] || break; done
  if [ $rc = 0 ] && ! cmp -s "$to.sum.0" "$to.sum.0x7F"; then rc=256; fi
  case $rc in 0) say=good;; 256) say="SOUND DEPENDS ON WHAT LAY IN FRESH MEMORY"; bad=1;; 135) say="WRONG ALIGNMENT"; bad=1;; *) say="ended with $rc $(head -c 200 "$to.err")"; bad=1;; esac
  echo "$(basename "$f"): $say"
done
exit $bad
