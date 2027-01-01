// SPDX-License-Identifier: GPL-3.0-only
// Cooperative IOP waits. All delays and callbacks use the virtual clock.
// The render thread never sleeps or runs an unbounded guest call.
#include "state.h"

static uint64_t get_time(p2_t *s, uint32_t p)
{
    uint8_t *b = p2_ram(s, p, 8);
    return b ? p2_w(b) | (uint64_t)p2_w(b + 4) << 32 : 0;
}

static void set_time(p2_t *s, uint32_t p, uint64_t v)
{
    uint8_t *b = p2_ram(s, p, 8);
    if (!b) return;
    p2_put(b, (uint32_t)v);
    p2_put(b + 4, (uint32_t)(v >> 32));
}

static uint32_t wait(p2_t *s, unsigned state, int64_t when)
{
    p2_vm *m = &s->m;
    if (m->interrupt || m->locked) return p2_bad(s);
    p2_thread *t = m->th + m->current;
    t->state = state;
    t->wait = when;
    p2_yield(&m->cpu);
    return 0;
}

static uint32_t timer(p2_t *s, uint32_t fn, uint32_t arg, int64_t next, unsigned period, unsigned code)
{
    if (!p2_code(fn) || next < 0) return p2_bad(s);
    for (unsigned i = 0; i < P2_ALARMS; i++) if (!s->m.alarm[i].fn) {
        s->m.alarm[i] = (p2_alarm){fn, arg, s->m.cpu.r[28], period, code, next};
        p2_yield(&s->m.cpu);
        return 0;
    }
    return p2_bad(s);
}

static uint32_t cancel(p2_t *s, unsigned kind, uint32_t fn, uint32_t arg)
{
    for (unsigned i = 0; i < P2_ALARMS; i++) {
        p2_alarm *a = &s->m.alarm[i];
        if (a->fn && kind == a->code && (!fn || a->fn == fn) && (kind || arg == a->arg)) {
            a->fn = 0;
            return 0;
        }
    }
    return UINT32_MAX;
}

static uint32_t threads(p2_t *s, unsigned id, const uint32_t *a)
{
    p2_vm *m = &s->m;
    unsigned tid = a[0] - 1;
    p2_thread *t = tid < P2_THREADS && m->th[tid].state ? m->th + tid : NULL;
    p2_thread *self = m->th + m->current;
    switch (id) {
    case 4: {
        const uint8_t *p = p2_ram(s, a[0], 20);
        if (!p) return 0;
        uint32_t pc = p2_w(p + 8), size = p2_w(p + 12), prio = p2_w(p + 16);
        if (!p2_code(pc) || size < 128 || size > PSX_RAM || prio > 127) return p2_bad(s);
        for (unsigned i = 1; i < P2_THREADS; i++) if (!m->th[i].state) {
            uint32_t base = p2_alloc(s, size, 1, 0);
            if (!base) break;
            m->th[i] = (p2_thread){.state = TS_INIT, .start = pc, .gp = m->cpu.r[28],
                                   .stack = base, .sp = base + (size & ~15u) - 32, .priority = prio};
            return i + 1;
        }
        return UINT32_MAX;
    }
    case 5:
        if (!t || t->state != TS_INIT) return UINT32_MAX;
        p2_free(s, t->stack);
        t->state = TS_NONE;
        return 0;
    case 6:
        if (!t || t->state != TS_INIT) return UINT32_MAX;
        memset(t->r, 0, sizeof(t->r));
        t->r[4] = a[1];
        t->r[28] = t->gp;
        t->r[29] = t->sp;
        t->r[31] = P2_RETURN;
        t->pc = t->start;
        t->state = TS_READY;
        p2_yield(&m->cpu);
        return 0;
    case 8: case 9:
        if (m->interrupt) return p2_bad(s);
        if (id == 8 && self->start) self->state = TS_INIT;
        else p2_finish(s);
        p2_yield(&m->cpu);
        return 0;
    case 10: case 11:
        if (!t || !t->start || t == self) return UINT32_MAX;
        t->state = TS_INIT;
        return 0;
    case 14: case 15:
        if (!a[0]) t = self;
        if (!t || a[1] > 127) return UINT32_MAX;
        t->priority = a[1];
        p2_yield(&m->cpu);
        return 0;
    case 16: case 17: p2_yield(&m->cpu); return 0;
    case 20: return m->current + 1;
    case 24:
        if (self->wake) { self->wake--; return 0; }
        return wait(s, TS_SLEEP, 0);
    case 25: case 26:
        if (!t) return UINT32_MAX;
        if (t->state == TS_SLEEP) { t->state = TS_READY; p2_yield(&m->cpu); }
        else t->wake++;
        return 0;
    case 27: case 28: {
        if (!t) return UINT32_MAX;
        uint32_t n = t->wake;
        t->wake = 0;
        return n;
    }
    case 33:
        return wait(s, TS_DELAY, p2_now(s) + ((uint64_t)a[0] * P2_CLOCK + 999999) / 1000000);
    case 34: set_time(s, a[0], p2_now(s)); return 0;
    case 35: case 36: {
        uint64_t ticks = get_time(s, a[0]);
        if (ticks > (uint64_t)P2_CLOCK * 86400) return p2_bad(s);
        return timer(s, a[1], a[2], p2_now(s) + (int64_t)ticks, 0, 0);
    }
    case 37: case 38: return cancel(s, 0, a[0], a[1]);
    case 39: set_time(s, a[1], (uint64_t)a[0] * P2_CLOCK / 1000000); return 0;
    case 40: {
        uint64_t n = get_time(s, a[0]);
        if (a[1]) p2_set(s, a[1], (uint32_t)(n / P2_CLOCK));
        if (a[2]) p2_set(s, a[2], (uint32_t)((n % P2_CLOCK) * 1000000 / P2_CLOCK));
        return 0;
    }
    default: return p2_bad(s);
    }
}

