// SPDX-License-Identifier: MIT
// Encoders for test files, for formats that no free program writes. Small and plain, not good at it.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// ---- Monkey's Audio 3.99, 16 bits, two channels ----

static const uint16_t COUNTS[22] = {0,     19578, 36160, 48417, 56323, 60899, 63265, 64435, 64971, 65232, 65351,
                                    65416, 65447, 65466, 65476, 65482, 65485, 65488, 65490, 65491, 65492, 65493};
typedef struct { uint8_t *to; uint32_t low, range, held, waiting; } coder_t;

static void normalize(coder_t *c)
{
    while (c->range <= 1u << 23)
    {
        if (c->low < 0xffu << 23 || c->low >> 31)
        {
            unsigned carry = c->low >> 31;
            *c->to++ = c->held + carry;
            for (; c->waiting; c->waiting--) *c->to++ = carry - 1;
            c->held = c->low >> 23 & 255;
        }
        else c->waiting++;
        c->range <<= 8;
        c->low = c->low << 8 & 0x7fffffff;
    }
}
static void put(coder_t *c, uint32_t size, uint32_t from, uint32_t total)
{
    normalize(c);
    uint32_t part = c->range / total;
    c->low += part * from;
    c->range = part * size;
}
static void finish(coder_t *c)
{
    normalize(c);
    uint32_t top = (c->low >> 23) + 1, carry = top >> 8;
    *c->to++ = c->held + carry;
    for (; c->waiting; c->waiting--) *c->to++ = carry - 1;
    *c->to++ = top;
    for (int i = 0; i < 3; i++) *c->to++ = 0;
}

typedef struct { uint32_t k, sum; } rice_t;
static void value(coder_t *c, rice_t *r, int32_t v)
{
    uint32_t x = v > 0 ? 2u * v - 1 : -2 * v, pivot = r->sum >> 5 ? r->sum >> 5 : 1;
    uint32_t over = x / pivot, base = x % pivot;
    if (over < 21) put(c, COUNTS[over + 1] - COUNTS[over], COUNTS[over], 65536);
    else if (over < 63) put(c, 1, 65472 + over, 65536);
    else
    {
        put(c, 1, 65535, 65536);
        put(c, 1, over >> 16, 65536);
        put(c, 1, over & 65535, 65536);
    }
    if (pivot < 65536) put(c, 1, base, pivot);
    else
    {
        unsigned bits = 0, high = pivot;
        while (high >> 16) high >>= 1, bits++;
        put(c, 1, base >> bits, high + 1);
        put(c, 1, base & ((1u << bits) - 1), 1u << bits);
    }
    r->sum += (x + 1) / 2 - ((r->sum + 16) >> 5);
    if (r->sum < (r->k ? 1u << (r->k + 4) : 0)) r->k--;
    else if (r->sum >= 1u << (r->k + 5) && r->k < 24) r->k++;
}

#define SIGN(x) (((x) < 0) - ((x) > 0))
typedef struct { int64_t a[4], b[5], ca[4], cb[5], last, sum, other; int sa[4], sb[5]; } side_t;
static int64_t guess(side_t *s, int64_t beside)
{
    int64_t a = s->a[0], b = s->b[0], sum = 0, more = 0;
    memmove(s->a + 1, s->a, sizeof(s->a) - 8), memmove(s->sa + 1, s->sa, sizeof(s->sa) - 4);
    memmove(s->b + 1, s->b, sizeof(s->b) - 8), memmove(s->sb + 1, s->sb, sizeof(s->sb) - 4);
    s->a[0] = s->last, s->a[1] = s->a[0] - a;
    s->b[0] = beside - (s->other * 31 >> 5), s->b[1] = s->b[0] - b;
    s->other = beside;
    for (int i = 0; i < 2; i++) s->sa[i] = SIGN(s->a[i]), s->sb[i] = SIGN(s->b[i]);
    for (int i = 0; i < 4; i++) sum += s->a[i] * s->ca[i];
    for (int i = 0; i < 5; i++) more += s->b[i] * s->cb[i];
    return (sum + (more >> 1)) >> 10;
}
static int32_t left_over(side_t *s, int32_t x, int64_t beside)
{
    int64_t want = x - (s->sum * 31 >> 5);
    int32_t rest = want - guess(s, beside), sign = SIGN(rest);
    s->last = want, s->sum = x;
    for (int i = 0; i < 4; i++) s->ca[i] += s->sa[i] * sign;
    for (int i = 0; i < 5; i++) s->cb[i] += s->sb[i] * sign;
    return rest;
}

