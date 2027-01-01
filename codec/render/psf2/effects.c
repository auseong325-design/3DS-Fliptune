// SPDX-License-Identifier: GPL-3.0-only
// SPU2 effects work area in sound RAM. The two channels are clocked on
// alternating output samples. Units of the address registers are words.
#include "state.h"

enum { SAME, SAME_IN, CROSS, CROSS_IN, COMB_A, COMB_B, COMB_C, COMB_D, APF_1, APF_2, FB_1, FB_2 };

static inline int32_t limited(int32_t value)
{
    return value < -32768 ? -32768 : value > 32767 ? 32767 : value;
}

static inline uint32_t words(const uint16_t *r, unsigned reg)
{
    return (uint32_t)r[reg/2] << 16 | r[reg/2 + 1];
}

static bool prepare(p2_t *s, p2_room *room, const uint16_t *r)
{
    uint32_t base = words(r, 0x2e0), end = ((uint32_t)r[0x33c/2] + 1) * 65536;
    if (base >= end || end > P2_SRAM / 2) return p2_unsupported(s, "invalid SPU2 effects area");
    room->base = base;
    room->size = end - base;
    room->cursor = (uint32_t)((s->m.samples >> 1) % room->size);
    room->head = s->m.samples & 63;
    static const uint16_t reg[] = {0x2ec, 0x304, 0x30c, 0x324, 0x2f4, 0x2fc, 0x314, 0x31c, 0x32c, 0x334};
    for (unsigned k = 0; k < 2; k++) {
        uint32_t *t = room->taps[k];
        for (unsigned i = 0; i < sizeof(reg)/sizeof(*reg); i++) {
            uint32_t p = words(r, reg[i] + 4 * (i == CROSS_IN ? k ^ 1 : k));
            if (p >= P2_SRAM / 2) return p2_unsupported(s, "invalid SPU2 reverb tap");
            t[i] = p % room->size;
        }
        for (unsigned i = 0; i < 2; i++) {
            uint32_t delay = words(r, 0x2e4 + 4 * i) % room->size;
            t[FB_1 + i] = (t[APF_1 + i] + room->size - delay) % room->size;
        }
    }
    room->prepared = true;
    return true;
}

// Symmetric 39-tap half-band response, shared with the original SPU's FIR.
// The centre coefficient and all ten mirrored non-zero pairs fit in s32.
static inline int32_t filter(const int16_t *x, unsigned pos)
{
    static const int16_t coef[10] = {-1, 2, -10, 35, -103, 266, -616, 1332, -2960, 10246};
    int32_t v = x[(pos - 19) & 63] * 16384;
    for (unsigned i = 0; i < 10; i++)
        v += coef[i] * (x[(pos - 2*i) & 63] + x[(pos + 2*i - 38) & 63]);
    return v;
}

static inline uint32_t index_of(const p2_room *room, unsigned ch, unsigned tap)
{
    uint32_t i = room->cursor + room->taps[ch][tap];
    return i < room->size ? i : i - room->size;
}

static int32_t feedback(p2_room *room, int16_t *ram, const int16_t *gain,
                        unsigned ch, int32_t input, bool enabled)
{
    if (enabled) for (unsigned tap = SAME; tap <= CROSS; tap += 2) {
        uint32_t dest = index_of(room, ch, tap), src = index_of(room, ch, tap + 1);
        int32_t prior = ram[dest ? dest - 1 : room->size - 1];
        int32_t delta = limited(input + (ram[src] * gain[5] >> 15) - prior);
        ram[dest] = (int16_t)limited(prior + (delta * gain[0] >> 15));
    }
    int32_t sum = 0;
    for (unsigned j = 0; j < 4; j++) sum += ram[index_of(room, ch, COMB_A + j)] * gain[1 + j] >> 15;
    sum = limited(sum);
    for (unsigned j = 0; j < 2; j++) {
        int32_t delayed = ram[index_of(room, ch, FB_1 + j)];
        int32_t y = limited(sum - (delayed * gain[6 + j] >> 15));
        if (enabled) ram[index_of(room, ch, APF_1 + j)] = (int16_t)y;
        sum = limited(delayed + (y * gain[6 + j] >> 15));
    }
    return sum;
}

bool p2_effect(p2_t *s, unsigned k, int32_t *dry, const int32_t *wet, unsigned n)
{
    p2_spu *spu = &s->m.spu;
    p2_room *room = &spu->core[k].room;
    const uint16_t *r = spu->io + k * 0x200;
    if (!room->prepared && !prepare(s, room, r)) return false;
    const int16_t *v = (const int16_t *)spu->io + (0x764 + 40 * k) / 2;
    const int16_t *gain = v + 8;
    bool enabled = r[0x19a/2] & 0x80;
    int16_t *ram = (int16_t *)s->sound + room->base;
    for (unsigned i = 0; i < n; i++) {
        unsigned pos = room->head, ch = pos & 1;
        room->input[0][pos] = (int16_t)(wet[i*2] >> 16);
        room->input[1][pos] = (int16_t)(wet[i*2+1] >> 16);
        int32_t input = limited(filter(room->input[ch], pos) >> 15);
        input = input * gain[8 + ch] >> 15;
        room->output[ch][pos] = (int16_t)feedback(room, ram, gain, ch, input, enabled);
        room->output[ch ^ 1][pos] = 0;
        for (unsigned j = 0; j < 2; j++) {
            // The half-rate stream has zeroes at alternating positions.
            // On the opposite phase only the centre tap contributes.
            int32_t f = j == ch ? limited(filter(room->output[j], pos) >> 14)
                                : room->output[j][(pos - 19) & 63];
            int64_t sum = (int64_t)dry[2*i+j] + (int64_t)f * v[j] * 2;
            dry[2*i+j] = sum > INT32_MAX ? INT32_MAX : sum < INT32_MIN ? INT32_MIN : (int32_t)sum;
        }
        if (ch && ++room->cursor >= room->size) room->cursor = 0;
        room->head = (pos + 1) & 63;
    }
    return true;
}

