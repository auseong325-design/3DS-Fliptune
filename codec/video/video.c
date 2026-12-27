// SPDX-License-Identifier: MIT
#include "plain.h"
#include <libavcodec/avcodec.h>
#include <libavutil/mem.h>
#include <stdlib.h>

/* Room for the tables that the decoders work out when they open (small.sh has moved them here), one piece for each kind of
 * film that is open. */
static struct Room { struct Room *next; size_t size, used; _Alignas(16) char at[]; } *rooms;
static char *made[32]; /* flags of what is worked out already */
static unsigned open_films;
static uint64_t kinds;

/* As much as is said by `enter`, never more: test.c opens every kind of film. */
void *ft_room(size_t bytes);
void *ft_room(size_t bytes) {
    bytes = (bytes+15) & ~15;
    if (!rooms || rooms->size-rooms->used < bytes) abort();
    rooms->used += bytes;
    return rooms->at+rooms->used-bytes;
}
int ft_once(char *done, void (*make)(void));
int ft_once(char *done, void (*make)(void)) {
    unsigned i = 0;
    if (*done) return 0;
    while (made[i]) if (++i == sizeof made/sizeof made[0]) abort();
    made[i] = done;
    make();
    *done = 1;
    return 0;
}
/* Bytes of tables that a kind of film wants */
static size_t tables(enum AVCodecID id) {
    enum { H263 = 73152, MPEG4 = 169744, MSMPEG4 = 331424, H264 = 70624, RV10 = 9856, RV34 = 470368, RV40 = 94368, X8 = 112608,
           VC1 = 149360, IVI = 524288 };
    switch (id) {
    case AV_CODEC_ID_H264: return H264;
    case AV_CODEC_ID_MPEG4: return H263+MPEG4;
    case AV_CODEC_ID_MSMPEG4V1: case AV_CODEC_ID_MSMPEG4V2: case AV_CODEC_ID_MSMPEG4V3: case AV_CODEC_ID_WMV1: return H263+MSMPEG4;
    case AV_CODEC_ID_WMV2: return H263+MSMPEG4+X8;
    case AV_CODEC_ID_WMV3: case AV_CODEC_ID_VC1: return X8+VC1;
    case AV_CODEC_ID_H263: case AV_CODEC_ID_FLV1: return H263;
    case AV_CODEC_ID_RV10: case AV_CODEC_ID_RV20: return H263+RV10;
    case AV_CODEC_ID_RV30: return RV34;
    case AV_CODEC_ID_RV40: return RV34+RV40;
    case AV_CODEC_ID_INDEO4: case AV_CODEC_ID_INDEO5: return IVI;
    case AV_CODEC_ID_INDEO2: return 65536;
    case AV_CODEC_ID_MOBICLIP: return 40960;
    case AV_CODEC_ID_BINKVIDEO: return 8192;
    case AV_CODEC_ID_SVQ1: return 9024;
    case AV_CODEC_ID_DVVIDEO: return 6656;
    case AV_CODEC_ID_H261: return 7312;
    case AV_CODEC_ID_4XM: return 1024;
    case AV_CODEC_ID_VP3: case AV_CODEC_ID_VP4: case AV_CODEC_ID_THEORA:
        return 9552; /* (24 + 2108 + 88 + 56 + 112) VLC entries */
    default: return 0;
    }
}
static int enter(enum AVCodecID id, unsigned kind) {
    size_t size = tables(id);
    /* The zero bit is free (AV_CODEC_ID_NONE). 4XM is past the end of the mask. */
    if (id == AV_CODEC_ID_4XM) kind = 0;
    if (size && kind >= 64) return 0;
    if (size && !(kinds & 1ull<<kind)) {
        struct Room *r = av_mallocz(sizeof *r+size);
        if (!r) return 0;
        r->next = rooms;
        r->size = size;
        rooms = r;
        kinds |= 1ull<<kind;
    }
    open_films++;
    return 1;
}
static void leave(void) {
    if (--open_films) return;
    while (rooms) {
        struct Room *r = rooms;
        rooms = r->next;
        av_free(r);
    }
    for (unsigned i = 0; i < sizeof made/sizeof made[0] && made[i]; i++) *made[i] = 0, made[i] = NULL;
    kinds = 0;
}

