// SPDX-License-Identifier: GPL-3.0-only
// Subset of IOP library services used by stand-alone PSF2 drivers.
// The guest can access its own RAM and the validated overlay only.
#include "state.h"

static uint32_t io(p2_t *s, unsigned id, const uint32_t *a)
{
    p2_fd *list = s->m.fd;
    if (id == 4) {
        const char *name = p2_string(s, a[0], 272);
        p2_file *f = name ? p2_find(s, name) : NULL;
        if (!f) return (uint32_t)-2;
        for (unsigned i = 3; i < P2_FDS; i++) if (!list[i].f) {
            list[i] = (p2_fd){.f = f};
            return i;
        }
        return (uint32_t)-24;
    }
    if (id == 7 && (a[0] == 1 || a[0] == 2)) return a[2]; // Guest console.
    if (a[0] >= P2_FDS || !list[a[0]].f) return (uint32_t)-9;
    p2_fd *d = &list[a[0]];
    switch (id) {
    case 5: d->f = NULL; return 0;
    case 6: {
        uint32_t left = d->pos < d->f->len ? d->f->len - d->pos : 0;
        uint32_t n = a[2] < left ? a[2] : left;
        if (!n) return 0;
        uint8_t *p = p2_ram(s, a[1], n);
        if (!p || !p2_charge(s, n)) return 0;
        memcpy(p, d->f->data + d->pos, n);
        d->pos += n;
        return n;
    }
    case 8: {
        if (a[2] > 2) return (uint32_t)-22;
        int64_t pos = a[2] == 0 ? 0 : a[2] == 1 ? d->pos : d->f->len;
        pos += (int32_t)a[1];
        if (pos < 0 || pos > INT32_MAX) return (uint32_t)-22;
        return d->pos = (uint32_t)pos;
    }
    default: return p2_bad(s);
    }
}

static uint32_t memory(p2_t *s, unsigned id, const uint32_t *a)
{
    p2_vm *m = &s->m;
    switch (id) {
    case 4: return p2_alloc(s, a[1], a[0], a[2]);
    case 5: return p2_free(s, a[0]) ? 0 : UINT32_MAX;
    case 6: return PSX_RAM;
    case 7: case 8: {
        uint32_t best = 0, from = KERNEL_END;
        for (unsigned i = 0; i <= m->chunks; i++) {
            uint32_t to = i == m->chunks ? P2_TOP : m->mem[i].addr;
            uint32_t gap = to - from;
            if (id == 8) best += gap;
            else if (gap > best) best = gap;
            if (i < m->chunks) from = to + m->mem[i].size;
        }
        return best;
    }
    case 9: case 10:
        for (unsigned i = 0; i < m->chunks; i++) {
            p2_chunk *b = m->mem + i;
            if ((a[0] & 0x1fffffff) - b->addr < b->size) return id == 9 ? b->addr : b->size;
        }
        return UINT32_MAX;
    case 14: return 0;
    default: return p2_bad(s);
    }
}

static uint32_t sysclib(p2_t *s, unsigned id, const uint32_t *a)
{
    uint32_t n = a[2], x = a[0], y = a[1];
    if (id == 19 || id == 42) return p2_format(s, a, id == 42);
    if (id == 6 || id == 7) {
        unsigned base = id == 6 ? 'a' : 'A';
        return x - base < 26 ? x ^ 32 : x;
    }
    if ((id >= 10 && id <= 17) || id == 40 || id == 41) {
        if (id == 17) n = y;
        if (id >= 40) {
            if (n > PSX_RAM / 4) return p2_bad(s);
            n *= 4;
        }
        if (!p2_charge(s, n)) return 0;
        uint8_t *p = p2_ram(s, x, n);
        if (!p) return 0;
        if (id == 10) {
            const uint8_t *b = memchr(p, y, n);
            return b ? x + (uint32_t)(b - p) : 0;
        }
        if (id == 14 || id == 17) { memset(p, id == 14 ? (uint8_t)y : 0, n); return x; }
        if (id == 41) {
            for (uint32_t i = 0; i < n; i += 4) p2_put(p + i, y);
            return x;
        }
        uint8_t *q = p2_ram(s, y, n);
        if (!q) return 0;
        if (id == 11 || id == 15) return (uint32_t)memcmp(p, q, n);
        if (id == 16) memmove(q, p, n);
        else memmove(p, q, n);
        return x;
    }
    const char *p = id == 23 || id == 30 ? "" : p2_string(s, x, 4096);
    if (!p) return 0;
    size_t len = strlen(p);
    if (!p2_charge(s, (uint32_t)len)) return 0;
    if (id == 27) return (uint32_t)len;
    if (id == 21 || id == 25 || id == 26 || id == 32) {
        const char *c = id == 21 || id == 25 ? strchr(p, (uint8_t)y) : strrchr(p, (uint8_t)y);
        return c ? x + (uint32_t)(c - p) : 0;
    }
    const char *q = p2_string(s, y, 4096);
    if (!q) return 0;
    size_t qlen = strlen(q);
    if (!p2_charge(s, (uint32_t)qlen)) return 0;
    if (id == 22 || id == 29) return (uint32_t)(id == 22 ? strcmp(p, q) : strncmp(p, q, n));
    if (id == 34) {
        const char *c = strstr(p, q);
        return c ? x + (uint32_t)(c - p) : 0;
    }
    if (id == 20 || id == 23 || id == 28 || id == 30) {
        if ((id == 28 || id == 30) && qlen > n) qlen = n;
        unsigned size = id == 30 ? n : (unsigned)(len + qlen + 1);
        if (!p2_charge(s, size)) return 0;
        uint8_t *dst = p2_ram(s, x, size);
        if (!dst) return 0;
        memmove(dst + len, q, qlen);
        memset(dst + len + qlen, 0, size - len - qlen);
        return x;
    }
    return p2_bad(s);
}

