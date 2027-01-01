// SPDX-License-Identifier: GPL-3.0-only
// Composer 667 and Davey W Taylor's FM Tracker, implemented for Fliptune.
// Format and tuning references in dosfm.md. The OPL rack retains its usual
// streaming, checkpoint, channel meter and seek behavior.
#include "log.h"
#include <stdlib.h>

enum { CHANNELS = 18, PATCHES = 64, KEYS = 109, MAX_SIZE = 218 + 256 * 3 + 256 * 256 * 8 };

typedef struct {
    uint8_t patch, volume, hi;
    uint16_t weight;
} voice_t;

typedef struct {
    uint8_t instrument, volume, note;  // Encoded as value + 1, zero means absent.
} cell_t;

typedef struct {
    cell_t cell[32][CHANNELS];
    unsigned rows, next;
} pattern_t;

typedef struct {
    const uint8_t *data;
    unsigned size;
    uint16_t offsets[128];
    uint8_t orders[128], played, loop, sides;
    pattern_t row;
} score_t;

typedef struct {
    unsigned offset[256];
    uint8_t notes[256][8];
} tracker_t;

typedef struct {
    uint16_t key[KEYS];
    unsigned peak;
    uint8_t patch[PATCHES][11];
    voice_t voice[CHANNELS];
    union { score_t score; tracker_t tracker; };
} fm_score_t;

static const uint8_t operators[] = { 0, 1, 2, 8, 9, 10, 16, 17, 18 };
static const uint8_t op_regs[] = { 0x20, 0x40, 0x60, 0x80, 0xe0 };

// First use tracker period rounding and its 4-bit fractional playback rate,
// then choose the smallest OPL block whose f-number fits in ten bits.
static void tune(fm_score_t *s, unsigned middle)
{
    static const uint16_t period[] = { 1712, 1616, 1524, 1440, 1356, 1280, 1208, 1140, 1076, 1016, 960, 907 };
    static const uint32_t limit[] = { 48503, 97006, 194013, 388026, 776053, 1552107, 3104215 };
    for (unsigned n = 0; n < KEYS; ++n) {
        unsigned p = (8363u * 32 * period[n % 12]) / (middle << (n / 12));
        unsigned rate = (8363u * 1712 * 16) / p;
        uint32_t mhz = ((uint64_t)rate * 261625 + 8363 * 8) / (8363 * 16);
        unsigned block = 0;
        while (block < 7 && mhz > limit[block]) ++block;
        unsigned f = (((uint64_t)mhz << (20 - block)) + 24858000) / 49716000;
        s->key[n] = (block << 10) | (f > 1023 ? 1023 : f);
    }
}

static uint8_t level(uint8_t raw, unsigned volume)
{
    // The tracker scale is 0..64. Preserve KSL and the patch's own loss.
    unsigned v = (volume * 63 + 32) >> 6;
    if (v >= 63) return raw;
    unsigned gain = v ? v + 1 : 0;
    return (raw & 192) | (63 - (((63 - (raw & 63)) * gain) >> 6));
}

// Estimate the simultaneous carrier level before rendering. Each eight
// steps of OPL total level approximately halves the amplitude. Linear
// interpolation gives a conservative bound inside an octave.
static unsigned weight(unsigned tl)
{
    tl &= 63;
    return (256 - (tl & 7) * 16) >> (tl >> 3);
}

static unsigned loudness(const uint8_t *p, unsigned volume)
{
    unsigned sum = weight(level(p[3], volume));
    if (p[10] & 1) sum += weight(level(p[2], volume));
    return sum;
}

static void balance(fm_score_t *s, unsigned channels, bool stereo)
{
    unsigned side[2] = {0};
    for (unsigned c = 0; c < channels; ++c)
        if (s->voice[c].hi) side[stereo ? c & 1 : 0] += s->voice[c].weight;
    for (unsigned k = 0; k < 2; ++k)
        if (side[k] > s->peak) s->peak = side[k];
}

// Both formats store two operators per voice. Only the carrier and
// additive modulators respond to channel volume.
static bool patch(log_t *l, unsigned port, unsigned c, const uint8_t *p, unsigned volume,
                  unsigned stereo, bool volume_only)
{
    unsigned slot = c % 9;
    for (unsigned op = 0; op < 2; ++op) {
        bool scale = op || (p[10] & 1);
        for (unsigned j = 0; j < 5; ++j) {
            if (volume_only && (j != 1 || !scale)) continue;
            uint8_t raw = p[2 * j + op];
            if (j == 1 && scale) raw = level(raw, volume);
            if (!emit(l, port, op_regs[j] + operators[slot] + 3 * op, raw)) return false;
        }
    }
    return volume_only || emit(l, port, 0xc0 + slot, (p[10] & 15) | stereo);
}

