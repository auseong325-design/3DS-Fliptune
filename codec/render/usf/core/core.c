// SPDX-License-Identifier: GPL-3.0-only
// Fliptune frontend for the lazyusf2 N64 CPU and audio emulation components.
// ROM and save memory are track-local. Code and TLB caches are disposable.
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
#include "usf/usf.h"
#include "usf/fliptune.h"
#include "usf/usf_internal.h"
#include "r4300/r4300.h"
#ifndef FTUSF_STANDALONE
#include "alloc.h"
#endif

#if defined(DYNAREC) || defined(NEW_DYNAREC)
#error USF playback requires the portable interpreter
#endif

static uint32_t leword(const uint8_t *p)
{
    return p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

size_t usf_get_state_size(void)
{
    // Retain lazyusf2's page alignment without charging for an unused page.
    return sizeof(usf_state_t) + 4096 + sizeof(usf_state_helper_t);
}

static void adjust(struct ft_context *c, size_t n)
{
    c->live += n;
    if (c->live > c->peak) c->peak = c->live;
}

// Every path through main_start and main_run is under this track's guard.
// All allocations in these paths remain attached to the track after an abort.
_Noreturn void ft_usf_fail(usf_state_t *s, const char *reason)
{
    s->ft.failure = reason;
    longjmp(s->ft.trap, 1);
}

void ft_usf_poll(usf_state_t *s)
{
    struct ft_context *c = &s->ft;
    if (c->cancel && c->cancel(c->user)) ft_usf_fail(s, "USF playback interrupted");
    if (!c->remaining) ft_usf_fail(s, "USF did not produce audio in time");
    --c->remaining;
}

static void *transient(usf_state_t *s, struct ft_chunk **head, size_t size)
{
    struct ft_context *c = &s->ft;
    struct ft_chunk *h;
    if (size > c->limit || sizeof(*h) + size > c->limit - c->live)
        ft_usf_fail(s, "USF memory limit");
    h = calloc(1, sizeof(*h) + size);
    if (!h) ft_usf_fail(s, "USF memory unavailable");
    h->size = sizeof(*h) + size;
    h->next = *head;
    *head = h;
    adjust(c, h->size);
    return h + 1;
}

void *ft_usf_alloc(usf_state_t *s, size_t size)
{
    void *p = transient(s, &s->ft.transient, size);
    // A burst of jumps through distinct pages can fill the cache well before
    // the periodic work check. Leave enough space to finish this instruction.
    if (!s->stop && s->ft.limit - s->ft.live < (2u << 20)) s->stop = FT_SWITCH;
    return p;
}

void *ft_usf_translation_row(usf_state_t *s)
{
    return transient(s, &s->ft.mappings, 4096);
}

precomp_block **ft_usf_block(usf_state_t *s, uint32_t page)
{
    if (page >= 0x100000) ft_usf_fail(s, "USF code address out of range");
    precomp_block ***row = &s->ft.code[page >> 10];
    if (!*row) *row = ft_usf_alloc(s, sizeof(precomp_block *) * 1024);
    return *row + (page & 1023);
}

static void release(struct ft_context *c, struct ft_chunk **head)
{
    while (*head) {
        struct ft_chunk *h = *head;
        *head = h->next;
        c->live -= h->size;
        free(h);
    }
}

static void drop_cache(struct ft_context *c)
{
    release(c, &c->transient);
    release(c, &c->mappings);
    memset(c->code, 0, sizeof c->code);
    memset(c->translation, 0, sizeof c->translation);
}

// A program that visits many unique pages may exhaust the decode cache.
// At a completed instruction boundary, carry the PC, RAM and active TLB into
// the direct interpreter. Never downgrade in the middle of a branch or DMA.
int ft_usf_low_memory(usf_state_t *s)
{
    struct ft_context *c = &s->ft;
    if (c->limit - c->live >= (2u << 20) || s->delay_slot || s->skip_jump) return 0;
    s->interp_PC.addr = s->PC->addr;
    s->PC = &s->interp_PC;
    s->r4300emu = CORE_PURE_INTERPRETER;
    s->actual = NULL;
    release(c, &c->transient);
    memset(c->code, 0, sizeof c->code);
    return 1;
}

// Untouched ROM pages read as zero, matching the full upstream ROM buffer.
uint8_t *ft_usf_rom(usf_state_t *s, uint32_t offset)
{
    if (offset >= FT_ROM_PAGE * FT_ROM_PAGES) ft_usf_fail(s, "USF cartridge address out of range");
    uint8_t *p = s->ft.rom[offset / FT_ROM_PAGE];
    return (p ? p : (uint8_t *)s->ft.blank) + (offset & (FT_ROM_PAGE - 1));
}

void ft_usf_copy_rom(usf_state_t *s, uint32_t ram, uint32_t rom, uint32_t bytes)
{
    // Inputs have already been clipped to the cartridge and RDRAM sizes.
    if (ram > sizeof s->g_rdram || bytes > sizeof s->g_rdram - ram ||
            rom > FT_ROM_PAGE * FT_ROM_PAGES || bytes > FT_ROM_PAGE * FT_ROM_PAGES - rom)
        ft_usf_fail(s, "USF cartridge transfer out of range");
    if (bytes && s->r4300emu != CORE_PURE_INTERPRETER) {
        uint32_t first = ram >> 12, end = (ram + bytes + 4095) >> 12;
        memset(s->invalid_code + 0x80000 + first, 1, end - first);
        memset(s->invalid_code + 0xa0000 + first, 1, end - first);
    }
    uint8_t *dst = (uint8_t *)s->g_rdram;
    while (bytes) {
        uint32_t n = FT_ROM_PAGE - (rom & (FT_ROM_PAGE - 1));
        if (n > bytes) n = bytes;
        uint8_t *page = ft_usf_rom(s, rom & ~(FT_ROM_PAGE - 1u));
        // Emulated memory is stored in little-endian words.
        if (!((ram | rom | n) & 3))
            memcpy(dst + ram, page + (rom & (FT_ROM_PAGE - 1)), n);
        else
            for (uint32_t i = 0; i < n; ++i)
                dst[(ram+i)^3] = page[((rom+i) & (FT_ROM_PAGE - 1))^3];
        ram += n;
        rom += n;
        bytes -= n;
        ft_usf_poll(s);
    }
}

static void initialize_cpu(usf_state_t *s)
{
    s->trunc_mode = 0xF3F;
    s->round_mode = 0x33F;
    s->ceil_mode = 0xB3F;
    s->floor_mode = 0x73F;
    for (uint32_t offset = 0; offset < 0x10000; offset += 4)
        s->EmptySpace[offset / 4] = (offset << 16) | offset;
}

int ftusf_init(void *state, size_t limit, int (*cancel)(void *), void *user)
{
    if (!state) return -1;
    size_t base = usf_get_state_size();
    memset(state, 0, base);
    USF_STATE_HELPER->offset_to_structure = sizeof(*USF_STATE_HELPER) +
        (-(uintptr_t)((uint8_t *)state + sizeof(*USF_STATE_HELPER)) & 4095);
    usf_state_t *s = USF_STATE;
    struct ft_context *c = &s->ft;
    c->limit = limit < FT_BUDGET ? limit : FT_BUDGET;
    c->cancel = cancel;
    c->user = user;
    if (c->limit < base + FT_SAVE_4M) return -2;
    s->save_state = calloc(1, FT_SAVE_4M);
    if (!s->save_state) return -2;
    s->save_state_size = FT_SAVE_4M;
    adjust(c, base + FT_SAVE_4M);
    initialize_cpu(s);
    return 0;
}

void usf_set_compare(void *state, int enable) { USF_STATE->enablecompare = !!enable; }
void usf_set_fifo_full(void *state, int enable) { USF_STATE->enableFIFOfull = !!enable; }
void usf_set_hle_audio(void *state, int enable) { USF_STATE->enable_hle_audio = !!enable; }
size_t ftusf_available(void *state) { return USF_STATE->samples_in_buffer; }
size_t ftusf_peak(void *state) { return USF_STATE->ft.peak; }

static int extend_save(usf_state_t *s)
{
    if (s->save_state_size == FT_SAVE_8M) return 0;
    size_t extra = FT_SAVE_8M - FT_SAVE_4M;
    if (extra > s->ft.limit - s->ft.live) return -2;
    // A second segment avoids moving the lower four MiB when patched
    // sections turn out to belong to an expansion-memory track.
    s->ft.upper_save = calloc(1, extra);
    if (!s->ft.upper_save) return -2;
    s->save_state_size = FT_SAVE_8M;
    adjust(&s->ft, extra);
    return 0;
}

int ftusf_upload_fragment(void *state, int is_rom, uint32_t offset, const void *src, uint32_t n)
{
    if (!state || (!src && n)) return -1;
    usf_state_t *s = USF_STATE;
    if (s->MemoryState || !s->save_state) return -1;
    uint32_t cap = is_rom ? FT_ROM_PAGE * FT_ROM_PAGES : FT_SAVE_8M;
    if (offset > cap || n > cap - offset) return -1;
    if (!n) return 0;
    if (!is_rom) {
        if (offset + n > s->save_state_size && extend_save(s)) return -2;
        const uint8_t *data = src;
        if (offset < FT_SAVE_4M) {
            uint32_t k = FT_SAVE_4M - offset;
            if (k > n) k = n;
            memcpy(s->save_state + offset, data, k);
            n -= k;
            offset += k;
            data += k;
        }
        if (n) memcpy(s->ft.upper_save + (offset - FT_SAVE_4M), data, n);
        return 0;
    }
    const uint8_t *data = src;
    while (n) {
        uint8_t **page = &s->ft.rom[offset / FT_ROM_PAGE];
        uint32_t at = offset & (FT_ROM_PAGE - 1);
        uint32_t k = FT_ROM_PAGE - at;
        if (k > n) k = n;
        if (!*page) {
            if (s->ft.limit - s->ft.live < FT_ROM_PAGE) return -2;
            *page = calloc(1, FT_ROM_PAGE);
            if (!*page) return -2;
            adjust(&s->ft, FT_ROM_PAGE);
        }
        memcpy(*page + at, data, k);
        offset += k;
        data += k;
        n -= k;
    }
    // Mimic lazyusf2's power-of-two logical size without allocating the holes.
    if (!s->g_rom_size) s->g_rom_size = 1 << 20;
    while (offset > (uint32_t)s->g_rom_size) s->g_rom_size *= 2;
    s->g_rom = ft_usf_rom(s, 0);
    return 0;
}

void usf_set_audio_format(void *opaque, unsigned int frequency, unsigned int bits)
{
    (void)bits;
    usf_state_t *s = opaque;
    if (frequency < 1000 || frequency > 200000) ft_usf_fail(s, "Invalid USF sampling rate");
    s->SampleRate = frequency;
}

static void copy_samples(int16_t *out, const int16_t *in, size_t frames)
{
    for (size_t i = 0; i < frames; ++i) {
        out[2*i] = in[2*i+1];
        out[2*i+1] = in[2*i];
    }
}

void usf_push_audio_samples(void *opaque, const void *buffer, size_t bytes)
{
    usf_state_t *s = opaque;
    const int16_t *samples = buffer;
    size_t frames = bytes / 4;
    if (!frames) return;
    size_t n = frames < s->sample_buffer_count ? frames : s->sample_buffer_count;
    if (s->sample_buffer) {
        copy_samples(s->sample_buffer, samples, n);
        s->sample_buffer += 2*n;
    }
    s->sample_buffer_count -= n;
    if (frames > n) {
        if (frames - n > sizeof(s->samplebuf) / 4 - s->samples_in_buffer)
            ft_usf_fail(s, "USF audio block too large");
        copy_samples(s->samplebuf + s->samples_in_buffer*2, samples + n*2, frames-n);
        s->samples_in_buffer += frames-n;
        s->stop = 1;
    }
}

static void start(usf_state_t *s)
{
    if (!s->save_state || leword(s->save_state) != 0x23d8a6c8)
        ft_usf_fail(s, "Invalid USF save state");
    uint32_t ram = leword(s->save_state + 4);
    if (ram != 0x400000 && ram != 0x800000) ft_usf_fail(s, "Invalid USF memory size");
    if (ram == 0x800000 && extend_save(s)) ft_usf_fail(s, "USF memory unavailable");
    if (leword(s->save_state + 0x4c) & 3) ft_usf_fail(s, "Invalid USF program counter");
    open_rom(s);
    if (main_start(s) != M64ERR_SUCCESS) ft_usf_fail(s, "Invalid USF save state");
    s->MemoryState = 1;
}

static const char *run(usf_state_t *s)
{
    if (setjmp(s->ft.trap)) return s->ft.failure;
    // The decoder is called for short blocks in the player. Allow more work
    // on startup and for the one-second chunks in the standalone CPU tests.
    size_t frames = s->sample_buffer_count;
    s->ft.remaining = (s->MemoryState ? 384u : 1536u) + (uint32_t)(frames / 16);
    ft_usf_poll(s);
    if (!s->MemoryState) start(s);
    s->stop = 0;
    main_run(s);
    if (s->last_error || s->sample_buffer_count || !s->SampleRate)
        ft_usf_fail(s, "USF rendering failed");
    return NULL;
}

const char *usf_render(void *state, int16_t *buffer, size_t count, int32_t *rate)
{
    usf_state_t *s = USF_STATE;
    if (s->ft.failure) return s->ft.failure;
    if (count > UINT32_MAX / 4) return "USF request too large";
    if (s->samples_in_buffer) {
        size_t n = s->samples_in_buffer < count ? s->samples_in_buffer : count;
        if (buffer) {
            memcpy(buffer, s->samplebuf + s->ft.read_pos * 2, n * 4);
            buffer += 2*n;
        }
        count -= n;
        s->samples_in_buffer -= n;
        s->ft.read_pos += n;
        if (rate) *rate = s->SampleRate;
        if (!count) return NULL;
    }
    s->ft.read_pos = 0;
    s->sample_buffer = buffer;
    s->sample_buffer_count = count;
    const char *error = run(s);
    if (rate) *rate = s->SampleRate;
    return error;
}

void usf_restart(void *state)
{
    usf_state_t *s = USF_STATE;
    // Preserve only the immutable input sections, options and accounting.
    uint8_t *save = s->save_state;
    uint32_t size = s->save_state_size;
    int rom_size = s->g_rom_size;
    int compare = s->enablecompare, fifo = s->enableFIFOfull, hle = s->enable_hle_audio;
    drop_cache(&s->ft);
    memset(s, 0, offsetof(usf_state_t, ft));
    s->ft.failure = NULL;
    s->ft.read_pos = 0;
    s->save_state = save;
    s->save_state_size = size;
    s->g_rom_size = rom_size;
    if (rom_size) s->g_rom = ft_usf_rom(s, 0);
    s->enablecompare = compare;
    s->enableFIFOfull = fifo;
    s->enable_hle_audio = hle;
    initialize_cpu(s);
}

void usf_shutdown(void *state)
{
    if (!state) return;
    usf_state_t *s = USF_STATE;
    drop_cache(&s->ft);
    free(s->ft.upper_save);
    s->ft.upper_save = NULL;
    free(s->save_state);
    s->save_state = NULL;
    for (unsigned i = 0; i < FT_ROM_PAGES; ++i)
        if (s->ft.rom[i]) {
            free(s->ft.rom[i]);
            s->ft.rom[i] = NULL;
        }
    s->g_rom = NULL;
    s->MemoryState = 0;
}

#ifdef FTUSF_STANDALONE
// Existing tools/new-only trials use a contiguous reserved section.
void usf_clear(void *state) { (void)ftusf_init(state, FT_BUDGET, NULL, NULL); }
int usf_upload_section(void *state, const uint8_t *data, size_t size)
{
    for (int rom = 1; rom >= 0; --rom) {
        if (size < 4) return -1;
        uint32_t type = leword(data);
        data += 4; size -= 4;
        if (!type) continue;
        if (type != 0x34365253) return -1;
        for (;;) {
            if (size < 4) return -1;
            uint32_t n = leword(data);
            data += 4; size -= 4;
            if (!n) break;
            if (size < 4 || n > size - 4) return -1;
            uint32_t at = leword(data);
            if (ftusf_upload_fragment(state, rom, at, data + 4, n)) return -1;
            data += n + 4; size -= n + 4;
        }
    }
    return 0;
}
#endif