static bool matched(p2_t *s, p2_signal *e, unsigned bits, unsigned mode, uint32_t ptr)
{
    if (mode & ~0x11u) return p2_bad(s);
    if ((mode & 1) ? !(e->value & bits) : (e->value & bits) != bits) return false;
    if (ptr) p2_set(s, ptr, e->value);
    if (mode & 16) e->value = 0;
    return true;
}

static uint32_t signal(p2_t *s, bool event, unsigned id, const uint32_t *a)
{
    p2_vm *m = &s->m;
    p2_signal *list = event ? m->event : m->sem;
    if (id == 4) {
        uint8_t *p = p2_ram(s, a[0], event ? 12 : 16);
        if (!p) return 0;
        uint32_t initial = p2_w(p + 8), limit = event ? UINT32_MAX : p2_w(p + 12);
        if (!limit || initial > limit) return UINT32_MAX;
        for (unsigned i = 0; i < P2_SIGNALS; i++) if (!list[i].used) {
            list[i] = (p2_signal){initial, limit, true};
            return i + 1;
        }
        return UINT32_MAX;
    }
    if (a[0] - 1 >= P2_SIGNALS || !list[a[0] - 1].used) return UINT32_MAX;
    p2_signal *e = list + a[0] - 1;
    unsigned state = event ? TS_EVENT : TS_SEM;
    if (id == 5) {
        for (unsigned i = 0; i < P2_THREADS; i++)
            if (m->th[i].state == state && m->th[i].object == a[0]) return p2_bad(s);
        e->used = false;
        return 0;
    }
    if (id == 6 || id == 7) {
        if (event) e->value |= a[1];
        else if (e->value < e->limit) e->value++;
        else return UINT32_MAX;
        for (unsigned i = 0; i < P2_THREADS; i++) {
            p2_thread *t = m->th + i;
            if (t->state != state || t->object != a[0]) continue;
            if (event && !matched(s, e, t->bits, t->how, t->event_out)) continue;
            t->state = TS_READY;
            p2_yield(&m->cpu);
            if (!event) { e->value--; break; }
        }
        return 0;
    }
    if (event && (id == 8 || id == 9)) { e->value &= a[1]; return 0; }
    if (id == (event ? 10u : 8u) || id == (event ? 11u : 9u)) {
        if (event && matched(s, e, a[1], a[2], a[3])) return 0;
        if (!event && e->value) { e->value--; return 0; }
        if (id & 1) return UINT32_MAX;
        p2_thread *self = m->th + m->current;
        self->object = a[0];
        self->bits = a[1]; self->how = a[2]; self->event_out = a[3];
        return wait(s, state, 0);
    }
    return p2_bad(s);
}

uint32_t p2_kernel(p2_t *s, const p2_import *imp)
{
    p2_vm *m = &s->m;
    const uint32_t *a = m->cpu.r + 4;
    unsigned id = imp->id, period = P2_CLOCK / m->hz;
    int64_t now = p2_now(s), blank = (now / period + 1) * period;
    if (!strcmp(imp->name, "thbase")) return threads(s, id, a);
    if (!strcmp(imp->name, "timrman")) return p2_counter(s, id, a);
    if (!strcmp(imp->name, "thsemap")) return signal(s, false, id, a);
    if (!strcmp(imp->name, "thevent")) return signal(s, true, id, a);
    if (!strcmp(imp->name, "vblank")) {
        if (id == 4 || id == 6) return wait(s, TS_DELAY, blank);
        if (id == 8 && !a[0]) return timer(s, a[2], a[3], blank, period, 1);
        if (id == 9 && !a[0]) return cancel(s, 1, a[1], 0);
    }
    if (!strcmp(imp->name, "intrman")) {
        if (id >= 4 && id <= 7 && a[0]) return p2_counter_irq(s, id, a);
        switch (id) {
        case 4:
            if (a[0] != 0) break;
            return timer(s, a[2], a[3], blank, period, 2);
        case 5: if (!a[0]) return cancel(s, 2, 0, 0); break;
        case 6: if (!a[0]) { m->irq = 1; return 0; } break;
        case 7:
            if (a[0]) break;
            if (a[1]) p2_set(s, a[1], m->irq);
            m->irq = 0;
            return 0;
        case 8: m->locked = 1; return 0;
        case 9: m->locked = 0; return 0;
        case 17:
            p2_set(s, a[0], m->locked ? 0 : 1);
            m->locked = 1;
            return 0;
        case 18: m->locked = !a[0]; return 0;
        case 23: case 24: return m->interrupt;
        default: break;
        }
    }
    return p2_bad(s);
}