static bool note(log_t *l, unsigned port, unsigned c, voice_t *v, unsigned key)
{
    v->hi = 0x20 | (key >> 8);
    return emit(l, port, 0xa0 + c % 9, key) && emit(l, port, 0xb0 + c % 9, v->hi);
}

// One row count applies to every FMT channel stream. An empty run encodes
// the current row and 0..127 more. Pattern numbers need not be contiguous.
static bool expand(tracker_t *t, const uint8_t *p, unsigned n, unsigned rows, unsigned *at)
{
    for (unsigned c = 0; c < 8; ++c) {
        for (unsigned row = 0; row < rows;) {
            if (*at >= n) return false;
            uint8_t b = p[(*at)++];
            if (b & 128) row += (b & 127) + 1;
            else {
                if (t) t->notes[row][c] = b;
                ++row;
            }
        }
    }
    return true;
}

static void dos_title(track_info_t *info, const uint8_t *p)
{
    static const uint16_t high[128] = {
        0x00c7, 0x00fc, 0x00e9, 0x00e2, 0x00e4, 0x00e0, 0x00e5, 0x00e7,
        0x00ea, 0x00eb, 0x00e8, 0x00ef, 0x00ee, 0x00ec, 0x00c4, 0x00c5,
        0x00c9, 0x00e6, 0x00c6, 0x00f4, 0x00f6, 0x00f2, 0x00fb, 0x00f9,
        0x00ff, 0x00d6, 0x00dc, 0x00a2, 0x00a3, 0x00a5, 0x20a7, 0x0192,
        0x00e1, 0x00ed, 0x00f3, 0x00fa, 0x00f1, 0x00d1, 0x00aa, 0x00ba,
        0x00bf, 0x2310, 0x00ac, 0x00bd, 0x00bc, 0x00a1, 0x00ab, 0x00bb,
        0x2591, 0x2592, 0x2593, 0x2502, 0x2524, 0x2561, 0x2562, 0x2556,
        0x2555, 0x2563, 0x2551, 0x2557, 0x255d, 0x255c, 0x255b, 0x2510,
        0x2514, 0x2534, 0x252c, 0x251c, 0x2500, 0x253c, 0x255e, 0x255f,
        0x255a, 0x2554, 0x2569, 0x2566, 0x2560, 0x2550, 0x256c, 0x2567,
        0x2568, 0x2564, 0x2565, 0x2559, 0x2558, 0x2552, 0x2553, 0x256b,
        0x256a, 0x2518, 0x250c, 0x2588, 0x2584, 0x258c, 0x2590, 0x2580,
        0x03b1, 0x00df, 0x0393, 0x03c0, 0x03a3, 0x03c3, 0x00b5, 0x03c4,
        0x03a6, 0x0398, 0x03a9, 0x03b4, 0x221e, 0x03c6, 0x03b5, 0x2229,
        0x2261, 0x00b1, 0x2265, 0x2264, 0x2320, 0x2321, 0x00f7, 0x2248,
        0x00b0, 0x2219, 0x00b7, 0x221a, 0x207f, 0x00b2, 0x25a0, 0x00a0,
    };
    uint8_t text[64];
    unsigned used = 0;
    while (used < sizeof(text) && *p) {
        unsigned c = *p++;
        if (c >= 128) c = high[c - 128];
        if (c < 32) c = ' ';
        text[used++] = c;
        text[used++] = c >> 8;
    }
    if (used) format_tag(info, "TITLE", TEXT_UTF16, text, used);
}

