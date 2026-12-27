// SPDX-License-Identifier: GPL-3.0-only
// ARMv6, little endian. Two signed halfword products per SMLAD.
#include <stddef.h>
#include <stdint.h>

static inline unsigned taps(const int16_t *f) {
    return (uint16_t)f[0] | ((unsigned)(uint16_t)f[2] << 16);
}

static inline int four(const uint8_t *p, unsigned even, unsigned odd, int sum) {
    unsigned bytes, a, b;
    // A normal LDR may read an unaligned motion-compensation window.
    asm("ldr %0, [%1]" : "=r"(bytes) : "r"(p) : "memory");
    asm("uxtb16 %0, %1" : "=r"(a) : "r"(bytes));
    asm("uxtb16 %0, %1, ror #8" : "=r"(b) : "r"(bytes));
    asm("smlad %0, %1, %2, %3" : "=r"(sum) : "r"(a), "r"(even), "r"(sum));
    asm("smlad %0, %1, %2, %3" : "=r"(sum) : "r"(b), "r"(odd), "r"(sum));
    return sum;
}

static void horizontal8(const uint8_t *src, ptrdiff_t pitch, uint8_t *dst,
                        ptrdiff_t stride, const int16_t *f, int w, int h) {
    const unsigned a = taps(f), b = taps(f+1), c = taps(f+4), d = taps(f+5);
    for (int y = 0; y < h; ++y) {
        for (int x = 0; x < w; ++x) {
            int sum = four(src+x, a, b, 64);
            sum = four(src+x+4, c, d, sum);
            asm("usat %0, #8, %1, asr #7" : "=r"(sum) : "r"(sum));
            dst[x] = sum;
        }
        src += pitch;
        dst += stride;
    }
}
