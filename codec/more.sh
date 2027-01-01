# Called from build.sh for every kind of library, in the folder of the result: decoders of rare files, whose large tables
# are there only while such a file is open (room.h, sound_room.h). Only copies are changed. `C` is that of small.sh.
more=(imc dcadec dcahuff atrac3plus atrac3plusdec qdmc mlpdec)
rooms=5
if [[ $FT_CODECS == all ]]; then more+=(atrac9dec); rooms=6; fi
for f in "${more[@]}"; do
    cp "$src/libavcodec/$f.c" ft/
    sed -i "$(grep -n '^#include' ft/$f.c | tail -1 | cut -d: -f1)a #include \"$d/room.h\"" ft/$f.c
done
sed -i '/^static VLCElem vlc_tables\[VLC_TABLES_SIZE\];$/d; /^    VLCInitState state = VLC_INIT_STATE(vlc_tables);$/i\    VLCElem (*const tables)[VLC_TABLES_SIZE] = ft_sound_room(sizeof *tables);\n#define vlc_tables (*tables)' ft/imc.c
grep -q 'ft_sound_room(sizeof \*tables)' ft/imc.c
roomy='s/^\( *\)static VLCElem \([a-z_]*\)\[\(.*\)\];$/\1VLCElem (*const room)[\3] = ft_sound_room(sizeof *room);\n#define \2 (*room)/'
sed -i "$roomy" ft/dcahuff.c
if [[ $FT_CODECS == all ]]; then
    # On devkitARM int32_t is long. Match the scalefactor and coefficient arrays.
    sed -i -e "$roomy" -e '
        s/const int \*baseline =/const int32_t *baseline =/
        s/int \*coeffs = &c->q_coeffs_coarse/int32_t *coeffs = \&c->q_coeffs_coarse/' ft/atrac9dec.c
    [[ $(grep -Fc 'const int32_t *baseline =' ft/atrac9dec.c) == 2 ]]
    grep -Fq 'int32_t *coeffs = &c->q_coeffs_coarse' ft/atrac9dec.c
