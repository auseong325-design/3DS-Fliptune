// SPDX-License-Identifier: GPL-3.0-only
#include "measure.h"
#include "sega.h"

static unsigned char state[10 << 20] __attribute__((aligned(32)));
static int16_t pcm[44100 * 2];
static uint32_t image[8192];

int main(void) {
    unsigned version;
    if (!transfer(0, &version, 4) || version < 1 || version > 2 ||
        !transfer(0, image, sizeof image)) return 1;
    if (sega_init() || sega_get_state_size(version) > sizeof state) return 2;
    sega_clear_state(state, version);
    sega_enable_dsp_dynarec(state, 0);
    if (sega_upload_program(state, image, sizeof image)) return 3;
    count_player();
    for (int second = 0; second < 2; ++second) {
        count_cook();
        unsigned done = 0;
        while (done < 44100) {
            unsigned n = 44100 - done;
            if (n > 512) n = 512;
            if (sega_execute(state, 512 * 256, pcm + done * 2, &n) < 0 ||
                n == 0 || n > 512) return 4;
            done += n;
        }
        count_end();
        if (!transfer(1, pcm, sizeof pcm)) return 5;
    }
    return 0;
}
