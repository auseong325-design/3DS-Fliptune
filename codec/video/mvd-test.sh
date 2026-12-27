#!/bin/bash
# SPDX-License-Identifier: MIT
# mvd.c with a stand-in for the chip, and real films: with and without pictures that are kept back, several slices, sizes with a border,
# colours that the film names.
#     bash codec/video/mvd-test.sh
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
ctru=${CTR_LIBCTRU:-$HOME/ctr/libctru/libctru}
p=${CARGO_TARGET_DIR:?}/mvd-test
mkdir -p "$p/3ds/allocator" "$p/3ds/services"
cd "$p"
for h in svc srv os synchronization allocator/linear services/gspgpu; do echo '#include <3ds.h>' > "3ds/$h.h"; done
patch -s -F0 -o mvdstd.c "$ctru/source/services/mvd.c" "$d/mvdstd.patch"
flags="-std=gnu11 -O1 -g -no-pie -fno-pie -Wall -Wextra -Werror -Wno-pointer-to-int-cast -fsanitize=undefined -fno-sanitize-recover -I. -I$d/stand -I$d -isystem $ctru/include"
gcc $flags -o test "$d/mvd-test.c" "$d/mvd.c" mvdstd.c
(cd "$d/../.." && cargo build -q -p ft-video --example packets)
film() {        # name, size, `pictures that are kept back, 709, full`, x264
 [[ -f $1.fv ]] || {
  ffmpeg -v error -nostdin -y -f lavfi -i "testsrc2=s=$2:r=24" -t 8 -threads 2 -pix_fmt yuv420p -c:v libx264 "${@:4}" "$1.mp4"
  "$CARGO_TARGET_DIR/debug/examples/packets" "$1.mp4" "$1.fv" >/dev/null
 }
 ./test "$1.fv" $3
}
film plain 400x240 0 -profile:v baseline -level 3.1 -refs 1 -bf 0 -g 30
film later 854x480 2 -profile:v high -bf 3 -refs 4 -g 48
film slices 720x480 1 -profile:v main -bf 1 -slices 4 -g 24
film many 400x240 1 -profile:v main -bf 1 -slices 15 -g 24
film wide 640x480 "3 709 full" -profile:v high -bf 3 -refs 3 -g 48 -colorspace bt709 -color_range pc -vf scale=out_range=pc
film deep 640x360 4 -profile:v high -bf 8 -b_strategy 0 -refs 8 -g 96 -x264-params b-pyramid=normal
