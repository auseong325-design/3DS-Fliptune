// SPDX-License-Identifier: GPL-3.0-only
// Equal temperament in Q15. Values are floor(32768 * 2^(i/divisor)).
static const uint16_t semitone[12] = {
    32768, 34716, 36780, 38967, 41285, 43740, 46340, 49096, 52015, 55108, 58385, 61857,
};
static const uint16_t fraction[128] = {
    32768, 32782, 32797, 32812, 32827, 32842, 32856, 32871, 32886, 32901, 32916, 32931,
    32945, 32960, 32975, 32990, 33005, 33020, 33035, 33050, 33065, 33080, 33094, 33109,
    33124, 33139, 33154, 33169, 33184, 33199, 33214, 33229, 33244, 33259, 33274, 33289,
    33304, 33319, 33334, 33349, 33364, 33379, 33394, 33410, 33425, 33440, 33455, 33470,
    33485, 33500, 33515, 33530, 33546, 33561, 33576, 33591, 33606, 33621, 33636, 33652,
    33667, 33682, 33697, 33712, 33728, 33743, 33758, 33773, 33789, 33804, 33819, 33834,
    33850, 33865, 33880, 33896, 33911, 33926, 33941, 33957, 33972, 33987, 34003, 34018,
    34033, 34049, 34064, 34080, 34095, 34110, 34126, 34141, 34157, 34172, 34187, 34203,
    34218, 34234, 34249, 34265, 34280, 34296, 34311, 34327, 34342, 34358, 34373, 34389,
    34404, 34420, 34435, 34451, 34466, 34482, 34497, 34513, 34528, 34544, 34560, 34575,
    34591, 34606, 34622, 34638, 34653, 34669, 34685, 34700,
};

static uint32_t note_to_pitch(const uint32_t *a)
{
    int ticks = ((int)(uint16_t)a[2] - (int)(uint16_t)a[0]) * 128 + (uint16_t)a[1] + (int16_t)a[3];
    int octave = ticks / 1536;
    int rem = ticks % 1536;
    if (rem < 0) { rem += 1536; octave--; }
    uint32_t unit = (uint32_t)semitone[rem >> 7] * fraction[rem & 127] >> 16;
    if (octave >= 2) return unit;
    if (octave < -14) return 0;
    unsigned shift = 2 - octave;
    return (unit + (1u << (shift - 1))) >> shift;
}

static uint32_t pitch_to_note(const uint32_t *a)
{
    uint32_t raw = (uint16_t)a[2];
    if (raw > 0x3fff) raw = 0x3fff;
    unsigned bit = raw ? 31u - (unsigned)__builtin_clz(raw) : 0;
    uint32_t normal = raw << (15 - bit);
    unsigned note = 11;
    while (note && semitone[note] > normal) note--;
    uint32_t ratio = normal * 32768u / semitone[note];
    unsigned lo = 0, hi = 128;
    while (lo + 1 < hi) {
        unsigned m = (lo + hi) / 2;
        if (fraction[m] <= ratio) lo = m;
        else hi = m;
    }
    unsigned fine = (uint16_t)(a[1] + lo + 1);
    unsigned key = a[0] + note + (bit - 12) * 12 + (fine >> 7);
    return (uint16_t)((key << 8) | (fine & 126));
}
