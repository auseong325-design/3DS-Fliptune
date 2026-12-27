#ifndef FLIPTUNE_DEC_H
#define FLIPTUNE_DEC_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct Dec Dec;
enum {
    DEC_MP3 = 1, DEC_AAC = 2, /* 3 was AAC in whole numbers */ DEC_FLAC = 4, DEC_OPUS = 5,
    DEC_VORBIS = 6, DEC_ALAC = 7, /* 8 is PCM, decoded in Rust */
    DEC_TTA = 9, DEC_WAVPACK, DEC_APE, DEC_MPC7, DEC_MPC8, DEC_TAK, DEC_AC3,
    DEC_EAC3, DEC_DTS, DEC_AMRNB, DEC_AMRWB, DEC_SPEEX,
    DEC_DSD_LSBF_PLANAR, DEC_DSD_MSBF_PLANAR, DEC_DSD_MSBF,
    DEC_WMAV1 = 24, DEC_WMAV2, DEC_WMAPRO, DEC_WMALOSSLESS, DEC_WMAVOICE,
    /* From here on three words come before the extra data: bytes of a block, bits of a sample, bits a second */
    DEC_TRUEHD = 29, DEC_MLP, DEC_ATRAC1, DEC_ATRAC3, DEC_ATRAC3P, DEC_ATRAC9, DEC_HCA, DEC_XMA1, DEC_XMA2, DEC_ALS,
    DEC_SHORTEN, DEC_RA144, DEC_RA288, DEC_COOK, DEC_SIPR, DEC_RALF, DEC_QDM2, DEC_QDMC, DEC_MACE3, DEC_MACE6, DEC_QCELP,
    DEC_TWINVQ, DEC_GSM, DEC_GSM_MS, DEC_G722, DEC_G723, DEC_G726, DEC_G726LE, DEC_G728, DEC_G729, DEC_ILBC, DEC_EVRC,
    DEC_TRUESPEECH, DEC_DSS, /* 63 is DST, 64 computed music */
    DEC_NELLYMOSER = 65, DEC_SBC, DEC_APTX, DEC_APTXHD, DEC_QOA, DEC_OSQ, DEC_RKA, DEC_WAVARC, DEC_BONK, DEC_DFPWM,
    DEC_SIREN, DEC_MSNSIREN, DEC_ACM, DEC_ADPCM, /* 79..81 decoded in Rust */ DEC_IMC = 82, DEC_IAC, DEC_MOST = DEC_IAC
};
/* One complete access unit per call. max_frames counts stereo pairs.
 * On failure the output is untouched, but the packet may have been consumed.
 * DEC_DSD_MSBF is DSD in WavPack: a frame is a byte of each channel, one after the other. */
Dec *dec_open(int codec, int rate, int channels, const uint8_t *extra, int extra_len, int *err);
int dec_packet(Dec *d, const uint8_t *pkt, int len, int32_t *out, int max_frames, int *rate);
/* For multi-frame codecs, call after dec_packet until zero. At end of
 * stream pass end=1 until zero to retrieve delayed samples, then flush. */
int dec_more(Dec *d, int end, int32_t *out, int max_frames, int *rate);
uint64_t dec_clipped(const Dec *d);
void dec_flush(Dec *d);
void dec_close(Dec *d);
const char *dec_versions(void);
#ifdef __cplusplus
}
#endif
#endif
