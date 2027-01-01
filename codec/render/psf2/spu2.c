// SPDX-License-Identifier: GPL-3.0-only
// Two banks of 24 voices share 2 MiB of sound RAM. The existing SPU routines
// decode the 16-byte blocks and do phase-correct four-tap Gaussian filtering.
#include "state.h"
#include "pitch.h"

enum {
    PMON = 0x180, NON = 0x184, VMIXL = 0x188, VMIXR = 0x190,
    MMIX = 0x198, ATTR = 0x19a, KON = 0x1a0, KOFF = 0x1a4, TSA = 0x1a8,
    DATA = 0x1ac, ADMAS = 0x1b0, SSA = 0x1c0, LSA = 0x1c4, NAX = 0x1c8,
    ENDX = 0x340, STATX = 0x344, MVOL = 0x760, EVOL = 0x764, AVOL = 0x768
};

static inline uint16_t *bank(p2_spu *p, unsigned k) { return p->io + k * 0x200; }
static inline uint16_t *main_vol(p2_spu *p, unsigned k) { return p->io + (MVOL + 40 * k) / 2; }
static inline uint32_t pair(const uint16_t *r, unsigned a) { return r[a/2] | (uint32_t)(r[a/2+1] & 255) << 16; }
static inline void set_pair(uint16_t *r, unsigned a, uint32_t v) { r[a/2] = v; r[a/2+1] = v >> 16; }
static inline int32_t volume(uint16_t w) { return (int16_t)(w * 2) >> 1; }
static inline int32_t clip(int64_t v) { return v > INT32_MAX ? INT32_MAX : v < INT32_MIN ? INT32_MIN : (int32_t)v; }

// Pairs of address registers count 16-bit words, high half first. The IOP
// API and the DMA engine use byte addresses.
static inline uint32_t addr(const uint16_t *r, unsigned a)
{
    return ((uint32_t)(r[a/2] & 15) << 17) | ((uint32_t)r[a/2+1] << 1);
}

static inline void set_addr(uint16_t *r, unsigned a, uint32_t v)
{
    r[a/2] = v >> 17 & 15;
    r[a/2+1] = v >> 1;
}

void p2_sound_reset(p2_t *s)
{
    p2_spu *p = &s->m.spu;
    memset(p, 0, sizeof(*p));
    for (unsigned k = 0; k < 2; k++) {
        uint16_t *r = bank(p, k), *v = main_vol(p, k);
        r[MMIX/2] = k ? 0xffc : 0xff0;
        r[ATTR/2] = 0xc000;
        r[STATX/2] = 0x80;
        set_pair(r, VMIXL, 0xffffff);
        set_pair(r, VMIXR, 0xffffff);
        set_pair(r, VMIXL + 4, 0xffffff);
        set_pair(r, VMIXR + 4, 0xffffff);
        set_addr(r, 0x2e0, k ? 0x1ffff0 : 0x1dfff0);
        set_addr(r, 0x33c, k ? 0x1ffffe : 0x1dfffe);
        v[4] = v[5] = 0x7fff;
    }
}

static void key(p2_t *s, unsigned k, uint32_t mask, bool on)
{
    p2_spu *p = &s->m.spu;
    p2_core *c = &p->core[k];
    uint16_t *r = bank(p, k);
    for (mask &= 0xffffff; mask; mask &= mask - 1) {
        unsigned i = (unsigned)__builtin_ctz(mask);
        p2_voice *v = &c->voice[i];
        if (on) {
            memset(v, 0, sizeof(*v));
            v->next = addr(r, SSA + 12 * i) & ~15u;
            v->loop = addr(r, LSA + 12 * i) & ~15u;
            v->pos = SPU_BLOCK_END;
            v->phase = ENV_ATTACK;
            c->on |= 1u << i;
            set_pair(r, ENDX, pair(r, ENDX) & ~(1u << i));
            p->triggered = true;
        } else if (v->phase) {
            v->phase = ENV_RELEASE;
            v->count = 0;
        }
    }
}

