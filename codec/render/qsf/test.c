// SPDX-License-Identifier: GPL-3.0-only
// Built only by verify.py. All programs and sample bytes are generated locally.
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef UPSTREAM
// Independent single-instruction runner. Link the original, pinned sources
// unchanged. Only accepts verify.py's uncompressed, generated vectors.
#include <z80.h>
#include <qsound.h>

static struct qsound_chip chip;
static uint8_t program[0x48000], ram[65536], samples[1 << 24];
static unsigned page;

static uint8_t read8(void *context, uint16_t addr)
{
    (void)context;
    if (addr < 32768) return program[addr];
    if (addr < 49152) return program[addr + 16384 * page];
    if (addr == 0xd007) return qsound_r(&chip);
    return ram[addr];
}

static void write8(void *context, uint16_t addr, uint8_t v)
{
    (void)context;
    if (addr >= 0xd000 && addr <= 0xd002) qsound_w(&chip, addr - 0xd000, v);
    else if (addr == 0xd003) page = v & 15;
    else if (addr >= 49152) ram[addr] = v;
}

int main(void)
{
    uint32_t h[4];
    assert(fread(h, sizeof(h), 1, stdin) == 1);
    assert(h[0] <= sizeof(program) && h[1] <= sizeof(samples) && h[2] <= sizeof(samples) - h[1]);
    assert(fread(program, 1, h[0], stdin) == h[0]);
    assert(fread(samples + h[1], 1, h[2], stdin) == h[2]);
    assert(qsound_start(&chip, 60000000) == 24038);
    chip.rom_data = samples;
    chip.rom_mask = sizeof(samples) - 1;
    z80 cpu;
    z80_init(&cpu);
    cpu.read_byte = read8;
    cpu.write_byte = write8;
    unsigned next_irq = 32000;
    for (unsigned frame = 1; frame <= h[3]; frame++) {
        while (cpu.cyc < (uint64_t)frame * 8000000 / 24038) {
            // Original core checks interrupt requests at the end of the instruction.
            // The IRQ probes are always in HALT when each interrupt arrives.
            if (cpu.halted && cpu.cyc + 4 >= next_irq) {
                z80_gen_int(&cpu, 0xff);
                next_irq += 32000;
            }
            z80_step(&cpu);
        }
        int16_t a, b, *out[] = {&a, &b};
        qsound_stream_update(&chip, out, 1);
        int32_t pcm[] = {a * 65536, b * 65536};
        assert(fwrite(pcm, sizeof(pcm), 1, stdout) == 1);
    }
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
    assert(fread(h, sizeof(h), 1, stdin) == 1 && h[0] == RND_QSF && h[4] <= 16);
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
        rnd_options opt = {.name = "probe.qsf", .open = fetch, .read = read_file, .resize = memory,
                           .budget = budget, .why = &why, .cancelled = cancel};
        rnd_t *r = rnd_open_with(RND_QSF, use_self ? NULL : files[0].data, files[0].n, song, h[2], &opt);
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
            assert(r->ops->levels(&r->d, levels) == 19);
            for (int i = 0; i < 19; i++) assert(levels[i] <= 127);
            unsigned seek[] = {duration * 2 / 3, 9, duration - 1, duration / 2 + 37, 0};
            for (size_t i = 0; i < sizeof(seek) / sizeof(*seek); i++) {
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
