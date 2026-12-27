// SPDX-License-Identifier: GPL-3.0-only
// Standalone ARM11 trial under qemu-arm. Mark only the work being timed.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

asm(".arm\n.global _start\n_start:\n bl main\n mov r7,#1\n svc 0\n");
#define MARK(name) __attribute__((noinline, noclone)) void count_##name(void) { \
    asm volatile("nop" ::: "memory"); \
}
MARK(player)
MARK(cook)
MARK(end)

static int transfer(int fd, void *p, unsigned n) {
    while (n) {
        register int a asm("r0") = fd;
        register void *b asm("r1") = p;
        register unsigned c asm("r2") = n;
        register int op asm("r7") = fd ? 4 : 3;
        asm volatile("svc 0" : "+r"(a) : "r"(b), "r"(c), "r"(op) : "memory", "cc");
        if (a <= 0 || (unsigned)a > n) return 0;
        n -= a;
        p = (char *)p + a;
    }
    return 1;
}

#ifdef HEAP_MB
static unsigned char heap[HEAP_MB << 20] __attribute__((aligned(4096)));
static unsigned used, peak;
void *_sbrk_r(struct _reent *unused, int delta) {
    if (used + delta > sizeof heap) return (void *)-1;
    void *p = heap + used;
    used += delta;
    if (peak < used) peak = used;
    return p;
}
#endif
