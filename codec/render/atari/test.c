// SPDX-License-Identifier: GPL-2.0-or-later
// Standalone host test called only by verify.py. Reads its generated diagnostic
// vectors. No disk-backed player or library is needed after open.
#include <assert.h>
#include <stdio.h>
#ifdef TEST_PHASE
#include "atari.c"

static PokeyTables tables;

// Read the original algorithm's little-endian tables from verify.py. Check
// every entry, including the final noise byte used by unaligned register reads.
void test_tables(const char *path)
{
    FILE *ref = fopen(path, "rb");
    assert(ref);
    PokeyTables_Init(&tables);
    for (unsigned i = 0; i < sizeof(poly9Lookup); ++i)
        assert(fgetc(ref) == poly9Lookup[i]);
    for (unsigned i = 0; i < sizeof(tables.poly17); ++i)
        assert(fgetc(ref) == tables.poly17[i]);
    for (int i = 0; i < 1024; ++i)
        for (int j = 0; j < 32; ++j) {
            uint16_t value = (uint16_t)tables.sinc[i][j];
            assert(fgetc(ref) == (value & 255));
            assert(fgetc(ref) == (value >> 8));
        }
    assert(fgetc(ref) == EOF && !ferror(ref));
    assert(fclose(ref) == 0);
}

// Check latches and the next timer event after accelerating silent channels,
// including divider periods exactly divisible by the 31-step gate.
void test_phase(void)
{
    static const int periods[] = { 4, 28, 31, 62, 114, 251, 1368 };
    static const int controls[] = { 0, 0x10, 0x1f, 0xa0 };
    PokeyPair pair = {0};
    for (int chip = 0; chip <= 1; ++chip)
    for (int ch = 0; ch < 4; ++ch)
    for (unsigned p = 0; p < sizeof(periods) / sizeof(periods[0]); ++p)
    for (unsigned j = 0; j < sizeof(controls) / sizeof(controls[0]); ++j)
    for (int start = 0; start < 31; ++start) {
        Pokey before = {0};
        Pokey_Bind(&before, &tables);
        Pokey_Initialize(&before, 44100);
        before.audctl = chip * 128;
        PokeyChannel *c = &before.channels[ch];
        c->audc = controls[j];
        c->delta = controls[j] & 15;
        c->out = start & 1;
        c->tickCycle = start;
        c->periodCycles = periods[p];
        int end = start + periods[p] * 23 + 71;
        Pokey after = before;
        Pokey_SkipIdle(&after, end);
        while (c->tickCycle < end)
            PokeyChannel_DoTick(c, &before, &pair, c->tickCycle, ch);
        assert(after.channels[ch].tickCycle == c->tickCycle);
        assert(after.channels[ch].out == c->out && after.channels[ch].delta == c->delta);
        assert(!memcmp(after.deltaBuffer, before.deltaBuffer, sizeof(before.deltaBuffer)));
    }
}
#else
#include <stdlib.h>
#include "render.c"
void test_phase(void);
void test_tables(const char *path);
#include <time.h>
#include <strings.h>
#ifdef REFERENCE
#include "asap.h"
typedef struct { int (*load)(const ASAPFileLoader *, const char *, uint8_t *, int); } file_ops;
struct ASAPFileLoader { const file_ops *vtbl; };
#endif

// The other kinds are not under test. This also keeps tests usable without
// building the external N64 emulator, FFmpeg or any of the application.
const decoder_ops_t xmp_ops, midi_ops, gme_ops, vgm_ops, sid_ops, sdat_ops, gsf_ops, psf_ops, usf_ops, qsf_ops, ssf_ops, dreamcast_ops, psf2_ops;
const decoder_ops_t hively_ops, hippel_ops, tfmx_ops;

static uint8_t main_file[65001], extra[12321];
static uint32_t main_sz, side_sz;
static const char *side_name;
static bool sealed;
static int opens, cancel;
static size_t live, peak;

static int open_file(void *user, const char *path, uint32_t *size)
{
    assert(!sealed);
    if (!strcmp(path, RND_SELF)) { *size = main_sz; return 0; }
    ++opens;
    if (!side_name || strcasecmp(path, side_name)) return -1;
    *size = side_sz;
    return 1;
}
static int read_file(void *user, int handle, uint32_t at, void *out, uint32_t n)
{
    assert(!sealed && handle >= 0 && handle <= 1);
    uint32_t size = handle ? side_sz : main_sz;
    assert(at <= size && n <= size - at);
    memcpy(out, (handle ? extra : main_file) + at, n);
    return 0;
}
static int stopped(void *user) { return cancel; }
static void *heap(void *user, void *p, size_t old, size_t n)
{
    assert(live >= old);
    if (n) assert(!sealed);
    live += n;
    live -= old;
    if (live > peak) peak = live;
    if (!n) { free(p); return NULL; }
    return realloc(p, n);
}
#ifdef REFERENCE
static int load_ref(const ASAPFileLoader *v, const char *filename, uint8_t *dst, int n)
{
    if (!side_name || strcasecmp(filename, side_name) || side_sz > (uint32_t)n) return -1;
    memcpy(dst, extra, side_sz);
    return side_sz;
}
#endif
static void receive(const char *path, uint8_t *out, size_t max, uint32_t *size)
{
    FILE *f = fopen(path, "rb");
    assert(f);
    *size = fread(out, 1, max, f);
    assert(getc(f) == EOF);
    fclose(f);
}

