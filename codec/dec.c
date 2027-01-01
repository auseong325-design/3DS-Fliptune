#include "dec.h"
#include <stdlib.h>
#include <string.h>
#include <libavcodec/avcodec.h>
#include <libavutil/mem.h>
#include <opus/opus_multistream.h>
#include <libavutil/intreadwrite.h>
#include "sound_room.h"

enum { BAD = -1, NOMEM = -2, SHORT = -3, UNSUPPORTED = -4, LIMIT = 2 << 20, MOST = 131072 };

struct Dec {
    AVCodecContext *ctx;
    AVPacket *packet;
    AVFrame *frame;
    OpusDecoder *opus;
    OpusMSDecoder *multi;
    uint64_t clipped;
    int channels, rate, ended, codec, dirty, asked, align, bits, bps, extra, entered;
    opus_int32 pcm[];
};

static const char *const NAMES[] = {
    [DEC_MP3]="mp3", [DEC_AAC]="aac", [DEC_FLAC]="flac", [DEC_VORBIS]="vorbis", [DEC_ALAC]="alac", [DEC_TTA]="tta",
    [DEC_WAVPACK]="wavpack", [DEC_APE]="ape", [DEC_MPC7]="mpc7", [DEC_MPC8]="mpc8", [DEC_TAK]="tak", [DEC_AC3]="ac3",
    [DEC_EAC3]="eac3", [DEC_DTS]="dca", [DEC_AMRNB]="amrnb", [DEC_AMRWB]="amrwb", [DEC_SPEEX]="speex",
    [DEC_WMAV1]="wmav1", [DEC_WMAV2]="wmav2", [DEC_WMAPRO]="wmapro", [DEC_WMALOSSLESS]="wmalossless",
    [DEC_WMAVOICE]="wmavoice", [DEC_TRUEHD]="truehd", [DEC_MLP]="mlp", [DEC_ATRAC1]="atrac1", [DEC_ATRAC3]="atrac3",
    [DEC_ATRAC3P]="atrac3plus", [DEC_ATRAC9]="atrac9", [DEC_HCA]="hca", [DEC_XMA1]="xma1", [DEC_XMA2]="xma2",
    [DEC_ALS]="als", [DEC_SHORTEN]="shorten", [DEC_RA144]="real_144", [DEC_RA288]="real_288", [DEC_COOK]="cook",
    [DEC_SIPR]="sipr", [DEC_RALF]="ralf", [DEC_QDM2]="qdm2", [DEC_QDMC]="qdmc", [DEC_MACE3]="mace3", [DEC_MACE6]="mace6",
    [DEC_QCELP]="qcelp", [DEC_TWINVQ]="twinvq", [DEC_GSM]="gsm", [DEC_GSM_MS]="gsm_ms", [DEC_G722]="g722",
    [DEC_G723]="g723_1", [DEC_G726]="g726", [DEC_G726LE]="g726le", [DEC_G728]="g728", [DEC_G729]="g729",
    [DEC_ILBC]="ilbc", [DEC_EVRC]="evrc", [DEC_TRUESPEECH]="truespeech", [DEC_DSS]="dss_sp",
    [DEC_NELLYMOSER]="nellymoser", [DEC_SBC]="sbc", [DEC_APTX]="aptx", [DEC_APTXHD]="aptx_hd", [DEC_QOA]="qoa",
    [DEC_OSQ]="osq", [DEC_RKA]="rka", [DEC_WAVARC]="wavarc", [DEC_BONK]="bonk", [DEC_DFPWM]="dfpwm", [DEC_SIREN]="siren",
    [DEC_MSNSIREN]="msnsiren", [DEC_ACM]="interplayacm", [DEC_IMC]="imc", [DEC_IAC]="iac",
    [DEC_DSD_MSBF]="wavpack", // DSD that WavPack has packed: the bits come out as they are
};
/* DEC_ADPCM: the kind stands in the second byte of the second word before the extra data. Never change the order.
 * Behind `=` stands a whole name: sound that is found in films only. */
