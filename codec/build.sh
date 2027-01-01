#!/bin/bash
# Builds the decoders for sound and prints the folder they are in, with lib/ and include/:   bash build.sh [arm|host|asan]
# Each state of the sources (FFmpeg and Opus as fetch.sh leaves them, the changes of this folder) has a folder of its own under
# ~/ctr/codec/lib. What is there is only named, so everybody who links asks here and never gets decoders older than their sources.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
source "$d/choice.sh"
mode=${1:-arm}
case $mode in arm|host|asan) ;; *) echo "build.sh: arm, host or asan" >&2; exit 2;; esac
root=${FT_CODEC_ROOT:-$HOME/ctr/codec}
decoders=mp3,aac,flac,vorbis,alac,wavpack,ape,tta,wmav1,wmav2,ac3,adpcm_ima_wav,adpcm_ms,mpc7,mpc8,atrac3,wmavoice,tak,amrnb,amrwb,speex
# Files of other times and places. codec/README.md says what each of them takes.
decoders+=,dca,truehd,mlp,atrac1,atrac3p,hca,shorten,ra_144,ra_288,cook,sipr,ralf,qdm2,qdmc,mace3,mace6,qcelp,twinvq,gsm,gsm_ms
decoders+=,g723_1,g728,g729,ilbc,evrc,truespeech,dss_sp,nellymoser,sbc,aptx,aptx_hd,qoa,osq,rka,wavarc,bonk,dfpwm,siren,msnsiren,interplay_acm,imc,iac
decoders+=,$(printf 'adpcm_%s,' ima_qt g722 g726 g726le yamaha ct swf ima_dk3 ima_dk4 ima_xbox ima_oki sanyo rhetorex ima_citrix sbpro_2 sbpro_3 sbpro_4 \
 ima_ws xa aica ima_rad psx thp thp_le afc dtk ea ea_r1 ea_r2 ea_r3 ea_xas ea_maxis_xa ima_ea_eacs ima_ea_sead ima_iss ima_apc ima_moflex mtaf vima adx)
# The sound of films from phones, consoles and games
decoders+=adpcm_ima_amv,binkaudio_dct,binkaudio_rdft,smackaud,roq_dpcm,interplay_dpcm,xan_dpcm,adpcm_4xm,vmdaudio,dsicinaudio,
decoders=${decoders%,}
[[ $FT_CODECS == free ]] || decoders+=,wmapro,wmalossless
[[ $FT_CODECS != all ]] || decoders+=,eac3,atrac9,xma1,xma2,als,fastaudio
parts=(build.sh choice.sh free.py fetch.sh opus-exact.sed quiet.h small.sh small.c more.sh room.h sound_room.h rare.h rare.S rare.patch wma.sh wma.patch arm.sh qmf.S taps.S dec.c dec.h)
if [[ $FT_CODECS == all ]]; then
  while IFS= read -r name; do parts+=("$name"); done < <(cd "$d" && find extras -type f | LC_ALL=C sort)
fi
sum() { sha256sum | cut -c1-12; }
to=$root/lib/$mode-$FT_CODECS-$(cd "$d" && cat "${parts[@]}" | sum)
if [[ -f $to/done ]]; then touch "$to"; echo "$to"; exit; fi

export DEVKITPRO=${DEVKITPRO:-/opt/devkitpro}
export PATH=$DEVKITPRO/devkitARM/bin:$DEVKITPRO/tools/bin:$PATH
# in a place that is the same for all copies of this project: the base below belongs to all of them
quiet=$root/lib/quiet-$(sum <"$d/quiet.h").h
flags="-O2 -ffunction-sections -fdata-sections -include $quiet"
cc=gcc ar=ar ld=""
ff=(--disable-x86asm)
op=(--disable-asm --disable-intrinsics)
case $mode in
arm)
  cc=arm-none-eabi-gcc
  ar=arm-none-eabi-ar
  flags+=" -ffile-prefix-map=$root=codec -ffile-prefix-map=$d=codec"
  flags+=" -fno-strict-aliasing -Wno-error=incompatible-pointer-types -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm"
  ld="$flags -specs=nosys.specs"
  ff=(--enable-cross-compile --target-os=none --arch=arm --cross-prefix=arm-none-eabi- --disable-neon --disable-vfpv3 --disable-armv6t2 --disable-armv8)
  # Keep the 16 KiB instruction cache for active loops. arm.sh overrides the critical kernels.
  if [[ $FT_CODECS == all ]]; then ff+=(--optflags=-Os); fi
  op=(--host=arm-none-eabi)
  ;;
