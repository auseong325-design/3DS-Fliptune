// SPDX-License-Identifier: GPL-3.0-only
// Bind the player's R3000A interpreter to a separate IOP address space.
#include "state.h"
#define PSX_UNKNOWN(p) p2_unsupported((p)->owner, "unsupported IOP instruction")
#include "psf/cpu.c"

void p2_yield(psx_t *p)
{
    p->time -= p->cycles;
    p->cycles = 0;
}

void p2_exception(psx_t *p, uint32_t code)
{
    (void)code;
    p2_bad(p->owner);
}

bool p2_trap(psx_t *p, uint32_t n)
{
    p2_t *s = p->owner;
    p2_vm *m = &s->m;
    if (n >= m->nimp || (p->pc & 0x1fffffff) != P2_TRAPS + n * 4 || ++m->deferred > 4096) return false;
    const p2_import *imp = m->imports + n;
    // Libraries registered by the program itself take precedence.
    for (unsigned i = m->nexp; i; i--) {
        p2_export *entry = m->exports + i - 1;
        if (memcmp(imp->name, entry->name, 8)) continue;
        uint32_t pc = p2_get(s, entry->addr + 20 + 4 * imp->id);
        if (!p2_code(pc)) return p2_bad(s);
        p->pc = pc;
        return true;
    }
    p->pc = p->r[31] & ~3u;
    p->r[2] = p2_import_call(s, imp);
    if (m->bad && !s->d->error[0]) {
        snprintf(s->d->error, sizeof(s->d->error), "PSF2: unsupported IOP %.8s #%u", imp->name, imp->id);
        rnd_blame(RND_UNSUPPORTED);
    }
    return !m->bad;
}

static uint32_t *port(psx_t *p, uint32_t a)
{
    if (a >= 0x1f8010c0 && a < 0x1f8010cc) return &p->dma[0][(a - 0x1f8010c0) >> 2];
    if (a >= 0x1f801500 && a < 0x1f80150c) return &p->dma[1][(a - 0x1f801500) >> 2];
    switch (a) {
    case 0x1f801070: return &p->i_stat;
    case 0x1f801074: return &p->i_mask;
    case 0x1f8010f0: return &p->dpcr;
    case 0x1f8010f4: return &p->dicr;
    case 0x1f801570: return &p->dma[2][0];
    case 0x1f801574: return &p->dma[2][1];
    default: return NULL;
    }
}

uint32_t p2_read_slow(psx_t *p, uint32_t a, unsigned n)
{
    p2_t *s = p->owner;
    a &= 0x1fffffff;
    if (a >= 0x1f900000 && a < 0x1f900800 && n != 1 && !(a & (n - 1))) {
        uint32_t reg = a - 0x1f900000;
        uint32_t v = p2_sound_read(s, reg);
        if (n == 4) v |= (uint32_t)p2_sound_read(s, reg + 2) << 16;
        return v;
    }
    if (a >= 0x1f801100 && a < 0x1f801130 && !(a & 3))
        return p2_counter_io(s, (a - 0x1f801100) >> 4, a & 15, false, 0);
    if (a >= 0x1f801480 && a < 0x1f8014b0 && !(a & 3))
        return p2_counter_io(s, 3 + ((a - 0x1f801480) >> 4), a & 15, false, 0);
    uint32_t *q = port(p, a & ~3u);
    if (q) return n == 4 ? *q : n == 2 ? (*q >> ((a & 2) * 8)) & 65535 : (*q >> ((a & 3) * 8)) & 255;
    if (a >= 0x1f800000 && a <= 0x1f800400 - n) {
        uint8_t *q8 = p->scratch + (a - 0x1f800000);
        return n == 4 ? p2_w(q8) : n == 2 ? p2_h(q8) : *q8;
    }
    return p2_bad(s);
}

void p2_write_slow(psx_t *p, uint32_t a, uint32_t v, unsigned n)
{
    p2_t *s = p->owner;
    a &= 0x1fffffff;
    if (a >= 0x1f900000 && a < 0x1f900800 && n != 1 && !(a & (n - 1))) {
        uint32_t reg = a - 0x1f900000;
        p2_sound_write(s, reg, (uint16_t)v);
        if (n == 4) p2_sound_write(s, reg + 2, (uint16_t)(v >> 16));
        return;
    }
    if (a >= 0x1f800000 && a <= 0x1f800400 - n) {
        uint8_t *q = p->scratch + (a - 0x1f800000);
        for (unsigned i = 0; i < n; i++) q[i] = (uint8_t)(v >> (i * 8));
        return;
    }
    if (a >= 0x1f801100 && a < 0x1f801130 && !(a & 3)) {
        p2_counter_io(s, (a - 0x1f801100) >> 4, a & 15, true, n == 2 ? v & 0xffff : v);
        return;
    }
    if (a >= 0x1f801480 && a < 0x1f8014b0 && !(a & 3)) {
        p2_counter_io(s, 3 + ((a - 0x1f801480) >> 4), a & 15, true, n == 2 ? v & 0xffff : v);
        return;
    }
    uint32_t *q = port(p, a & ~3u);
    if (!q || n != 4 || (a & 3)) { p2_bad(s); return; }
    *q = v;
    if ((a == 0x1f8010c8 || a == 0x1f801508) && (v & (1u << 24))) {
        unsigned k = a == 0x1f801508;
        uint32_t words = p->dma[k][1] & 65535, blocks = p->dma[k][1] >> 16;
        if (!blocks) blocks = 1;
        uint32_t size = words * blocks;
        if (!size || size > P2_SRAM / 4 || (v & 2)) { p2_bad(s); return; }
        if (!p2_transfer(s, k, p->dma[k][0], UINT32_MAX, size * 4, !(v & 1))) return;
        p->dma[k][0] += size * 4;
        *q &= ~(1u << 24);
    }
}

