// SPDX-License-Identifier: GPL-3.0-only
// PSF2 is an IOP program and a private file system, never a host executable.
// All guest addresses and import identifiers below are integers.
#pragma once

#include <limits.h>
#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "decoder.h"
#include "psf/container.h"
#include "synth.h"

#define psx_read_slow p2_read_slow
#define psx_write_slow p2_write_slow
#define psx_yield p2_yield
#define psx_exception p2_exception
#define kernel_trap p2_trap
#define r3000_run p2_run
#include "psf/psx.h"
#include "psf/spu.h"

enum {
    P2_RATE = 48000, P2_CLOCK = 36864000, P2_TICK = P2_CLOCK / P2_RATE,
    P2_BLOCK = 128, P2_SRAM = 2 << 20, P2_MAX_DISK = 12 << 20,
    P2_FILES = 512, P2_FDS = 32, P2_THREADS = 32, P2_CHUNKS = 256,
    P2_MODULES = 24, P2_EXPORTS = 32, P2_IMPORTS = 1024,
    P2_SIGNALS = 32, P2_ALARMS = 16, P2_ARGS = 1024, P2_TIMERS = 6, P2_HEAPS = 8,
    P2_RETURN = 0x400, P2_TRAPS = 0x1000,
    P2_TOP = PSX_RAM - 0x4000, P2_FRAME = P2_TOP + 0x3fc0
};

typedef struct {
    char name[256];
    uint8_t *data;
    uint32_t len;
    uint8_t layer;
    bool dir;
} p2_file;

typedef struct {
    unsigned count, bytes, nodes, blocks, layer;
    p2_file files[P2_FILES];
} p2_disk;

typedef struct {
    uint32_t addr, size;
    uint16_t group;
} p2_chunk;

typedef struct {
    char name[9];
    uint32_t addr;
} p2_export;

typedef struct {
    char name[9];
    uint16_t id;
} p2_import;

typedef struct {
    uint32_t base, end, pc, gp;
    p2_file *image;
} p2_module;

typedef struct {
    p2_file *f;
    uint32_t pos;
} p2_fd;

enum { TS_NONE, TS_INIT, TS_READY, TS_SLEEP, TS_DELAY, TS_SEM, TS_EVENT, TS_CHILD };
typedef struct {
    uint32_t r[34], pc, start, gp, sp, stack, back;
    uint32_t object, bits, how, result, wake, event_out;
    int64_t wait;
    unsigned priority, state;
} p2_thread;

typedef struct {
    uint32_t value, limit;
    bool used;
} p2_signal;

typedef struct {
    uint32_t mode, value, compare, divide, fn, arg, gp;
    int64_t since;
    bool allocated, enabled;
} p2_timer;

typedef struct {
    uint32_t addr, size, flags;
} p2_heap;

typedef struct {
    uint32_t fn, arg, gp, period, code;
    int64_t next;
} p2_alarm;

enum { ENV_OFF, ENV_ATTACK, ENV_DECAY, ENV_SUSTAIN, ENV_RELEASE };
typedef struct {
    spu_buffer_t data;
    uint32_t pos, next, loop, step, inverse, count;
    int32_t level;
    uint8_t phase, flags;
    bool fixed;
} p2_voice;

typedef struct {
    int32_t level, step, low, high;
    uint32_t count, increment;
} p2_slide;

typedef struct {
    uint32_t base, size, cursor, taps[2][12];
    int16_t input[2][64], output[2][64];
    unsigned head;
    bool prepared;
} p2_room;

typedef struct {
    p2_voice voice[24];
    p2_slide slide[25][2]; // 0..23 voices, then the core master
    uint32_t on, sweeping;
    int32_t noise_clock;
    uint16_t noise;
    p2_room room;
    uint8_t effect[20];
} p2_core;

typedef struct {
    uint16_t io[0x400];
    p2_core core[2];
    int32_t mix[2][2 * P2_BLOCK], wet[2][2 * P2_BLOCK], separate[P2_BLOCK * 2], paired[P2_BLOCK * 2];
    int16_t modulator[P2_BLOCK], noise[P2_BLOCK];
    bool triggered;
} p2_spu;

typedef struct {
    psx_t cpu;
    p2_chunk mem[P2_CHUNKS];
    p2_module mod[P2_MODULES];
    p2_import imports[P2_IMPORTS];
    p2_export exports[P2_EXPORTS];
    p2_fd fd[P2_FDS];
    p2_thread th[P2_THREADS], isr;
    p2_signal sem[P2_SIGNALS], event[P2_SIGNALS];
    p2_alarm alarm[P2_ALARMS];
    p2_timer timers[P2_TIMERS];
    p2_heap heaps[P2_HEAPS];
    p2_chunk pieces[P2_CHUNKS];
    unsigned parts;
    char buffer[P2_ARGS];
    unsigned chunks, modules, nimp, nexp, current, alarm_id;
    uint32_t irq, locked, hz, deferred;
    int64_t time;
    uint64_t samples;
    unsigned block_at, busy, work, trials, mix_work, window_work;
    bool interrupt, bad, started;
    p2_spu spu;
} p2_vm;

