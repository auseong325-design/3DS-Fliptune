#!/bin/bash
# From the project root. Arguments select one or more of the generated cases.
set -eu
r=$CARGO_TARGET_DIR/render
if [ "$#" -eq 0 ]; then set -- s98 mdx pdx ym ym3 vtx pt3 ts psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr sapr saps hescd dro imf wlf rad rad2 hsc lds amd amd2 mad dfm a2m a2m8 a2m1 a2m5 rol rol2 d00 d001 mkj ksm ksm2 rix mkf xad1 xad2 xad3 cmf rhythm mus xmi hmp hmi ahx hvl ims digi dtm mptm mo3 mo3d mo3p plm c67 dmf dmfh ams amsp gt2 j2b0 j2b1 galaxy0 galaxy1 symmod sympack symshort fc13 fc14 hip hipc mdat tfx tfmod sndh mfp sc68; fi
python3 codec/render/old.py
for mode in host arm asan; do bash codec/render/build.sh "$mode"; done
for n in "$@"; do
  echo "$n"
  timeout 60 "$r/host/test" < "$r/fixtures/$n" > "$r/h"
  timeout 60 qemu-arm -cpu arm11mpcore "$r/arm/test" < "$r/fixtures/$n" > "$r/a"
  cmp "$r/h" "$r/a"
  ASAN_OPTIONS=quarantine_size_mb=16 DAMAGE=2500 timeout 180 "$r/asan/test" < "$r/fixtures/$n"
done
python3 codec/render/cost.py "$@"
arm-none-eabi-size "$r"/arm/{emu68/*.o,vgm/atari.c.o,vgm/rad.cpp.o,vgm/lds.cpp.o,vgm/admod.cpp.o,vgm/d00.cpp.o,vgm/rix.cpp.o,vgm/{log,mdx,ym,spectrum,opl,rol,xad,cmf}.c.o,midi/{dos,xmi}.c.o,hively.c.o,hively/{replay,waves}.c.o,hippel.c.o,tfmx.c.o,gme/sap.cpp.o,xmp/libxmp/loaders/{digi,ims,dt,mo3,dosmod,j2b,symmod}_load.c.o}
