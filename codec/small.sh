# Called from build.sh for every kind of library, in the folder of the result: what our decoders never ask for stays out.
# A console shares one memory between a program with its empty tables and everything it does.
src=$root/ffmpeg-9.1
C=($cc $flags -O3 -fomit-frame-pointer -fno-math-errno -fno-signed-zeros -DHAVE_AV_CONFIG_H -Iff -I"$src" -I"$src/libavcodec" -iquote "$src/libavutil")
if [[ $mode == arm ]]; then C+=(-I"$src/compat/stdbit" -mfp16-format=ieee); else C+=(-fPIC -DPIC); fi
# Transforms with real numbers only, and none above 4,096 points: the longest sound frame is 8,192 (WMA Pro), and that is a
# transform of half as many complex numbers. FFmpeg's tables go up to 131,072, three times.
sed '/^    ff_tx_codelet_list_double_c,$/d; /^    ff_tx_codelet_list_int32_c,$/d' "$src/libavutil/tx.c" >ft/tx.c
[[ $(diff "$src/libavutil/tx.c" ft/tx.c | grep -c '^<') == 2 ]]
long='\(8192\|16384\|32768\|65536\|131072\)'
sed "/^    SR_TABLE($long) /d; /^DECL_SR_CODELET($long,/d; /^    &TX_NAME(ff_tx_fft${long}_ns_def),/d" \
    "$src/libavutil/tx_template.c" >ft/tx_template.c
[[ $(diff "$src/libavutil/tx_template.c" ft/tx_template.c | grep -c '^<') == 15 ]]
sed -i '1i /* Modified by Fliptune, 2026-12-26. See codec/small.sh. */' ft/tx.c ft/tx_template.c
cp "$src/libavutil/tx_float.c" ft/
for f in tx tx_float; do "${C[@]}" -Ift -c ft/$f.c -o ft/$f.o; done
$ar d lib/libavutil.a tx_double.o tx_int32.o avsscanf.o eval.o parseutils.o pixdesc.o random_seed.o sha.o
$ar rcs lib/libavutil.a ft/tx.o ft/tx_float.o
xll_flags=()
if [[ $FT_CODECS == all ]]; then xll_flags+=(-DFT_USE_XLL); fi
"${C[@]}" "${xll_flags[@]}" -c "$d/small.c" -o ft/small.o
$ar d lib/libavcodec.a codec_desc.o encode.o exif.o
$ar rcs lib/libavcodec.a ft/small.o
