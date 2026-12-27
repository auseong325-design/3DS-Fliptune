#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
d=${CARGO_TARGET_DIR:?}/trial
mkdir -p "$d"
gcc -O2 tools/count/count.c -o "$d/count"
arm=(-O2 -fno-strict-aliasing -fwrapv -ffunction-sections -fdata-sections
     -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm)
link=(-nostartfiles -specs=nosys.specs -Wl,-e,_start,-Ttext-segment=0x10000,--gc-sections)
case $1 in
sega)
    src=$(realpath "${2:?Highly Theoretical Core directory}")
    # C68K uses integer fetch addresses. Omit x86 calling conventions on ARM.
    sed '/C68k_Set_Fetch/s/, RAMBYTEPTR);/, (pointer)RAMBYTEPTR);/' "$src/satsound.c" > "$d/satsound.c"
    sed 's/^#define __fastcall .*/#undef __fastcall\n#define __fastcall/' "$src/yam.c" > "$d/yam.c"
    arm-none-eabi-gcc "${arm[@]}" "${link[@]}" -DEMU_COMPILE -DEMU_LITTLE_ENDIAN \
        -DC68K_NO_JUMP_TABLE -fmax-errors=3 -I"$src" "$d"/{satsound,yam}.c \
        "$src"/{sega,dcsound,arm,c68k/c68k,c68k/c68kexec}.c \
        tools/new-only/sega.c -lm -o "$d/sega"
    ;;
usf)
    src=$(realpath "${2:?fresh lazyusf2 directory}")
    ports=$DEVKITPRO/portlibs/3ds
    # The cached interpreter includes this POSIX header but never calls mmap.
    mkdir -p "$d/sys"
    : > "$d/sys/mman.h"
    # Upstream passes 32-bit long pointers as int pointers and returns 0 in a void function.
    arm+=(-I"$ports/include" -std=gnu11 -Wno-error=return-mismatch -Wno-error=incompatible-pointer-types)
    make -s -C "$src" liblazyusf.a CPU=arm ARCH=arm CC=arm-none-eabi-gcc AR=arm-none-eabi-ar \
        CFLAGS="-c -I. -I$d ${arm[*]}" OBJS_RECOMPILER_arm=r4300/empty_dynarec.o
    arm-none-eabi-gcc "${arm[@]}" "${link[@]}" -I"$src" tools/new-only/usf.c \
        "$src/liblazyusf.a" -L"$ports/lib" -lz -lm -o "$d/usf"
    ;;
vp9)
    src=$(realpath "${2:?libvpx 1.15.2 source directory}")
    mkdir -p "$d/vpx"
    (
        cd "$d/vpx"
        LDFLAGS="-specs=nosys.specs ${arm[*]}" CC=arm-none-eabi-gcc AR=arm-none-eabi-ar \
            LD=arm-none-eabi-gcc NM=arm-none-eabi-nm "$src/configure" --target=generic-gnu \
            --disable-vp8 --disable-vp9-encoder --disable-vp9-highbitdepth \
            --disable-runtime-cpu-detect --disable-multithread --disable-examples \
            --disable-tools --disable-docs --disable-unit-tests --disable-webm-io \
            --disable-libyuv --disable-postproc --disable-vp9-postproc \
            --extra-cflags="${arm[*]}" > configure.log
        make -s -j2 libvpx.a > make.log
    )
    arm+=(-I"$src" -I"$d/vpx")
    arm-none-eabi-gcc "${arm[@]}" "${link[@]}" tools/new-only/vp9.c "$d/vpx/libvpx.a" -lm -o "$d/vp9"
    # Specialize the unscaled horizontal filter only. Build from a temporary copy.
    sed '/^static void convolve_horiz(/,/^}/ {
        /src -= SUBPEL_TAPS/a\
  if (x_step_q4 == 16) {\
    horizontal8(src + (x0_q4 >> 4), src_stride, dst, dst_stride, x_filters[x0_q4 \& 15], w, h);\
    return;\
  }
    }' "$src/vpx_dsp/vpx_convolve.c" > "$d/convolve.c"
    arm-none-eabi-gcc "${arm[@]}" -fPIC -DNDEBUG -include tools/new-only/filter.h -c "$d/convolve.c" -o "$d/filter.o"
    arm-none-eabi-gcc "${arm[@]}" "${link[@]}" tools/new-only/vp9.c "$d/filter.o" \
        "$d/vpx/libvpx.a" -lm -o "$d/vp9-arm"
    arm-none-eabi-nm -n --defined-only "$d/vp9-arm" > "$d/vp9-arm.sym"
    ;;
*) exit 2 ;;
esac
arm-none-eabi-nm -n --defined-only "$d/$1" > "$d/$1.sym"