static const char *const ADPCM[] = {
    "ima_wav", "ms", "yamaha", "ct", "swf", "ima_dk3", "ima_dk4", "ima_xbox", "ima_oki", "sanyo", "rhetorex", "ima_citrix",
    "sbpro_2", "sbpro_3", "sbpro_4", "ima_ws", "xa", "aica", "ima_rad", "psx", "thp", "thp_le", "afc", "dtk", "ea", "ea_r1",
    "ea_r2", "ea_r3", "ea_xas", "ea_maxis_xa", "ima_ea_eacs", "ima_ea_sead", "ima_iss", "ima_apc", "ima_moflex", "mtaf",
    "vima", "adx", "ima_qt", "ima_amv", "=fastaudio", "=binkaudio_dct", "=binkaudio_rdft", "=smackaud", "=roq_dpcm",
    "=interplay_dpcm", "=xan_dpcm", "4xm", "=vmdaudio", "=dsicinaudio",
};

const char *dec_versions(void) { return "ffmpeg 9.1 / opus 1.6.1"; }

void dec_close(Dec *d) {
    if (!d) return;
    if (d->multi) opus_multistream_decoder_destroy(d->multi);
    if (d->opus) opus_decoder_destroy(d->opus);
    av_frame_free(&d->frame);
    av_packet_free(&d->packet);
    avcodec_free_context(&d->ctx);
    if (d->entered) leave(d->codec);
    free(d);
}

// FFmpeg asks here for the memory of every frame. Its loop over a packet ends only with a frame or an error, and some
// decoders keep a lack of memory to themselves: they would ask for ever, here or for the little things behind it.
// A limit below zero ends that loop. More than eight channels nobody plays, and FFmpeg trips over its own list for
// them when there is no memory.
static int buffer(AVCodecContext *c, AVFrame *f, int flags) {
    Dec *d = c->opaque;
    int many = f->ch_layout.nb_channels > 8;
    int rc = many || ++d->asked > 100 ? AVERROR(EINVAL) : avcodec_default_get_buffer2(c, f, flags);
    if (rc < 0) c->max_samples = many ? BAD : NOMEM;
    return rc;
}

// FFmpeg counts samples across all channels. A TTA block lasts 256/245 s.
// Only these two formats need larger mono/stereo blocks at high rates.
// Keep the normal ceiling for other decoders, multichannel and unrelated rates.
static int sample_limit(const Dec *d) {
    if (d->rate <= 192000 && d->channels <= 2) {
        if (d->codec == DEC_TTA) return FFMAX(MOST, (d->rate * 256 / 245) * d->channels);
        if (d->codec == DEC_WAVPACK) return FFMAX(MOST, FFMIN(d->rate, 131072) * d->channels);
    }
    return MOST;
}

static AVCodecContext *context(Dec *d, const AVCodec *c) {
    AVCodecContext *x = avcodec_alloc_context3(c);
    if (!x) return NULL;
    x->thread_count = 1;
    x->sample_rate = d->rate;
    av_channel_layout_default(&x->ch_layout, d->channels);
    x->max_samples = sample_limit(d);
    x->get_buffer2 = buffer;
    x->opaque = d;
    return x;
}

void dec_flush(Dec *d) {
    if (!d) return;
    d->ended = 0;
    if (d->multi) {
        opus_multistream_decoder_ctl(d->multi, OPUS_RESET_STATE);
    } else if (d->opus) {
        opus_decoder_ctl(d->opus, OPUS_RESET_STATE);
    } else {
        // A fresh SV7 decoder emits immediately. Its flush callback would
        // silently swallow 32 packets, even on a rewind to the beginning.
        // The speech decoders have none, and with the sound of another place
        // in their filters they can roar for seconds.
        if (d->codec == DEC_MPC7 || (d->codec >= DEC_AMRNB && d->codec <= DEC_SPEEX) || d->codec >= DEC_TRUEHD) {
            if (!d->dirty) return;
            AVCodecContext *old = d->ctx;
            d->ctx = context(d, old->codec);
            if (d->ctx) {
                d->ctx->block_align = d->align;
                d->ctx->bits_per_coded_sample = d->bits;
                d->ctx->bit_rate = d->bps;
                d->ctx->codec_tag = old->codec_tag;
                d->ctx->extradata = old->extradata;
                d->ctx->extradata_size = d->extra;
                old->extradata = NULL;
                old->extradata_size = 0;
                if (avcodec_open2(d->ctx, old->codec, NULL) < 0) avcodec_free_context(&d->ctx);
            }
            avcodec_free_context(&old);
            d->dirty = 0;
            return;
        }
        avcodec_flush_buffers(d->ctx);
        av_frame_unref(d->frame);
    }
}

uint64_t dec_clipped(const Dec *d) { return d ? d->clipped : 0; }