static bool decode(p2_t *s, uint16_t *r, unsigned i, p2_voice *v)
{
    if (v->flags & 1) {
        set_pair(r, ENDX, pair(r, ENDX) | (1u << i));
        if (!(v->flags & 2)) {
            v->phase = ENV_OFF;
            v->level = 0;
            return false;
        }
        v->next = v->loop;
    }
    uint32_t at = v->next;
    const uint8_t *in = s->sound + at;
    v->flags = in[1];
    if ((v->flags & 4) && !v->fixed) {
        v->loop = at;
        set_addr(r, LSA + i * 12, at);
    }
    v->next = (at + 16) & (P2_SRAM - 16);
    v->pos -= SPU_BLOCK_END;
#define Q(a, b) ((uint16_t)((a) * 256) | (uint32_t)((b) * 256) << 16)
    static const uint32_t coeff[5] = {0, Q(60, 0), Q(115, -52), Q(98, -55), Q(122, -60)};
#undef Q
    unsigned filter = in[0] >> 4, shift = in[0] & 15;
    if (filter >= 5) return p2_bad(s);
    if (shift > 12) shift = 9;
    spu_adpcm(v->data, in, coeff[filter], 1u << (14 - shift));
    return true;
}

// Advance one envelope tick. Long plateaus use the whole interpolation loop.
static bool envelope(p2_voice *v, uint16_t a, uint16_t b)
{
    unsigned rate;
    bool down, curve;
    switch (v->phase) {
    case ENV_ATTACK: rate = a >> 8 & 127; down = false; curve = a >> 15; break;
    case ENV_DECAY: rate = a >> 2 & 60; down = curve = true; break;
    case ENV_SUSTAIN: rate = b >> 6 & 127; down = b >> 14 & 1; curve = b >> 15; break;
    case ENV_RELEASE: rate = (b & 31) * 4; down = true; curve = b >> 5 & 1; break;
    default: return true;
    }
    if (rate == 127 || (v->phase == ENV_RELEASE && rate == 124) ||
        (v->phase == ENV_SUSTAIN && v->level == (down ? 0 : 32767))) return true;
    if (v->count) { v->count--; return false; }
    int shift = rate >> 2;
    int32_t step = 7 - (int32_t)(rate & 3);
    if (down) step = ~step;
    if (shift < 11) step *= 1 << (11 - shift);
    int wait = shift <= 11 ? 1 : 1 << (shift - 11);
    if (curve && down) step = step * v->level >> 15;
    if (curve && !down && v->level > 0x6000) {
        if (shift < 10) step >>= 2;
        else if (shift == 10) { step >>= 1; wait *= 2; }
        else wait *= 4;
    }
    v->count = wait - 1;
    v->level += step;
    if (v->level < 0) v->level = 0;
    if (v->level > 32767) v->level = 32767;
    if (v->phase == ENV_ATTACK && v->level == 32767) { v->phase = ENV_DECAY; v->count = 0; }
    if (v->phase == ENV_DECAY && v->level <= ((a & 15) + 1) * 2048) { v->phase = ENV_SUSTAIN; v->count = 0; }
    if (v->phase == ENV_RELEASE && !v->level) v->phase = ENV_OFF;
    return false;
}

// A volume register in sweep mode starts from the preceding live value.
// The phase bit reverses the direction except on exponential decay.
static void set_level(p2_core *c, unsigned i, unsigned side, uint16_t value, uint16_t other)
{
    p2_slide *g = &c->slide[i][side];
    g->count = g->increment = 0;
    if (!(value & 0x8000)) g->level = (int16_t)(value * 2);
    else if ((value & 127) != 127) {
        unsigned shift = value >> 2 & 31;
        bool down = value & 0x2000, exp = value & 0x4000, phase = value & 0x1000;
        g->increment = 32768u >> (shift > 11 ? shift - 11 : 0);
        if (!g->increment) g->increment = 1;
        int32_t step = 7 - (int32_t)(value & 3);
        if (down) step = ~step;
        if (shift < 11) step *= 1 << (11 - shift);
        if (phase && !(exp && down)) step = -step;
        g->step = step;
        g->low = down && (exp || !phase) ? 0 : -32768;
        g->high = down && !exp && phase ? 0 : 32767;
    }
    if ((value | other) & 0x8000) c->sweeping |= 1u << i;
    else c->sweeping &= ~(1u << i);
}