static bool tracker(fm_score_t *s, log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n < 218 || memcmp(p, "FMTracker\1\1", 11)) return false;
    unsigned rows = 1 + p[215], orders = 1 + p[216], count = 1 + p[217];
    unsigned at = 218 + 2 * orders + count;
    if (at + 8 * count > n) return false;
    const uint8_t *sequence = p + 218, *delay = sequence + orders, *map = delay + orders;
    for (unsigned k = 0; k < orders; ++k) if (!delay[k] || delay[k] > 8) return false;
    tracker_t *t = &s->tracker;
    for (unsigned c = 0; c < 8; ++c) {
        uint8_t *ins = s->patch[c];
        memcpy(ins, p + 71 + 19 * c, 11);
        if ((ins[8] & 0xfc) || (ins[9] & 0xfc) || (ins[10] & 0xf0)) return false;
    }
    for (unsigned k = 0; k < count; ++k) {
        if (t->offset[map[k]]) return false;
        t->offset[map[k]] = at;
        if (rnd_cancelled() || !expand(NULL, p, n, rows, &at)) return false;
    }
    put32(l->data + 0x50, 3579545);
    if (!emit(l, 0x5a, 1, 32)) return false;
    for (unsigned c = 0; c < 8; ++c) {
        if (!patch(l, 0x5a, c, s->patch[c], 64, 0, false)) return false;
        s->voice[c].weight = loudness(s->patch[c], 64);
    }
    tune(s, 8215);
    bool sound = false;
    for (unsigned k = 0; k < orders; ++k) {
        at = t->offset[sequence[k]];
        memset(t->notes, 0, rows * 8);
        if (at && !expand(t, p, n, rows, &at)) return false;
        for (unsigned r = 0; r < rows; ++r) {
            if (!(r & 31) && rnd_cancelled()) return false;
            for (unsigned c = 0; c < 8; ++c) {
                unsigned b = t->notes[r][c];
                if (b == 0 || b > 97) continue;
                // This player stops at zero frequency, including on a retrigger.
                if (s->voice[c].hi &&
                    (!emit(l, 0x5a, 0xa0 + c, 0) || !emit(l, 0x5a, 0xb0 + c, 0))) return false;
                s->voice[c].hi = 0;
                if (b > 1) {
                    if (!note(l, 0x5a, c, &s->voice[c], s->key[b + 11])) return false;
                    sound = true;
                }
            }
            balance(s, 8, false);
            // The next pattern's delay already applies on this pattern's last row.
            unsigned index = r + 1 < rows ? k : k + 1 == orders ? 0 : k + 1;
            if (!elapse(l, delay[index], 5, 91)) return false;
        }
    }
    strcpy(info->codec, "FMT");
    dos_title(info, p + 31);
    return sound;
}

// Composer 667 has 32 rows and two banks of nine voices. Keep a single
// unpacked pattern, merging the last command of each kind within a row.
static bool pattern(score_t *s, unsigned index, unsigned following)
{
    if (index >= 128 || s->offsets[index] >= s->size) return false;
    unsigned at = s->offsets[index];
    unsigned end = index < 127 ? s->offsets[index + 1] : s->size;
    if (end > s->size) end = s->size;
    if (end > at + 4674) end = at + 4674;
    unsigned row = 0;
    pattern_t *out = &s->row;
    memset(out, 0, sizeof(*out));
    out->next = following;
    bool done = false;
    while (at < end) {
        uint8_t op = s->data[at++];
        if (op == 0xff) {
            if (at == end) return false;
            unsigned count = s->data[at++];
            if (!count || row + count >= 32) {
                done = true;
                break;
            }
            row += count;
        } else if (op == 0xfe || op == 0xfd) {
            if (end - at < 2) return false;
            unsigned c = s->data[at++], value = s->data[at++];
            if (c >= CHANNELS || value >= PATCHES) return false;
            cell_t *m = &out->cell[row][c];
            if (op == 0xfe) m->instrument = value + 1;
            else m->volume = value + 1;
        } else if (op == 0xfc || op == 0xfb) {
            if (op == 0xfc && at == end) return false;
            unsigned jump = op == 0xfc ? s->data[at++] : following;
            if (!out->rows || out->rows == row + 1) {
                out->rows = row + 1;
                out->next = jump;
            }
        } else if (op < CHANNELS) {
            if (at == end || s->data[at] >= 0x7c) return false;
            if (!out->rows || out->rows == row + 1) s->sides |= 1u << (op & 1);
            out->cell[row][op].note = s->data[at++] + 1;
        } else return false;
    }
    if (!done && !out->rows) return false;
    if (!out->rows) out->rows = 32;
    return true;
}