static int opus_open(Dec *d, const uint8_t *x, int len) {
    int rc, gain = 0, ch = d->channels;
    if (len) {
        if (len < 19 || memcmp(x, "OpusHead", 8) || x[8] > 15 || x[9] != ch) return BAD;
        gain = (int16_t)AV_RL16(x + 16);
        if (x[18] == 1) {
            if (len < 21 + ch || !x[19] || x[20] > x[19] || x[19] + x[20] > ch)
                return BAD;
            d->multi = opus_multistream_decoder_create(d->rate, ch, x[19], x[20], x+21, &rc);
            if (!d->multi) return BAD;
            return opus_multistream_decoder_ctl(d->multi, OPUS_SET_GAIN(gain));
        }
        if (x[18]) return UNSUPPORTED;
    }
    if (ch > 2) return BAD;
    d->opus = opus_decoder_create(d->rate, ch, &rc);
    if (!d->opus) return BAD;
    return opus_decoder_ctl(d->opus, OPUS_SET_GAIN(gain));
}

// Replace the potentially large Vorbis comment with a minimal empty one.
// The identification and setup packets retain their original bytes.
static int setup(AVCodecContext *ctx, int codec, const uint8_t *x, int len, int ch) {
    static const uint8_t comment[16] = {3,'v','o','r','b','i','s',[15]=1};
    const uint8_t *id = NULL;
    int prefix = 0;
    if (codec == DEC_VORBIS) {
        for (int i=0; i<3; ++i) {
            if (len < 11) return BAD;
            unsigned n = AV_RL32(x);
            x += 4;
            len -= 4;
            if (n < 7 || n > (unsigned)len || x[0] != 1+2*i || memcmp(x+1,"vorbis",6)) return BAD;
            if (!i) {
                if (n != 30 || x[11] != ch) return BAD;
                id = x;
            }
            if (i == 2) {
                if (n != (unsigned)len) return BAD;
                break;
            }
            x += n;
            len -= n;
        }
        prefix = 3 + 30 + sizeof comment;
    } else if (codec == DEC_ALAC) {
        if (len >= 36 && !memcmp(x+4,"alac",4)) { x+=12; len-=12; }
        if (len < 24 || x[9] != ch || AV_RB32(x) > 65536 || AV_RB32(x)*ch > 131072)
            return BAD;
        prefix = 12;
        len = 24;
    } else if (codec == DEC_FLAC) {
        if (len != 34 || ((x[12] >> 1) & 7)+1 != ch || AV_RB16(x+2)*ch > 131072)
            return BAD;
    } else if (codec == DEC_TTA) {
        if (len != 22 || AV_RL16(x+6) != ch || AV_RL32(x+10) != (unsigned)ctx->sample_rate ||
            (unsigned)ctx->sample_rate * 256 / 245 * ch > (unsigned)ctx->max_samples) return BAD;
    } else if (codec == DEC_TAK) {
        // The decoder wants the sample size before it has seen the first frame.
        if (len < 10) return BAD;
        ctx->bits_per_coded_sample = 8 + (AV_RL16(x+8) >> 6 & 31);
    }
    if (!len) return 0;
    uint8_t *dst = av_mallocz(prefix + len + AV_INPUT_BUFFER_PADDING_SIZE);
    if (!dst) return NOMEM;
    if (id) {
        dst[0]=2; dst[1]=30; dst[2]=sizeof comment;
        memcpy(dst+3,id,30);
        memcpy(dst+33,comment,sizeof comment);
    } else if (prefix) {
        dst[3]=36;
        memcpy(dst+4,"alac",4);
    }
    memcpy(dst+prefix,x,len);
    ctx->extradata = dst;
    ctx->extradata_size = prefix + len;
    return 0;
}

// What a call of FFmpeg gave, unless `buffer` said no meanwhile: then the rest of the packet goes too.
static int checked(Dec *d, int rc) {
    d->asked = 0;
    if (d->ctx->max_samples >= 0) return rc;
    rc = (int)d->ctx->max_samples;
    d->ctx->max_samples = sample_limit(d);
    dec_flush(d);
    return rc;
}

// Only some frames of TAK tell the format, and the decoder listens to nothing else: from the middle of a file it would be
// deaf for a second. A frame made of the file's own words tells it at once. That it holds no sound does not matter.
static void introduce(Dec *d) {
    uint8_t p[96] = {0xff, 0xa0, 2};
    int32_t none[2];
    int rate, n = FFMIN(d->ctx->extradata_size, 64);
    memcpy(p+5, d->ctx->extradata, n);
    dec_packet(d, p, n+32, none, 1, &rate);
    dec_flush(d);
}

