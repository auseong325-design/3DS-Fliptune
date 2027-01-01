// SPDX-License-Identifier: GPL-3.0-only
// Private IOP heap blocks. Host pointers and renderer allocations are never
// exposed to the guest, even when a heap has to grow.
#include "state.h"

static uint32_t extend(p2_t *s, unsigned id, uint32_t n, uint32_t flags)
{
    uint32_t p = p2_alloc(s, n, (flags >> 1) & 1, 0);
    if (!p) return 0;
    for (unsigned j = 0; j < s->m.chunks; j++) if (s->m.mem[j].addr == p) {
        s->m.mem[j].group = id + 1;
        return p;
    }
    return p2_bad(s);
}

static uint32_t reserve(p2_vm *m, unsigned id, uint32_t bytes)
{
    if (!bytes || m->parts >= P2_CHUNKS) return 0;
    for (unsigned j = 0; j < m->chunks; j++) {
        p2_chunk *page = m->mem + j;
        if (page->group != id + 1) continue;
        uint32_t from = page->addr + 32;
        uint32_t end = page->addr + page->size;
        for (unsigned k = 0; k <= m->parts; k++) {
            if (k < m->parts && m->pieces[k].addr < from) continue;
            uint32_t to = k == m->parts || m->pieces[k].addr >= end ? end : m->pieces[k].addr;
            if (from <= to && bytes <= to - from) {
                memmove(m->pieces + k + 1, m->pieces + k, (m->parts - k) * sizeof(*m->pieces));
                m->pieces[k] = (p2_chunk){from, bytes, id + 1};
                m->parts++;
                return from;
            }
            if (to == end) break;
            from = m->pieces[k].addr + m->pieces[k].size;
        }
    }
    return 0;
}

uint32_t p2_heaplib(p2_t *s, unsigned id, const uint32_t *a)
{
    p2_vm *m = &s->m;
    if (id == 4) {
        if (a[0] < 64 || a[0] > PSX_RAM || a[1] > 3) return 0;
        for (unsigned i = 0; i < P2_HEAPS; i++) if (!m->heaps[i].addr) {
            uint32_t base = extend(s, i, a[0], a[1]);
            m->heaps[i] = (p2_heap){base, a[0], a[1]};
            return base;
        }
        return 0;
    }
    unsigned i = 0;
    while (i < P2_HEAPS && a[0] != m->heaps[i].addr) i++;
    if (!a[0] || i == P2_HEAPS) return UINT32_MAX;
    if (id == 5) {
        unsigned keep = 0;
        for (unsigned j = 0; j < m->parts; j++)
            if (m->pieces[j].group != i + 1) m->pieces[keep++] = m->pieces[j];
        m->parts = keep;
        keep = 0;
        for (unsigned j = 0; j < m->chunks; j++)
            if (m->mem[j].group != i + 1) m->mem[keep++] = m->mem[j];
        m->chunks = keep;
        m->heaps[i].addr = 0;
        return 0;
    }
    if (id == 6) {
        if (!a[1] || a[1] > PSX_RAM) return 0;
        uint32_t n = (a[1] + 7) & ~7u;
        uint32_t p = reserve(m, i, n);
        p2_heap *h = m->heaps + i;
        if (p || !(h->flags & 1) || m->parts >= P2_CHUNKS) return p;
        if (!extend(s, i, h->size < n + 32 ? n + 32 : h->size, h->flags)) return 0;
        return reserve(m, i, n);
    }
    if (id == 7) {
        for (unsigned j = 0; j < m->parts; j++) if (m->pieces[j].group == i + 1 && m->pieces[j].addr == a[1]) {
            m->parts--;
            memmove(m->pieces + j, m->pieces + j + 1, (m->parts - j) * sizeof(*m->pieces));
            return 0;
        }
        return UINT32_MAX;
    }
    if (id == 8) {
        uint32_t sum = 0;
        for (unsigned j = 0; j < m->chunks; j++) if (m->mem[j].group == i + 1) sum += m->mem[j].size - 32;
        for (unsigned j = 0; j < m->parts; j++) if (m->pieces[j].group == i + 1) sum -= m->pieces[j].size;
        return sum;
    }
    return p2_unsupported(s, "IOP heap function");
}

// sprintf and vsprintf for driver paths. Only the supported scalar conversions
// are interpreted here. A guest format string is never passed to host stdio.
uint32_t p2_format(p2_t *s, const uint32_t *a, bool list)
{
    const char *fmt = p2_string(s, a[1], 512);
    if (!fmt) return 0;
    char *out = s->m.buffer;
    unsigned index = 0, made = 0;
    for (; *fmt; fmt++) {
        if (made >= P2_ARGS - 1) return p2_bad(s);
        if (*fmt != '%') { out[made++] = *fmt; continue; }
        fmt++;
        if (*fmt == '%') { out[made++] = '%'; continue; }
        bool zero = *fmt == '0';
        unsigned width = 0;
        while (*fmt >= '0' && *fmt <= '9') {
            width = width * 10 + *fmt++ - '0';
            if (width > 64) return p2_unsupported(s, "IOP format width");
        }
        if (*fmt == 'l') fmt++;
        if (index >= 32) return p2_bad(s);
        uint32_t value = list ? p2_get(s, a[2] + index * 4) : index < 2 ? a[2 + index] :
                         p2_get(s, s->m.cpu.r[29] + 16 + (index - 2) * 4);
        index++;
        char temp[16];
        const char *text = NULL;
        unsigned n = 0;
        if (*fmt == 's') {
            text = p2_string(s, value, P2_ARGS);
            if (!text) return 0;
            n = (unsigned)strlen(text);
        } else if (*fmt == 'c') {
            temp[0] = (char)value;
            text = temp;
            n = 1;
        } else {
            if (*fmt != 'd' && *fmt != 'i' && *fmt != 'u' && *fmt != 'x' && *fmt != 'X')
                return p2_unsupported(s, "IOP format conversion");
            bool negative = (*fmt == 'i' || *fmt == 'd') && (int32_t)value < 0;
            if (negative) value = 0u - value;
            unsigned base = *fmt == 'x' || *fmt == 'X' ? 16 : 10;
            do {
                unsigned digit = value % base;
                temp[15 - n++] = digit < 10 ? '0' + digit : (*fmt == 'X' ? 'A' : 'a') + digit - 10;
                value /= base;
            } while (value);
            if (negative && zero) {
                out[made++] = '-';
                if (width) width--;
            } else if (negative) temp[15 - n++] = '-';
            text = temp + 16 - n;
        }
        unsigned pad = n < width ? width - n : 0;
        if (made + n + pad >= P2_ARGS) return p2_bad(s);
        memset(out + made, zero ? '0' : ' ', pad);
        memcpy(out + made + pad, text, n);
        made += n + pad;
    }
    out[made] = 0;
    uint8_t *dst = p2_ram(s, a[0], made + 1);
    if (!dst || !p2_charge(s, made + 1)) return 0;
    memcpy(dst, out, made + 1);
    return made;
}