typedef struct { int order, bits; int16_t c[1280], x[1280], s[1280]; int avg; } filter_t;
static int32_t filtered(filter_t *f, int32_t out)
{
    int32_t sum = 0;
    for (int i = 0; i < f->order; i++) sum += f->c[i] * f->x[i];
    int32_t in = out - (int32_t)((sum + (1ll << (f->bits - 1))) >> f->bits), sign = SIGN(in);
    for (int i = 0; i < f->order; i++) f->c[i] += sign * f->s[i];
    memmove(f->x + 1, f->x, 2 * f->order - 2), memmove(f->s + 1, f->s, 2 * f->order - 2);
    f->x[0] = out < -32768 ? -32768 : out > 32767 ? 32767 : out;
    int size = abs(out);
    f->s[0] = size ? SIGN(out) * (8 << ((size > f->avg * 3ll) + (size > f->avg + f->avg / 3))) : 0;
    f->avg += (size - f->avg) / 16;
    if (f->order > 8) f->s[1] >>= 1, f->s[2] >>= 1, f->s[8] >>= 1;
    return in;
}

static uint32_t crc32(const uint8_t *p, size_t n)
{
    uint32_t c = ~0u;
    while (n--) for (int i = (c ^= *p++, 0); i < 8; i++) c = c >> 1 ^ (c & 1 ? 0xedb88320 : 0);
    return ~c;
}
// The frames of the whole song, and where each one begins. Returns their bytes.
long ape(const int16_t *pcm, uint32_t frames, int level, uint32_t block, uint8_t *out, uint32_t *starts)
{
    static const int orders[5][3] = {{0}, {16}, {64}, {32, 256}, {16, 256, 1280}}, bits[5][3] = {{0}, {11}, {11}, {10, 13}, {11, 13, 15}};
    coder_t c = {.to = out};
    filter_t *f = malloc(6 * sizeof(*f));
    for (uint32_t at = 0; at < frames; at += block)
    {
        uint32_t n = frames - at < block ? frames - at : block, crc = crc32((const uint8_t *)(pcm + 2 * at), 4 * n) >> 1;
        starts[at / block] = c.to - out;
        for (int i = 24; i >= 0; i -= 8) *c.to++ = crc >> i;
        c = (coder_t){.to = c.to, .range = 1u << 31};
        rice_t rice[2] = {{10, 16384}, {10, 16384}};
        side_t side[2] = {{.ca = {360, 317, -109, 98}}, {.ca = {360, 317, -109, 98}}};
        memset(f, 0, 6 * sizeof(*f));
        for (int i = 0; i < 6; i++) f[i].order = orders[level / 1000 - 1][i / 2], f[i].bits = bits[level / 1000 - 1][i / 2];
        for (uint32_t i = 0; i < n; i++)
        {
            int l = pcm[2 * (at + i)], r = pcm[2 * (at + i) + 1], x[2] = {r - l, l + (r - l) / 2};
            for (int k = 0; k < 2; k++)
            {
                int32_t v = left_over(side + k, x[k], side[!k].sum);
                for (int j = 2; j >= 0; j--) if (f[2 * j + k].order) v = filtered(f + 2 * j + k, v);
                value(&c, rice + k, v);
            }
        }
        finish(&c);
    }
    free(f);
    while ((c.to - out) & 3) *c.to++ = 0;
    for (uint8_t *p = out; p < c.to; p += 4)
    {
        uint8_t a = p[0], b = p[1];
        p[0] = p[3], p[1] = p[2], p[2] = b, p[3] = a;
    }
    return c.to - out;
}

