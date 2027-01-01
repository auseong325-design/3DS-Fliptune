// SPDX-License-Identifier: GPL-3.0-only
// Relocatable little-endian MIPS IRX. Only its bytes in IOP RAM are ever
// interpreted. There is no host symbol resolution, JIT or native loading.
#include "state.h"

const char *p2_string(p2_t *s, uint32_t at, uint32_t size)
{
    at &= 0x1fffffff;
    if (at < PSX_RAM) {
        if (size > PSX_RAM - at) size = PSX_RAM - at;
        const char *p = (const char *)s->m.cpu.ram + at;
        if (memchr(p, 0, size)) return p;
    }
    p2_bad(s);
    return NULL;
}

uint32_t p2_alloc(p2_t *s, uint32_t n, unsigned mode, uint32_t at)
{
    p2_vm *m = &s->m;
    if (mode > 2 || !n || n > P2_TOP - KERNEL_END || m->chunks == P2_CHUNKS) return 0;
    n = (n + 255) & ~255u;
    for (unsigned i = 0; i <= m->chunks; i++) {
        unsigned j = mode == 1 ? m->chunks - i : i;
        uint32_t low = j ? m->mem[j - 1].addr + m->mem[j - 1].size : KERNEL_END;
        uint32_t high = j < m->chunks ? m->mem[j].addr : P2_TOP;
        if (n > high - low) continue;
        uint32_t p = mode == 0 ? low : mode == 1 ? high - n : at & 0x1fffffff;
        if (p < low || p > high - n || (p & 255)) continue;
        memmove(m->mem + j + 1, m->mem + j, (m->chunks - j) * sizeof(*m->mem));
        m->mem[j] = (p2_chunk){.addr = p, .size = n};
        m->chunks++;
        return p;
    }
    return 0;
}

bool p2_free(p2_t *s, uint32_t addr)
{
    p2_vm *m = &s->m;
    for (unsigned i = 0; i < m->chunks; i++) {
        if (m->mem[i].addr != (addr & 0x1fffffff)) continue;
        m->chunks--;
        memmove(m->mem + i, m->mem + i + 1, (m->chunks - i) * sizeof(*m->mem));
        return true;
    }
    return false;
}

static bool reloc(uint8_t *dst, uint32_t size, uint32_t base, const uint8_t *r, uint32_t bytes)
{
    uint32_t high = 0, count = 0;
    if (bytes & 7) return false;
    for (uint32_t i = 0; i < bytes; i += 8) {
        uint32_t at = p2_w(r + i), op = p2_w(r + i + 4) & 255;
        if ((at & 3) || !p2_range(at, 4, size)) return false;
        uint32_t v = p2_w(dst + at);
        if (count && op != 5 && op != 6) return false;
        switch (op) {
        case 0: continue;
        case 2: v += base; break;
        case 4: v = (v & 0xfc000000u) | ((v + (base >> 2)) & 0x3ffffff); break;
        case 5:
            if (!count) high = i;
            count++;
            continue;
        case 6: {
            uint32_t carry = (base + (v & 65535)) >> 16;
            // HI16 pairs with a signed immediate. Account for both the
            // original sign extension and any new carry through bit 15.
            carry += (((base + v) >> 15) & 1) - ((v >> 15) & 1);
            for (uint32_t j = 0; j < count; j++) {
                uint8_t *p = dst + p2_w(r + high + j * 8);
                uint32_t hi = p2_w(p);
                p2_put(p, (hi & 0xffff0000u) | ((hi + carry) & 65535));
            }
            count = 0;
            v = (v & 0xffff0000u) | ((v + base) & 65535);
            break;
        }
        default: return false;
        }
        p2_put(dst + at, v);
    }
    return count == 0;
}

static bool imports(p2_t *s, uint8_t *dst, uint32_t size)
{
    p2_vm *m = &s->m;
    for (uint32_t i = 0; i + 28 <= size; i += 4) {
        const uint8_t *head = dst + i;
        if (p2_w(head) != 0x41e00000 || p2_w(head + 4) || !head[12]) continue;
        uint32_t at = i + 20;
        while (p2_range(at, 8, size) && p2_w(dst + at) == 0x03e00008) {
            uint32_t id = p2_w(dst + at + 4);
            if ((id >> 16) != 0x2400 || m->nimp == P2_IMPORTS) return false;
            p2_import *imp = &m->imports[m->nimp];
            memcpy(imp->name, head + 12, 8);
            imp->id = (uint16_t)id;
            uint32_t hook = P2_TRAPS + m->nimp * 4;
            p2_set(s, hook, KERNEL_TRAP(m->nimp));
            p2_put(dst + at, 0x08000000 | (hook >> 2));
            at += 8;
            m->nimp++;
        }
        if (!p2_range(at, 8, size) || p2_w(dst + at) || p2_w(dst + at + 4)) return false;
        i = at + 4;
    }
    return true;
}

