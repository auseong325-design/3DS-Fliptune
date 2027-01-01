// SPDX-License-Identifier: GPL-2.0-or-later
// Native Atari 8-bit tracker modules. SAP files still go through gme/sap.cpp.
// Emulation, player routines and song-length analysis adapted from ASAP 8.0.1.
// See README.md, upstream/COPYING and the notices in upstream/*.fu.
#include "decoder.h"
#include "synth.h"
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "machine.inc"

enum { RATE = 44100, MAX_FILE = 65000, WORK = 2000000, MAX_SAVED = 8, BLOCK = 256 };

// The same budget is used for the indexer's pattern walkers (media/atari.rs).
// A jump inside a pattern need not ever reach a note.
static bool step(ASAPInfo *i)
{
    if (--i->remaining < 0) return false;
    if (!(i->remaining & 4095) && rnd_cancelled()) {
        i->remaining = -1;
        return false;
    }
    return true;
}

#include "scan.inc"

static bool parse(ASAPInfo *i, const char *ext, const uint8_t *data, int len)
{
    i->channels = 1;
    i->fastplay = 312;
    i->player = i->init = i->covoxAddr = -1;
    i->remaining = WORK;
    if (!strcasecmp(ext, "cmc")) return ASAPInfo_ParseCmc(i, data, len, ASAPModuleType_CMC);
    if (!strcasecmp(ext, "cm3")) return ASAPInfo_ParseCmc(i, data, len, ASAPModuleType_CM3);
    if (!strcasecmp(ext, "cmr")) return ASAPInfo_ParseCmc(i, data, len, ASAPModuleType_CMR);
    if (!strcasecmp(ext, "cms")) {
        i->channels = 2;
        return ASAPInfo_ParseCmc(i, data, len, ASAPModuleType_CMS);
    }
    if (!strcasecmp(ext, "dmc")) {
        i->fastplay = 156;
        return ASAPInfo_ParseCmc(i, data, len, ASAPModuleType_CMC);
    }
    if (!strcasecmp(ext, "dlt")) return ASAPInfo_ParseDlt(i, data, len);
    if (!strcasecmp(ext, "mpd")) i->fastplay = 156;
    if (i->fastplay == 156 || !strcasecmp(ext, "mpt")) return ASAPInfo_ParseMpt(i, data, len, ASAPModuleType_MPT);
    if (!strcasecmp(ext, "md1")) return ASAPInfo_ParseMpt(i, data, len, ASAPModuleType_MD1);
    if (!strcasecmp(ext, "md2")) return ASAPInfo_ParseMpt(i, data, len, ASAPModuleType_MD2);
    if (!strcasecmp(ext, "rmt")) return ASAPInfo_ParseRmt(i, data, len);
    if (!strcasecmp(ext, "tm8") || !strcasecmp(ext, "tmc")) return ASAPInfo_ParseTmc(i, data, len);
    if (!strcasecmp(ext, "tm2")) return ASAPInfo_ParseTm2(i, data, len);
    return false;
}

// Ordered 256-byte pages. Reject missing and inconsistent tables separately.
static bool sample_pages(const uint8_t *b, int n)
{
    if (n < 288 || b[0] == 0) return false;
    int end = b[0], k = 0;
    for (; k < 16 && b[k]; k++) {
        if (b[k] != end || b[k + 16] <= end) return false;
        end = b[k + 16];
    }
    for (; k < 16; k++) if (b[k] || b[k + 16]) return false;
    return (end - b[0]) * 256 + 32 <= n;
}