typedef struct {
    decoder_t *d;
    psfc_tags_t tags;
    synth_clock_t clock;
    p2_disk disk;
    uint8_t *mem, *sound;
    int32_t held[P2_BLOCK * 2];
    unsigned pos, have;
    p2_vm m;
} p2_t;

static inline bool p2_bad(p2_t *s)
{
    s->m.bad = s->m.cpu.dead = true;
    s->m.cpu.cycles = 0;
    return false;
}

static inline bool p2_unsupported(p2_t *s, const char *feature)
{
    if (!s->d->error[0]) snprintf(s->d->error, sizeof(s->d->error), "PSF2: %s", feature);
    rnd_blame(RND_UNSUPPORTED);
    return p2_bad(s);
}

static inline uint16_t p2_h(const uint8_t *p)
{
    return p[0] | (uint16_t)p[1] << 8;
}

static inline uint32_t p2_w(const uint8_t *p)
{
    return p2_h(p) | (uint32_t)p2_h(p + 2) << 16;
}

static inline void p2_put(uint8_t *p, uint32_t v)
{
    p[0] = v; p[1] = v >> 8; p[2] = v >> 16; p[3] = v >> 24;
}

static inline bool p2_range(uint32_t at, uint32_t n, uint32_t end)
{
    return at <= end && n <= end - at;
}

static inline uint8_t *p2_ram(p2_t *s, uint32_t at, uint32_t n)
{
    at &= 0x1fffffff;
    if (!p2_range(at, n, PSX_RAM)) { p2_bad(s); return NULL; }
    return s->m.cpu.ram + at;
}

static inline uint32_t p2_get(p2_t *s, uint32_t at)
{
    const uint8_t *p = p2_ram(s, at, 4);
    return p ? p2_w(p) : 0;
}

static inline void p2_set(p2_t *s, uint32_t at, uint32_t v)
{
    uint8_t *p = p2_ram(s, at, 4);
    if (p) p2_put(p, v);
}

static inline bool p2_code(uint32_t at)
{
    at &= 0x1fffffff;
    return !(at & 3) && at >= KERNEL_END && at < P2_TOP;
}

static inline int64_t p2_now(p2_t *s)
{
    return psx_now(&s->m.cpu);
}

bool p2_section(void *user, decoder_t *d, uint32_t bytes);
p2_file *p2_find(p2_t *s, const char *name);
const char *p2_string(p2_t *s, uint32_t at, uint32_t size);
uint32_t p2_alloc(p2_t *s, uint32_t n, unsigned mode, uint32_t at);
bool p2_free(p2_t *s, uint32_t addr);
unsigned p2_load(p2_t *s, p2_file *file);
bool p2_start(p2_t *s, unsigned id, uint32_t len, uint32_t args, uint32_t result);
void p2_finish(p2_t *s);
uint32_t p2_import_call(p2_t *s, const p2_import *imp);
uint32_t p2_kernel(p2_t *s, const p2_import *imp);
uint32_t p2_counter(p2_t *s, unsigned id, const uint32_t *a);
uint32_t p2_counter_irq(p2_t *s, unsigned id, const uint32_t *a);
uint32_t p2_counter_io(p2_t *s, unsigned i, unsigned reg, bool write, uint32_t value);
uint32_t p2_heaplib(p2_t *s, unsigned id, const uint32_t *a);
uint32_t p2_format(p2_t *s, const uint32_t *a, bool list);
static inline bool p2_charge(p2_t *s, uint32_t n)
{
    if (n > (8u << 20) - s->m.work) return p2_bad(s);
    s->m.work += n;
    return true;
}

bool p2_transfer(p2_t *s, unsigned k, uint32_t ram, uint32_t where, uint32_t n, bool read);
void p2_sound_reset(p2_t *s);
bool p2_sound_flush(p2_t *s, int64_t cycles);
bool p2_effect(p2_t *s, unsigned k, int32_t *dry, const int32_t *wet, unsigned n);
uint16_t p2_sound_read(p2_t *s, unsigned reg);
void p2_sound_write(p2_t *s, unsigned reg, uint16_t v);
uint32_t p2_libsd(p2_t *s, unsigned id);
uint32_t p2_preset(p2_t *s, unsigned id, const uint32_t *a);
bool p2_block(p2_t *s, unsigned n);
bool p2_reset(p2_t *s);
