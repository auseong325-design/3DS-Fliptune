#include <string.h>
#include <stdlib.h>
#include <stdio.h>

#ifdef __arm__
// QEMU only. Extra capacity for New 3DS emulators. The renderer still enforces each format's budget.
static unsigned char heap[52<<20] __attribute__((aligned(4096)));
static unsigned used, peak, heap_limit = 8u << 20;
void *_sbrk_r(struct _reent *unused, int delta) {
    if (used + delta > heap_limit) return (void *)-1;
    void *p = heap + used;
    used += delta;
    if (used > peak) peak = used;
    return p;
}
static int io(int fd, void *p, unsigned n) {
    register int a asm("r0") = fd;
    register void *b asm("r1") = p;
    register unsigned c asm("r2") = n;
    register int op asm("r7") = fd ? 4 : 3;
    asm volatile("svc 0" : "+r"(a) : "r"(b),"r"(c),"r"(op) : "memory","cc");
    return a;
}
asm(".arm\n.global _start\n_start:\n bl main\n mov r7,#1\n svc 0\n");
#else
static unsigned peak;
static int io(int fd, void *p, unsigned n) {
    return fd ? fwrite(p,1,n,stdout) : fread(p,1,n,stdin);
}
#endif

static void transfer(int fd, void *p, unsigned n) {
    while (n) {
        int k = io(fd,p,n);
        if (k <= 0) abort();
        p = (char *)p + k;
        n -= k;
    }
}

#include "render.h"
// The files beside a song: the bank of instruments, and what stands behind the song in the input.
__asm__(".section .rodata\n.balign 4\nbank:.incbin \"../../assets/midi.bank\"\nbank_end:\n.previous\n");
extern const uint8_t bank[], bank_end[];
static uint8_t data[4<<20];
static int32_t out[2048], other[2048];
static struct { const char *name; const uint8_t *data; uint32_t size; } beside[18], *self;
static int opened, files;
static int open_beside(void *user, const char *name, uint32_t *size)
{
    for (int i = 0; i < files; i++)
        if (!strcmp(name, beside[i].name)) { opened++; *size = beside[i].size; return i; }
    return -1;
}
static int read_beside(void *user, int i, uint32_t at, void *to, uint32_t n)
{
    if (i < 0 || i >= files || at > beside[i].size || n > beside[i].size - at) abort();
    memcpy(to, beside[i].data + at, n);
    return 0;
}
static rnd_options options = {.open = open_beside, .read = read_beside};
#ifndef __arm__
#include "damage.h"
#endif

// The loudest difference between two pieces, in parts of a thousand of the loudest sample of the song
static int64_t most = 1;
static void loud(const int32_t *a, int n)
{
    for (int i = 0; i < n; i++) if (a[i] > most || -(int64_t)a[i] > most) most = a[i] < 0 ? -(int64_t)a[i] : a[i];
}
static int unlike(const int32_t *a, const int32_t *b, int n)
{
    int64_t off = 0;
    for (int i = 0; i < n; i++) {
        int64_t d = (int64_t)a[i] - b[i];
        if (d < 0) d = -d;
        if (d > off) off = d;
    }
    return off * 1000 / most;
}
// How loud a piece is, in parts of a hundred of another one
static int level(const int32_t *a, const int32_t *b, int n)
{
    int64_t x = 0, y = 0;
    for (int i = 0; i < n; i++) x += llabs((int64_t)a[i]) >> 8, y += llabs((int64_t)b[i]) >> 8;
    return y ? x * 100 / y : 100;
}
static void say(const char *text, unsigned a, unsigned b)
{
#ifndef __arm__
    fprintf(stderr, text, a, b);
#endif
}

