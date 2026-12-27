// SPDX-License-Identifier: GPL-3.0-only
// Divides as the ARM11 does and compares with what this processor says; on the ARM11 also both filters of rare.S with those
// of rare.h. Run by rare.sh.
#define FT_NO_DIVIDER
#include <string.h>
#ifdef __arm__
#undef __arm__
#include "rare.h"
#undef ft_rka_taps
#undef ft_bonk_taps
#define __arm__ 1
int32_t ft_rka_taps(const int32_t *c, const int32_t *s, int n);
int32_t ft_bonk_taps(const int32_t *k, int32_t *state, int n, int32_t x);
#else
#include "rare.h"
#endif

static uint32_t r = 1;
static uint32_t any(void) { return r = (r ^ r >> 15) * 1664525 + 1013904223; }
/* All sizes of numbers, and those at the ends of them */
static uint32_t sized(void) {
    uint32_t top = 31 - any() % 32, x = any() % 8;
    return x == 0 ? 1u << top : x == 1 ? (2u << top) - 1 : any() >> (31 - top);
}
/* 0: all right; otherwise which of them is wrong */
int main(void) {
    for (int i = 0; i < 3000000; i++) {
        uint32_t d = sized() | !(i % 7), n = sized();
        if (!d) d = 1;
        if (i % 5 == 0) n = d * (n / d) - (i % 2 && n >= d);
        if (ft_divide(n, d, 2) != n / d) return 1;
        if (n / d < 65536 && ft_divide(n, d, 1) != n / d) return 2;
    }
#ifdef __arm__
    static int32_t k[600], a[602], b[602];
    for (int i = 0; i < 3000; i++) {
        int n = i % 520 + 1, wide = i % 3 ? 16 : 0;
        for (int j = 0; j < n; j++) k[j] = (int32_t)any() >> wide, a[j + 1] = b[j + 1] = (int32_t)any() >> wide;
        a[0] = b[0] = a[n + 1] = b[n + 1] = 77;
        int32_t x = (int32_t)any() >> wide;
        if (ft_rka_taps(k, a + 1, n) != taps_of_rka(k, a + 1, n)) return 3;
        if (ft_bonk_taps(k + n, a + n, n, x) != taps_of_bonk(k + n, b + n, n, x) || memcmp(a, b, sizeof a)) return 4;
    }
#endif
    return 0;
}
#ifdef __arm__
void _start(void) {
    register int code asm("r0") = main();
    register int call asm("r7") = 1;
    asm volatile("svc 0" :: "r"(code), "r"(call));
    __builtin_unreachable();
}
#endif