static bool samples(ASAP *a, const char *path, int last)
{
    char name[512];
    size_t len = strlen(path);
    if (len < 4 || len >= sizeof(name)) return false;
    memcpy(name, path, len - 3);
    bool found = false, ok = false;
    ASAPMptSamples *s = malloc(sizeof(*s));
    if (!s) return false;
    for (int k = a->moduleInfo.type == ASAPModuleType_MD1 ? 0 : 1; k < 2 && !ok; k++) {
        bool upper = path[len - 3] == 'M';
        strcpy(name + len - 3, k ? (upper ? "D8" : "d8") : (upper ? "D15" : "d15"));
        decoder_t *side = rnd_side(name);
        if (!side) continue;
        found = true;
        long n = side->file_size;
        ok = n >= 288 && n <= (long)sizeof(s->content) &&
            dio_read(side, s->content, n) == (size_t)n && sample_pages(s->content, n);
        free(side);
        if (!ok) continue;
        s->contentLength = (int)n;
        int start = a->moduleInfo.music;
        ASAPMptSamples_Relocate(s, start, last);
        int off = s->content[0] * 256 - 32;
        if (off < 0xf00 || off + n > 65536 || (off <= last && off + n > start) ||
            (off < 0xd800 && off + n > 0xd000) || !sample_pages(s->content, n)) {
            ok = false;
            continue;
        }
        a->mptSamplesPage = s->content[0];
        a->mptSamples15kHz = !k;
        memcpy(a->cpu.memory + off, s->content, n);
    }
    free(s);
    if (!found) rnd_blame(RND_MISSING);
    return ok;
}

static bool load(ASAP *a, decoder_t *d, const uint8_t *data, int len, int song)
{
    ASAPInfo *i = &a->moduleInfo;
    const uint8_t *routine = ASAP6502_GetPlayerRoutine(i);
    if (!routine) return false;
    int player = ASAPInfo_GetWord(routine, 2);
    int last = ASAPInfo_GetWord(routine, 4);
    int low = i->type == ASAPModuleType_TM2 ? 0x1400 : 0x1000;
    if (i->music < low) i->music = low;
    int end = i->music + ASAPInfo_GetWord(data, 4) - ASAPInfo_GetWord(data, 2);
    if (end > 65535 || (i->music <= 0xd7ff && end >= 0xd000) || i->music <= last) return false;
    if ((i->type == ASAPModuleType_MD1 || i->type == ASAPModuleType_MD2) &&
        !samples(a, d->path, end + 1)) return false;

    ASAPModuleTransfer transfer = {
        .source = data, .sourceEnd = len, .output = a->cpu.memory, .outputOffset = i->music
    };
    ASAPModuleTransfer_TransferModule(&transfer, i, len, false, false);
    if (transfer.invalid || transfer.outputOffset != end + 1) return false;
    memcpy(a->cpu.memory + player, routine + 6, last - player + 1);
    if (i->player < 0) i->player = player;
    a->currentSampleRate = RATE;
    a->cpu.asap = a;
    return ASAP_PlaySong(a, song, -1);
}

// Each snapshot keeps the filter tail and all mutable emulation state. Its
// CPU points to the same live machine and its POKEYs share the same tables.
// The owning allocation stays at a fixed address until close.
typedef struct {
    synth_clock_t clock;
    uint32_t interval, slots, stored;
    ASAP live;
    PokeyTables tables;
    ASAP saved[];
} native_t;