static uint32_t loadcore(p2_t *s, unsigned id, const uint32_t *a)
{
    p2_vm *m = &s->m;
    if (id == 4 || id == 5) return 0; // The interpreter has no code cache.
    const uint8_t *p = p2_ram(s, a[0], 20);
    if (!p) return 0;
    if (id == 6 || id == 10) {
        if (m->nexp >= P2_EXPORTS || p2_w(p) != 0x41c00000) return p2_bad(s);
        p2_export *entry = &m->exports[m->nexp++];
        memcpy(entry->name, p + 12, 8);
        entry->addr = a[0];
        return 0;
    }
    if (id == 11) {
        for (unsigned i = m->nexp; i; i--) if (!memcmp(m->exports[i-1].name, p + 12, 8)) return m->exports[i-1].addr;
        return 0;
    }
    return p2_bad(s);
}

static uint32_t modload(p2_t *s, unsigned id, const uint32_t *a)
{
    unsigned mod;
    if (id == 6 || id == 7) {
        const char *name = p2_string(s, a[0], 272);
        p2_file *file = name ? p2_find(s, name) : NULL;
        if (!file) return (uint32_t)-2;
        if (!p2_charge(s, file->len)) return 0;
        mod = p2_load(s, file);
        if (!mod) return p2_bad(s);
        if (id == 6) return mod;
        if (!p2_start(s, mod, a[1], a[2], a[3])) return p2_bad(s);
    } else if (id == 8) {
        mod = a[0];
        if (!p2_start(s, mod, a[2], a[3], p2_get(s, s->m.cpu.r[29] + 16))) return p2_bad(s);
    } else return p2_bad(s);
    return mod;
}

static uint32_t dmac(p2_t *s, unsigned id, const uint32_t *a)
{
    psx_t *p = &s->m.cpu;
    if (id >= 14 && id <= 17) {
        uint32_t *r = id < 16 ? &p->dpcr : &p->dma[2][0];
        if (!(id & 1)) *r = a[0];
        return *r;
    }
    if (a[0] != 4 && a[0] != 7) return p2_unsupported(s, "non-audio IOP DMA");
    unsigned k = a[0] == 7;
    uint32_t *d = p->dma[k];
    uint32_t hw = k ? 0x1f801500 : 0x1f8010c0;
    if (id >= 4 && id <= 9) {
        unsigned i = (id - 4) / 2;
        if (!(id & 1)) p2_write_slow(p, hw + 4 * i, a[1], 4);
        return d[i];
    }
    if (id == 28) {
        uint32_t dir = p2_get(s, p->r[29] + 16);
        if (dir > 1 || !a[2] || !a[3] || a[2] > 65535 || a[3] > 65535) return p2_bad(s);
        d[0] = a[1];
        d[1] = a[2] | a[3] << 16;
        d[2] = 0x200 | dir;
        return 1;
    }
    if (id == 32) {
        p2_write_slow(p, hw + 8, d[2] | (1u << 24), 4);
        return 0;
    }
    if (id >= 33 && id <= 35) {
        uint32_t *r = k ? &p->dma[2][0] : &p->dpcr;
        unsigned shift = k ? 0 : 16;
        if (id == 33) *r = (*r & ~(7u << shift)) | (a[1] & 7) << shift;
        if (id == 34) *r |= 8u << shift;
        if (id == 35) *r &= ~(8u << shift);
        return 0;
    }
    return p2_unsupported(s, "IOP DMA service");
}

uint32_t p2_import_call(p2_t *s, const p2_import *imp)
{
    const char *name = imp->name;
    unsigned id = imp->id;
    const uint32_t *a = s->m.cpu.r + 4;
    if (!strcmp(name, "libsd")) return p2_libsd(s, id);
    if (!strcmp(name, "sysclib")) return sysclib(s, id, a);
    if (!strcmp(name, "sysmem")) return memory(s, id, a);
    if (!strcmp(name, "heaplib")) return p2_heaplib(s, id, a);
    if (!strcmp(name, "dmacman")) return dmac(s, id, a);
    if (!strcmp(name, "ioman")) return io(s, id, a);
    if (!strcmp(name, "loadcore")) return loadcore(s, id, a);
    if (!strcmp(name, "modload")) return modload(s, id, a);
    if (!strcmp(name, "stdio") && (id == 4 || id == 6 || id == 7 || id == 9)) return 0;
    return p2_kernel(s, imp);
}