struct FTVideo {
    AVCodecContext *c;
    AVFrame *frame;
    AVPacket *pkt;
    FTPlain plain;
    uint32_t *palette; /* sent along with every packet, by those who have it from the file */
    int inside;        /* the packets themselves tell when it changes */
    /* Times of the packets whose pictures have not come out yet, for files that number them in the order of decoding */
    int64_t wait[16], last;
    int waits, mixed;
};
void ftv_close(FTVideo *v) {
    if (!v) return;
    avcodec_free_context(&v->c);
    av_packet_free(&v->pkt);
    av_frame_free(&v->frame);
    av_free(v->plain.room);
    av_free(v->palette);
    av_free(v);
    leave();
}

FTVideo *ftv_open(unsigned codec, int w, int h, const uint8_t *extra, int len) {
    static const enum AVCodecID ids[] = {
        AV_CODEC_ID_NONE, AV_CODEC_ID_MPEG4, AV_CODEC_ID_H264, AV_CODEC_ID_H263,
        AV_CODEC_ID_MPEG1VIDEO, AV_CODEC_ID_MPEG2VIDEO, AV_CODEC_ID_VP8, AV_CODEC_ID_MSMPEG4V3,
        AV_CODEC_ID_MJPEG, AV_CODEC_ID_FLV1, AV_CODEC_ID_MSMPEG4V1, AV_CODEC_ID_MSMPEG4V2, AV_CODEC_ID_WMV1, AV_CODEC_ID_WMV2,
        AV_CODEC_ID_WMV3, AV_CODEC_ID_VC1, AV_CODEC_ID_RV10, AV_CODEC_ID_RV20, AV_CODEC_ID_RV30, AV_CODEC_ID_RV40,
        AV_CODEC_ID_THEORA, AV_CODEC_ID_VP3, AV_CODEC_ID_VP5, AV_CODEC_ID_VP6, AV_CODEC_ID_VP6F, AV_CODEC_ID_VP6A,
        AV_CODEC_ID_CINEPAK, AV_CODEC_ID_INDEO2, AV_CODEC_ID_INDEO3, AV_CODEC_ID_INDEO4, AV_CODEC_ID_INDEO5, AV_CODEC_ID_SVQ1,
        AV_CODEC_ID_SVQ3, AV_CODEC_ID_MSVIDEO1, AV_CODEC_ID_MSRLE, AV_CODEC_ID_RPZA, AV_CODEC_ID_SMC, AV_CODEC_ID_QTRLE,
        AV_CODEC_ID_8BPS, AV_CODEC_ID_HUFFYUV, AV_CODEC_ID_FFVHUFF, AV_CODEC_ID_DVVIDEO, AV_CODEC_ID_H261, AV_CODEC_ID_MJPEGB,
        AV_CODEC_ID_AMV, AV_CODEC_ID_MOBICLIP, AV_CODEC_ID_THP, AV_CODEC_ID_SMACKVIDEO, AV_CODEC_ID_BINKVIDEO, AV_CODEC_ID_ROQ,
        AV_CODEC_ID_IDCIN, AV_CODEC_ID_CDXL, AV_CODEC_ID_FLIC,
        AV_CODEC_ID_VP4, AV_CODEC_ID_VP7, AV_CODEC_ID_MDEC, AV_CODEC_ID_ZMBV, AV_CODEC_ID_TSCC, AV_CODEC_ID_CSCD,
        AV_CODEC_ID_FLASHSV, AV_CODEC_ID_FLASHSV2, AV_CODEC_ID_MSZH, AV_CODEC_ID_ZLIB,
        AV_CODEC_ID_WS_VQA, AV_CODEC_ID_INTERPLAY_VIDEO, AV_CODEC_ID_TRUEMOTION1, AV_CODEC_ID_TRUEMOTION2,
        AV_CODEC_ID_XAN_WC4, AV_CODEC_ID_4XM, AV_CODEC_ID_VMDVIDEO,
        AV_CODEC_ID_CMV, AV_CODEC_ID_MAD, AV_CODEC_ID_TGQ, AV_CODEC_ID_TGV, AV_CODEC_ID_TQI,
        AV_CODEC_ID_ESCAPE124, AV_CODEC_ID_ESCAPE130, AV_CODEC_ID_DSICINVIDEO, AV_CODEC_ID_ANM
    };
    unsigned bits = codec>>8 & 255, half = codec>>16 & 3;
    codec &= 255;
    if (!codec || codec >= sizeof(ids)/sizeof(ids[0]) || len < 0 || len > 65536 ||
        (len && !extra) || w < 1 || w > 1024 << half || h < 1 || h > 576 << half) return NULL;
    const AVCodec *dec = avcodec_find_decoder(ids[codec]);
    if (!dec) return NULL;
    if (!enter(ids[codec],codec)) return NULL;
    FTVideo *v = av_mallocz(sizeof *v);
    if (!v) return leave(), NULL;
    v->c = avcodec_alloc_context3(dec);
    v->frame = av_frame_alloc();
    v->pkt = av_packet_alloc();
    AVCodecContext *c = v->c;
    if (!c || !v->frame || !v->pkt) goto bad;
    c->width = w;
    c->height = h;
    /* No picture may become much larger than the file says. The decoders of the MPEG-4 family hold their 280 rows for the edges of
     * a picture against this limit too (ff_mpv_framesize_alloc), 64 wider than its stride, which is at most the next 128: films as
     * flat as 320x64 would have no picture at all. */
    c->max_pixels = FFMAX(((w+191)&~63)*((h+191)&~63), (FFALIGN(w,128)+64)*280);
    /* Keep the VQA limit whose formula small.sh removes from the option parser. */
    if (ids[codec] == AV_CODEC_ID_WS_VQA) c->max_pixels = FFMIN(c->max_pixels, 640*480);
    c->thread_count = 1;
    c->pkt_timebase = (AVRational){1,1000000};
    c->bits_per_coded_sample = bits;
    c->lowres = half;
    v->last = INT64_MIN;
    switch (ids[codec]) {
    case AV_CODEC_ID_SMACKVIDEO: case AV_CODEC_ID_BINKVIDEO: /* the version is part of the sign of the file */
        if (len < 4) goto bad;
        c->codec_tag = extra[0] | extra[1]<<8 | extra[2]<<16 | (unsigned)extra[3]<<24;
        /* a version nobody has written would be taken for the oldest, but without its tables */
        if (ids[codec] == AV_CODEC_ID_BINKVIDEO && !memchr("bfghik",extra[3],6)) goto bad;
        extra += 4, len -= 4;
        break;
    case AV_CODEC_ID_VP4:
        /* VP3 and VP4 share the decoder. The tag chooses its quantisation and VLC tables. */
        c->codec_tag = MKTAG('V','P','4','0');
        break;
    case AV_CODEC_ID_MPEG4: { /* whose it is: `Track::letters`. The decoder knows the mistakes of each */
        static const uint32_t makers[] = {0, MKTAG('X','V','I','D'), MKTAG('D','I','V','X'), MKTAG('M','P','4','S'),
            MKTAG('X','V','I','X'), MKTAG('U','M','P','4'), MKTAG('W','V','1','F')};
        if (bits < FF_ARRAY_ELEMS(makers)) c->codec_tag = makers[bits];
        c->bits_per_coded_sample = 0;
        break;
    }
    case AV_CODEC_ID_INTERPLAY_VIDEO: case AV_CODEC_ID_IDCIN: v->inside = 1; /* fall through */
    case AV_CODEC_ID_MSVIDEO1: case AV_CODEC_ID_MSRLE: case AV_CODEC_ID_CINEPAK: case AV_CODEC_ID_SMC: case AV_CODEC_ID_QTRLE:
    case AV_CODEC_ID_TSCC: case AV_CODEC_ID_CSCD: case AV_CODEC_ID_8BPS:
        if (bits > 8 && !v->inside) break;
        if (!(v->palette = av_mallocz(AVPALETTE_SIZE))) goto bad;
        if (!v->inside) memcpy(v->palette,extra,FFMIN(len,AVPALETTE_SIZE)), len = 0;
        for (int i=0;i<256;i++) v->palette[i] |= 0xFFu<<24;
        break;
    default: break;
    }
    if (len) {
        c->extradata = av_mallocz(len+AV_INPUT_BUFFER_PADDING_SIZE);
        if (!c->extradata) goto bad;
        memcpy(c->extradata,extra,len);
        c->extradata_size = len;
    }
    if (avcodec_open2(c,dec,NULL) >= 0) return v;
bad:
    ftv_close(v);
    return NULL;
}

