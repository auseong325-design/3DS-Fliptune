# Called from build.sh, in its folder: a film decoder that takes less of the program. Only copies are changed.
#  - H.264 with 8 bits, the only kind that is shown. FFmpeg has everything five times, up to 14 bits. The others are still
#    refused: video.c says so where their first picture would come.
#  - Large tables only while a film is open (room.h, video.c)
#  - Names of pixels, data of cameras, Dolby Vision: small.c of the sound decoders, and descriptions of the pixels we show
mkdir -p ft/libavcodec ft/libavutil
sc=$src/libavcodec to=ft/libavcodec
same() { [[ $(diff "$1" "$2" | grep -c '^<') == "$3" ]] || { echo "small.sh: $2 has changed in FFmpeg" >&2; exit 1; }; }
for f in h264qpel h264pred h264dsp h264idct; do
 sed '/^#define BIT_DEPTH \(9\|1[0-4]\)$/,/^#undef BIT_DEPTH$/d; /^ *case \(9\|1[0-4]\):$/,/^ *break;$/d; s/SET_QPEL(FPEL, 16)/SET_QPEL(FPEL, 8)/; s/SET_PIXSIZE_FUNCS(16)/SET_PIXSIZE_FUNCS(8)/' "$sc/$f.c" >$to/$f.c
done
sed -i '/^#define BIT_DEPTH 16$/,/^#undef BIT_DEPTH$/d' $to/h264dsp.c
same "$sc/h264qpel.c" $to/h264qpel.c 27
same "$sc/h264pred.c" $to/h264pred.c 27
same "$sc/h264dsp.c" $to/h264dsp.c 28
same "$sc/h264idct.c" $to/h264idct.c 12
sed '/^#define BIT_DEPTH 16$/,/^#undef *BIT_DEPTH$/d; s/SET_CHROMA(16)/SET_CHROMA(8)/' "$sc/h264chroma.c" >$to/h264chroma.c
same "$sc/h264chroma.c" $to/h264chroma.c 6
sed '/^#define BIT_DEPTH 16$/,/^#undef BIT_DEPTH$/d; s/emulated_edge_mc_16/emulated_edge_mc_8/' "$sc/videodsp.c" >$to/videodsp.c
same "$sc/videodsp.c" $to/videodsp.c 4
if [[ $FT_CODECS == all ]]; then
for f in h264_mb.c h264_mb_template.c h264_cabac.c h264_cavlc.c h264_loopfilter.c h264_slice.c; do sed 's/h->pixel_shift\([^ ]\| [^ ]\)/0\1/' "$sc/$f" >$to/$f; done
sed -i '/^#undef  BITS$/,/^#include "h264_mb_template.c"$/d; s/^        hl_decode_mb_simple_16(h, sl);/        ;/' $to/h264_mb.c
grep -q 'hl_decode_mb_simple_16' $to/h264_mb.c && exit 1
sed 's/^    if (sps->bit_depth_luma > 14) {$/    if (sps->bit_depth_luma > 8) {\n        avctx->bits_per_raw_sample = sps->bit_depth_luma;/' "$sc/h264_ps.c" >$to/h264_ps.c
same "$sc/h264_ps.c" $to/h264_ps.c 1

fi
roomy() { sed -i "$(grep -n '^#include' "$1" | tail -1 | cut -d: -f1)a #include \"$d/room.h\"" "$1"; }
for f in msmpeg4dec mpeg4videodec ituh263dec msmpeg4_vc1_data rv10 rv34 rv40 intrax8 ivi indeo2 bink svq1dec dvdec h261dec 4xm vp3; do cp "$sc/$f.c" $to/; roomy $to/$f.c; done
rooms=25
if [[ $FT_CODECS == all ]]; then
 rooms=29
 for f in h264dec vc1dec mobiclip; do cp "$sc/$f.c" $to/; roomy $to/$f.c; done
 roomy $to/h264_cavlc.c
fi
# What a damaged film must not do, and FFmpeg takes it for impossible: a decoder that says it has a picture and has none (Apple's
# MJPEG B does), or says it is at the end. An error of this packet, not the end of the program
sed '/^    if (!ret)$/{N; s/^    if (!ret)\n        av_assert0(frame->buf\[0\]);$/    if (!ret \&\& !frame->buf[0])\n        ret = AVERROR_INVALIDDATA;/}
 s/^    av_assert0(consumed != AVERROR(EAGAIN) && consumed != AVERROR_EOF);$/    if (consumed == AVERROR(EAGAIN) || consumed == AVERROR_EOF)\n        consumed = AVERROR_INVALIDDATA;/' "$sc/decode.c" >$to/decode.c
same "$sc/decode.c" $to/decode.c 3
# a limit written as a formula, and nothing here reads formulas
sed 's/^    \.defaults       = idcin_defaults,$//; /^static const FFCodecDefault idcin_defaults\[\]/,/^};$/d' "$sc/idcinvideo.c" >$to/idcinvideo.c
sed 's/^    \.defaults       = vqa_defaults,$//; /^static const FFCodecDefault vqa_defaults\[\]/,/^};$/d' "$sc/vqavideo.c" >$to/vqavideo.c
buf='s/^    static VLCElem vlc_buf\[\(.*\)\];$/    VLCElem (*const room)[\1] = ft_room(sizeof *room);/; s/VLC_INIT_STATE(vlc_buf)/VLC_INIT_STATE((*room))/'
sed -i "$buf" $to/{msmpeg4dec,mpeg4videodec,msmpeg4_vc1_data,intrax8}.c
if [[ $FT_CODECS == all ]]; then
sed -i "$buf" $to/mobiclip.c
sed -i "${buf//vlc_buf/vlc_table}" $to/vc1dec.c
fi
sed -i 's/^    static VLCElem table_data\[\(8192 \* 16\)\];$/    VLCElem *const table_data = ft_room((\1) * sizeof *table_data);/' $to/ivi.c
if [[ $FT_CODECS == all ]]; then
sed -i 's/^static VLCElem chroma422_dc_coeff_token_vlc_table\(\[.*\]\);$/static VLCElem (*chroma422_room)\1;\n#define chroma422_dc_coeff_token_vlc_table (*chroma422_room)/
 s/^static VLCElem run7_vlc_table\(\[.*\)$/static VLCElem (*run7_room)\1/
 s|^\( *+ (520 + 332 + 280 + 256).*\];\)$|\1\n#define run7_vlc_table (*run7_room)|
 s/^    const VLCElem \*coeff_token_vlc_original\[4\];$/    run7_room = ft_room(sizeof *run7_room);\n    chroma422_room = ft_room(sizeof *chroma422_room);\n&/' $to/h264_cavlc.c