// ---- One bit, 64 times as often as the samples ----
// One channel, the first bit is the highest of its byte.
void one_bit(const int16_t *pcm, uint32_t frames, uint8_t *out)
{
    double a = 0, b = 0;
    for (uint32_t i = 0; i < frames; i++)
        for (int k = 0; k < 64; k++)
        {
            double next = i + 1 < frames ? pcm[i + 1] : pcm[i], x = (pcm[i] + (next - pcm[i]) * k / 64) / 65536;
            int bit = b >= 0;
            double y = bit ? 1 : -1;
            a += x - y, b += a - 2 * y;
            out[i * 8 + k / 8] = out[i * 8 + k / 8] << 1 | bit;
        }
}

// ---- Four bits for a sample beside two predictors ----
static int clip(int v) { return v < -32768 ? -32768 : v > 32767 ? 32767 : v; }
// 14 samples in 8 bytes, 8 pairs of `coef`. `heard` is what a decoder makes of it.
void dsp(const int16_t *pcm, uint32_t frames, const int16_t *coef, uint8_t *out, int16_t *heard)
{
    int a = 0, b = 0;
    for (uint32_t at = 0; at < frames; at += 14, out += 8)
    {
        double best = 1e30;
        int ba = 0, bb = 0;
        for (int p = 0; p < 8; p++)
            for (int scale = 0; scale < 12; scale++)
            {
                int h1 = a, h2 = b, codes[14] = {0};
                int16_t made[14] = {0};
                double off = 0;
                for (int i = 0; i < 14; i++)
                {
                    int x = at + i < frames ? pcm[at + i] : 0, before = coef[2 * p] * h1 + coef[2 * p + 1] * h2;
                    int n = (x * 2048 - before + (1024 << scale)) >> (11 + scale);
                    codes[i] = n = n < -8 ? -8 : n > 7 ? 7 : n;
                    h2 = h1, h1 = made[i] = clip((n * (2048 << scale) + 1024 + before) >> 11);
                    off += (double)(x - h1) * (x - h1);
                }
                if (off >= best) continue;
                best = off, ba = h1, bb = h2, out[0] = p << 4 | scale;
                for (int i = 0; i < 7; i++) out[1 + i] = codes[2 * i] << 4 | (codes[2 * i + 1] & 15);
                for (int i = 0; i < 14 && at + i < frames; i++) heard[at + i] = made[i];
            }
        a = ba, b = bb;
    }
}
// 28 samples in 16 bytes, as the PlayStation has them
void psx(const int16_t *pcm, uint32_t frames, uint8_t *out)
{
    static const int f[5][2] = {{0, 0}, {60, 0}, {115, -52}, {98, -55}, {122, -60}};
    int a = 0, b = 0;
    for (uint32_t at = 0; at < frames; at += 28, out += 16)
    {
        double best = 1e30;
        int ba = 0, bb = 0;
        for (int p = 0; p < 5; p++)
            for (int shift = 0; shift < 13; shift++)
            {
                int h1 = a, h2 = b, codes[28];
                double off = 0;
                for (int i = 0; i < 28; i++)
                {
                    int x = at + i < frames ? pcm[at + i] : 0, before = (f[p][0] * h1 + f[p][1] * h2 + 32) >> 6, step = 4096 >> shift;
                    int n = (x - before + (x < before ? -step / 2 : step / 2)) / step;
                    codes[i] = n = n < -8 ? -8 : n > 7 ? 7 : n;
                    h2 = h1, h1 = clip(n * step + before);
                    off += (double)(x - h1) * (x - h1);
                }
                if (off >= best) continue;
                best = off, ba = h1, bb = h2, out[0] = p << 4 | shift, out[1] = 0;
                for (int i = 0; i < 14; i++) out[2 + i] = (codes[2 * i] & 15) | codes[2 * i + 1] << 4;
            }
        a = ba, b = bb;
    }
}