int ftv_send(FTVideo *v, const uint8_t *data, int len, int64_t pts) {
    if (!v || len < 0 || len > 1048576 || (!data != !len)) return -1;
    if (len) {
        if (v->inside && *data) { /* 256 colours stand in front */
            if (len < 1+768) return -1;
            for (int i=0;i<256;i++) v->palette[i] = 0xFFu<<24 | data[1+3*i]<<16 | data[2+3*i]<<8 | data[3+3*i];
            data += 768, len -= 768;
        }
        if (v->inside) data++, len--;
        int key = 0;
        if (v->c->codec_id == AV_CODEC_ID_FLASHSV2) {
            key = *data >> 4 == 1;
            data++, len--;
        }
        if (len < 1 || av_new_packet(v->pkt,len) < 0) return -1;
        if (key) v->pkt->flags |= AV_PKT_FLAG_KEY;
        memcpy(v->pkt->data,data,len);
        v->pkt->pts = pts;
        uint8_t *colours = v->palette ? av_packet_new_side_data(v->pkt,AV_PKT_DATA_PALETTE,AVPALETTE_SIZE) : NULL;
        if (colours) memcpy(colours,v->palette,AVPALETTE_SIZE);
    }
    int rc = avcodec_send_packet(v->c,len ? v->pkt : NULL);
    av_packet_unref(v->pkt);
    if (rc == AVERROR(EAGAIN)) return 0;
    if (rc < 0) return rc;
    if (len) {
        if (v->waits == FF_ARRAY_ELEMS(v->wait)) memmove(v->wait,v->wait+1,--v->waits*sizeof *v->wait);
        v->wait[v->waits++] = pts;
    }
    return 1;
}