fi
# A table of the whole file: where it is declared, and the function that fills it, which takes the room first
lend() {
 local f=$to/$1.c fill=$2 v; shift 2
 for v in "$@"; do
  sed -i "s/^static \\(VLCElem\\|RL_VLC_ELEM\\|int32_t\\) $v\\(\\[.*\\]\\);\$/static \\1 (*${v}_room)\\2;\\n#define $v (*${v}_room)/
   /^static av_cold void $fill(void)\$/,/^{\$/s/^{\$/{\\n    ${v}_room = ft_room(sizeof *${v}_room);/" "$f"
 done
}
sed -i 's/^static VLCElem rv_dc_lum\[1472\], rv_dc_chrom\[992\];$/static VLCElem rv_dc_lum[1472];\nstatic VLCElem rv_dc_chrom[992];/' $to/rv10.c
lend rv10 rv10_init_static rv_dc_lum rv_dc_chrom
lend rv34 rv34_init_tables table_data
lend rv40 rv40_init_tables aic_top_vlc
lend indeo2 ir2_init_static ir2_vlc
lend bink binkb_calc_quant binkb_intra_quant binkb_inter_quant
lend svq1dec svq1_static_init svq1_motion_component svq1_intra_mean svq1_inter_mean
lend dvdec dv_init_static dv_rl_vlc
lend 4xm init_vlcs block_type_vlc
# The VP4 decoder extends the shared VP3 and Theora VLCs by 2,108 entries.
sed -i '/^static VLCElem .*_vlc\[[0-9]*\];/s/; .*$/;/' $to/vp3.c
lend vp3 init_tables_once mode_code_vlc superblock_run_length_vlc fragment_run_length_vlc motion_vector_vlc
lend h261dec h261_decode_init_static h261_mba_vlc h261_mtype_vlc h261_mv_vlc h261_cbp_vlc
[[ $(cat $to/*.c | grep -c 'ft_room(') == $rooms ]]

seen='YUV420P\|YUV422P\|YUV444P\|YUV440P\|GRAY8\|YUVJ420P\|YUVJ422P\|YUVJ444P\|YUVJ440P\|YUV410P\|YUV411P\|YUVA420P\|PAL8\|BGR555LE\|RGB555LE\|RGB565LE\|RGB24\|BGR24\|ARGB\|BGRA\|0RGB\|BGR0\|GBRP\|GBRAP\|YUVA422P\|YUVA444P'
sed "/^static const AVPixFmtDescriptor av_pix_fmt_descriptors/,/^};/{
 /^    \[AV_PIX_FMT_/{s/^/@/; s/^@\(    \[AV_PIX_FMT_\($seen\)\] = \)/\1/}
 /^@/,/^    [ ]\?},\$/d
 }
 s/av_pix_fmt_descriptors\[AV_PIX_FMT_NB\]/av_pix_fmt_descriptors[]/; s/AV_PIX_FMT_NB/(int)FF_ARRAY_ELEMS(av_pix_fmt_descriptors)/" "$src/libavutil/pixdesc.c" >ft/libavutil/pixdesc.c
[[ $(grep -c '^    \[AV_PIX_FMT' ft/libavutil/pixdesc.c) == 26 ]]

C=(-O2 -fomit-frame-pointer -fno-math-errno -fno-signed-zeros -DHAVE_AV_CONFIG_H -w -I. -I"$src" -I"$sc")
if [[ $mode == arm ]]; then C+=(-I"$src/compat/stdbit" -mfp16-format=ieee); else C+=(-fPIC -DPIC); fi
sed -i '1i /* Modified by Fliptune, 2026-12-26 and 2026-12-27. See codec/video/small.sh. */' $to/*.c ft/libavutil/pixdesc.c
for f in $to/*.c ft/libavutil/pixdesc.c; do
 # Some of the motion and prediction helpers are shared with RV40 and SVQ3.
 [[ $f != $to/h264* || -f libavcodec/$(basename "${f%.c}").o ]] || continue
 case $f in *_template.c) continue;; esac
 $cc $flags "${C[@]}" -iquote "$src/$(basename "${f%/*}")" -c "$f" -o "${f%.c}.o"
done
$cc $flags "${C[@]}" -DFT_FILMS -c "$d/../small.c" -o ft/small.o
cp libavcodec/libavcodec.a libavutil/libavutil.a ft/
${prefix}ar d ft/libavcodec.a codec_desc.o encode.o exif.o dovi_rpudec.o
${prefix}ar rcs ft/libavcodec.a ft/libavcodec/*.o ft/small.o
${prefix}ar d ft/libavutil.a avsscanf.o eval.o parseutils.o random_seed.o sha.o
${prefix}ar rcs ft/libavutil.a ft/libavutil/pixdesc.o
