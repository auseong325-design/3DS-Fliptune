/* SPDX-License-Identifier: LGPL-2.1-or-later
 * What FFmpeg points to and nobody reaches here: the data of cameras, sizes and colours in words, formulas as options,
 * names of pixels, encoders. Every function says no. The archive members that hold the real ones are taken out by small.sh
 * (this folder for sound, video/ for films with FT_FILMS), so one that is missing here, or needed after all, stops the link
 * and does not come back in silence. */
#include "libavcodec/avcodec.h"
#include "libavcodec/codec_desc.h"
#include "libavcodec/encode.h"
#include "libavcodec/exif.h"
#include "libavutil/avstring.h"
#include "libavutil/eval.h"
#include "libavutil/parseutils.h"
#include "libavutil/pixdesc.h"

#ifdef FT_FILMS
#include "libavcodec/dovi_rpu.h"
#endif

#define NO AVERROR(ENOSYS)

int32_t av_exif_get_tag_id(const char *name) { return NO; }
int av_exif_get_entry(void *c, AVExifMetadata *ifd, uint16_t id, int flags, AVExifEntry **value) { return NO; }
int av_exif_remove_entry(void *c, AVExifMetadata *ifd, uint16_t id, int flags) { return NO; }
int av_exif_parse_buffer(void *c, const uint8_t *data, size_t size, AVExifMetadata *ifd, enum AVExifHeaderMode mode) { return NO; }
int av_exif_write(void *c, const AVExifMetadata *ifd, AVBufferRef **buffer, enum AVExifHeaderMode mode) { return NO; }
void av_exif_free(AVExifMetadata *ifd) { }
int av_exif_ifd_to_dict(void *c, const AVExifMetadata *ifd, AVDictionary **metadata) { return NO; }
AVExifMetadata *av_exif_clone_ifd(const AVExifMetadata *ifd) { return NULL; }
int av_exif_orientation_to_matrix(int32_t *matrix, int orientation) { return NO; }

int av_sscanf(const char *text, const char *format, ...) { return 0; }
int av_parse_video_size(int *w, int *h, const char *text) { return NO; }
int av_parse_video_rate(AVRational *rate, const char *text) { return NO; }
int av_parse_time(int64_t *us, const char *text, int duration) { return NO; }
int av_parse_color(uint8_t *rgba, const char *text, int len, void *c) { return NO; }
int av_expr_parse_and_eval(double *res, const char *s, const char *const *names, const double *values,
                           const char *const *names1, double (*const *f1)(void *, double),
                           const char *const *names2, double (*const *f2)(void *, double, double),
                           void *opaque, int offset, void *c) { return NO; }

int ff_encode_preinit(AVCodecContext *c) { return NO; }
int ff_encode_receive_frame(AVCodecContext *c, AVFrame *frame) { return NO; }
int ff_encode_receive_packet(AVCodecContext *c, AVPacket *packet) { return NO; }
int avcodec_default_get_encode_buffer(AVCodecContext *c, AVPacket *packet, int flags) { return NO; }
void ff_encode_flush_buffers(AVCodecContext *c) { }
struct AVCodecInternal *ff_encode_internal_alloc(void) { return NULL; }

#ifndef FT_FILMS
/* Of DTS only the core is played. What stands beside it, without loss or for low rates, is refused (more.sh). */
#include "libavcodec/dcadec.h"
int ff_dca_xll_parse(DCAXllDecoder *s, const uint8_t *data, DCAExssAsset *asset) { return NO; }
int ff_dca_xll_filter_frame(DCAXllDecoder *s, AVFrame *frame) { return NO; }
void ff_dca_xll_flush(DCAXllDecoder *s) { }
void ff_dca_xll_close(DCAXllDecoder *s) { }
int ff_dca_lbr_parse(DCALbrDecoder *s, const uint8_t *data, DCAExssAsset *asset) { return NO; }
int ff_dca_lbr_filter_frame(DCALbrDecoder *s, AVFrame *frame) { return NO; }
int ff_dca_lbr_init(DCALbrDecoder *s) { return 0; }
void ff_dca_lbr_init_tables(void) { }
void ff_dca_lbr_flush(DCALbrDecoder *s) { }
void ff_dca_lbr_close(DCALbrDecoder *s) { }

/* xHE-AAC is refused by its number (mp4.rs). Its header cannot stand beside that of DTS: pointers are pointers. */
int ff_aac_usac_config_decode(void *ac, void *avctx, void *gb, void *oc, int channel_config) { return NO; }
int ff_aac_usac_reset_state(void *ac, void *oc) { return 0; }
int ff_aac_usac_decode_frame(void *avctx, void *ac, void *gb, int *got_frame_ptr) { return NO; }

const AVPixFmtDescriptor *av_pix_fmt_desc_get(enum AVPixelFormat f) { return NULL; }
const char *av_get_pix_fmt_name(enum AVPixelFormat f) { return NULL; }
enum AVPixelFormat av_get_pix_fmt(const char *name) { return AV_PIX_FMT_NONE; }
const char *av_color_range_name(enum AVColorRange r) { return NULL; }
const char *av_color_primaries_name(enum AVColorPrimaries p) { return NULL; }
const char *av_color_transfer_name(enum AVColorTransferCharacteristic t) { return NULL; }
const char *av_color_space_name(enum AVColorSpace s) { return NULL; }
const char *av_chroma_location_name(enum AVChromaLocation l) { return NULL; }
int av_get_bits_per_pixel(const AVPixFmtDescriptor *d) { return 0; }
void av_write_image_line2(const void *src, uint8_t *data[4], const int linesize[4], const AVPixFmtDescriptor *d,
                          int x, int y, int c, int w, int element) { }
int av_pix_fmt_count_planes(enum AVPixelFormat f) { return NO; }

/* Asked for once, when a decoder opens. All of ours are for sound. */
const AVCodecDescriptor *avcodec_descriptor_get(enum AVCodecID id)
{
    static const AVCodecDescriptor sound = { .type = AVMEDIA_TYPE_AUDIO, .name = "", .props = AV_CODEC_PROP_LOSSY };
    return &sound;
}
#else
int ff_dovi_rpu_parse(DOVIContext *c, const uint8_t *data, size_t size, int strict) { return NO; }
int ff_dovi_get_metadata(DOVIContext *c, AVDOVIMetadata **out) { return NO; }
void ff_dovi_ctx_unref(DOVIContext *c) { }
void ff_dovi_ctx_replace(DOVIContext *c, const DOVIContext *from) { }
void ff_dovi_ctx_flush(DOVIContext *c) { }

const AVCodecDescriptor *avcodec_descriptor_get(enum AVCodecID id)
{
    static const AVCodecDescriptor film = { .type = AVMEDIA_TYPE_VIDEO, .name = "", .props = AV_CODEC_PROP_LOSSY };
    static const AVCodecDescriptor whole = { .type = AVMEDIA_TYPE_VIDEO, .name = "", .props = AV_CODEC_PROP_INTRA_ONLY };
    return id == AV_CODEC_ID_MJPEG ? &whole : &film;
}
#endif
