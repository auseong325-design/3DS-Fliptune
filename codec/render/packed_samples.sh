#!/bin/bash
# As old.sh, with libdec linked as in the app. Built in the test build directory.
set -eu
export PACKED_SAMPLES=1
r=$CARGO_TARGET_DIR/render
python3 codec/render/old.py
for mode in host arm asan; do
    lib=$(bash codec/build.sh "${mode/asan/host}")/lib
    bash codec/render/build.sh "$mode" lib
    # Relink the test driver alone with the optional codec objects.
    touch "$r/$mode/librender.a"
    bash codec/render/build.sh "$mode" "libs=-Wl,-u,dec_open -L$lib -ldec -lavcodec -lavutil -lopus -lz -lm"
done
for n in sf3 mo3ogg mo3mp3; do
    echo "$n"
    timeout 60 "$r/host/test" < "$r/fixtures/$n" > "$r/h"
    timeout 60 qemu-arm -cpu arm11mpcore "$r/arm/test" < "$r/fixtures/$n" > "$r/a"
    rounds=2500
    if [ "$n" = sf3 ]; then rounds=8000; fi # every eighth mutation hits the bank
    ASAN_OPTIONS=quarantine_size_mb=16 DAMAGE=$rounds timeout 180 "$r/asan/test" < "$r/fixtures/$n"
done
python3 codec/render/cost.py sf3 mo3ogg mo3mp3
arm-none-eabi-size "$r"/arm/{compressed.c.o,midi/sf2.c.o,xmp/libxmp/loaders/mo3_load.c.o}
python3 codec/render/old_compare.py