Dec *dec_open(int codec, int rate, int channels, const uint8_t *extra, int extra_len, int *err) {
    Dec *d = NULL;
    int rc = BAD;
    if (codec < DEC_MP3 || codec > DEC_MOST || codec == 8 || rate < 1 || rate > 384000 ||
        channels < 1 || channels > 8 || extra_len < 0 || extra_len > (1 << 20) ||
        (extra_len && !extra)) goto fail;
    rc = NOMEM;
    d = calloc(1, sizeof(*d) + (codec == DEC_OPUS ? 5760 * channels * sizeof(opus_int32) : 0));
    if (!d) goto fail;
    d->codec = codec;
    d->channels = channels;
    d->rate = rate;
    if (codec == DEC_OPUS) {
        rc = opus_open(d, extra, extra_len);
        if (rc < 0) goto fail;
    } else {
        char adpcm[24] = "adpcm_";
        const char *name = codec < (int)FF_ARRAY_ELEMS(NAMES) ? NAMES[codec] : NULL;
        if (codec == DEC_ADPCM && extra_len >= 12 && extra[5] < FF_ARRAY_ELEMS(ADPCM)) {
            strcpy(adpcm+6, ADPCM[extra[5]]);
            name = adpcm[6] == '=' ? adpcm+7 : adpcm;
        }
        if (!name) { rc = UNSUPPORTED; goto fail; }
        const AVCodec *c = avcodec_find_decoder_by_name(name);
        if (!c) { rc = UNSUPPORTED; goto fail; }
        if (!enter(codec)) goto fail;
        d->entered = 1;
        d->ctx = context(d, c);
        d->packet = av_packet_alloc();
        d->frame = av_frame_alloc();
        if (!d->ctx || !d->packet || !d->frame) goto fail;
        // The file knows how many frames come before the first real one (`Stream::start`). Nothing is left out here.
        if (codec == DEC_WMAV1 || codec == DEC_WMAV2) d->ctx->flags2 |= AV_CODEC_FLAG2_SKIP_MANUAL;
        // Block-based formats need fields usually carried outside extradata.
        if (codec == DEC_APE || (codec >= DEC_WMAV1 && codec <= DEC_WMAVOICE) ||
            codec >= DEC_TRUEHD) {
            rc = BAD;
            if (extra_len < 12) goto fail;
            unsigned align = AV_RL32(extra), bits = AV_RL16(extra+6) << 16 | extra[4], bps = AV_RL32(extra+8);
            if (codec == DEC_WAVARC) { d->ctx->codec_tag = bps; bps = 0; } // which of its six ways to pack
            if (align > LIMIT || bits > 64 || bps > 100000000 ||
                (codec >= DEC_WMAV1 && codec <= DEC_WMAVOICE && !align)) goto fail;
            d->ctx->block_align = d->align = align;
            d->ctx->bits_per_coded_sample = d->bits = bits;
            d->ctx->bit_rate = d->bps = bps;
            extra += 12;
            extra_len -= 12;
        }
        rc = setup(d->ctx, codec, extra, extra_len, channels);
        if (rc < 0) goto fail;
        d->extra = d->ctx->extradata_size;
        rc = avcodec_open2(d->ctx, c, NULL);
        if (rc < 0) goto fail;
        if (codec == DEC_TAK) introduce(d);
    }
    if (err) *err = 0;
    return d;
fail:
    dec_close(d);
    if (err) *err = rc < 0 ? rc : BAD;
    return NULL;
}

static inline int32_t scale24(int32_t x) {
    if (x > 8388607) return INT32_MAX;
    if (x < -8388608) return INT32_MIN;
    return x * 256;
}

static inline int32_t scale(Dec *d, float x) {
    if (x >= 1) { ++d->clipped; return INT32_MAX; }
    if (x < -1) { ++d->clipped; return INT32_MIN; }
    return x == x ? (int32_t)(x * 2147483648.0f) : 0;
}