static inline uint32_t increment(const p2_slide *g, uint16_t value)
{
    uint32_t inc = g->increment;
    if (inc && (value & 0x6000) == 0x4000 && g->level > 0x6000) inc = inc >= 4 ? inc >> 2 : 1;
    return inc;
}

static inline int32_t slide(p2_slide *g, uint16_t value)
{
    uint32_t inc = increment(g, value);
    if (!inc) return g->level >> 1;
    if ((g->count += inc) >= 32768) {
        g->count = 0;
        int32_t step = g->step;
        if ((value & 0x6000) == 0x6000) step = step * g->level >> 15;
        int32_t next = g->level + step;
        g->level = next < g->low ? g->low : next > g->high ? g->high : next;
        if ((step <= 0 && g->level == g->low) || (step >= 0 && g->level == g->high)) g->increment = 0;
    }
    return g->level >> 1;
}

static void noise_clock(p2_core *c, int16_t *out, unsigned n, uint16_t attr)
{
    int32_t period = 0x20000 >> (attr >> 10 & 15), delta = 4 + (attr >> 8 & 3);
    int32_t remaining = c->noise_clock;
    uint32_t value = c->noise;
    if (!out && remaining >= (int32_t)n * delta) remaining -= (int32_t)n * delta;
    else for (unsigned i = 0; i < n; i++) {
        remaining -= delta;
        if (remaining < 0) {
            uint32_t feedback = (value >> 15) ^ (value >> 12) ^ (value >> 11) ^ (value >> 10) ^ 1;
            value = (value << 1) | (feedback & 1);
            remaining += period;
            if (remaining < 0) remaining += period;
        }
        if (out) out[i] = (int16_t)value;
    }
    c->noise_clock = remaining;
    c->noise = (uint16_t)value;
}

static inline int32_t sample(const p2_voice *v, uint32_t pos)
{
    const int16_t *k = spu_gauss[pos >> 4 & 255];
    const uint32_t *x = v->data + (pos >> 13) + (pos >> 12 & 1) * 16;
#if defined(__arm__) && defined(__ARM_FEATURE_SIMD32)
    // Two aligned pairs, including the phase that starts on an odd sample.
    uint32_t weights[2];
    memcpy(weights, k, sizeof(weights));
    int32_t sum;
    __asm__("smuad %0, %1, %2" : "=r"(sum) : "r"(x[0]), "r"(weights[0]));
    __asm__("smlad %0, %1, %2, %0" : "+r"(sum) : "r"(x[1]), "r"(weights[1]));
    return sum;
#else
    return (int16_t)x[0] * k[0] + (int16_t)(x[0] >> 16) * k[1] +
           (int16_t)x[1] * k[2] + (int16_t)(x[1] >> 16) * k[3];
#endif
}

static inline int32_t scaled(int32_t x, int16_t gain)
{
#if defined(__arm__) && defined(__ARM_FEATURE_DSP)
    int32_t y;
    __asm__("smulwb %0, %1, %2" : "=r"(y) : "r"(x), "r"(gain));
    return y;
#else
    return (int32_t)((int64_t)x * gain >> 16);
#endif
}

