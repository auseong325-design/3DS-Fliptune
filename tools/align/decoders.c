/* SPDX-License-Identifier: GPL-3.0-only */
/* One FPK1 file of packets (codec/clips) on stdin, through the decoders as they are linked into the player: once as it is, then ROUNDS
 * packets cut short and damaged. Numbers are as on the console: nearest, tiny ones are 0. QEMU ends it with a bus error where ARM11
 * would stop. The packets lie at multiples of eight, as in the ring of the player, the sound at an odd multiple of four. FRESH fills
 * the memory before the first use; the sum of all sound goes to stdout and must be the same with whatever lay there. */
#include "dec.h"
#include <stdlib.h>
#include <string.h>

static unsigned char heap[24 << 20] __attribute__((aligned(4096)));
static unsigned used;
void *_sbrk_r(struct _reent *r, int more)
{
    (void)r;
    if (used + more > sizeof heap) return (void *)-1;
    used += more;
    return heap + used - more;
}
static int call(int what, int a, void *b, unsigned c)
{
    register int r0 __asm__("r0") = a;
    register void *r1 __asm__("r1") = b;
    register unsigned r2 __asm__("r2") = c;
    register int r7 __asm__("r7") = what;
    __asm__ volatile("svc 0" : "+r"(r0) : "r"(r1), "r"(r2), "r"(r7) : "memory", "cc");
    return r0;
}
__asm__(".arm\n.global _start\n_start:\n bl main\n mov r7, #1\n svc 0\n");
static void need(void *to, unsigned n)
{
    for (unsigned got = 0; got < n;) {
        int k = call(3, 0, (char *)to + got, n - got);
        if (k <= 0) call(1, 9, NULL, 0);
        got += k;
    }
}
static unsigned seed = 17;
static unsigned pick(unsigned n)
{
    seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
    return seed % n;
}
enum { CAP = 65536, MOST = 256 };
static int32_t room[2 * CAP + 2] __attribute__((aligned(8))), *const out = room + 1;
static unsigned sum = 2166136261u;
static int heard(int n)
{
    sum = (sum ^ (unsigned)n) * 16777619u;
    for (int i = 0; i < 2 * n; i++) sum = (sum ^ (unsigned)out[i]) * 16777619u;
    return n;
}
static uint8_t *packet[MOST];
int main(void)
{
    unsigned h[8], size[MOST];
    int err, rate = 0;
    __asm__ volatile("vmsr fpscr, %0" :: "r"(0x03000000));
    memset(heap, FRESH, sizeof heap);
    need(h, sizeof h);
    if (memcmp(h, "FPK1", 4) || h[7] > 1 << 20 || !h[4]) return 1;
    uint8_t *extra = malloc((h[7] + 3) & ~3u);
    need(extra, (h[7] + 3) & ~3u);
    Dec *d = dec_open(h[1], h[2], h[3], extra, h[7], &err);
    if (!d) return 2;
    unsigned n = h[4] < MOST ? h[4] : MOST;
    for (unsigned i = 0; i < n; i++) {
        need(&size[i], 4);
        if (!size[i] || size[i] > 1 << 20 || !(packet[i] = malloc(size[i]))) return 3;
        need(packet[i], size[i]);
        if (heard(dec_packet(d, packet[i], size[i], out, CAP, &rate)) < 0) return 4;
        while (h[1] >= DEC_TTA && heard(dec_more(d, 0, out, CAP, &rate)) > 0) {}
    }
    for (unsigned i = 0; i < ROUNDS; i++) {
        unsigned k = pick(n), len = i & 1 ? 1 + pick(size[k]) : size[k];
        uint8_t *p = malloc(len);
        if (!p) return 5;
        memcpy(p, packet[k], len);
        p[pick(len)] ^= 1u << pick(8);
        if (i % 4 == 3) memset(p + pick(len), pick(256), 1);
        heard(dec_packet(d, p, len, out, i % 17 ? CAP : 1, &rate));
        free(p);
        if (i % 8 == 0) dec_flush(d);
    }
    dec_close(d);
    call(4, 1, &sum, sizeof sum);
    unsigned mode;
    __asm__ volatile("vmrs %0, fpscr" : "=r"(mode));
    return (mode & 0x03F70000) == 0x03000000 ? 0 : 6;      /* nobody has left other rules behind */
}
