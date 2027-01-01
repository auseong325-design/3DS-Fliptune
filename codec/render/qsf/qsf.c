// SPDX-License-Identifier: GPL-3.0-only
// New 3DS. Plain user-authored PSF 0x41 programs only.
// See README.md, LICENSE.z80 and LICENSE.qsound.
// Avoid duplicating the bus map at every Z80 instruction on the console.
// ARM11 -Os cuts this object by more than half. See README.md for costs.
#if defined(__arm__) && defined(__GNUC__) && !defined(__clang__)
#pragma GCC optimize ("Os")
#endif
#include "psf/container.h"
#include "synth.h"
#include "tags.h"
#include "z80.h"
#include <stdlib.h>
#include <string.h>

enum {
    VERSION = 0x41, RATE = 24038, CPU_HZ = 8000000, IRQ_T = CPU_HZ / 250,
    PROGRAM_SIZE = 0x8000 + 16 * 0x4000, SAMPLE_PAGES = 256, PAGE_SIZE = 65536,
    MAX_SECTIONS = 65536, MAX_INFLATED = 64 * 1024 * 1024,
    MAX_SAVED = 32, SEEK_BLOCK = 128
};

#include "dsp.inc"

typedef struct {
    z80 cpu;                  // first, for the memory callbacks
    uint32_t bank, deadline, fraction;
    const uint8_t *program;
    uint8_t ram[8192];
    struct qsound_chip dsp;
} machine_t;

static inline uint8_t bus_read(z80 *cpu, uint16_t addr)
{
    machine_t *m = (machine_t *)cpu;
    if (addr < 0x8000) return m->program[addr];
    if (addr < 0xc000) return m->program[m->bank + (addr & 0x3fff)];
    if (addr < 0xd000) return m->ram[addr - 0xc000];
    if (addr >= 0xf000) return m->ram[addr - 0xe000];
    if (addr == 0xd007) return m->dsp.ready_flag;
    return 0xff;
}

static inline void bus_write(z80 *cpu, uint16_t addr, uint8_t v)
{
    machine_t *m = (machine_t *)cpu;
    if (addr < 0xc000) return;
    if (addr < 0xd000) m->ram[addr - 0xc000] = v;
    else if (addr >= 0xf000) m->ram[addr - 0xe000] = v;
    else switch (addr) {
    case 0xd000: m->dsp.data_latch = (m->dsp.data_latch & 255) | (v << 8); break;
    case 0xd001: m->dsp.data_latch = (m->dsp.data_latch & 0xff00) | v; break;
    case 0xd002: qsound_write_data(&m->dsp, v, m->dsp.data_latch); break;
    case 0xd003: m->bank = 0x8000u + (v & 15) * 0x4000u; break;
    }
}

// No separate I/O port devices on this bus.
static inline uint8_t input_port(uint8_t port) { (void)port; return 0xff; }
static inline void output_port(uint8_t port, uint8_t v) { (void)port; (void)v; }

#include "cpu.inc"

static void interrupt(z80 *z)
{
    z->int_pending = z->halted = z->iff1 = z->iff2 = false;
    inc_r(z);
    if (z->interrupt_mode == 2) {
        z->cyc += 19;
        call(z, rw(z, (z->i << 8) | 0xff));
    } else {
        // IM 0 sees 0xff (RST 38h), the same vector as IM 1.
        z->cyc += 13;
        call(z, 0x38);
    }
}

// Fractional CPU ticks and the final instruction's overshoot survive both
// output chunk boundaries and snapshots. IRQ is held until acknowledged.
static bool tick(machine_t *m)
{
    z80 *z = &m->cpu;
    m->deadline += CPU_HZ / RATE;
    m->fraction += CPU_HZ % RATE;
    if (m->fraction >= RATE) {
        m->fraction -= RATE;
        m->deadline++;
    }
    for (;;) {
        unsigned stop = m->deadline < IRQ_T ? m->deadline : IRQ_T;
        while (z->cyc < stop) {
            if (z->int_pending && z->iff1 && !z->iff_delay) {
                interrupt(z);
            } else if (z->halted) {
                // HALT still issues M1 fetches. Batch them up to the next edge.
                unsigned steps = (stop - z->cyc + 3) / 4;
                z->r = (z->r & 0x80) | ((z->r + steps) & 0x7f);
                z->cyc += 4 * steps;
            } else {
                z->iff_delay = 0;
                exec_opcode(z, nextb(z));
                if (z->fault) return false;
            }
        }
        if (stop != IRQ_T) break;
        z->int_pending = true;
        m->deadline -= IRQ_T;
        z->cyc -= IRQ_T;
    }
    update_sample(&m->dsp);
    return true;
}

