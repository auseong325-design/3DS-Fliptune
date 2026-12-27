// SPDX-License-Identifier: GPL-3.0-only
#define HEAP_MB 64
#include "measure.h"
#include "usf/usf.h"

static int16_t pcm[65536 * 2];
int main(void) {
    unsigned id;
    if (!transfer(0, &id, 4) || id > 2) return 1;
    const unsigned step[] = {389, 601, 919};
    const unsigned divider[] = {2208, 1521, 1104};
    // Second channel uses the same phase, a double ramp, or a pulse train.
    const unsigned shape[] = {0x01408025, 0x000a8040, 0x31504000};

    // Sparse USF state with a 4 MiB system, no ROM. Our MIPS loop
    // synthesizes ramps into RAM, then submits 512 frames to the AI.
    uint32_t program[] = {
        0x3c08a450, 0x24090000 | (divider[id] - 1), 0xad090010, // DAC divider
        0x240a0000, 0x3c0b8000, 0x356b4000, 0x240c0200,
        0x254a0000 | step[id], 0x000a6c00, shape[id], 0x320effff, 0x01ae6825,
        0xad6d0000, 0x258cffff, 0x1580fff8, 0x256b0004,
        0x240f4000, 0xad0f0000, 0x240f0800, 0xad0f0004,
        0x1000ffef, 0
    };
    uint32_t section[16 + sizeof program / 4] = {
        0, 0x34365253, 8, 0, 0x23d8a6c8, 0x400000,
        8, 0x48, 1000000, 0x80001000,
        sizeof program, 0x75c + 0x1000
    };
    memcpy(section + 12, program, sizeof program);
    unsigned bytes = usf_get_state_size();
    void *state = malloc(bytes);
    if (!state) return 2;
    usf_clear(state);
    if (usf_upload_section(state, (void *)section, sizeof section)) return 3;
    int32_t rate;
    if (usf_render(state, NULL, 0, &rate) || rate <= 0 || rate > 65536) return 4;
    count_player();
    for (int i = 0; i < 2; ++i) {
        count_cook();
        if (usf_render(state, pcm, rate, NULL)) return 5;
        count_end();
        if (!transfer(1, pcm, rate * 4)) return 6;
    }
    unsigned result[] = {rate, bytes, peak};
    return !transfer(1, result, sizeof result);
}