static void voice(p2_t *s, unsigned k, unsigned i, int32_t *out, unsigned frames, unsigned route)
{
    p2_spu *p = &s->m.spu;
    uint16_t *r = bank(p, k), *t = r + i * 8;
    p2_core *core = &p->core[k];
    p2_voice *v = &core->voice[i];
    uint32_t pitch = t[2] < 0x4000 ? t[2] : 0x3fff;
    if (v->step != pitch) {
        v->step = pitch;
        v->inverse = pitch > 1 ? UINT32_MAX / pitch + 1 : 0;
    }
    int32_t left = (route & 5) ? core->slide[i][0].level >> 1 : 0;
    int32_t right = (route & 10) ? core->slide[i][1].level >> 1 : 0;
    spu_gain_t gain = {spu_gauss, 0, 0, left, right};
    bool noise = pair(r, NON) >> i & 1;
    bool bent = i && (pair(r, PMON) >> i & 1), bends = pair(r, PMON) >> (i + 1) & 1;
    bool swept = core->slide[i][0].increment || core->slide[i][1].increment;
    // Conservative ARM11 work estimate, in instructions per output frame.
    // Count every active route, including silent modulators and the slow
    // envelope path. Never reduce interpolation quality or drop a voice.
    unsigned load = 17 + (pitch >> 8);
    if (bent || bends) load += 34;
    if (noise) load += bent || bends ? 125 : 42;
    if (swept) {
        bool fast = !bent && !bends && !noise &&
                    core->slide[i][0].increment <= 4096 && core->slide[i][1].increment <= 4096;
        load += fast ? 38 : 118;
    }
    s->m.mix_work += load * frames;
    unsigned j = 0;
    while (j < frames && v->phase) {
        if (v->pos >= SPU_BLOCK_END && !decode(s, r, i, v)) break;
        bool steady = envelope(v, t[3], t[4]);
        if (!steady) s->m.mix_work += 85;
        bool run = steady && !noise && !bent && !bends && swept &&
                   core->slide[i][0].increment <= 4096 && core->slide[i][1].increment <= 4096;
        if (!run && steady && !bent && !bends && (noise || swept)) {
            uint32_t pos = v->pos;
            int16_t amp = (int16_t)(v->level >> 1);
            do {
                int32_t x = noise ? p->noise[j] * 32768 : sample(v, pos);
                int32_t y = scaled(x, amp);
                if (swept) {
                    left = slide(&core->slide[i][0], t[0]);
                    right = slide(&core->slide[i][1], t[1]);
                }
                if (route & 5) out[2*j] += scaled(y, (int16_t)left);
                if (route & 10) out[2*j+1] += scaled(y, (int16_t)right);
                pos += pitch;
                j++;
            } while (j < frames && pos < SPU_BLOCK_END);
            v->pos = pos;
            continue;
        }
        if (steady && !noise && !swept && (bent || bends)) {
            // A modulated voice cannot use the constant-pitch assembly
            // loop, but the envelope and volume still have long plateaus.
            uint32_t pos = v->pos, base = t[2];
            int16_t amp = (int16_t)(v->level >> 1);
            do {
                int32_t y = scaled(sample(v, pos), amp);
                if (bent) {
                    pitch = base * (32768 + p->modulator[j]) >> 15;
                    if (pitch > 0x3fff) pitch = 0x3fff;
                }
                if (bends) p->modulator[j] = (int16_t)(y >> 13);
                out[2*j] += scaled(y, (int16_t)left);
                out[2*j+1] += scaled(y, (int16_t)right);
                pos += pitch;
                j++;
            } while (j < frames && pos < SPU_BLOCK_END);
            v->pos = pos;
            continue;
        }
        if (!run && (noise || bent || bends || swept)) {
            int32_t y = noise ? p->noise[j] * 32768 : sample(v, v->pos);
            y = (int32_t)((int64_t)y * (v->level >> 1) >> 16);
            if (bent) {
                pitch = ((uint32_t)t[2] * (32768 + p->modulator[j])) >> 15;
                if (pitch > 0x3fff) pitch = 0x3fff;
            }
            if (bends) p->modulator[j] = (int16_t)(y >> 13);
            if (swept) {
                left = slide(&core->slide[i][0], t[0]);
                right = slide(&core->slide[i][1], t[1]);
            }
            if (route & 5) out[2*j] += (int32_t)((int64_t)y * left >> 16);
            if (route & 10) out[2*j+1] += (int32_t)((int64_t)y * right >> 16);
            v->pos += pitch;
            j++;
            continue;
        }
        unsigned n = frames - j;
        if (!steady && n > v->count + 1) n = v->count + 1;
        if (n > 64) n = 64;
        // The dividend is below 2^17 and the divisor below 2^14, so
        // multiplication by ceil(2^32 / pitch) gives the exact quotient.
        unsigned room = SPU_BLOCK_END - v->pos;
        if (pitch * n > room)
            n = pitch == 1 ? room : (unsigned)((uint64_t)(room + pitch - 1) * v->inverse >> 32);
        if (run) {
            // Long sweeps often keep the same volume for 8..32768 samples.
            // Stop exactly before the first channel changes its gain.
            p2_slide *g = core->slide[i];
            left = slide(&g[0], t[0]);
            right = slide(&g[1], t[1]);
            gain.left = route & 5 ? left : 0;
            gain.right = route & 10 ? right : 0;
            unsigned a = increment(&g[0], t[0]), b = increment(&g[1], t[1]);
            if (a) {
                unsigned span = 1 + ((32767 - g[0].count) >> __builtin_ctz(a));
                if (span < n) n = span;
            }
            if (b) {
                unsigned span = 1 + ((32767 - g[1].count) >> __builtin_ctz(b));
                if (span < n) n = span;
            }
            g[0].count += a * (n - 1);
            g[1].count += b * (n - 1);
        }
        if (!steady) v->count -= n - 1;
        gain.level = v->level << 15;
        if (v->level && (gain.left | gain.right)) spu_voice(out + 2*j, v->data, v->pos, pitch, n, &gain);
        v->pos += pitch * n;
        j += n;
    }
    if (bends && j < frames) memset(p->modulator + j, 0, (frames - j) * sizeof(*p->modulator));
    if (swept) for (; j < frames; j++) {
        slide(&core->slide[i][0], t[0]);
        slide(&core->slide[i][1], t[1]);
    }
    if (!core->slide[i][0].increment && !core->slide[i][1].increment) core->sweeping &= ~(1u << i);
    if (!v->phase) core->on &= ~(1u << i);
    t[5] = v->level;
    set_addr(r, NAX + 12 * i, v->next);
}

