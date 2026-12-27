#!/bin/bash
# SPDX-License-Identifier: MIT
# Test films in the kinds of old, 80 MB, into ~/ctr/codec/samples/film: from the test suite of FFmpeg and the collection beside it.
# They are for tests only and never go into the repository or the app.
set -euo pipefail
mkdir -p ~/ctr/codec/samples/film
cd ~/ctr/codec/samples/film
get() {
 local from=$1 cut=$2 p f; shift 2
 for p in "$@"; do f=${p//\//_}; [[ -s $f ]] || echo "$from/$p $f $cut"; done |
  xargs -r -P 6 -L 1 bash -c 'curl -sSf -m 150 -r "0-$2" -o "$1" "$0" || { rm -f "$1"; echo "no $0" >&2; }'
}
get https://fate-suite.ffmpeg.org 20000000 8bps/full9iron-partial.mov bink/{RISE.BIK,RazOnBull.bik,hol2br.bik} \
 cdxl/{cat,fruit,maku,mirage,bitline}.cdxl cram/{clock-cram16,skating}.avi \
 cvid/{catfight-cvid-pal8-partial.mov,laracroft-cinepak-partial.avi,pcitva15.avi} \
 flash-vp6/{300x180-Scr-f8-056alpha.mov,clip1024.flv} fli/{fli-engines,jj00c2}.fli idcin/idlog-2MB.cin idroq/idlogo.roq \
 iv32/{OPENINGH.avi,cubes.mov} iv41/indeo41-partial.avi iv50/Educ_Movie_DeadlyForce.avi mjpegb/mjpegb_part.mov \
 msmpeg4v1/mpg4.avi msrle/Search-RLE.avi ogg/{bear,videotest}.ogv \
 qtrle/{Animation-16Greys,Animation-4Greys,Animation-Monochrome,aletrek-rle,criticalpath-credits,mr-cork-rle}.mov \
 real/{G2_with_SVT_320_240,rv30}.rm real/spygames-2MB.rmvb rpza/rpza2.mov rt21/{ISKATE,VPAR0026}.AVI smacker/wetlogo.smk \
 smc/cass_schi.qt svq1/marymary-shackles.mov svq3/Vertical400kbit.sorenson3.mov thp/pikmin2-opening1-partial.thp vc1/{SA00040,SA10091}.vc1 \
 vp3/vp31.avi vp5/potter512-400-partial.avi vp6/interlaced32x32.avi wmv8/wmv8_x8intra.wmv
get https://samples.ffmpeg.org 4999999 game-formats/moflex/B7.moflex V-codecs/WMV9/{wmv3.avi,nokia_n90.wmv,buggyDMOdecoding.wmv,b52crash2.wmv} \
 V-codecs/WVC1/glitch-ffvc1.avi asf-wmv/{IMAG0002.ASF,V_000038.asf,welcome3.wmv,The_Matrix_2.asf,broken.asf} \
 real/VC-RV10/{thankyou,sp_sample1}.rm real/VC-RV40/dquant1.rm V-codecs/VP6/{predator2_vp60,vid}.avi \
 V-codecs/SMC/{quiz,image_not_available,aletrek-smc,angrams}.mov
