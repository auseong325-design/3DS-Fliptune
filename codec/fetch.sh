#!/bin/bash
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$HOME/ctr/codec"
cd "$HOME/ctr/codec"
fetch() {
 local file=${1##*/}
 if [[ ! -f $file ]]; then
   curl --retry 3 -fLsS "$1" -o "$file.part"
   mv "$file.part" "$file"
 fi
 echo "$2  $file" | sha256sum -c -
 case $file in
   *.deb) dpkg-deb -x "$file" tools ;;
   *) tar xf "$file" ;;
 esac
}
fetch https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz 1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
# Silence the private FFmpeg build without calling a global setter in dec_open.
sed -i 's/) = av_log_default_callback;/) = NULL;/' ffmpeg-9.1/libavutil/log.c
grep -q 'av_log_callback).* = NULL;' ffmpeg-9.1/libavutil/log.c
# Newlib ARM EABI uses short enums. AV_TX_NB is outside the accepted input range.
sed -i 's/^#define TX_TYPE_ANY INT32_MAX/#define TX_TYPE_ANY AV_TX_NB/' ffmpeg-9.1/libavutil/tx_priv.h
sed -i '1i /* Modified by Fliptune, 2026-12-24. See codec/SOURCES.md. */' ffmpeg-9.1/libavutil/{log.c,tx_priv.h}
fetch https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz 6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1
sed -i -f "$d/opus-exact.sed" opus-1.6.1/celt/arm/fixed_armv5e.h
sed -i '/kiss_fft_armv[45]/d' opus-1.6.1/celt/_kiss_fft_guts.h
if [[ ${1:-} == --clips ]]; then
 fetch https://archive.ubuntu.com/ubuntu/pool/multiverse/f/fdkaac/fdkaac_1.0.0-1build1_amd64.deb d286ed21e510c3af09f1e895fc80368474748ae866e17064b1d56c91d73a5868
 fetch https://deb.debian.org/debian/pool/non-free/f/fdk-aac/libfdk-aac2_2.0.2-1_amd64.deb 65312f10cc6cb28bb1a2ee02153181500769b5ceef54f1fe74390bc47cabd297
fi
