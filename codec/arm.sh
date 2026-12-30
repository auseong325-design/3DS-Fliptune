# Called from build.sh, in the ARM install prefix. Build a private copy of
# the float SBR object, keeping the pinned sources and fixed decoder intact.
mkdir -p ft
src=$root/ffmpeg-9.1
if [[ $FT_CODECS != free ]]; then
cp "$src/libavcodec/aacsbr.c" ft/
sed '/dsp->vector_fmul    (out, v /,/dsp->vector_fmul_add(out, v + (1216/ c\
        extern void ft_sbr_window(float *, const float *, const float *, int);\
        ft_sbr_window(out, v, sbr_qmf_window, 64 >> div);' \
    "$src/libavcodec/aacsbr_template.c" >ft/aacsbr_template.c
sed -i '1i /* Modified by Fliptune, 2026-12-24. See codec/arm.sh. */' ft/aacsbr_template.c
grep -q 'ft_sbr_window(out' ft/aacsbr_template.c
$cc $flags -O3 -fno-math-errno -fno-signed-zeros -Iff -I"$src" -I"$src/libavcodec" \
    -I"$src/compat/stdbit" -c ft/aacsbr.c -o ft/aacsbr.o
$cc $flags -c "$d/qmf.S" -o ft/qmf.o
$ar rcs lib/libavcodec.a ft/aacsbr.o ft/qmf.o
sed '/s->sum64x5 = sbr_sum64x5_c;/c\
    extern void ft_sbr_sum(float *);\
    s->sum64x5 = ft_sbr_sum;' "$src/libavcodec/sbrdsp_template.c" >ft/sbrdsp_template.c
sed -i '1i /* Modified by Fliptune, 2026-12-24. See codec/arm.sh. */' ft/sbrdsp_template.c
grep -q 's->sum64x5 = ft_sbr_sum' ft/sbrdsp_template.c
cp "$src/libavcodec/sbrdsp.c" ft/
$cc $flags -O3 -funroll-loops -fno-math-errno -fno-signed-zeros -Iff -I"$src" -I"$src/libavcodec" \
    -I"$src/compat/stdbit" -c ft/sbrdsp.c -o ft/sbrdsp.o
$ar rcs lib/libavcodec.a ft/sbrdsp.o
fi
# The long filters of APE and WMA Lossless. The second one clears a kilobyte for every sample to fill up vectors that are
# not used here: its orders are multiples of eight.
cat >ft/lossless_audiodsp_init_arm.c <<'C'
/* Fliptune replacement, 2026-12-26. LGPL-2.1-or-later. */
#include "libavcodec/lossless_audiodsp.h"
int32_t ft_taps16(int16_t *, const int16_t *, const int16_t *, int, int);
int32_t ft_taps32(int16_t *, const int32_t *, const int16_t *, int, int);
void ff_llauddsp_init_arm(LLAudDSPContext *c) {
    c->scalarproduct_and_madd_int16 = ft_taps16;
    c->scalarproduct_and_madd_int32 = ft_taps32;
}
C
filters=(lossless_audiodsp_init_arm)
if [[ $FT_CODECS != free ]]; then
cp ft/wmalosslessdec.c ft/ends.c # of wma.sh
sed '/^    memset(s->cdlms\[ich\]\[ilms\].lms_updates + recent + order, 0, /,/(recent+order)); /d
s/FFALIGN(s->cdlms\[ch\]\[ilms\].order, ROUND)/s->cdlms[ch][ilms].order/' \
    ft/ends.c >ft/wmalosslessdec.c
[[ $(diff ft/ends.c ft/wmalosslessdec.c | grep -c '^[<>]') == 5 ]]
filters+=(wmalosslessdec)
fi
for f in "${filters[@]}"; do
    $cc $flags -O3 -fno-math-errno -fno-signed-zeros -DHAVE_AV_CONFIG_H -Iff -I"$src" -I"$src/libavcodec" \
        -I"$src/compat/stdbit" -c ft/$f.c -o ft/$f.o
done
$cc $flags -c "$d/taps.S" -o ft/taps.o
$ar rcs lib/libavcodec.a $(printf 'ft/%s.o ' "${filters[@]}") ft/taps.o
