// SPDX-License-Identifier: GPL-3.0-only
// Standalone host test. No external files or recorded audio.
// From codec/render, set OUT to a temporary directory and use:
// gcc -I. -include alloc.h -std=gnu11 -fwrapv -O1 -g render.c load.c tags.c sjis.c sdat/*.c -lz -lm -o "$OUT/ssar"
#include "formats.h"
#include "render.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

const decoder_ops_t xmp_ops, midi_ops, gme_ops, vgm_ops, sid_ops, stream_ops, gsf_ops, psf_ops, usf_ops,
                    hively_ops, hippel_ops, tfmx_ops, atari_ops;

static void put(uint8_t *p, unsigned v)
{
    for (int i = 0; i < 4; i++) p[i] = v >> (8 * i);
}

static void header(uint8_t *p, const char *type, unsigned n)
{
    memcpy(p, type, 4);
    put(p + 4, 0x0100feff);
    put(p + 8, n);
    put(p + 12, 0x10010);
    memcpy(p + 16, "DATA", 4);
    put(p + 20, n - 16);
}

static uint8_t bank[74], wave[0x14c], set[78], seq[32], archive[0x500];
static const uint8_t pulse[] = {60, 127, 8, 0xff};
static const uint8_t quiet[] = {0xc1, 40, 0x94, 0, 0, 0}; // Jump to the shared command before our entry

static void fixtures(void)
{
    header(set, "SSAR", sizeof(set));
    put(set + 24, 68);
    put(set + 28, 3);
    put(set + 44, UINT32_MAX);
    put(set + 56, 4);
    set[38] = set[62] = 127;
    set[39] = set[63] = 64;
    memcpy(set + 68, pulse, sizeof(pulse));
    memcpy(set + 72, quiet, sizeof(quiet));
    header(seq, "SSEQ", sizeof(seq));
    put(seq + 24, 28);
    memcpy(seq + 28, pulse, sizeof(pulse));
    header(bank, "SBNK", sizeof(bank));
    put(bank + 56, 1);
    put(bank + 60, 0x4001);
    memcpy(bank + 68, (uint8_t[]){60, 127, 100, 100, 110, 64}, 6);
    header(wave, "SWAR", sizeof(wave));
    put(wave + 56, 1);
    put(wave + 60, 64);
    put(wave + 66, 32728);
    put(wave + 68, 512);
    put(wave + 72, 64);
    for (unsigned i = 76; i < sizeof(wave); i++) wave[i] = i % 17 == 0 ? 100 : 0;

    uint8_t *a = archive, *info = a + 64, *fat = a + 192;
    memcpy(a, "SDAT", 4);
    put(a + 4, 0x0100feff);
    put(a + 8, sizeof(archive));
    put(a + 12, 0x30040);
    put(a + 24, 64);
    put(a + 28, 128);
    put(a + 32, 192);
    put(a + 36, 92);
    memcpy(info, "INFO", 4);
    put(info + 4, 128);
    const unsigned groups[] = {0, 1, 2, 3, 7}, rows[] = {88, 100, 104, 116, 120};
    for (unsigned i = 0; i < 5; i++)
    {
        put(info + 8 + 4 * groups[i], 40 + i * 8);
        put(info + 40 + i * 8, 1);
        put(info + 44 + i * 8, rows[i]);
        put(info + rows[i], i);
    }
    info[94] = 127;
    info[95] = 64;
    memset(info + 110, 0xff, 6);
    memcpy(fat, "FAT ", 4);
    put(fat + 4, 92);
    put(fat + 8, 5);
    const uint8_t *files[] = {seq, set, bank, wave};
    const unsigned sizes[] = {sizeof(seq), sizeof(set), sizeof(bank), sizeof(wave)};
    unsigned at = 0x120;
    for (unsigned k = 0; k < 4; k++)
    {
        put(fat + 12 + k * 16, at);
        put(fat + 16 + k * 16, sizes[k]);
        memcpy(a + at, files[k], sizes[k]);
        at += sizes[k];
    }
}

enum { BANK = 1, WAVES = 2, SDAT = 4 };
static int available, reason;
static const char *names[] = {"a.sbnk", "a.swar", "a.sdat"};
static const uint8_t *data[] = {bank, wave, archive};
static const unsigned sizes[] = {sizeof(bank), sizeof(wave), sizeof(archive)};

static int side(void *unused, const char *name, uint32_t *size)
{
    (void)unused;
    for (int i = 0; i < 3; i++)
        if ((available & (1 << i)) && !strcmp(names[i], name)) { *size = sizes[i]; return i; }
    return -1;
}
static int read_side(void *unused, int f, uint32_t at, void *to, uint32_t n)
{
    (void)unused;
    if (f < 0 || f >= 3 || at > sizes[f] || n > sizes[f] - at) return -1;
    memcpy(to, data[f] + at, n);
    return 0;
}

static rnd_t *open_set(const uint8_t *bytes, unsigned n, unsigned song, int files)
{
    available = files;
    rnd_options opts = {.name = "a.ssar", .open = side, .read = read_side, .why = &reason};
    return rnd_open_with(RND_SDAT, bytes, n, song, 32728, &opts);
}

static int64_t play(rnd_t *r, unsigned count)
{
    assert(r && rnd_info(r)->songs == count);
    int32_t out[512], again[512];
    assert(rnd_read(r, out, 256) == 256);
    int64_t level = 0;
    for (int i = 0; i < 512; i++) level += out[i] < 0 ? -(int64_t)out[i] : out[i];
    assert(level > 0);
    assert(!rnd_seek(r, 0));
    assert(rnd_read(r, again, 256) == 256 && !memcmp(again, out, sizeof(out)));
    rnd_close(r);
    return level;
}

int main(void)
{
    fixtures();
    int64_t loud = play(open_set(set, sizeof(set), 1, BANK | WAVES), 2);
    int64_t soft = play(open_set(set, sizeof(set), 2, BANK | WAVES), 2);
    assert(soft < loud);
    assert(play(open_set(set, sizeof(set), 2, SDAT), 2) == soft);
    assert(play(open_set(archive, sizeof(archive), 1, 0), 4) == loud);
    assert(!open_set(archive, sizeof(archive), 2, 0));  // STRM is handled in Rust
    assert(play(open_set(archive, sizeof(archive), 3, 0), 4) == loud);
    assert(play(open_set(archive, sizeof(archive), 4, 0), 4) == soft);
    assert(!open_set(archive, sizeof(archive), 5, 0));
    assert(!open_set(set, sizeof(set), 3, BANK | WAVES));
    assert(!open_set(set, sizeof(set), 1, 0) && reason == RND_MISSING);
    assert(!open_set(set, sizeof(set), 1, BANK) && reason == RND_MISSING);
    set[60] = 1;
    assert(!open_set(set, sizeof(set), 1, BANK | WAVES) && reason == RND_MISSING);
    assert(!open_set(set, sizeof(set), 2, SDAT) && reason == RND_MISSING);
    set[60] = 0;
    for (unsigned n = 0; n < sizeof(set); n++) assert(!open_set(set, n, 1, BANK | WAVES));
    set[75] = 50;
    assert(!open_set(set, sizeof(set), 2, BANK | WAVES));
    set[75] = 0;
    wave[72]++;
    assert(!open_set(set, sizeof(set), 1, BANK | WAVES));
    wave[72]--;
    bank[60] = 3; // Noise instruments do not need SWAR.
    play(open_set(set, sizeof(set), 1, BANK), 2);
    puts("SSAR host: shared commands, seek, SDAT numbering, SBNK, SWAR, missing and malformed inputs passed");
    return 0;
}