// Xiph order differs from AVChannelLayout. C and each surround contribute
// -3 dB. Use the same normalization on both sides to preserve the image.
static int mix(Dec *d, const AVFrame *f, int n, int fmt, int planar, int32_t *out) {
    static const char *const order[] = {
        NULL,NULL,NULL,"LCR","LRlr","LCRlr","LCRlr.","LCRlrB.","LCRlrlr."
    };
    int ch = f ? f->ch_layout.nb_channels : d->channels;
    float w[8][2], l=0, r=0;
    const void *data[8];
    const float k = 0.70710678f;
    for (int c=0; c<ch; ++c) {
        char role;
        if (f) {
            switch (av_channel_layout_channel_from_index(&f->ch_layout,c)) {
            case AV_CHAN_FRONT_LEFT: role='L'; break;
            case AV_CHAN_FRONT_RIGHT: role='R'; break;
            case AV_CHAN_FRONT_CENTER: role='C'; break;
            case AV_CHAN_BACK_CENTER: role='B'; break;
            case AV_CHAN_BACK_LEFT: case AV_CHAN_SIDE_LEFT: case AV_CHAN_FRONT_LEFT_OF_CENTER: role='l'; break;
            case AV_CHAN_BACK_RIGHT: case AV_CHAN_SIDE_RIGHT: case AV_CHAN_FRONT_RIGHT_OF_CENTER: role='r'; break;
            case AV_CHAN_LOW_FREQUENCY: role='.'; break;
            default: return UNSUPPORTED;
            }
            data[c]=f->extended_data[planar ? c : 0];
        } else {
            role=order[ch][c];
            data[c]=d->pcm;
        }
        float both = role=='C' || role=='B' ? k : 0;
        l += w[c][0] = role=='L' ? 1 : role=='l' ? k : both;
        r += w[c][1] = role=='R' ? 1 : role=='r' ? k : both;
    }
    float norm = 1.0f / (l>r ? l : r);
    for (int i=0; i<n; ++i) {
        l=r=0;
        for (int c=0; c<ch; ++c) {
            int j=planar ? i : i*ch+c;
            float x;
            if (!f) x=d->pcm[j]*0x1p-23f;
            else if (fmt==AV_SAMPLE_FMT_U8) x=(((const uint8_t *)data[c])[j]-128)*0x1p-7f;
            else if (fmt==AV_SAMPLE_FMT_S16) x=((const int16_t *)data[c])[j]*0x1p-15f;
            else if (fmt==AV_SAMPLE_FMT_S32) x=((const int32_t *)data[c])[j]*0x1p-31f;
            else x=((const float *)data[c])[j];
            l += x*w[c][0];
            r += x*w[c][1];
        }
        out[2*i]=scale(d,l*norm);
        out[2*i+1]=scale(d,r*norm);
    }
    return n;
}

static int convert(Dec *d, const AVFrame *f, int32_t *out, int cap, int *rate) {
    int n = f->nb_samples, ch = f->ch_layout.nb_channels;
    if (n < 0 || n > cap) return SHORT;
    if (ch < 1 || ch > 8 || f->sample_rate <= 0 || f->sample_rate > 768000) return UNSUPPORTED;
    const int planar = av_sample_fmt_is_planar(f->format);
    const int step = planar ? 1 : ch;
    if (d->codec == DEC_DSD_MSBF) {
        if (f->format != AV_SAMPLE_FMT_DSD) return UNSUPPORTED;
        memcpy(out, f->data[0], (size_t)n * ch);
        *rate = f->sample_rate;
        return n;
    }
    const int fmt = av_get_packed_sample_fmt(f->format);
    if (fmt!=AV_SAMPLE_FMT_U8 && fmt!=AV_SAMPLE_FMT_S16 && fmt!=AV_SAMPLE_FMT_S32 && fmt!=AV_SAMPLE_FMT_FLT) return UNSUPPORTED;
    if (ch>2) {
        int rc=mix(d,f,n,fmt,planar,out);
        if (rc>=0) *rate=f->sample_rate;
        return rc;
    }
#if defined(__arm__) && !defined(FT_SCALAR)
    // MPEG audio outputs S16P. Interleave while both channels are in cache.
    if (fmt==AV_SAMPLE_FMT_S16 && planar && ch==2) {
        const int16_t *left=(const void *)f->extended_data[0];
        const int16_t *right=(const void *)f->extended_data[1];
        int i=0;
        for (; i+1<n; i+=2) {
            uint32_t a,b;
            memcpy(&a,left+i,4);
            memcpy(&b,right+i,4);
            out[2*i]=(int32_t)(a<<16);
            out[2*i+1]=(int32_t)(b<<16);
            out[2*i+2]=(int32_t)(a&0xffff0000);
            out[2*i+3]=(int32_t)(b&0xffff0000);
        }
        if (i<n) {
            out[2*i]=left[i]*65536;
            out[2*i+1]=right[i]*65536;
        }
        *rate=f->sample_rate;
        return n;
    }
#endif
    for (int c = 0; c < 2; ++c) {
        int side = ch == 1 ? 0 : c;
        const void *p = f->extended_data[planar ? side : 0];
        int j = planar ? 0 : side;
        switch (fmt) {
        case AV_SAMPLE_FMT_U8:
            for (int i=0; i<n; ++i,j+=step) out[2*i+c] = (((const uint8_t *)p)[j]-128)*16777216;
            break;
        case AV_SAMPLE_FMT_S16:
            for (int i=0; i<n; ++i,j+=step) out[2*i+c] = ((const int16_t *)p)[j] * 65536;
            break;
        case AV_SAMPLE_FMT_S32:
            for (int i=0; i<n; ++i,j+=step) out[2*i+c] = ((const int32_t *)p)[j];
            break;
        case AV_SAMPLE_FMT_FLT:
            for (int i=0; i<n; ++i,j+=step) out[2*i+c] = scale(d,((const float *)p)[j]);
            break;
        default: return UNSUPPORTED;
        }
    }
    *rate = f->sample_rate;
    return n;
}