unsigned p2_load(p2_t *s, p2_file *file)
{
    if (!file || file->len < 52 || file->len > (4u << 20) || s->m.modules == P2_MODULES) return 0;
    const uint8_t *h = file->data;
    uint32_t size = file->len;
    if (memcmp(h, "\177ELF\1\1\1", 7) || (p2_h(h + 16) & 0xfffeu) != 0xff80 ||
        p2_h(h + 18) != 8 || p2_w(h + 20) != 1 || p2_h(h + 40) != 52) return 0;
    uint32_t entry = p2_w(h + 24), ph = p2_w(h + 28), sh = p2_w(h + 32);
    uint32_t pn = p2_h(h + 44), sn = p2_h(h + 48);
    if (!pn || pn > 8 || p2_h(h + 42) != 32 || !p2_range(ph, pn * 32, size) ||
        !sn || sn > 256 || p2_h(h + 46) != 40 || !p2_range(sh, sn * 40, size)) return 0;
    uint32_t off = 0, bytes = 0, space = 0, gp = 0, text = 0;
    for (unsigned i = 0; i < pn; i++) {
        const uint8_t *p = h + ph + 32 * i;
        uint32_t type = p2_w(p);
        if (type == 1) {
            if (space || p2_w(p + 8)) return 0;
            off = p2_w(p + 4);
            bytes = p2_w(p + 16);
            space = p2_w(p + 20);
            if (!bytes || bytes > space || !p2_range(off, bytes, size) || space >= PSX_RAM) return 0;
        } else if (type == 0x70000080) {
            uint32_t meta = p2_w(p + 4);
            if (!p2_range(meta, 24, size) || p2_w(p + 16) < 24) return 0;
            gp = p2_w(h + meta + 8);
            text = p2_w(h + meta + 12);
        }
    }
    if (!space || (entry & 3) || !p2_range(entry, 4, bytes) || text > bytes) return 0;
    uint32_t base = p2_alloc(s, space, 0, 0);
    if (!base) return 0;
    uint8_t *dst = s->m.cpu.ram + base;
    memset(dst, 0, space);
    memcpy(dst, h + off, bytes);
    uint32_t total = 0;
    for (unsigned i = 0; i < sn; i++) {
        const uint8_t *p = h + sh + 40 * i;
        uint32_t type = p2_w(p + 4), at = p2_w(p + 16), len = p2_w(p + 20);
        if (type != 8 && !p2_range(at, len, size)) return 0;
        if (type == 9) {
            if (len > size - total || !reloc(dst, bytes, base, h + at, len)) return 0;
            total += len;
        } else if (type == 0x70000080) {
            if (len < 24) return 0;
            gp = p2_w(h + at + 8);
            text = p2_w(h + at + 12);
        } else if (type == 4) return 0;
    }
    if (text > bytes || !imports(s, dst, text ? text : bytes)) return 0;
    p2_module *m = &s->m.mod[s->m.modules++];
    *m = (p2_module){base, base + space, base + entry, gp == UINT32_MAX ? 0 : base + gp, file};
    return s->m.modules;
}

bool p2_start(p2_t *s, unsigned id, uint32_t len, uint32_t args, uint32_t result)
{
    p2_vm *m = &s->m;
    if (!id || id > m->modules || len > P2_ARGS || m->interrupt) return false;
    unsigned t = m->started ? 1 : 0;
    m->started = true;
    while (t < P2_THREADS && m->th[t].state) t++;
    if (t == P2_THREADS) return false;
    p2_module *mod = &m->mod[id - 1];
    uint32_t stack = p2_alloc(s, 0x4000, 1, 0);
    if (!stack) return false;
    // argv[0] includes the device prefix and the real IRX filename.
    uint32_t name = stack + 128;
    const char *path = mod->image->name;
    uint8_t *p = m->cpu.ram + name;
    memcpy(p, "hefile:/", 8);
    memcpy(p + 8, path, strlen(path) + 1);
    uint32_t argv = stack;
    p2_set(s, argv, name);
    unsigned argc = 1;
    if (len) {
        const uint8_t *in = p2_ram(s, args, len);
        if (!in || in[len - 1]) return false;
        uint32_t first = name + 264;
        memmove(m->cpu.ram + first, in, len);
        for (unsigned i = 0; i < len; i++) {
            if (i && m->cpu.ram[first + i - 1]) continue;
            if (argc >= 31) return false;
            p2_set(s, argv + 4 * argc++, first + i);
        }
    }
    p2_set(s, argv + 4 * argc, 0);
    p2_thread *th = &m->th[t];
    *th = (p2_thread){.state = TS_READY, .pc = mod->pc, .stack = stack,
                      .sp = stack + 0x3fc0, .priority = 8, .result = result};
    th->r[4] = argc;
    th->r[5] = argv;
    th->r[28] = mod->gp;
    th->r[29] = th->sp;
    th->r[31] = P2_RETURN;
    if (t) {
        th->back = m->current + 1;
        m->th[m->current].state = TS_CHILD;
        p2_yield(&m->cpu);
    }
    return true;
}

void p2_finish(p2_t *s)
{
    p2_vm *m = &s->m;
    p2_thread *th = &m->th[m->current];
    if (th->back) {
        p2_thread *caller = &m->th[th->back - 1];
        if (caller->state != TS_CHILD) { p2_bad(s); return; }
        caller->state = TS_READY;
        if (th->result) p2_set(s, th->result, m->cpu.r[2]);
    }
    if (th->stack) p2_free(s, th->stack);
    th->state = TS_NONE;
}
