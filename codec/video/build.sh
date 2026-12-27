#!/bin/bash
# SPDX-License-Identifier: MIT
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
source "$d/../choice.sh"
mode=${1:-host}
src=$HOME/ctr/codec/ffmpeg-9.1
p=${CARGO_TARGET_DIR:?}/video/$FT_CODECS/$mode
mkdir -p "$p"
cd "$p"
decoders=mpeg4,h263,mpeg1video,mpeg2video,vp8,msmpeg4v3,mjpeg,flv
# Windows; Real; Flash, On2 and Theora; QuickTime, Video for Windows and other old ones; games and consoles
decoders+=,msmpeg4v1,msmpeg4v2,wmv1,wmv2
decoders+=,rv10,rv20,rv30,rv40
decoders+=,vp5,vp6,vp6a,vp6f,theora,vp3
decoders+=,cinepak,indeo2,indeo3,indeo4,indeo5,svq1,svq3,msvideo1,msrle,rpza,smc,qtrle,eightbps,huffyuv,ffvhuff,dvvideo,h261,mjpegb,amv
decoders+=,thp,smacker,bink,roq,idcin,cdxl,flic
[[ $FT_CODECS != all ]] || decoders+=,h264,wmv3,vc1,mobiclip
export TMPDIR=$PWD
ff=(--disable-x86asm)
flags="-O2 -ffunction-sections -fdata-sections -include $d/../quiet.h"
ld=""
prefix=""
case $mode in
 arm)
 prefix=arm-none-eabi-
 flags+=" -fno-strict-aliasing -Wno-error=incompatible-pointer-types -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm"
 ld="$flags -specs=nosys.specs"
 ff=(--enable-cross-compile --target-os=none --arch=arm --cross-prefix=arm-none-eabi- --disable-neon --disable-vfpv3 --disable-armv6t2 --disable-armv8);;
 host) ;;
 asan) flags+=" -O1 -fsanitize=address -fno-omit-frame-pointer"; ld="-fsanitize=address";;
 *) exit 2;;
esac
if [[ ! -e config.h || $(cat ft-decoders 2>/dev/null || true) != "$decoders $flags" ]]; then
 # -O3 unrolls what moves pieces of pictures about until nothing of it stays in the 16 KB a console has for code: more
 # instructions here, but fewer to fetch, and a third of the size (codec/ab.sh)
 "$src/configure" "${ff[@]}" --optflags=-O2 --extra-cflags="$flags" --extra-ldflags="$ld" \
 --disable-everything --disable-autodetect --disable-programs --disable-doc --disable-debug --disable-shared \
 --disable-avdevice --disable-avformat --disable-avfilter --disable-swresample --disable-swscale \
 --disable-network --disable-pthreads --disable-w32threads --disable-os2threads --disable-runtime-cpudetect \
 --enable-decoder=$decoders
 echo "$decoders $flags" >ft-decoders
fi
make -s -j2 libavcodec/libavcodec.a libavutil/libavutil.a
[[ ${2:-} == ff ]] && exit 0
cc=${prefix}gcc
source "$d/small.sh"
$cc $flags -Wall -Wextra -Werror -I. -I"$src" -c "$d/video.c" "$d/plain.c"
# Namespace every defined FFmpeg symbol, including assembly references.
# The audio-only library can then keep its own codec registry.
libs="ft/libavcodec.a ft/libavutil.a"
${prefix}nm -g --defined-only $libs | awk 'NF==3 && $3 !~ /^__/ {print $3, "ftv_"$3}' | sort -u >symbols
echo "create raw.a
addmod video.o
addmod plain.o
addlib ft/libavcodec.a
addlib ft/libavutil.a
save
end" | ${prefix}ar -M
${prefix}objcopy --redefine-syms=symbols raw.a libftvideo.a
rm -f raw.a
if [[ $mode == arm ]]; then
 $cc $flags -Wall -Wextra -Werror -D__3DS__ -I"$DEVKITPRO/libctru/include" -c "$d/mvd.c" "$d/y2r.c"
 # libctru's calls for the chip wait without an end. This copy has one; linked first, it takes the place of the library's.
 patch -s -F0 -o mvdstd.c "${CTR_LIBCTRU:-$HOME/ctr/libctru/libctru}/source/services/mvd.c" "$d/mvdstd.patch"
 $cc $flags -Wall -Wextra -Werror -D__3DS__ -I"$DEVKITPRO/libctru/include" -c mvdstd.c
 ${prefix}ar rcs libftvideo.a mvd.o mvdstd.o y2r.o
 flags+=" -nostartfiles -specs=nosys.specs -Wl,--gc-sections,-e,_start,-Ttext-segment=0x10000"
fi
sed -n '/^enum { CAP/q; /^#ifdef __arm__/,$p' "$d/../test.c" >test_io.h
$cc $flags -I. "$d/test.c" libftvideo.a -lm -o test
[[ $mode != asan ]] || $cc $flags -Wall -Wextra "$d/damage.c" libftvideo.a -lm -o damage
echo "$FT_CODECS" >ft-codecs
${prefix}size test