typedef struct {
    machine_t live, *saved;
    uint8_t *samples[SAMPLE_PAGES];
    synth_clock_t clock;
    uint32_t interval, stored, slots;
    int32_t gain;
    uint8_t program[PROGRAM_SIZE];
} player_t;

typedef struct {
    psfc_sink_t sink;
    player_t *player;
    uint8_t header[11];
    unsigned head, at, left, sections, total;
    bool program, have_start, have_samples;
} loader_t;

static bool begin_file(psfc_sink_t *sink, unsigned depth)
{
    (void)sink;
    (void)depth;
    return !rnd_cancelled();
}

static bool section(loader_t *l)
{
    if (++l->sections > MAX_SECTIONS) return false;
    if (!memcmp(l->header, "Z80", 3)) l->program = true;
    else if (!memcmp(l->header, "SMP", 3)) l->program = false;
    else {
        // Unknown and non-plain sections are never interpreted.
        rnd_blame(RND_UNSUPPORTED);
        return false;
    }
    l->head = 0;
    l->at = le32(l->header + 3);
    l->left = le32(l->header + 7);
    unsigned limit = l->program ? PROGRAM_SIZE : SAMPLE_PAGES * PAGE_SIZE;
    if (l->at >= limit || !l->left || l->left > limit - l->at) return false;
    if (l->program && !l->at) l->have_start = true;
    if (!l->program) l->have_samples = true;
    return true;
}

// Load straight into the final memory map. A header, program patch or bank can
// straddle any DEFLATE window. Files may overlay one another, not run together.
static bool feed(psfc_sink_t *sink, uint32_t offset, const uint8_t *bytes, uint32_t size)
{
    (void)offset;
    loader_t *l = (loader_t *)sink;
    if (rnd_cancelled() || size > MAX_INFLATED - l->total) return false;
    l->total += size;
    while (size) {
        uint32_t n;
        if (!l->left) {
            n = sizeof(l->header) - l->head;
            if (n > size) n = size;
            memcpy(l->header + l->head, bytes, n);
            l->head += n;
            if (l->head == sizeof(l->header) && !section(l)) return false;
        } else {
            n = l->left < size ? l->left : size;
            if (l->program) memcpy(l->player->program + l->at, bytes, n);
            else {
                uint8_t **page = &l->player->samples[l->at / PAGE_SIZE];
                unsigned index = l->at % PAGE_SIZE;
                if (!*page && !(*page = calloc(PAGE_SIZE, 1))) return false;
                if (n > PAGE_SIZE - index) n = PAGE_SIZE - index;
                memcpy(*page + index, bytes, n);
            }
            l->at += n;
            l->left -= n;
        }
        bytes += n;
        size -= n;
    }
    return true;
}

static bool end_file(psfc_sink_t *sink, uint32_t size)
{
    (void)size;
    loader_t *l = (loader_t *)sink;
    return !l->left && !l->head;
}

