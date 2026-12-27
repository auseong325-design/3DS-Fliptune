// SPDX-License-Identifier: MIT
/* Damaged pictures without end: a film that examples/packets.rs has taken apart goes through the decoder in short pieces, each
 * with other damage. Only for the library of `build.sh asan`, where every wrong access is an end.
 *
 *   damage SECONDS FIRST < PACKETS      rounds from number FIRST on; the last line says how many
 *
 * The number of a round that ends badly stands in the last line of the errors; `damage 0 NUMBER` runs that one alone. */
#include "video.h"
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

void __asan_set_death_callback(void (*)(void));

typedef struct {
    int64_t pts;
    uint8_t *data;
    unsigned len;
} Packet;
static uint8_t *all;
static size_t size;
static Packet *packet;
static unsigned packets, codec, width, height, extra;
static uint32_t round_, state;

static uint32_t any(uint32_t below) {
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return below ? (uint32_t)((uint64_t)state * below >> 32) : 0;
}
static void number(void) { dprintf(2, "round %u\n", round_); }
static void hangs(int unused) {
    (void)unused;
    dprintf(2, "no end\n");
    abort();
}
/* `ft_room` was asked for more than video.c has said */
static void gives_up(int s) {
    dprintf(2, "given up in ");
    number();
    signal(s, SIG_DFL);
}
static uint32_t word(size_t at) {
    uint32_t v;
    if (at + 4 > size) exit(1);
    memcpy(&v, all + at, 4);
    return v;
}
static void take_apart(void) {
    size_t room = 1 << 20;
    all = malloc(room);
    for (size_t n; (n = fread(all + size, 1, room - size, stdin)) > 0;)
        if ((size += n) == room) all = realloc(all, room *= 2);
    codec = word(0), width = word(4), height = word(8), extra = word(12);
    size_t at = 16 + extra;
    packet = malloc((size / 12 + 1) * sizeof *packet);
    while (at + 12 <= size) {
        Packet p = {.len = word(at), .data = all + at + 12};
        memcpy(&p.pts, all + at + 4, 8);
        if (!p.len || p.len > size - at - 12) break;
        packet[packets++] = p;
        at += 12 + p.len;
    }
    if (!packets) exit(1);
}
/* A copy that ends where its memory ends */
static uint8_t *copy(const uint8_t *from, unsigned len) {
    uint8_t *p = malloc(len ? len : 1);
    memcpy(p, from, len);
    return p;
}
static unsigned harm(uint8_t *p, unsigned len) {
    if (!len) return len;
    unsigned head = len < 24 ? len : 24, at = any(len), n = 1 + any(len - at);
    switch (any(8)) {
    case 0: return 1 + any(len);                                                   /* cut off */
    case 1: memset(p + at, any(2) ? 0 : 255, n); break;
    case 2: while (n--) p[at + n] = any(256); break;
    case 3: memmove(p + at, p + any(len - n + 1), n); break;                       /* another piece of itself */
    case 4: for (n = 1 + any(3); n--;) p[any(head)] = any(256); break;             /* sizes and kinds stand in front */
    case 5: for (n = 1 + any(4); n--;) p[any(head)] ^= 1u << any(8); break;
    default: for (n = 1 + any(12); n--;) p[any(len)] ^= 1u << any(8); break;
    }
    return len;
}
static void look(FTVideo *v) {
    FTPicture p;
    static volatile unsigned sum;
    while (ftv_receive(v, &p) > 0) {
        if (p.width < 1 || p.height < 1 || p.width > 8192 || p.height > 8192) abort();
        for (int i = 0; i < 3; i++)
            for (int y = 0, w = p.width >> (i != 0); y < p.height >> (i != 0); y++) {
                const uint8_t *row = p.plane[i] + (ptrdiff_t)p.stride[i] * y;
                /* both ends of each eight bytes: the checker keeps its books for eight at a time */
                for (int x = 0; x < w; x += 8) sum += row[x];
                sum += row[w - 1];
            }
    }
}
static void go(void) {
    state = round_ * 2654435761u | 1;
    alarm(60);
    uint8_t *ex = copy(all + 16, extra);
    unsigned len = extra, kind = codec, w = width, h = height, bad = 1 + any(4);
    if (!any(5)) len = harm(ex, len);
    if (!any(6)) kind ^= 1u << 16;                                                 /* half its size, or not */
    if (!any(12)) w = 1 + any(any(2) ? 1024 : 64), h = 1 + any(any(2) ? 768 : 64);  /* the container does not tell the truth */
    FTVideo *v = ftv_open(kind, w, h, ex, len);
    free(ex);
    if (!v) return;
    /* from the beginning, as most need it, or from the middle, as after a jump */
    unsigned at = any(3) ? 0 : any(packets), n = 4 + any(28);
    for (; n-- && at < packets; at++) {
        if (!any(16)) at = any(packets);
        Packet *p = packet + at;
        uint8_t *d = copy(p->data, p->len);
        unsigned l = any(bad) ? p->len : harm(d, p->len);
        if (!any(24)) ftv_flush(v);
        if (!any(24)) ftv_skip(v, any(3), any(3));
        if (!ftv_send(v, d, l, p->pts)) {
            look(v);
            ftv_send(v, d, l, p->pts);
        }
        free(d);
        look(v);
    }
    ftv_send(v, NULL, 0, 0);
    look(v);
    ftv_close(v);
}
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    take_apart();
    __asan_set_death_callback(number);
    signal(SIGALRM, hangs);
    signal(SIGABRT, gives_up);
    const time_t end = time(NULL) + atoi(argv[1]);
    const uint32_t first = strtoul(argv[2], NULL, 10);
    round_ = first;
    do go(); while (round_++, time(NULL) < end);
    printf("%u rounds\n", round_ - first);
    return 0;
}