int dec_packet(Dec *d, const uint8_t *pkt, int len, int32_t *out, int max_frames, int *rate) {
    if (!d || !pkt || len <= 0 || len > LIMIT || !out || !rate ||
        max_frames < 1 || max_frames > INT32_MAX / 8) return BAD;
    if (d->multi) {
        int n=opus_multistream_decode24(d->multi,pkt,len,d->pcm,max_frames<5760 ? max_frames : 5760,0);
        if (n<0) return BAD;
        *rate=d->rate;
        if (d->channels>2) return mix(d,NULL,n,0,0,out);
        for (int i=0; i<n; ++i) {
            out[2*i]=scale24(d->pcm[d->channels*i]);
            out[2*i+1]=scale24(d->pcm[d->channels*i+d->channels-1]);
        }
        return n;
    }
    if (d->opus) {
        int n = opus_decoder_get_nb_samples(d->opus, pkt, len);
        if (n <= 0 || n > max_frames) return n > max_frames ? SHORT : BAD;
        opus_int32 *pcm = d->pcm;
        if (n > 5760) return BAD;
        n = opus_decode24(d->opus, pkt, len, pcm, n, 0);
        if (n < 0) return n;
        for (int i=0; i<n; ++i) {
            out[2*i] = scale24(pcm[d->channels*i]);
            out[2*i+1] = scale24(pcm[d->channels*i + d->channels-1]);
        }
        *rate = d->rate;
        return n;
    }
    if (!d->ctx) return NOMEM;
    if (d->codec == DEC_APE && (len < 12 || AV_RL32(pkt) > 1048576 || AV_RL32(pkt+4) > 3)) return BAD;
    if (d->codec == DEC_MPC7 && (len < 8 || pkt[0] > 51 || (len & 3))) return BAD;
    d->dirty = 1;
    AVPacket *p = d->packet;
    if (!p->buf || !av_buffer_is_writable(p->buf) ||
        p->buf->size < (size_t)len + AV_INPUT_BUFFER_PADDING_SIZE) {
        av_packet_unref(p);
        int rc = av_new_packet(p, len);
        if (rc < 0) return rc;
    }
    p->size = len;
    memcpy(p->data, pkt, len);
    memset(p->data + len, 0, AV_INPUT_BUFFER_PADDING_SIZE);
    int rc = checked(d, avcodec_send_packet(d->ctx, p));
    if (rc < 0) return rc;
    return dec_more(d, 0, out, max_frames, rate);
}

int dec_more(Dec *d, int end, int32_t *out, int max_frames, int *rate) {
    if (!d || !out || !rate || max_frames < 1 || max_frames > INT32_MAX / 8) return BAD;
    if (!d->ctx) return 0;
    if (end && !d->ended) {
        int rc = checked(d, avcodec_send_packet(d->ctx, NULL));
        if (rc < 0 && rc != AVERROR_EOF) return rc;
        d->ended = 1;
    }
    int rc = checked(d, avcodec_receive_frame(d->ctx, d->frame));
    if (rc == AVERROR(EAGAIN) || rc == AVERROR_EOF) return 0;
    if (rc < 0) return rc;
    rc = convert(d,d->frame, out, max_frames, rate);
    av_frame_unref(d->frame);
    return rc;
}
