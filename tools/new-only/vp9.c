// SPDX-License-Identifier: GPL-3.0-only
#define HEAP_MB 12
#include "measure.h"
#include <vpx/vpx_decoder.h>
#include <vpx/vp8dx.h>

static unsigned char packet[256 << 10];
int main(void) {
    vpx_codec_ctx_t ctx;
    vpx_codec_dec_cfg_t cfg = {1, 400, 240};
    if (vpx_codec_dec_init(&ctx, vpx_codec_vp9_dx(), &cfg, 0)) return 1;
    count_player();
    for (int frame = 0; frame < 24; ++frame) {
        unsigned len;
        if (!transfer(0, &len, 4) || !len || len > sizeof packet ||
            !transfer(0, packet, len)) return 2;
        vpx_codec_iter_t it = NULL;
        count_cook();
        if (vpx_codec_decode(&ctx, packet, len, NULL, 0)) return 3;
        vpx_image_t *im = vpx_codec_get_frame(&ctx, &it);
        count_end();
        if (!im || im->d_w != 400 || im->d_h != 240 || im->fmt != VPX_IMG_FMT_I420) return 4;
        for (int c = 0; c < 3; ++c) {
            unsigned w = c ? 200 : 400, h = c ? 120 : 240;
            for (unsigned y = 0; y < h; ++y)
                if (!transfer(1, im->planes[c] + y * im->stride[c], w)) return 5;
        }
    }
    if (vpx_codec_destroy(&ctx) || !transfer(1, &peak, 4)) return 6;
    return 0;
}