static bool mix(p2_t *s, int32_t *out, unsigned n)
{
    p2_spu *p = &s->m.spu;
    s->m.mix_work += 350 * n;
    for (unsigned k = 0; k < 2; k++) {
        uint16_t *r = bank(p, k), *vol = main_vol(p, k);
        p2_core *core = &p->core[k];
        uint32_t mask = core->on | (core->sweeping & 0xffffff);
        uint32_t dl = pair(r, VMIXL), dr = pair(r, VMIXR);
        bool effect = (r[ATTR/2] & 0x80) || vol[2] || vol[3];
        uint32_t wl = effect ? pair(r, VMIXL + 4) : 0, wr = effect ? pair(r, VMIXR + 4) : 0;
        int32_t *dst = p->mix[k], *wet = p->wet[k];
        memset(dst, 0, n * 2 * sizeof(*dst));
        if (effect) {
            memset(wet, 0, n * 2 * sizeof(*wet));
            s->m.mix_work += 730 * n;
        }
        noise_clock(core, (mask & pair(r, NON)) ? p->noise : NULL, n, r[ATTR/2]);
        unsigned previous = 25;
        bool joined = false;
        while (mask) {
            unsigned i = (unsigned)__builtin_ctz(mask);
            if (i && previous + 1 != i && (pair(r, PMON) >> i & 1)) memset(p->modulator, 0, n * sizeof(*p->modulator));
            unsigned route = (dl >> i & 1) | ((dr >> i & 1) << 1) | ((wl >> i & 1) << 2) | ((wr >> i & 1) << 3);
            if (route < 4) voice(s, k, i, dst, n, route);
            else if (!(route & 3)) voice(s, k, i, wet, n, route);
            else if ((route & 3) == (route >> 2)) {
                // Voices routed to both busses can share one sum. Distribute
                // it once per block, not once per active voice.
                if (!joined) memset(p->paired, 0, n * 2 * sizeof(*dst));
                joined = true;
                voice(s, k, i, p->paired, n, route);
            } else {
                s->m.mix_work += 48 * n;
                memset(p->separate, 0, n * 2 * sizeof(*dst));
                voice(s, k, i, p->separate, n, route);
                for (unsigned j = 0; j < 2*n; j++) {
                    if (route & (1u << (j & 1))) dst[j] += p->separate[j];
                    if (route & (4u << (j & 1))) wet[j] += p->separate[j];
                }
            }
            if (s->m.bad) return false;
            previous = i;
            mask &= mask - 1;
        }
        // Core 0's mastered output is the external input of core 1.
        for (unsigned side = 0; side < 2; side++) {
            bool direct = r[MMIX/2] & (0x800 >> side);
            bool send = effect && (r[MMIX/2] & (0x200 >> side));
            bool add_dry = k && (r[MMIX/2] & (8 >> side));
            bool add_wet = k && effect && (r[MMIX/2] & (2 >> side));
            int32_t ext = (int16_t)vol[4 + side];
            for (unsigned j = side; j < n * 2; j += 2) {
                int32_t other = k ? (int32_t)clip((int64_t)out[j] * ext >> 15) : 0;
                int32_t common = joined ? p->paired[j] : 0;
                int64_t v = direct ? (int64_t)(dst[j] + common) * 32 : 0;
                dst[j] = clip(v + (add_dry ? other : 0));
                if (effect) {
                    int64_t w = send ? (int64_t)(wet[j] + common) * 32 : 0;
                    wet[j] = clip(w + (add_wet ? other : 0));
                }
            }
        }
        if (effect && !p2_effect(s, k, dst, wet, n)) return false;
        for (unsigned side = 0; side < 2; side++) {
            int32_t gain = volume(vol[side]);
            for (unsigned j = side; j < n * 2; j += 2) {
                if (vol[side] & 0x8000) gain = slide(&core->slide[24][side], vol[side]);
                out[j] = clip((int64_t)dst[j] * gain >> 14);
            }
        }
    }
    return true;
}

