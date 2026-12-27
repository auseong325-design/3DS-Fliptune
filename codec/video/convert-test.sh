#!/bin/bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$CARGO_TARGET_DIR/films"
trap 'rm -f old.avi new.mp4 old.fv new.fv' EXIT
for machine in old new; do
 if [[ $machine == old ]]; then
    size=400x240; fps=24; dst=old.avi; args=(-c:v mpeg4 -vtag XVID -q:v 5 -bf 0 -g 24)
 else
    size=854x480; fps=30; dst=new.mp4; args=(-c:v libx264 -profile:v baseline -level 3.1 -refs 1 -crf 21 -preset veryfast -maxrate 3M -bufsize 3M -bf 0 -g 30 -movflags +faststart)
 fi
 ffmpeg -v error -nostdin -y -filter_threads 1 -f lavfi -i "testsrc2=s=$size:r=$fps" -f lavfi -i anullsrc=r=48000:cl=stereo -t 60 -threads 2 -pix_fmt yuv420p "${args[@]}" -c:a libmp3lame -b:a 128k "$dst"
 wc -c "$dst"
 ../debug/examples/packets "$dst" "$machine.fv" | wc -l
 ffprobe -v error -show_entries stream=codec_name,width,height,profile,level,r_frame_rate -of compact "$dst"
done