// Input: kind, length of the song, rate, mode, number of files beside it; the song; for each file 32 bytes with the name, its
// length and its bytes. Mode 0 checks the song, n renders n blocks (for counting instructions),
// UINT32_MAX writes all Q31 stereo frames, including the last partial block, on host or ARM.
int main(void)
{
    uint32_t h[5];
    transfer(0,h,sizeof h);
#ifdef __arm__
    if (h[0] == RND_USF || h[0] == RND_DREAMCAST || h[0] == RND_PSF2) heap_limit = sizeof heap;
#endif
    if (h[1] > sizeof data || h[4] > 16) return 1;
    transfer(0,data,h[1]);
    if (h[0] == RND_XMP && h[1] >= 2 && data[0]+256u*data[1] == h[1]-2) options.name = "song.imf";
    if (h[0] == RND_GME && h[1] >= 4 && !memcmp(data,"HESM",4)) options.name = "song.hes";
    uint8_t *at = data + h[1];
    for (unsigned entry=0; entry<h[4]; ++entry) {
        uint32_t n;
        beside[files].name = (char *)at;
        transfer(0, at, 32);
        transfer(0, &n, 4);
        if (n > (size_t)(data + sizeof data - at - 32)) return 1;
        // An empty "song.ext" supplies the real ending to readers without a signature.
        if (!n && !memcmp(at,"song.",5) && memchr(at,0,32)) {
            options.name = (const char *)at;
            at += 32;
            continue;
        }
        beside[files].data = at + 32;
        beside[files++].size = n;
        transfer(0, at + 32, n);
        at += (32 + n + 3) & ~3u;
    }
    beside[files].name = "*bank";
    beside[files].data = bank;
    beside[files++].size = bank_end - bank;
    // An archive is not held in memory: the decoder reads it as a file.
    if (h[0] >= RND_SDAT) {
        beside[files].name = "*self";
        beside[files].data = data;
        self = beside + files++;
        self->size = h[1];
    }
#ifndef __arm__
    if (getenv("DAMAGE")) return damage(h, (unsigned)atoi(getenv("DAMAGE")));
#endif
    rnd_t *a = rnd_open_with(h[0],self ? NULL : data,h[1],0,h[2],&options);
    if (!a) return 2;
    const rnd_info_t *info = rnd_info(a);
    say("  %u frames, %u songs", (unsigned)info->frames, info->songs);
#ifndef __arm__
    fprintf(stderr, ", '%s' '%s' '%s'\n", info->title, info->artist, info->game);
    if (getenv("PLAY")) h[3] = UINT32_MAX;
#endif
    if (h[3] == UINT32_MAX) {
        unsigned frames = 0;
        int n;
        while ((n = rnd_read(a,out,1024)) > 0) {
            transfer(1,out,n * 8);
            frames += n;
        }
        rnd_close(a);
#ifdef __arm__
        transfer(2, (unsigned[]){peak, frames}, 8);
#endif
        return n < 0 ? 3 : 0;
    }
    if (h[3]) {
        unsigned frames = 0;
        for (int n, i=0; i<(int)h[3] && (n = rnd_read(a,out,1024)) > 0; i++) frames += n;
        if (!frames) return 3;
#ifdef __arm__
        transfer(2, (unsigned[]){peak, frames}, 8);     // for cost.py: the most memory it had
#endif
    } else {
        // Two at once, and pieces of any size
        rnd_t *b = rnd_open_with(h[0],self ? NULL : data,h[1],0,h[2],&options);
        if (!b || rnd_read(a,out,1024)!=1024 || rnd_read(b,other,17)!=17 ||
            rnd_read(b,other+34,1007)!=1007 || memcmp(out,other,sizeof out)) return 4;
        // To a place in the middle: in one go, in steps, and backwards
        uint32_t place = info->frames * 2 / 3;
        for (uint32_t k = 1024; k < place;) {
            int n = place - k > 1024 ? 1024 : place - k;
            if (rnd_read(a,other,n) != n) return 5;
            loud(other, n * 2);
            k += n;
        }
        if (most < 1 << 22) return 10;      // Silence
        int want = info->frames - place > 1024 ? 1024 : info->frames - place;
        if (rnd_read(a,out,want)!=want) return 5;
        int steps = 0, got;
        while (!(got = rnd_approach(b,place,16))) if (++steps > 100000) return 6;
        if (got < 0 || rnd_read(b,other,want)!=want) return 6;
        int first = unlike(out, other, want * 2);
        say("  after a jump %u of a hundred as loud", level(other, out, want * 2), 0);
        if (rnd_seek(a, 37) || rnd_read(a,other,64)!=64 || rnd_seek(a, place) || rnd_read(a,other,want)!=want) return 7;
        say(", off by %u and %u parts of a thousand", first, unlike(out, other, want * 2));
        say(", in %u steps%.0u\n", steps, 0);
        // To the end: exactly as long as it says
        uint64_t left = info->frames - place - want;
        while (left) {
            int n = rnd_read(a,other,1024);
            if (n <= 0 || n > 1024 || (uint32_t)n > left) return 8;
            left -= n;
        }
        if (rnd_read(a,other,1024)!=0 || rnd_seek(a, 1<<30) || rnd_read(a,other,1024)!=0) return 9;
        rnd_close(b);
    }
    transfer(1,out,sizeof out);
    rnd_close(a);
    return 0;
}