static bool begin(decoder_t *d, track_info_t *info, const uint8_t *data)
{
    ASAPInfo i = {0};
    const char *ext = d->path ? strrchr(d->path, '.') : NULL;
    if (!ext || !parse(&i, ext + 1, data, d->file_size) || i.remaining < 0 ||
        i.songs < 1 || i.songs > 32 || d->song > i.songs || rnd_cancelled()) return false;
    int song = d->song ? d->song - 1 : i.defaultSong;
    bool any = false;
    for (int k = 0; k < i.songs; ++k) if (i.durations[k] > 0) any = true;
    if (!any) return false;
    int ms = i.durations[song];
    bool loop = i.loops[song];
    uint32_t fade = (!ms || loop) ? RATE * SYNTH_FADE : 0;
    uint32_t body = ms ? (uint64_t)ms * RATE * (loop ? SYNTH_LOOPS : 1) / 1000 : RATE * SYNTH_SECONDS;
    info->songs = i.songs;
    info->channels = i.channels;
    info->rate = RATE;
    info->bits = 16;
    info->loops = loop;
    info->total_frames = body + fade;
    snprintf(info->codec, sizeof(info->codec), "%.3s", ext + 1);
    snprintf(info->tags.title, sizeof(info->tags.title), "%.95s", i.title);
    if (d->probing) return true;
    // One snapshot per ~5 seconds, with a hard cap even for long sequences.
    unsigned slots = 1 + body / (5 * RATE);
    if (slots > MAX_SAVED) slots = MAX_SAVED;
    native_t *p = malloc(sizeof(*p) + slots * sizeof(ASAP));
    if (!p) return false;
    // Only the initial state needs clearing. Each table entry is assigned
    // below, and a snapshot is only read after its entire state is saved.
    memset(p, 0, offsetof(native_t, tables));
    PokeyTables_Init(&p->tables);
    Pokey_Bind(&p->live.pokeys.basePokey, &p->tables);
    Pokey_Bind(&p->live.pokeys.extraPokey, &p->tables);
    p->live.moduleInfo = i;
    if (!load(&p->live, d, data, d->file_size, song)) {
        free(p);
        return false;
    }
    p->interval = (info->total_frames + slots - 1) / slots;
    p->slots = slots;
    p->saved[p->stored++] = p->live;
    synth_length(&p->clock, body, fade);
    d->priv = p;
    return true;
}

static bool atari_open(decoder_t *d, track_info_t *info)
{
    if (d->file_size < 0x30 || d->file_size > MAX_FILE) return false;
    if (d->data) return begin(d, info, d->data);
    uint8_t *data = malloc(d->file_size);
    if (!data) return false;
    bool ok = dio_read(d, data, d->file_size) == (size_t)d->file_size && begin(d, info, data);
    free(data);
    return ok;
}

static int atari_read(decoder_t *d, int16_t *out, int count)
{
    native_t *p = d->priv;
    int want = synth_want(&p->clock, count), done = 0;
    int channels = p->live.moduleInfo.channels;
    while (done < want) {
        unsigned limit = p->interval * p->stored;
        if (p->stored < p->slots && p->clock.pos == limit) {
            p->saved[p->stored++] = p->live;
            limit += p->interval;
        }
        int n = want - done;
        if (p->stored < p->slots && p->clock.pos + n > limit) n = limit - p->clock.pos;
        int16_t *dst = out + done * channels;
        int bytes = n * channels * 2;
        if (ASAP_GenerateAt(&p->live, (uint8_t *)dst, 0, bytes, ASAPSampleFormat_S16_L_E) != bytes)
            return -1;
        synth_advance(&p->clock, dst, n, channels);
        done += n;
    }
    return done;
}

static uint64_t atari_seek(decoder_t *d, uint64_t to)
{
    native_t *p = d->priv;
    if (to > p->clock.end) to = p->clock.end;
    unsigned k = to / p->interval;
    if (k >= p->stored) k = p->stored - 1;
    if (to < p->clock.pos || k * p->interval > p->clock.pos) {
        p->live = p->saved[k];
        p->clock.pos = k * p->interval;
    }
    int16_t scratch[BLOCK * 2];
    while (p->clock.pos < to) {
        if (rnd_cancelled()) { d->io_failed = true; break; }
        unsigned n = to - p->clock.pos;
        if (atari_read(d, scratch, n > BLOCK ? BLOCK : (int)n) <= 0) { d->io_failed = true; break; }
        if (!decoder_continue()) break;
    }
    return p->clock.pos;
}

static void atari_close(decoder_t *d)
{
    free(d->priv);
    d->priv = NULL;
}

static unsigned atari_levels(const decoder_t *d, uint8_t *levels)
{
    const native_t *p = d->priv;
    int n = 4 * p->live.moduleInfo.channels;
    for (int i = 0; i < n; ++i) {
        const Pokey *chip = i < 4 ? &p->live.pokeys.basePokey : &p->live.pokeys.extraPokey;
        levels[i] = decoder_level(chip->channels[i & 3].audc & 15, 4);
    }
    return n;
}

const decoder_ops_t atari_ops = {
    .open = atari_open, .read16 = atari_read, .seek = atari_seek, .close = atari_close, .levels = atari_levels
};