static bool qsf_open(decoder_t *d, track_info_t *info)
{
    psfc_tags_t tags;
    if (d->song > 1 || rnd_cancelled() || !psfc_tags(d, info, VERSION, &tags)) return false;
    uint64_t body;
    uint32_t fade;
    psfc_length(&tags, RATE, &body, &fade);
    info->rate = RATE;
    info->channels = 2;
    info->bits = 16;
    info->total_frames = body + fade;
    memcpy(info->codec, "QSF", 4);
    if (info->total_frames > (uint64_t)RATE * 86400) return false;

    player_t *p = d->priv = calloc(1, sizeof(*p));
    if (!p) return false;
    loader_t loader = {.sink = {begin_file, feed, end_file}, .player = p};
    if (!psfc_load(d, VERSION, &tags, &loader.sink) ||
        !loader.have_start || !loader.have_samples || rnd_cancelled()) return false;

    machine_t *m = &p->live;
    m->program = p->program;
    m->bank = 0x8000;
    z80_init(&m->cpu);
    m->dsp.samples = p->samples;
    init_pan_tables(&m->dsp);
    init_register_map(&m->dsp);
    p->gain = tags.gain;
    synth_length(&p->clock, body, fade);

    // Only restore into live. The DSP's register pointers always point there.
    // With a small arena one initial state is enough for exact rewinding.
    p->slots = (p->clock.end + RATE - 1) / RATE;
    if (p->slots > MAX_SAVED) p->slots = MAX_SAVED;
    while (p->slots && !(p->saved = malloc(p->slots * sizeof(machine_t)))) p->slots /= 2;
    if (!p->slots) return false;
    p->interval = (p->clock.end + p->slots - 1) / p->slots;
    p->saved[p->stored++] = *m;
    if (!tick(m)) return false;
    *m = p->saved[0];
    return true;
}

static inline int16_t apply_gain(int16_t v, int32_t gain)
{
    int32_t scaled = (v * gain) >> 12;
    return scaled < -32768 ? -32768 : scaled > 32767 ? 32767 : (int16_t)scaled;
}

static int qsf_read(decoder_t *d, int16_t *out, int count)
{
    player_t *p = d->priv;
    int want = synth_want(&p->clock, count), done = 0;
    while (done < want) {
        if (d->io_failed || rnd_cancelled()) {
            d->io_failed = true;
            return -1;
        }
        unsigned limit = p->interval * p->stored;
        if (p->stored < p->slots && p->clock.pos == limit) {
            p->saved[p->stored++] = p->live;
            limit += p->interval;
        }
        int n = want - done;
        if (n > SEEK_BLOCK) n = SEEK_BLOCK;
        if (p->stored < p->slots && p->clock.pos + n > limit) n = limit - p->clock.pos;
        int16_t *dst = out + done * 2;
        for (int i = 0; i < n; i++) {
            if (!tick(&p->live)) {
                d->io_failed = true;
                return -1;
            }
            dst[i * 2] = apply_gain(p->live.dsp.out[0], p->gain);
            dst[i * 2 + 1] = apply_gain(p->live.dsp.out[1], p->gain);
        }
        synth_advance(&p->clock, dst, n, 2);
        done += n;
    }
    return done;
}

static uint64_t qsf_seek(decoder_t *d, uint64_t to)
{
    player_t *p = d->priv;
    if (to > p->clock.end) to = p->clock.end;
    unsigned k = to / p->interval;
    if (k >= p->stored) k = p->stored - 1;
    if (to < p->clock.pos || k * p->interval > p->clock.pos) {
        p->live = p->saved[k];
        p->clock.pos = k * p->interval;
    }
    int16_t scratch[SEEK_BLOCK * 2];
    while (p->clock.pos < to) {
        unsigned n = to - p->clock.pos;
        if (qsf_read(d, scratch, n > SEEK_BLOCK ? SEEK_BLOCK : (int)n) <= 0) {
            d->io_failed = true;
            break;
        }
        if (!decoder_continue()) break;
    }
    return p->clock.pos;
}

static unsigned qsf_levels(const decoder_t *d, uint8_t levels[DECODER_LEVELS])
{
    const player_t *p = d->priv;
    for (int i = 0; i < 19; i++) levels[i] = decoder_level(abs(p->live.dsp.voice_output[i]), 15);
    return 19;
}

static void qsf_close(decoder_t *d)
{
    player_t *p = d->priv;
    for (unsigned i = 0; i < SAMPLE_PAGES; i++) free(p->samples[i]);
    free(p->saved);
    free(p);
    d->priv = NULL;
}

const decoder_ops_t qsf_ops = {
    .open = qsf_open, .read16 = qsf_read, .seek = qsf_seek,
    .close = qsf_close, .levels = qsf_levels
};