fi
# there it stands inside of a loop
sed -i "/static VLCElem vlc_buf/d; s/^    for (int i = 0; i < 3; i++) {\$/    VLCElem (*const room)[3 * VLC_STATIC_SIZE] = ft_sound_room(sizeof *room);\n#define vlc_buf (*room)\n&/" ft/mlpdec.c
sed -i "/static VLCElem vlc_buffer/d; s/^    for (unsigned i = 0, offset = 0; i < FF_ARRAY_ELEMS(vtable); i++) {\$/    VLCElem (*const room)[13698] = ft_sound_room(sizeof *room);\n#define vlc_buffer (*room)\n&/" ft/qdmc.c
sed -i 's/^static VLCElem tables_data\[154276\];$/static VLCElem (*tables_room)[154276];\n#define tables_data (*tables_room)/' ft/atrac3plus.c
sed -i '/^av_cold void ff_atrac3p_init_vlcs(void)$/,/^{$/s/^{$/{\n    tables_room = ft_sound_room(sizeof *tables_room);/' ft/atrac3plus.c
[[ $(cat ft/*.c | grep -c 'ft_sound_room(sizeof') == $rooms ]]
# Prefer the core unless a validated XLL stream was explicitly selected.
sed -i 's/\(OFFSET(core_only), AV_OPT_TYPE_BOOL, { .i64 = \)0 }/\11 }/' ft/dcadec.c
sed -i 's/^    if (m->downmix_layout.nb_channels) {$/    m->downmix_layout = (AVChannelLayout)AV_CHANNEL_LAYOUT_STEREO;\n&/' ft/mlpdec.c
grep -q 'i64 = 1 }, 0, 1, PARAM' ft/dcadec.c && grep -q 'downmix_layout = (AVChannelLayout)' ft/mlpdec.c
if [[ $FT_CODECS == all ]]; then
  # Require a genuine lossless packet and reject CRC errors or recovery frames.
  # Ordinary DTS and the explicit light fallback retain their original decoder.
  sed -i '/^    s->xll.avctx = avctx;$/a\
    if (avctx->extradata_size == 4 \&\& !memcmp(avctx->extradata, "fXLL", 4)) {\
        s->core_only = 0;\
        avctx->err_recognition |= AV_EF_CRCCHECK | AV_EF_EXPLODE;\
    }' ft/dcadec.c
  sed -i '/^    \*got_frame_ptr = 1;$/i\
    if (!s->core_only \&\& (!(s->packet \& DCA_PACKET_XLL) || (s->packet \& DCA_PACKET_RECOVERY)))\
        return AVERROR_INVALIDDATA;' ft/dcadec.c
  grep -q 'avctx->extradata, "fXLL"' ft/dcadec.c
  grep -q 'if (!s->core_only && (!(s->packet' ft/dcadec.c
fi
# Cook is silent for two packets, but only the first time and not after a jump. The player cuts them off itself.
cp "$src/libavcodec/cook.c" ft/; more+=(cook)
sed -i 's/q->discarded_packets >= 2/1/; s/q->discarded_packets < 2/0/' ft/cook.c
[[ $(grep -c 'discarded_packets' ft/cook.c) == 2 ]]
# The chips of OKI and Dialogic cut the rest off each part of a step, FFmpeg only off the whole. Which way a file wants is found by
# the reader (`Kind::listen` in crates/media/src/even.rs) and told as one bit a second.
cp "$src/libavcodec/adpcm.c" ft/; more+=(adpcm)
sed -i 's|diff = ((2 \* delta + 1) \* step) >> 3;|diff = c->step ? (step >> 3) + (delta \& 1) * (step >> 2) + (delta >> 1 \& 1) * (step >> 1) + (delta >> 2) * step\n                   : ((2 * delta + 1) * step) >> 3;|
    s|^    CASE(ADPCM_IMA_OKI,$|&\n        c->status[0].step = c->status[st].step = avctx->bit_rate == 1;|' ft/adpcm.c
[[ $(grep -c 'diff = c->step ? (step >> 3)\|avctx->bit_rate == 1' ft/adpcm.c) == 2 ]]
# DSD in WavPack divides twice for every byte: rare.h does that in a quarter of the time
cp "$src/libavcodec/wavpack.c" ft/; more+=(wavpack)
sed -i '/^#include "dsd.h"$/a #include "rare.h"
    s|"thread.h"|"libavcodec/thread.h"|
    s|int32_t \*pp = s->ptable|int *pp = s->ptable|
    s|mult = (high - low) / s->summed_probabilities\[p0\]\[255\];|mult = ft_divide(high - low, s->summed_probabilities[p0][255], 2);|
    s|^        index = (value - low) / mult;$|        if (value - low >= s->summed_probabilities[p0][255] * mult)\n            return AVERROR_INVALIDDATA;\n        index = ft_divide(value - low, mult, 1);|' ft/wavpack.c
[[ $(grep -c 'rare.h\|ft_divide(' ft/wavpack.c) == 3 ]]
grep -Fq 'int *pp = s->ptable' ft/wavpack.c
# RKA and Bonk need less than half of the time and a tenth of the memory, ACM may have loud blocks: rare.patch, rare.h, rare.S
cp "$src"/libavcodec/{rka,bonk,interplayacm}.c ft/; more+=(rka bonk interplayacm)
patch -s -p2 -d ft <"$d/rare.patch"
if [[ $mode == arm ]]; then $cc $flags -c "$d/rare.S" -o ft/rare.o; $ar rcs lib/libavcodec.a ft/rare.o; fi
sed -i '1i /* Modified by Fliptune, 2026-12-26. See codec/more.sh. */' $(printf 'ft/%s.c ' "${more[@]}")
for f in "${more[@]}"; do "${C[@]}" -I"$d" -c ft/$f.c -o ft/$f.o; $ar rcs lib/libavcodec.a ft/$f.o; done
$ar d lib/libavcodec.a dca_lbr.o aacdec_usac.o aacdec_usac_mps212.o
if [[ $FT_CODECS != all ]]; then $ar d lib/libavcodec.a dca_xll.o; fi