bool p2_sound_flush(p2_t *s, int64_t cycles)
{
    p2_vm *m = &s->m;
    if (cycles < 0 || m->bad) return false;
    uint64_t target = (uint64_t)cycles / P2_TICK;
    if (target <= m->samples) return true;
    uint64_t n = target - m->samples;
    if (n > P2_BLOCK - m->block_at || !mix(s, s->held + m->block_at * 2, (unsigned)n)) return p2_bad(s);
    m->block_at += (unsigned)n;
    m->samples = target;
    return true;
}

uint16_t p2_sound_read(p2_t *s, unsigned reg)
{
    if (reg >= 0x800 || (reg & 1) || !p2_sound_flush(s, p2_now(s))) return 0;
    unsigned k = reg >> 10, a = reg & 0x3ff;
    uint16_t *r = bank(&s->m.spu, k);
    if (a == DATA) {
        unsigned at = addr(r, TSA);
        set_addr(r, TSA, at + 2);
        return p2_h(s->sound + at);
    }
    if (a < 0x180 && (a & 15) >= 12)
        return (uint16_t)s->m.spu.core[k].slide[a >> 4][a >> 1 & 1].level;
    if (reg == 0x770 || reg == 0x772 || reg == 0x798 || reg == 0x79a)
        return (uint16_t)s->m.spu.core[reg >= 0x798].slide[24][reg >> 1 & 1].level;
    return r[a/2];
}

