#!/bin/bash
# SPDX-License-Identifier: MIT
set -euo pipefail
source "$(dirname "$0")/../choice.sh"
p="$CARGO_TARGET_DIR/video/$FT_CODECS/arm"
cd "$p"
echo 'int main(void){return 0;}' >smoke.c
arm-none-eabi-gcc -specs=3dsx.specs -march=armv6k -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm \
 -Wl,--gc-sections,-u,ftv_mvd_open,-u,ftv_mvd_next,-u,ftv_mvd_close,-u,ftv_mvd_send,-u,ftv_y2r_open,-u,ftv_y2r_send,-u,ftv_y2r_poll,-u,ftv_y2r_close,-u,ftv_open,-u,ftv_send,-u,ftv_receive,-u,ftv_flush,-u,ftv_skip,-u,ftv_close \
 smoke.c libftvideo.a -L"$DEVKITPRO/portlibs/3ds/lib" -lz -L"$DEVKITPRO/libctru/lib" -lctru -lm -o smoke.elf
arm-none-eabi-size smoke.elf
arm-none-eabi-size video.o y2r.o mvd.o mvdstd.o
grep -E '^#define (CONFIG_GPL|FFMPEG_LICENSE|HAVE_ARMV6 |HAVE_NEON )' config.h
arm-none-eabi-ar t libavcodec/libavcodec.a | grep armv6
