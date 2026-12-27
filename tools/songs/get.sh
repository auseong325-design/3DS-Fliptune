#!/bin/bash
# Real files for tools/songs, into ~/ctr/songs: some made here, the others from the test suite of FFmpeg (about 20 MB).
#   bash tools/songs/get.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p ~/ctr/songs && cd ~/ctr/songs
clips=~/ctr/clips
make() { [ -s "$1" ] || ffmpeg -v error -y -i "$clips/s16.wav" -strict -2 -threads 1 "${@:2}" "$1"; }
make tta.tta -c:a tta
make tta24.tta -c:a tta -sample_fmt s32
make wv.wv -c:a wavpack
make wv-mono.wv -c:a wavpack -ac 1
make wma1.wma -c:a wmav1 -b:a 128k
make wma2.wma -c:a wmav2 -b:a 128k
make wma2-22.wma -c:a wmav2 -ar 22050 -ac 1 -b:a 32k
make ac3.ac3 -c:a ac3 -b:a 192k
make ac3-51.ac3 -c:a ac3 -af "pan=5.1(side)|FL=FL|FR=FR|FC=0.4*FL|LFE=0.2*FR|SL=0.5*FR|SR=0.5*FL" -b:a 448k
make eac3.eac3 -c:a eac3 -b:a 192k
for r in 8000 16000 32000; do make speex-$r.spx -c:a libspeex -ar $r -ac 1; done
make speex-two.spx -c:a libspeex -ar 32000 -ac 2 -frames_per_packet 4
while read -r sum path; do
  f=$(basename "$path")
  [ -s "$f" ] || curl -sSf -m 120 -o "$f" "https://fate-suite.ffmpeg.org/$path"
  echo "$sum  $f"
done < "$here/songs.txt" | sha256sum --quiet -c
# These come as MP4.
for f in seed-6k60 seed-23k85 deus-23k85; do [ -s $f.raw.awb ] || ffmpeg -v error -i $f.awb -c copy -f amr $f.raw.awb; done
