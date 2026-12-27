// SPDX-License-Identifier: GPL-3.0-only
// Exercise the conversion boundary without depending on a lossy encoder.
#include "dec.c"
#include <assert.h>
#include <math.h>

int main(void) {
    Dec d = {0};
    int rate=0, err;
    int32_t out[4];
    float pcm[12] = {
        1, 0, 0, 100, 0, 0,    // Front left and discarded LFE.
        0, 0, 1, 0, 0, 1       // Centre and right surround.
    };
    uint8_t *data[] = { (uint8_t *)pcm };
    AVFrame f = {
        .nb_samples=2, .sample_rate=48000, .format=AV_SAMPLE_FMT_FLT,
        .ch_layout=AV_CHANNEL_LAYOUT_5POINT1, .extended_data=data
    };
    assert(convert(&d,&f,out,2,&rate)==2 && rate==48000);
    assert(abs(out[0]-889516852)<256 && out[1]==0);
    assert(abs(out[2]-628983398)<256 && out[3]==2*out[2]);
    assert(!dec_clipped(&d));
    f.ch_layout=(AVChannelLayout)AV_CHANNEL_LAYOUT_MONO;
    pcm[0]=1.25f;
    pcm[1]=-1.25f;
    assert(convert(&d,&f,out,2,&rate)==2);
    assert(out[0]==INT32_MAX && out[1]==INT32_MAX);
    assert(out[2]==INT32_MIN && out[3]==INT32_MIN && dec_clipped(&d)==4);
    assert(scale(&d,NAN)==0 && scale(&d,-1)==INT32_MIN);
    assert(dec_clipped(&d)==4);
    uint8_t header[32]={0};
    for (int n=0; n<24; ++n) {
        assert(!dec_open(DEC_ALAC,44100,2,header,n,&err));
        assert(!dec_open(DEC_VORBIS,44100,2,header,n,&err));
        assert(!dec_open(DEC_FLAC,44100,2,header,n,&err));
        if (n) assert(!dec_open(DEC_OPUS,48000,2,header,n,&err));
    }
    return 0;
}