static void compare(const char *name, int track, int check, int cap)
{
    int why = -1;
    sealed = false;
    cancel = 0;
    rnd_options options = {.open = open_file, .read = read_file, .name = name, .resize = heap, .why = &why, .cancelled = stopped};
    if (check == 3) options.budget = 32000;
    if (check == 4) cancel = 1;
    for (int mode = 0; mode < 2; mode++) {
        rnd_t *r = rnd_open_with(RND_ATARI, mode ? main_file : NULL, mode ? main_sz : 0, track, 44100, &options);
        if (check != 0) {
            if (r) fprintf(stderr, "Unexpected success %s track %d\n", name, track);
            assert(!r && !live);
            if (check == 2) assert(why == RND_MISSING);
            if (check == 3) assert(why == RND_MEMORY);
            if (check == 1) assert(why == RND_DAMAGED);
            continue;
        }
        if (!r) fprintf(stderr, "Cannot play %s, reason %d track %d\n", name, why, track);
        assert(r);
        sealed = true;
        const rnd_info_t *info = rnd_info(r);
        int channels = r->d.channels;
#ifdef REFERENCE
        int body = info->frames - (info->loops ? 8 * 44100 : 0);
#endif
        int n = info->frames < (unsigned)cap ? (int)info->frames : cap;
        int32_t *samples = malloc((size_t)n * 8);
        assert(samples && n > 0);
        int peaks[2] = {0};
        clock_t started = clock();
        for (int at = 0; at < n;) {
            int m = 1 + ((at + 19) * 37u % 571);
            if (m > n - at) m = n - at;
            assert(rnd_read(r, samples + 2 * at, m) == m);
            at += m;
        }
        double cpu_ms = 1000.0 * (double)(clock() - started) / CLOCKS_PER_SEC;
        if (info->frames == (unsigned)n) assert(!rnd_read(r, samples, 1));
#ifdef REFERENCE
        int k = track ? track - 1 : 0;
        ASAP *asap = ASAP_New();
        static const file_ops cb = {load_ref};
        const ASAPFileLoader loader = {&cb};
        assert(asap && ASAP_LoadWithExtraFiles(asap, name, main_file, main_sz, &loader));
        const ASAPInfo *reference = ASAP_GetInfo(asap);
        assert((unsigned)ASAPInfo_GetSongs(reference) == info->songs);
        assert(ASAPInfo_GetChannels(reference) == channels && !strncmp(ASAPInfo_GetTitle(reference), info->title, 95));
        assert(ASAPInfo_GetLoop(reference, k) == info->loops);
        int ms = ASAPInfo_GetDuration(reference, k);
        uint64_t blocks = ms > 0 ? (uint64_t)ms * 44100 * (info->loops ? 2 : 1) / 1000 : 150 * 44100;
        assert(info->frames == blocks + (!ms || info->loops ? 8 * 44100 : 0));
        assert(ASAP_PlaySong(asap, k, -1));
        int16_t *ref = malloc((size_t)n * 4);
        assert(ref);
        assert(ASAP_Generate(asap, (uint8_t *)ref, n * 2 * channels, ASAPSampleFormat_S16_L_E) == n * 2 * channels);
#endif
        for (int i = 0; i < n; i++) for (int c = 0; c < 2; c++) {
            int v = samples[2 * i + c] / 65536;
            if (abs(v) > peaks[c]) peaks[c] = abs(v);
#ifdef REFERENCE
            int expected = ref[channels * i + c % channels];
            if (i >= body) {
                int64_t left = ((info->frames - i) << 15) / (8 * 44100);
                expected = (int)(expected * ((left * left) >> 15) >> 15);
            }
            if (v != expected) {
                fprintf(stderr, "%s #%d sample %d/%d: got %d wanted %d\n", name, track, i, c, v, expected);
                abort();
            }
#endif
        }
#ifdef REFERENCE
        ASAP_Delete(asap);
        free(ref);
#endif
        // Account for already rendered frames in the stereo read-ahead buffer.
        int32_t block[2 * 173];
        int seeks[] = { n * 2 / 3, n / 11, n - 1, n / 4, 0 };
        for (unsigned i = 0; i < sizeof(seeks)/sizeof(seeks[0]); ++i) {
            int at = seeks[i], want = n - at < 173 ? n - at : 173;
            int passes = 0, result;
            do {
                result = rnd_approach(r, at, 2);
                assert(++passes <= n / 128 + 10);
            } while (!result);
            assert(result == 1 && rnd_place(r) == (unsigned)at);
            assert(rnd_read(r, block, want) == want && !memcmp(block, samples + at * 2, want * 8));
        }
        if (n > 12000) {
            cancel = 1;
            assert(rnd_approach(r, n - 2, 1) == -1);
            cancel = 0;
        }
        if (mode) printf("%s %d %u %u %llu %d %d %d %d %zu %d %.3f\n", name, track, info->songs, info->loops,
            (unsigned long long)info->frames, channels, n, peaks[0], peaks[1], peak, opens, cpu_ms);
        free(samples);
        rnd_close(r);
        assert(!live);
        sealed = false;
    }
}

int main(int argc, char **argv)
{
    if (argc == 2) { test_tables(argv[1]); test_phase(); return 0; }
    assert(argc == 7);
    receive(argv[1], main_file, sizeof(main_file), &main_sz);
    if (strcmp(argv[2], "-")) {
        receive(argv[2], extra, sizeof(extra), &side_sz);
        side_name = strrchr(argv[2], '/');
        side_name = side_name ? side_name + 1 : argv[2];
    }
    compare(argv[3], atoi(argv[4]), atoi(argv[5]), atoi(argv[6]));
    return 0;
}
#endif