void p2_sound_write(p2_t *s, unsigned reg, uint16_t value)
{
    if (reg >= 0x800 || (reg & 1) || !p2_sound_flush(s, p2_now(s))) return;
    unsigned k = reg >> 10, a = reg & 0x3ff;
    p2_spu *p = &s->m.spu;
    uint16_t *r = bank(p, k);
    r[a/2] = value;
    if (a < 0x180 && (a & 15) < 4)
        set_level(&p->core[k], a >> 4, a >> 1 & 1, value, r[(a ^ 2)/2]);
    else if ((reg & ~2u) == MVOL || (reg & ~2u) == MVOL + 40)
        set_level(&p->core[reg >= MVOL + 40], 24, reg >> 1 & 1, value, p->io[(reg ^ 2)/2]);
    else if (a == ATTR && (value & 0x40)) p2_unsupported(s, "SPU2 IRQ");
    else if ((a >= 0x2e0 && a < 0x340) || a == ATTR) p->core[k].room.prepared = false;
    else if (a >= KON && a < KON + 8) key(s, k, (uint32_t)value << ((a & 2) * 8), a < KOFF);
    else if (a == ENDX || a == ENDX + 2) r[a/2] = 0;
    else if (a == DATA) {
        uint32_t at = addr(r, TSA);
        s->sound[at] = value;
        s->sound[at + 1] = value >> 8;
        set_addr(r, TSA, at + 2);
    } else if (a == ADMAS && (value & 3)) p2_unsupported(s, "SPU2 AutoDMA");
    else if (a < 0x180 && (a & 15) == 10) p->core[k].voice[a >> 4].level = value & 0x7fff;
    else if (a >= SSA && a < SSA + 24 * 12) {
        unsigned index = (a - SSA) / 12, item = (a - SSA) % 12;
        p2_voice *v = &p->core[k].voice[index];
        if ((item & ~3u) == 4) {
            v->loop = addr(r, LSA + index * 12) & ~15u;
            v->fixed = true;
        } else if ((item & ~3u) == 8) v->next = addr(r, NAX + index * 12) & ~15u;
    }
}

bool p2_transfer(p2_t *s, unsigned k, uint32_t ram, uint32_t where, uint32_t n, bool read)
{
    if (k > 1 || !p2_sound_flush(s, p2_now(s)) || !p2_charge(s, n)) return p2_bad(s);
    uint16_t *r = bank(&s->m.spu, k);
    if (where == UINT32_MAX) where = addr(r, TSA);
    if ((where & 1) || !p2_range(where, n, P2_SRAM)) return p2_bad(s);
    uint8_t *p = p2_ram(s, ram, n);
    if (!p) return false;
    if (read) memcpy(p, s->sound + where, n);
    else memcpy(s->sound + where, p, n);
    set_addr(r, TSA, where + n);
    return true;
}

