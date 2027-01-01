// SPDX-License-Identifier: GPL-3.0-only
// Built only by verify.py. All programs and sample bytes are generated locally.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef UPSTREAM
// Link the original core as a separate ARM diagnostic. Its memory, timing
// and mixer code are independent of the player and all adapted sources.
#include "sega.h"

asm(".arm\n.global _start\n_start:\n bl main\n mov r7,#1\n svc 0\n");
static int transfer(int fd, void *p, unsigned n)
{
    while (n) {
        register int a asm("r0") = fd;
        register void *b asm("r1") = p;
        register unsigned c asm("r2") = n;
        register int op asm("r7") = fd ? 4 : 3;
        asm volatile("svc 0" : "+r"(a) : "r"(b), "r"(c), "r"(op) : "memory", "cc");
        if (a <= 0 || (unsigned)a > n) return 0;
        p = (char *)p + a;
        n -= a;
    }
    return 1;
}

static unsigned char state[10 << 20] __attribute__((aligned(32)));
static uint32_t image[8192];
static int16_t pcm[88200 * 2];

int main(void)
{
    unsigned version;
    if (!transfer(0, &version, 4) || version < 1 || version > 2 ||
        !transfer(0, image, sizeof image)) return 1;
    if (sega_init() || sega_get_state_size(version) > sizeof state) return 2;
    sega_clear_state(state, version);
    sega_enable_dsp_dynarec(state, 0);
    if (sega_upload_program(state, image, sizeof image)) return 3;
    // Do not restart the native 512-frame quantum at one-second boundaries.
    for (unsigned done = 0; done < 88200;) {
        unsigned n = 88200 - done;
        if (n > 512) n = 512;
        if (sega_execute(state, 512 * 256, pcm + done * 2, &n) < 0 || !n || n > 512) return 4;
        done += n;
    }
    return !transfer(1, pcm, sizeof pcm);
}
#else

#include "render.c"

typedef struct {
    uint8_t *data;
    uint32_t n;
    char name[33];
} file_t;

static file_t files[17];
static int count, stop, poll, opens;
static size_t live, peak;
static bool sealed;

static int fetch(void *user, const char *name, uint32_t *n)
{
    assert(!sealed);
    ++opens;
    for (int i = 0; i < count; ++i)
        if (!strcmp(files[i].name, name)) { *n = files[i].n; return i; }
    return -1;
}

static int read_file(void *user, int i, uint32_t at, void *to, uint32_t n)
{
    assert(!sealed && i >= 0 && i < count && at <= files[i].n && n <= files[i].n - at);
    memcpy(to, files[i].data + at, n);
    return 0;
}

static void *memory(void *user, void *ptr, size_t old, size_t n)
{
    assert(live >= old && (!sealed || !n));
    live = live - old + n;
    if (live > peak) peak = live;
    if (!n) { free(ptr); return NULL; }
    void *p = realloc(ptr, n);
    assert(p);
    return p;
}

static int cancel(void *user)
{
    return ++poll == stop;
}

int main(int argc, char **argv)
{
    assert(argc == 6);
    uint32_t h[5];
    assert(fread(h, sizeof(h), 1, stdin) == 1 && (h[0] == RND_SSF || h[0] == RND_DREAMCAST) && h[4] <= 16);
    count = h[4] + 1;
    for (int i = 0; i < count; ++i) {
        file_t *f = files + i;
        if (!i) {
            strcpy(f->name, RND_SELF);
            f->n = h[1];
        } else {
            assert(fread(f->name, 32, 1, stdin) == 1);
            assert(fread(&f->n, 4, 1, stdin) == 1);
        }
        f->data = malloc(f->n + 1);
        assert(f->data && fread(f->data, 1, f->n, stdin) == f->n);
    }
    int expected = atoi(argv[1]);
    unsigned song = atoi(argv[2]);
    stop = atoi(argv[3]);
    unsigned budget = atoi(argv[4]);
    uint64_t duration = strtoull(argv[5], NULL, 10);
    for (int use_self = 0; use_self <= 1; ++use_self) {
        int why = -1;
        poll = opens = 0;
        rnd_options opt = {.name = h[0] == RND_SSF ? "probe.ssf" : "probe.dsf", .open = fetch, .read = read_file, .resize = memory,
                           .budget = budget, .why = &why, .cancelled = cancel};
        rnd_t *r = rnd_open_with(h[0], use_self ? NULL : files[0].data, files[0].n, song, h[2], &opt);
        if (expected >= 0) {
            assert(!r && !live && why == expected);
            continue;
        }
        assert(r && opens == count - 1 + use_self);
        const rnd_info_t *info = rnd_info(r);
        assert(info->songs == 1 && info->frames == duration && !strcmp(info->title, "Probe") &&
               !strcmp(info->artist, "Test") && !strcmp(info->game, "Diagnostic"));
        sealed = true;
        int32_t block[2 * 193];
        if (expected == -2) {
            assert(rnd_read(r, block, 193) < 0);
        } else if (expected == -3) {
            assert(rnd_read(r, block, 1) == 1);
        } else {
            assert(duration > 2048 && duration < 500000);
            int32_t *pcm = malloc(duration * 8);
            assert(pcm);
            for (unsigned at = 0; at < duration;) {
                int want = 1 + at % 1003;
                if (at + want > duration) want = duration - at;
                assert(rnd_read(r, pcm + 2 * at, want) == want);
                at += want;
            }
            assert(!rnd_read(r, block, 1));
            uint8_t levels[DECODER_LEVELS];
            unsigned n = r->ops->levels(&r->d, levels);
            assert(n == (h[0] == RND_SSF ? 32 : 64));
            for (unsigned i = 0; i < n; i++) assert(levels[i] <= 127);
            unsigned seek[] = {duration * 2 / 3, 9, duration - 1, duration / 2 + 37, 44544, 44101, 44099, 0};
            for (size_t i = 0; i < sizeof(seek) / sizeof(*seek); i++) {
                if (seek[i] >= duration) continue;
                unsigned at = seek[i], want = duration - at < 193 ? duration - at : 193;
                int result, steps = 0;
                do {
                    result = rnd_approach(r, at, 1);
                    assert(++steps < 5000);
                } while (result == 0);
                assert(result == 1 && rnd_place(r) == at);
                assert(rnd_read(r, block, want) == (int)want && !memcmp(block, pcm + 2 * at, want * 8));
            }
            stop = poll + 1;
            assert(rnd_approach(r, duration - 1, 1) == -1);
            stop = 0;
            free(pcm);
        }
        rnd_close(r);
        assert(!live);
        sealed = false;
    }
    for (int i = 0; i < count; ++i) free(files[i].data);
    printf("%zu\n", peak);
}

#endif
