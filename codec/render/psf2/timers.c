// SPDX-License-Identifier: GPL-3.0-only
// Six IOP root counters. Support system-clock timing only, including the
// usual periodic compare interrupt. Unsupported clock sources fail explicitly.
#include "state.h"

static unsigned irq_of(unsigned i) { return i < 3 ? i + 4 : i + 11; }
static uint32_t mask_of(unsigned i) { return i < 3 ? 65535 : UINT32_MAX; }
static uint32_t handle_of(unsigned i)
{
    return (i + 1) * 0x10000000u | (i < 3 ? 0x1f80110 + i : 0x1f80148 + i - 3);
}

static uint32_t value_of(const p2_timer *t, unsigned i, int64_t now)
{
    if (!t->divide) return t->value;
    uint64_t ticks = (uint64_t)(now - t->since) / t->divide + t->value;
    if ((t->mode & 8) && t->compare) ticks %= t->compare;
    return (uint32_t)ticks & mask_of(i);
}

static void arm(p2_t *s, unsigned i)
{
    p2_vm *m = &s->m;
    p2_timer *t = &m->timers[i];
    p2_alarm *a = NULL;
    for (unsigned j = 0; j < P2_ALARMS; j++) {
        if (m->alarm[j].code == 10 + i) { a = &m->alarm[j]; a->fn = 0; break; }
        if (!m->alarm[j].fn) a = &m->alarm[j];
    }
    if (!t->fn || !t->enabled || !t->divide || !(t->mode & 0x30)) return;
    if (!a || (t->mode & 0x20) || !(t->mode & 8) || !t->compare || t->compare > UINT32_MAX / t->divide) {
        p2_unsupported(s, "IOP counter mode");
        return;
    }
    int64_t now = p2_now(s);
    uint32_t left = t->compare - value_of(t, i, now);
    uint32_t period = t->mode & 64 ? t->compare * t->divide : 0;
    int64_t at = now + (int64_t)left * t->divide - (now - t->since) % t->divide;
    *a = (p2_alarm){t->fn, t->arg, t->gp, period, 10 + i, at};
    p2_yield(&m->cpu);
}

uint32_t p2_counter_io(p2_t *s, unsigned i, unsigned reg, bool write, uint32_t value)
{
    if (i >= P2_TIMERS) return p2_bad(s);
    p2_timer *t = s->m.timers + i;
    int64_t now = p2_now(s);
    value &= mask_of(i);
    if (reg == 0) {
        if (!write) return value_of(t, i, now);
        t->value = value;
        t->since = now;
    } else if (reg == 4) {
        if (!write) return t->mode;
        if (value & (1 | 256)) return p2_unsupported(s, "gated or externally clocked IOP timer");
        static const unsigned div[] = {1,8,16,256};
        t->mode = value & 65535;
        t->since = now;
        t->value = 0;
        t->divide = i < 3 ? (value & 512 ? 8 : 1) : div[value >> 13 & 3];
    } else if (reg == 8) {
        if (!write) return t->compare;
        t->compare = value;
    } else return p2_bad(s);
    arm(s, i);
    return 0;
}

uint32_t p2_counter_irq(p2_t *s, unsigned id, const uint32_t *a)
{
    unsigned i = 0;
    while (i < P2_TIMERS && irq_of(i) != a[0]) i++;
    if (i == P2_TIMERS) return p2_unsupported(s, "IOP interrupt source");
    p2_timer *t = &s->m.timers[i];
    if (id == 4) {
        if (!p2_code(a[2])) return p2_bad(s);
        t->fn = a[2];
        t->arg = a[3];
        t->gp = s->m.cpu.r[28];
    } else if (id == 5) t->fn = 0;
    else if (id == 6) t->enabled = true;
    else if (id == 7) {
        if (a[1]) p2_set(s, a[1], t->enabled);
        t->enabled = false;
    } else return p2_bad(s);
    arm(s, i);
    return 0;
}

uint32_t p2_counter(p2_t *s, unsigned id, const uint32_t *a)
{
    if (id == 4) {
        if (a[0] != 1 || (a[1] != 16 && a[1] != 32)) return p2_unsupported(s, "IOP timer input");
        static const uint8_t order[] = {2,5,4,3,0,1};
        for (unsigned j = 0; j < P2_TIMERS; j++) {
            unsigned i = order[j], max = i == 2 ? 8 : i >= 4 ? 256 : 1;
            p2_timer *t = s->m.timers + i;
            if (t->allocated || a[1] != (i < 3 ? 16u : 32u) || a[2] > max) continue;
            *t = (p2_timer){.allocated = true, .since = p2_now(s), .divide = 1};
            return handle_of(i);
        }
        return UINT32_MAX;
    }
    unsigned i = (a[0] >> 28) - 1;
    if (i >= P2_TIMERS || a[0] != handle_of(i) || !s->m.timers[i].allocated) return UINT32_MAX;
    switch (id) {
    case 6: s->m.timers[i] = (p2_timer){0}; arm(s, i); return 0;
    case 7: case 8: return p2_counter_io(s, i, 4, id == 7, a[1]);
    case 9: case 10: return p2_counter_io(s, i, 0, id == 9, a[1]);
    case 11: case 12: return p2_counter_io(s, i, 8, id == 11, a[1]);
    case 16: return irq_of(i);
    default: return p2_unsupported(s, "IOP timer service");
    }
}