// Register settings from the project SPU test driver (test_psf.py, ROOMS).
static const uint16_t room_settings[32] = {
    0x007d, 0x005b, 0x6d80, 0x54b8, 0xbed0, 0x0000, 0x0000, 0xba80,
    0x5800, 0x5300, 0x04d6, 0x0333, 0x03f0, 0x0227, 0x0374, 0x01ef,
    0x0334, 0x01b5, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000,
    0x0000, 0x0000, 0x01b4, 0x0136, 0x00b8, 0x005c, 0x8000, 0x8000,
};
static const uint16_t studio_settings[32] = {
    0x0033, 0x0025, 0x70f0, 0x4fa8, 0xbce0, 0x4410, 0xc0f0, 0x9c00,
    0x5280, 0x4ec0, 0x03e4, 0x031b, 0x03a4, 0x02af, 0x0372, 0x0266,
    0x031c, 0x025d, 0x025c, 0x018e, 0x022f, 0x0135, 0x01d2, 0x00b7,
    0x018f, 0x00b5, 0x00b4, 0x0080, 0x004c, 0x0026, 0x8000, 0x8000,
};
static const uint16_t hall_settings[32] = {
    0x01a5, 0x0139, 0x6000, 0x5000, 0x4c00, 0xb800, 0xbc00, 0xc000,
    0x6000, 0x5c00, 0x15ba, 0x11bb, 0x14c2, 0x10bd, 0x11bc, 0x0dc1,
    0x11c0, 0x0dc3, 0x0dc0, 0x09c1, 0x0bc4, 0x07c1, 0x0a00, 0x06cd,
    0x09c2, 0x05c1, 0x05c0, 0x041a, 0x0274, 0x013a, 0x8000, 0x8000,
};

static void tap(uint16_t *r, unsigned reg, uint32_t words)
{
    r[reg/2] = words >> 16;
    r[reg/2 + 1] = (uint16_t)words;
}

uint32_t p2_preset(p2_t *s, unsigned id, const uint32_t *a)
{
    // Work area sizes are in bytes. The IOP presents delays in groups of
    // four words, while the SPU2 registers count individual 16-bit words.
    static const uint32_t sizes[] = {16, 0x26c0, 0x1f40, 0x4840, 0x6fe0, 0xade0, 0xf6c0, 0x18040, 0x18040, 0x3c00};
    unsigned k = a[0];
    if (k > 1 || (id != 25 && !a[1])) return p2_bad(s);
    p2_spu *spu = &s->m.spu;
    p2_core *core = &spu->core[k];
    uint16_t *r = spu->io + k * 0x200, *vol = spu->io + (0x764 + k * 40) / 2;
    uint8_t *arg = id == 25 ? NULL : p2_ram(s, a[1], 20);
    if (s->m.bad) return 0;
    if (id == 24) { memcpy(arg, core->effect, 20); p2_put(arg, k); return 0; }
    uint32_t raw = id == 25 ? a[2] : p2_w(arg + 4), mode = raw & ~0x100u;
    if (mode >= sizeof(sizes)/sizeof(*sizes)) return p2_unsupported(s, "invalid libsd effect mode");
    uint32_t end = ((uint32_t)r[0x33c/2] + 1) * 0x20000, size = sizes[mode];
    if (end > P2_SRAM || size > end) return p2_bad(s);
    if (id == 25 || (raw & 0x100)) {
        if (!p2_charge(s, size)) return 0;
        memset(s->sound + end - size, 0, size);
        if (id == 25) return 0;
    }
    uint16_t line[32] = {0};
    const uint16_t *settings = line;
    switch (mode) {
    case 0: break;
    case 1: settings = room_settings; break;
    case 2: settings = studio_settings; break;
    case 5: settings = hall_settings; break;
    case 7: case 8: {
        uint32_t ticks = p2_w(arg + 12), gain = p2_w(arg + 16);
        if (ticks > 255 || gain > 255) return p2_unsupported(s, "libsd delay parameters");
        uint32_t delay = (ticks + 1) * 32;
        line[0] = line[1] = 3;
        line[2] = line[3] = 32767;
        line[7] = (uint16_t)(gain * 258);
        line[10] = 2 * delay - 3;
        line[11] = delay - 3;
        line[12] = line[16] = delay + 9;
        line[13] = line[17] = 9;
        // The other reflection path is not mixed into the delay return.
        line[18] = line[19] = 8191;
        line[26] = delay + 8;
        line[27] = delay + 4;
        line[28] = 8;
        line[29] = 4;
        line[30] = line[31] = 0x8000;
        break;
    }
    default: return p2_unsupported(s, "unavailable libsd reverb preset");
    }
    memcpy(core->effect, arg, 20);
    p2_put(core->effect, k);
    tap(r, 0x2e0, (end - size) / 2);
    for (unsigned i = 0; i < 2; i++) tap(r, 0x2e4 + 4 * i, (uint32_t)settings[i] * 4);
    for (unsigned i = 0; i < 8; i++) vol[8+i] = settings[2+i];
    for (unsigned i = 0; i < 20; i++) tap(r, 0x2ec + 4 * i, (uint32_t)settings[10+i] * 4);
    for (unsigned i = 0; i < 2; i++) {
        vol[i] = p2_h(arg + 8 + 2*i);
        vol[16+i] = settings[30+i];
    }
    memset(&core->room, 0, sizeof(core->room));
    return 0;
}