bool p2_reset(p2_t *s)
{
    p2_vm *m = &s->m;
    memset(m, 0, sizeof(*m));
    // The ARM ADPCM loop stops at a 16-byte address boundary.
    uint8_t *map = (uint8_t *)(((uintptr_t)s->mem + 15) & ~(uintptr_t)15);
    memset(map, 0, LINES + PSX_RAM + P2_SRAM);
    m->cpu.owner = s;
    m->cpu.ram = map + LINES;
    s->sound = m->cpu.ram + PSX_RAM;
    m->hz = s->tags.refresh == 50 ? 50 : 60;
    p2_sound_reset(s);
    unsigned mod = p2_load(s, p2_find(s, "psf2.irx"));
    s->pos = s->have = 0;
    s->clock.pos = 0;
    return mod && p2_start(s, mod, 0, 0, 0) && !m->bad;
}

static int64_t schedule(p2_t *s, int64_t end, p2_thread **out)
{
    p2_vm *m = &s->m;
    if (m->interrupt) { *out = &m->isr; return end; }
    if (!m->locked) for (unsigned i = 0; i < P2_ALARMS; i++) {
        p2_alarm *a = &m->alarm[i];
        if (!a->fn || (a->code == 2 && !m->irq)) continue;
        if (a->next > m->time) {
            if (a->next < end) end = a->next;
            continue;
        }
        m->alarm_id = i;
        m->interrupt = true;
        m->isr = (p2_thread){.state = TS_READY, .pc = a->fn, .start = a->fn};
        m->isr.r[4] = a->arg;
        m->isr.r[28] = a->gp;
        m->isr.r[29] = P2_FRAME;
        m->isr.r[31] = P2_RETURN;
        *out = &m->isr;
        return end;
    }
    unsigned best = P2_THREADS, priority = UINT_MAX;
    for (unsigned j = 1; j <= P2_THREADS; j++) {
        unsigned i = (m->current + j) % P2_THREADS;
        p2_thread *t = &m->th[i];
        if (t->state == TS_DELAY) {
            if (t->wait <= m->time) t->state = TS_READY;
            else if (t->wait < end) end = t->wait;
        }
        if (t->state == TS_READY && t->priority < priority) {
            priority = t->priority;
            best = i;
        }
    }
    *out = NULL;
    if (best < P2_THREADS) {
        m->current = best;
        *out = &m->th[best];
    }
    return end;
}

static void complete(p2_t *s, p2_thread *t)
{
    p2_vm *m = &s->m;
    if (m->interrupt) {
        m->interrupt = false;
        p2_alarm *a = &m->alarm[m->alarm_id];
        if (a->fn != t->start) return;
        if (!t->r[2]) a->fn = 0;
        else if (!a->code) a->next = m->time + t->r[2];
        else if (!a->period) a->fn = 0;
        else if (a->next <= m->time) a->next += ((m->time - a->next) / a->period + 1) * a->period;
    } else if (t->start) t->state = TS_INIT;
    else p2_finish(s);
}

bool p2_block(p2_t *s, unsigned n)
{
    p2_vm *m = &s->m;
    if (!n || n > P2_BLOCK || m->bad || rnd_cancelled()) return false;
    int64_t end = (int64_t)(m->samples + n) * P2_TICK;
    m->block_at = m->deferred = m->mix_work = 0;
    if (!(m->trials++ & 15)) m->busy = m->work = m->window_work = 0;
    while (m->time < end) {
        p2_thread *t;
        int64_t until = schedule(s, end, &t);
        if (!t) { m->time = until; continue; }
        psx_t *p = &m->cpu;
        memcpy(p->r, t->r, sizeof(t->r));
        p->pc = t->pc;
        p->time = until;
        p->cycles = (int32_t)(until - m->time);
        p2_run(p, P2_RETURN, 8192);
        if (p->dead || m->bad || rnd_cancelled()) return p2_bad(s);
        int64_t now = p2_now(s);
        if (now <= m->time) return p2_bad(s);
        if (now > until) now = until;
        m->busy += (unsigned)(now - m->time);
        if (m->busy > 360000) return p2_unsupported(s, "IOP execution limit");
        m->time = now;
        memcpy(t->r, p->r, sizeof(t->r));
        t->pc = p->pc;
        if (t->pc == P2_RETURN && t->state == TS_READY) complete(s, t);
        if (m->bad) return false;
    }
    if (!p2_sound_flush(s, end) || m->block_at != n) return false;
    // ~78% of a New 3DS at 48 kHz and 2.5 cycles per instruction. Also
    // account for guest execution, library calls and copies across 16 blocks.
    enum { LIMIT = 5250 };
    m->window_work += m->mix_work + 320 * m->deferred;
    if (m->mix_work > LIMIT * n ||
        (!(m->trials & 15) && m->window_work + m->busy * 18 + m->work / 4 > LIMIT * P2_BLOCK * 16))
        return p2_unsupported(s, "New 3DS rendering budget");
    return true;
}