static bool play_order(fm_score_t *s, log_t *l, unsigned index, unsigned speed)
{
    score_t *score = &s->score;
    if (rnd_cancelled() || !pattern(score, index, 0)) return false;
    for (unsigned r = 0; r < score->row.rows; ++r) {
        for (unsigned c = 0; c < CHANNELS; ++c) {
            cell_t m = score->row.cell[r][c];
            if (!(m.instrument | m.volume | m.note)) continue;
            voice_t *v = &s->voice[c];
            unsigned port = c < 9 ? 0x5e : 0x5f;
            unsigned pan = score->sides == 3 ? (c & 1 ? 32 : 16) : 48;
            unsigned previous = v->volume;
            bool change = m.instrument && v->patch != m.instrument;
            if (m.instrument) {
                v->patch = m.instrument;
                v->volume = 64;
            }
            if (m.volume) v->volume = 64 - m.volume;
            if (!v->patch) continue;
            if (m.note && v->hi && !emit(l, port, 0xb0 + c % 9, v->hi & 31)) return false;
            if (change || v->volume != previous) {
                v->weight = loudness(s->patch[v->patch - 1], v->volume);
                if (!patch(l, port, c, s->patch[v->patch - 1], v->volume, pan, !change)) return false;
            }
            if (m.note) {
                unsigned key = m.note - 1;
                key = 12 + (key >> 4) * 12 + (key & 15);
                if (!note(l, port, c, v, s->key[key])) return false;
            }
        }
        balance(s, CHANNELS, score->sides == 3);
        if (!elapse(l, speed, 1, 60)) return false;
    }
    return true;
}

static bool composer(fm_score_t *s, log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n < 772 || memcmp(p, "gf", 2)) return false;
    unsigned speed = p[514], orders = p[515];
    if (!speed || speed > 15 || !orders || orders > 128 || n < 772 + orders + 64 * 11) return false;
    for (unsigned j = 2; j < 514; ++j) if (p[j] < 32) return false;
    score_t *score = &s->score;
    for (unsigned k = 0; k < 128; ++k) {
        score->offsets[k] = le16(p + 516 + 2 * k);
        if (k && score->offsets[k] <= score->offsets[k - 1]) return false;
    }
    const uint8_t *sequence = p + 772;
    const uint8_t *bank = sequence + orders;
    for (unsigned k = 0; k < orders; ++k) if (sequence[k] >= 128) return false;
    for (unsigned k = 0; k < PATCHES; ++k) {
        const uint8_t *raw = bank + 11 * k;
        // Each operator is stored as five consecutive bytes in this format.
        for (unsigned j = 0; j < 5; ++j) {
            s->patch[k][2 * j] = raw[1 + j];
            s->patch[k][2 * j + 1] = raw[6 + j];
        }
        s->patch[k][10] = raw[0];
    }
    score->data = bank + 64 * 11;
    score->size = n - (772 + orders + 64 * 11);

    // Resolve position jumps before generating any events. A repeated
    // order ends the first traversal. Reachable voices determine panning.
    uint8_t seen[128] = {0};
    score->loop = 255;
    for (unsigned pos = 0; pos < orders;) {
        if (seen[pos]) {
            score->loop = seen[pos] - 1;
            break;
        }
        if (rnd_cancelled() || !pattern(score, sequence[pos], pos + 1)) return false;
        score->orders[score->played++] = sequence[pos];
        seen[pos] = score->played;
        pos = score->row.next;
    }
    if (!score->sides) return false;
    put32(l->data + 0x5c, 14318180);
    if (!emit(l, 0x5f, 5, 1) || !emit(l, 0x5f, 4, 0)) return false;
    tune(s, 8363);
    for (unsigned k = 0; k < score->played; ++k)
        if (!play_order(s, l, score->orders[k], speed)) return false;
    if (score->loop < score->played) {
        // A jump can carry a different patch, volume or key state into
        // the same first row. Record the second pass with those latches,
        // then loop only that stable pass during the normal rack fade.
        uint32_t start = l->ticks;
        put32(l->data + 0x1c, l->used - 0x1c);
        l->data[0x7e] = 1;
        for (unsigned k = score->loop; k < score->played; ++k)
            if (!play_order(s, l, score->orders[k], speed)) return false;
        put32(l->data + 0x20, l->ticks - start);
    }
    strcpy(info->codec, "667");
    return true;
}

bool dosfm(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n < 2 || n > MAX_SIZE) return false;
    fm_score_t *s = calloc(1, sizeof(*s));
    if (!s) return false;
    bool ok = !memcmp(p, "gf", 2) ? composer(s, l, info, p, n) : tracker(s, l, info, p, n);
    // Seven simultaneous full-scale operators fit comfortably in the
    // existing rack. Use one fixed gain for louder scores, without pumping.
    unsigned steps = 0;
    for (unsigned headroom = 7 * 256; headroom < s->peak && steps < 63; ++steps)
        headroom = (headroom * 66971u) >> 16;
    l->data[0x7c] = (uint8_t)-steps;
    ok = ok && s->peak > 0;
    free(s);
    return ok;
}