asan) flags+=" -g -fsanitize=address -fno-omit-frame-pointer"; ld="-fsanitize=address";;
esac

# FFmpeg and Opus themselves, once for every choice of decoders and flags. compare.sh wants them as they are.
base() {
  mkdir -p "$base"/{ff,op}
  cd "$base/ff"
  local source=$root/ffmpeg-9.1
  if [[ $FT_CODECS != all ]]; then
    python3 "$d/free.py" "$source" "$base/core" "$FT_CODECS"
    source=$base/core
  fi
  "$source/configure" --prefix="$base" "${ff[@]}" --extra-cflags="$flags" --extra-ldflags="$ld" \
   --disable-everything --disable-autodetect --disable-programs --disable-doc --disable-debug --disable-shared \
   --disable-avdevice --disable-avformat --disable-avfilter --disable-swresample --disable-swscale \
   --disable-network --disable-pthreads --disable-w32threads --disable-os2threads --disable-runtime-cpudetect \
   --enable-decoder="$decoders"
  make -j2 install
  cd "$base/op"
  CC=$cc CFLAGS="${flags/ -include $quiet}" LDFLAGS="$ld" "$root/opus-1.6.1/configure" --prefix="$base" "${op[@]}" \
   --disable-shared --enable-static --enable-fixed-point --disable-float-api --disable-rtcd --disable-extra-programs --disable-doc
  make -j2 install
  touch "$base/done"
}

# ... and with our changes.
finish() {
  rm -rf "$to"; mkdir -p "$to"/{ft,lib,licenses}
  cp "$base"/lib/lib{avcodec,avutil,opus}.a "$to/lib/"
  cp -R "$base/include" "$to/"
  ln -s "$base/ff" "$to/ff"
  cd "$to"
  source "$d/small.sh"
  source "$d/wma.sh"
  source "$d/more.sh"
  $cc $flags -Wall -Wextra -Wcast-align=strict -Werror -Iinclude -c "$d/dec.c" -o ft/dec.o
  $ar rcs lib/libdec.a ft/dec.o
  cp "$d/dec.h" include/
  if [[ $FT_CODECS == all ]]; then source "$d/extras/build.sh"; fi
  if [[ $mode == arm ]]; then source "$d/arm.sh"; fi
  cp "$root/ffmpeg-9.1/"COPYING.{LGPLv2.1,GPLv3} licenses/
  cp "$root/ffmpeg-9.1/LICENSE.md" licenses/FFmpeg.md
  cp "$root/opus-1.6.1/COPYING" licenses/Opus.txt
  echo "$FT_CODECS" >lib/ft-codecs
  touch done
}

mkdir -p "$root/lib"
if [[ ! -s $quiet ]]; then
  cp "$d/quiet.h" "$quiet.$$"
  mv -f "$quiet.$$" "$quiet"
fi
log=$root/lib/$mode.log
exec 8>"$root/lib/$mode.lock"; flock 8
if [[ ! -f $to/done ]]; then
  [[ -d $root/ffmpeg-9.1 && -d $root/opus-1.6.1 ]] || { echo "first: codec/fetch.sh" >&2; exit 1; }
  export TMPDIR=$root
  base=$root/lib/base-$mode-$FT_CODECS-$(echo "$decoders $flags $ld ${ff[*]} ${op[*]} $($cc -dumpfullversion)" | cat - "$d/fetch.sh" "$d/free.py" "$d/opus-exact.sed" | sum)
  echo "decoders ($mode) for new sources, half a minute, or some minutes the first time" >&2
  # not as a condition: that would switch off -e inside
  set +e; ( set -e; [[ -f $base/done ]] || base; finish ) >"$log" 2>&1 </dev/null; rc=$?; set -e
  [[ $rc == 0 ]] || { tail -20 "$log" >&2; echo "the whole of it: $log" >&2; exit 1; }
  # states that nobody has asked for in four days
  find "$root/lib" -maxdepth 1 -type d -name "$mode-*" -mtime +4 -exec rm -rf {} +
fi
echo "$to"