static uint32_t control(p2_t *s, unsigned id, uint16_t entry, uint32_t value)
{
    unsigned k = entry & 1, i = (entry >> 1) & 31, type = entry >> 8;
    uint16_t *r = bank(&s->m.spu, k);
    unsigned reg = 0;
    if (id == 5 || id == 6) {
        if (type < 8 && i < 24) reg = k * 0x400 + i * 16 + type * 2;
        else if (type == 8) reg = k * 0x400 + MMIX;
        else if (type >= 9 && type <= 18) reg = MVOL + k * 40 + (type - 9) * 2;
        else return p2_bad(s);
        if (id == 6) return p2_sound_read(s, reg);
        p2_sound_write(s, reg, (uint16_t)value);
    } else if (id == 7 || id == 8) {
        static const uint16_t map[] = {PMON, NON, KON, KOFF, ENDX, VMIXL, VMIXL+4, VMIXR, VMIXR+4};
        if (type < 0x13 || type > 0x1b) return p2_bad(s);
        reg = map[type - 0x13];
        if (id == 8) return pair(r, reg);
        p2_sound_write(s, reg + k * 0x400, (uint16_t)value);
        p2_sound_write(s, reg + k * 0x400 + 2, (uint16_t)(value >> 16));
    } else if (id == 9 || id == 10) {
        static const uint16_t map[] = {0x2e0, 0x33c, TSA, 0x19c};
        if (type >= 0x1c && type < 0x20) reg = map[type - 0x1c];
        else if (type >= 0x20 && type <= 0x22 && i < 24) reg = SSA + i * 12 + (type - 0x20) * 4;
        else return p2_bad(s);
        if (id == 10) return addr(r, reg);
        if (value >= P2_SRAM) return p2_bad(s);
        p2_sound_write(s, reg + k * 0x400, (uint16_t)(value >> 17));
        p2_sound_write(s, reg + k * 0x400 + 2, (uint16_t)(value >> 1));
    } else if (id == 11 || id == 12) {
        unsigned bit;
        switch (entry & ~1u) {
        case 2: bit = 0x80; break;
        case 4: bit = 0x40; break;
        case 6: bit = 0x4000; break;
        case 8:
            if (id == 12) return r[ATTR/2] >> 8 & 63;
            r[ATTR/2] = (r[ATTR/2] & ~0x3f00) | ((value & 63) << 8);
            return 0;
        default: return p2_bad(s);
        }
        if (id == 12) return !!(r[ATTR/2] & bit);
        if (value && bit != 0x80) return p2_unsupported(s, "libsd IRQ or mute");
        r[ATTR/2] = (r[ATTR/2] & ~bit) | (value ? bit : 0);
    } else return p2_bad(s);
    return 0;
}

uint32_t p2_libsd(p2_t *s, unsigned id)
{
    const uint32_t *a = s->m.cpu.r + 4;
    if (!p2_sound_flush(s, p2_now(s))) return 0;
    if (id >= 5 && id <= 12) return control(s, id, a[0], a[1]);
    switch (id) {
    case 2:
    case 4:
        if (id == 4 && a[0] > 1) return p2_bad(s);
        p2_sound_reset(s);
        return 0;
    case 13: return note_to_pitch(a);
    case 14: return pitch_to_note(a);
    case 15: {
        if (a[2] > 4096 || !p2_charge(s, a[2] * 32)) return p2_bad(s);
        const uint8_t *p = p2_ram(s, a[0], a[2] * 8);
        uint8_t *out = a[1] ? p2_ram(s, a[1], a[2] * 4) : NULL;
        if (s->m.bad) return 0;
        for (uint32_t i = 0; i < a[2]; i++, p += 8) {
            unsigned op = p2_h(p);
            if ((op & ~0x10u) < 1 || (op & ~0x10u) > 4) return p2_bad(s);
            uint32_t val = control(s, 3 + 2 * (op & 15) + (op >> 4), p2_h(p + 2), p2_w(p + 4));
            if (s->m.bad) return 0;
            if (out) p2_put(out + 4 * i, val);
        }
        return a[2];
    }
    case 17: {
        uint32_t n = p2_get(s, s->m.cpu.r[29] + 16);
        if ((a[1] & ~9u) || a[3] >= P2_SRAM) return p2_bad(s);
        if (!p2_transfer(s, a[0], a[2], a[3], n, a[1] & 1)) return 0;
        return n;
    }
    case 18: case 20: return p2_unsupported(s, "libsd block transfer");
    case 19: return 1; // synchronous transfers
    case 21: case 26: if (!a[1]) return 0; break;
    case 22: case 27: if (!a[0]) return 0; break;
    case 23: case 24: case 25: return p2_preset(s, id, a);
    case 28: case 29: case 30: return 0;
    default: break;
    }
    return p2_bad(s);
}