/* Windows Media, Real and AVI number the pictures as they are decoded, and those that look ahead come out in another order.
 * As soon as one is earlier than the one before, the earliest of the times that wait is right for each of them. */
static int64_t when(FTVideo *v, int64_t pts) {
    v->mixed |= pts < v->last;
    int at = 0;
    for (int i=0;i<v->waits;i++) if (v->mixed ? v->wait[i] < v->wait[at] : v->wait[i] == pts) at = i;
    if (v->mixed && v->waits) pts = FFMAX(v->wait[at],v->last);
    if (v->waits) memmove(v->wait+at,v->wait+at+1,(--v->waits-at)*sizeof *v->wait);
    return v->last = pts;
}

int ftv_receive(FTVideo *v, FTPicture *p) {
    if (!v || !p || v->c->bits_per_raw_sample > 8) return -1; /* small.sh: eight bits are all there is */
    AVFrame *f = v->frame;
    int rc = avcodec_receive_frame(v->c,f);
    if (rc == AVERROR(EAGAIN) || rc == AVERROR_EOF) {
        /* more than the decoder can hold: their pictures are lost */
        int most = v->c->has_b_frames+1;
        if (v->waits > most) memmove(v->wait,v->wait+v->waits-most,most*sizeof *v->wait), v->waits = most;
        return 0;
    }
    if (rc < 0) return rc;
    if (f->width > 1024 || f->height > 576 || f->width < 2 || f->height < 2) return -1; /* no points of colour in it */
    for (int i=0;i<3;i++) {
        p->plane[i] = f->data[i];
        p->stride[i] = f->linesize[i];
    }
    p->width = f->width&~1; /* the chip that shows them takes pairs */
    p->height = f->height&~1;
    p->pts = when(v,f->pts);
    p->full_range = f->color_range == AVCOL_RANGE_JPEG;
    p->bt709 = f->colorspace == AVCOL_SPC_BT709;
    return ftv_plain(&v->plain,f,p) < 0 ? -1 : 1;
}
void ftv_skip(FTVideo *v, int frames, int filter) {
    if (!v) return;
    v->c->skip_frame = frames >= 2 ? AVDISCARD_NONKEY : frames == 1 ? AVDISCARD_NONREF : AVDISCARD_DEFAULT;
    v->c->skip_loop_filter = filter >= 2 ? AVDISCARD_ALL : filter == 1 ? AVDISCARD_NONREF : AVDISCARD_DEFAULT;
}
void ftv_flush(FTVideo *v) {
    if (!v) return;
    av_frame_unref(v->frame);
    avcodec_flush_buffers(v->c);
    v->waits = 0;
    v->last = INT64_MIN;
}
