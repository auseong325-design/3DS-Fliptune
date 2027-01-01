/* SPDX-License-Identifier: LGPL-2.1-or-later
 * What takes most of the time in RKA and Bonk (more.sh puts it into copies of FFmpeg's rka.c and bonk.c). */
#include <stdint.h>

/* n / d for a processor that cannot divide: the ARM11 takes about 90 steps in libgcc and 25 here. d is never 0. */
/* 2^14 / k for the middle of each piece of 64 <= k < 128 */
static const uint8_t ft_inverse[64] = {
    254, 250, 246, 242, 239, 235, 232, 229, 225, 222, 219, 217, 214, 211, 208, 206, 203, 201, 198, 196, 193, 191,
    189, 187, 185, 183, 181, 179, 177, 175, 173, 171, 169, 168, 166, 164, 163, 161, 159, 158, 156, 155, 153, 152,
    151, 149, 148, 146, 145, 144, 143, 141, 140, 139, 138, 137, 135, 134, 133, 132, 131, 130, 129, 128};
static inline uint32_t ft_high(uint32_t a, uint32_t b) { return (uint64_t)a * b >> 32; }
/* `steps`: 2 for every quotient, 1 for those below 2^16 */
static inline uint32_t ft_divide(uint32_t n, uint32_t d, int steps) {
#if defined(__arm__) || defined(FT_NO_DIVIDER)
    int up = __builtin_clz(d);
    uint32_t m = d << up, x = (uint32_t)ft_inverse[(m >> 25) - 64] << 24, q;
    /* Newton: 2^63 / m, twice as many right bits each time and never too much */
    while (steps--) x = ft_high(x, ~ft_high(m, x)) << 1;
    q = ft_high(n, x) >> (31 - up);
    for (n -= q * d; n >= d; n -= d) q++;
    return q;
#else
    (void)steps;
    return n / d;
#endif
}

/* The sum of c[i] * s[i] */
int32_t ft_rka_taps(const int32_t *c, const int32_t *s, int n);
/* Through a lattice from its far end: n more taps lie below k and state, x is what comes in, and each state moves one up. */
_Static_assert(sizeof(int) == sizeof(int32_t), "Bonk taps use 32-bit int arrays");
int32_t ft_bonk_taps(const int *k, int *state, int n, int32_t x);
#ifndef __arm__
static inline int32_t taps_of_rka(const int32_t *c, const int32_t *s, int n) {
    uint32_t sum = 0;
    for (int i = 0; i < n; i++) sum += (uint32_t)c[i] * s[i];
    return sum;
}
static inline int32_t taps_of_bonk(const int *k, int *state, int n, int32_t x) {
    while (n--) {
        uint32_t by = *--k, was = *--state;
        int32_t down = by * was, up;
        x = x - (uint32_t)(down >> 10) + (down >> 31);
        up = by * x;
        state[1] = was + (up >> 10) - (up >> 31);
    }
    return x;
}
#define ft_rka_taps taps_of_rka
#define ft_bonk_taps taps_of_bonk
#endif
