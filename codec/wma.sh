# Called from build.sh for every kind of library, in its install prefix: how a song in WMA ends (wma.patch says it place
# by place). Only copies are changed, the pinned sources stay.
mkdir -p ft
src=$root/ffmpeg-9.1
wma=(wmadec wmaprodec wmalosslessdec)
for f in "${wma[@]}"; do cp "$src/libavcodec/$f.c" ft/; done
patch -s -p1 -d ft <"$d/wma.patch"
sed -i '1i /* Modified by Fliptune, 2026-12-26. See codec/wma.patch. */' ft/{wmadec,wmaprodec,wmalosslessdec}.c
[[ $FT_CODECS != free ]] || wma=(wmadec)
for f in "${wma[@]}"; do
    $cc $flags -O3 -fno-math-errno -fno-signed-zeros -DHAVE_AV_CONFIG_H -Iff -I"$src" -I"$src/libavcodec" \
        -I"$src/compat/stdbit" -Wno-stringop-overflow -c ft/$f.c -o ft/$f.o
    $ar rcs lib/libavcodec.a ft/$f.o
done
