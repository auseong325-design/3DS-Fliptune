/* SPDX-License-Identifier: MIT
 * Face The Music embedded modules. Layout and control references: OpenMPT
 * Load_ftm.cpp and InstrumentSynth.cpp (BSD-3-Clause, LICENSE.openmpt).
 *
 * Translate the eight spaced channel streams to a bounded timeline at open.
 * One XMPlayer row represents one FTM tick. The player therefore needs no
 * extra mutable script state, including when seeking across measure loops.
 */
#include "retro.h"
#include "../ftm_extra.h"

struct program { const uint8 *ops; unsigned count; };
struct cell { uint8 cmd, param, note; };
struct lfo { unsigned mode, phase, speed, depth; };
struct voice {
    int sample, active, root, pitch, volume, prev_volume;
    int end_pitch, start_pitch, glide, glide_left, fade, fade_left, start_volume;
    int program, pc, wait, work, counter, interrupt[6];
    int trigger, detune;
    struct lfo lfo[4];
};
struct tick { struct xmp_event e[8]; int16 bend[8]; };
struct compiler {
    struct program code[64];
    struct voice voices[8];
    unsigned budget, ticks;
    int speed, tempo, volume, samples;
};

static int ftm_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[82];
    if (retro_read(f, start, h, 82) || memcmp(h, "FTMN", 4) || h[4] != 3 || !h[5] || h[5] > 63 ||
        !readmem16b(h + 6) || readmem16b(h + 6) > 256 || readmem16b(h + 8) < 4096 ||
        readmem16b(h + 8) >= 20480 || h[10] >= 12 || h[12] > 63 || (h[13] & ~2) != 1 ||
        !h[14] || h[14] > 24 || h[15] != 96 / h[14] || h[80] > 64 || h[81]) return -1;
    if (title) libxmp_copy_adjust(title, h + 16, 32);
    return 0;
}

static int read_streams(HIO_HANDLE *f, struct cell *cells, unsigned rows)
{
    for (int c = 0; c < 8; ++c) {
        unsigned step = hio_read16b(f), bytes = hio_read32b(f), spacing = step, at = 0;
        if (hio_error(f) || bytes & 1 || bytes > 262144 || !retro_fits(f, hio_tell(f), bytes)) return -1;
        for (unsigned left = bytes; left; left -= 2) {
            unsigned d = hio_read16b(f);
            if ((d >> 12) == 15) { spacing = d & 4095; continue; }
            at += spacing;
            if (at >= rows) {
                if (hio_seek(f, left - 2, SEEK_CUR)) return -1;
                break;
            }
            cells[at * 8 + c] = (struct cell){d >> 12, (d >> 6) & 63, d & 63};
            ++at;
            spacing = step;
        }
    }
    return hio_error(f) ? -1 : 0;
}

/* A loop repeats whole measures, including nested loops. Do not truncate
 * an arrangement the 256-entry order table cannot represent. */
static int expand(const struct cell *cells, int measures, int rows, uint8 *order)
{
    unsigned len = 0, depth = 0, base[16], repeat[16];
    for (int p = 0; p < measures; ++p) {
        if (len == 256) return -1;
        order[len++] = p;
        for (int i = 0; i < rows * 8; ++i) {
            const struct cell *d = cells + (p * rows * 8) + i;
            if (d->cmd != 14) continue;
            if (d->param) {
                if (depth >= 16) return -1;
                base[depth] = len - 1;
                repeat[depth++] = d->param;
            } else if (depth) {
                --depth;
                unsigned size = len - base[depth];
                if ((repeat[depth] - 1) * size > 256 - len) return -1;
                for (unsigned k = 1; k < repeat[depth]; ++k) {
                    memcpy(order + len, order + base[depth], size);
                    len += size;
                }
            }
        }
    }
    return (int)len;
}

static void select_effect(struct compiler *s, int c, int id)
{
    struct voice *v = &s->voices[c];
    v->program = s->code[id].ops ? id : -1;
    v->pc = v->wait = v->counter = 0;
    v->work = c;
    for (int i = 0; i < 6; ++i) v->interrupt[i] = -1;
}

static int input(struct compiler *s, int c, const struct cell *d)
{
    struct voice *v = &s->voices[c];
    int op = d->cmd, x = d->param, note = d->note;
    if (op == 11) select_effect(s, c, x);
    if (op < 11 && x) {
        if (x > s->samples) return -1;
        v->sample = x;
    }
    if (op >= 1 && op <= 10) {
        v->volume = ((op - 1) * 64 + 4) / 9;
        v->fade_left = 0;
    }
    if (op == 13) {
        v->start_volume = v->volume;
        v->fade_left = v->fade = s->speed * x;
        if (!x) v->volume = 0;
    }
    if (note >= 35) {
        v->trigger = -1;
    } else if (note) {
        int pitch = (note - 1) * 64;
        if (op == 12 && v->active && x) {
            v->start_pitch = v->pitch;
            v->end_pitch = pitch;
            v->glide_left = v->glide = s->speed * x;
        } else {
            v->glide_left = 0;
            v->pitch = pitch;
            if (v->sample && (!v->active || (op < 11 && x))) v->trigger = 1;
        }
    }
    int raised[6] = {note && note < 35, op && op <= 10, op <= 10 && x, note >= 35, op == 12, op == 13};
    if (v->program >= 0 && op != 11) {
        for (int j = 0; j < 6; ++j) {
            if (!raised[j] || v->interrupt[j] < 0) continue;
            v->pc = v->interrupt[j];
            v->interrupt[j] = -1;
            v->wait = 0;
        }
    }
    return 0;
}

/* No unbounded control flow. Both per-tick work and total work have limits.
 * Unsupported dynamic sample-window or transport actions reject the song. */
static int run(struct compiler *s, int c)
{
    struct voice *owner = &s->voices[c];
    if (owner->wait) { --owner->wait; return 0; }
    for (int i = 0; i < 128; ++i) {
        if (owner->program < 0) return 0;
        const struct program *pr = &s->code[owner->program];
        if ((unsigned)owner->pc >= pr->count) { owner->program = -1; return 0; }
        if (!s->budget) return -1;
        --s->budget;
        const uint8 *op = pr->ops + 4 * owner->pc++;
        int cmd = op[0], param = readmem16b(op + 2), x = op[3];
        int hi = readmem24b(op + 1) >> 12, lo = param & 4095;
        struct voice *v = &s->voices[owner->work];
        switch (cmd) {
        case 0: break;
        case 1:
            if (param) owner->wait = param - 1;
            else owner->program = -1;
            return 0;
        case 2: owner->pc = lo; break;
        case 3:
            if (!owner->counter) owner->counter = hi + 1;
            if (--owner->counter > 0) owner->pc = lo;
            break;
        case 4:
            if (hi >= 64 || !s->code[hi].ops) return -1;
            owner->program = hi;
            owner->pc = lo;
            break;
        case 5: owner->program = -1; return 0;
        case 6: case 7: case 8: case 9: case 10: case 11: {
            int test = cmd < 9 ? v->pitch / 4 : v->volume;
            if (cmd % 3 == 0 ? test == hi : cmd % 3 == 1 ? test < hi : test > hi) owner->pc = lo;
            break;
        }
        case 12: case 13: case 14: case 15: case 16: case 17:
            owner->interrupt[cmd - 12] = lo;
            break;
        case 18: v->trigger = 1; break;
        case 19: v->trigger = -1; break;
        case 23: v->pitch = MIN(lo, 271) * 8; v->glide_left = 0; break;
        case 24: s->voices[owner->work & ~1].detune = -lo; break;
        case 25: case 26: {
            int sign = cmd == 25 ? 1 : -1;
            struct voice *pair = &s->voices[owner->work & ~1];
            pair->detune -= sign * hi;
            CLAMP(pair->detune, -4095, 4095);
            v->pitch += sign * lo * 8;
            CLAMP(v->pitch, 0, 2168);
            break;
        }
        case 27: v->volume = MIN(x, 64); break;
        case 28: v->volume = MIN(v->volume + x, 64); break;
        case 29: v->volume = MAX(v->volume - x, 0); break;
        case 30:
            if (x >= s->samples) return -1;
            v->sample = x + 1;
            break;
        case 40: case 41: case 42: {
            const struct voice *other = &s->voices[x & 7];
            if (cmd == 40) v->pitch = other->pitch;
            else if (cmd == 41) v->volume = other->volume;
            else v->sample = other->sample;
            break;
        }
        case 44: case 45: case 46: case 47: case 48: case 49:
        case 50: case 51: case 52: case 53: case 54: case 55: {
            struct lfo *l = &owner->lfo[(cmd - 44) / 3];
            int mode = (cmd - 44) % 3;
            if (!mode) *l = (struct lfo){.mode = op[1]};
            int speed = l->speed, depth = l->depth;
            speed += mode == 2 ? -op[2] : op[2];
            depth += mode == 2 ? -x : x;
            CLAMP(speed, 0, 191);
            CLAMP(depth, 0, 127);
            l->speed = speed;
            l->depth = depth;
            break;
        }
        case 56: owner->work = x & 7; break;
        case 57: owner->work = (owner->work + x) & 7; break;
        case 58: s->volume = (MIN(x, 63) * 64 + 31) / 63; break;
        case 59:
            CLAMP(param, 4096, 20479);
            s->tempo = (1777517 + param / 2) / param;
            if (s->tempo > 255) return -1;
            break;
        case 60:
            if (!x || x > 24) return -1;
            s->speed = x;
            break;
        default: return -1;
        }
    }
    return -1;
}

static void oscillators(struct voice *owner, int *level, int *bend)
{
    static const int8 quarter[65] = {0, 2, 3, 5, 6, 8, 9, 11, 12, 14, 16, 17, 19, 20, 22, 23, 24, 26, 27, 29, 30, 32, 33, 34, 36, 37, 38, 39, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 56, 57, 58, 59, 59, 60, 60, 61, 61, 62, 62, 62, 63, 63, 63, 64, 64, 64, 64, 64, 64};
    for (int i = 0; i < 4; ++i) {
        struct lfo *l = &owner->lfo[i];
        if (!l->depth && !l->speed) continue;
        int phase = (l->phase * 4 + 1) / 3, value = 0;
        switch (l->mode & 7) {
        case 0:
            value = quarter[phase & 64 ? 64 - (phase & 63) : phase & 63];
            if (phase & 128) value = -value;
            break;
        case 1: value = phase < 128 ? 64 : -64; break;
        case 2: value = 64 - abs(((phase + 64) & 255) - 128); break;
        case 3: value = 64 - phase / 2; break;
        case 4: value = phase / 2 - 64; break;
        }
        int target = l->mode >> 4;
        if (target < 10) value += 64;
        value *= (int)l->depth;
        if (target >= 1 && target <= 4) owner->lfo[target - 1].speed = MIN(value / 64, 191);
        else if (target >= 5 && target <= 8) owner->lfo[target - 5].depth = MIN(value / 64, 127);
        else if (target == 10) *level = value / 64;
        else if (target == 15) *bend = value / 8;
        l->phase += l->speed;
        if (l->phase >= 192) {
            l->phase -= 192;
            if (l->mode & 8) { l->speed = 0; l->phase = 191; }
        }
    }
}

static int emit(struct compiler *s, struct tick *t)
{
    int levels[8] = {0}, bends[8] = {0};
    int prev_volume = s->volume, prev_tempo = s->tempo;
    if (++s->ticks > 24576) return -1;
    for (int c = 0; c < 8; ++c) {
        struct voice *v = &s->voices[c];
        if (run(s, c)) return -1;
        oscillators(v, &levels[v->work], &bends[v->work]);
    }
    if (s->volume != prev_volume) { t->e[0].f2t = FX_GLOBALVOL; t->e[0].f2p = s->volume; }
    if (s->tempo != prev_tempo) { t->e[1].f2t = FX_S3M_BPM; t->e[1].f2p = s->tempo; }
    for (int c = 0; c < 8; ++c) {
        struct voice *v = &s->voices[c];
        struct xmp_event *e = &t->e[c];
        if (v->trigger < 0) { e->note = XMP_KEY_OFF; v->active = 0; }
        if (v->trigger > 0) {
            if (v->sample <= 0 || v->sample > s->samples) return -1;
            e->ins = v->sample;
            v->root = v->pitch / 64;
            e->note = v->root + 49;
            v->active = 1;
        }
        v->trigger = 0;
        int volume = v->volume + levels[c];
        CLAMP(volume, 0, 64);
        if (volume != v->prev_volume) {
            e->fxt = FX_TRK_VOL;
            e->fxp = volume;
            v->prev_volume = volume;
        }
        if (v->active) t->bend[c] = v->pitch - v->root * 64 + bends[c] + v->detune / 16;
        if (v->glide_left) {
            --v->glide_left;
            v->pitch = v->end_pitch + (v->start_pitch - v->end_pitch) * v->glide_left / v->glide;
        }
        if (v->fade_left) {
            --v->fade_left;
            v->volume = (v->start_volume * v->fade_left + v->fade / 2) / v->fade;
        }
    }
    return 0;
}

static int compile_patterns(struct module_data *m, HIO_HANDLE *f, const struct cell *cells,
                            struct compiler *s, const uint8 *order, int rows)
{
    struct xmp_module *mod = &m->mod;
    struct ftm_extra *extra = calloc(1, sizeof(*extra));
    if (!extra) return -1;
    m->extra = extra;
    extra->magic = FTM_EXTRA_MAGIC;
    struct tick *ticks = hio_scratch(f, 1024 * sizeof(*ticks));
    if (!ticks) return -1;
    for (int c = 0; c < 8; ++c) {
        struct voice *v = &s->voices[c];
        v->program = -1;
        v->work = c;
        v->volume = v->prev_volume = 64;
    }
    for (int p = 0; p < mod->pat; ++p) {
        int count = 0, has_bend = 0;
        mod->xxo[p] = p;
        if (rnd_cancelled()) return -1;
        for (int r = 0; r < rows; ++r) {
            const struct cell *row = cells + (order[p] * rows + r) * 8;
            for (int c = 0; c < 8; ++c)
                if (input(s, c, row + c)) return -1;
            for (int t = 0; t < s->speed; ++t) {
                if (count >= 1024) return -1;
                memset(ticks + count, 0, sizeof(*ticks));
                if (emit(s, ticks + count)) return -1;
                for (int c = 0; c < 8; ++c) has_bend |= ticks[count].bend[c] != 0;
                ++count;
            }
        }
        if (libxmp_alloc_pattern_tracks(mod, p, count)) return -1;
        if (has_bend) {
            extra->pitch[p] = malloc(count * 8 * sizeof(int16));
            if (!extra->pitch[p]) return -1;
        }
        for (int r = 0; r < count; ++r) {
            for (int c = 0; c < 8; ++c) EVENT(p, c, r) = ticks[r].e[c];
            if (has_bend) memcpy(extra->pitch[p] + 8 * r, ticks[r].bend, sizeof(ticks[r].bend));
        }
    }
    return 0;
}

static int ftm_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    uint8 h[82], order[256];
    if (ftm_test(f, NULL, start) || retro_read(f, start, h, 82)) return -1;
    struct xmp_module *mod = &m->mod;
    unsigned measures = readmem16b(h + 6), rows = h[15], names = start + 82;
    unsigned timer = readmem16b(h + 8);
    struct compiler *s = hio_scratch(f, sizeof(*s));
    struct cell *cells = hio_scratch(f, measures * rows * 8 * sizeof(*cells));
    if (!s || !cells || hio_seek(f, names + 32 * h[5], SEEK_SET)) return -1;
    s->budget = 524288;
    s->samples = h[5];
    s->speed = h[14];
    s->tempo = mod->bpm = (1777517 + timer / 2) / timer;
    s->volume = m->gvol = (h[12] * 64 + 31) / 63;
    mod->spd = 1;
    libxmp_copy_adjust(mod->name, h + 16, 32);
    for (int i = 0; i < h[80]; ++i) {
        unsigned lines = hio_read16b(f), id = hio_read16b(f);
        if (lines > 512 || id >= 64 || s->code[id].ops) return -1;
        uint8 *ops = hio_scratch(f, MAX(1u, 4 * lines));
        if (!ops || (lines && hio_read(ops, 4, lines, f) != lines)) return -1;
        s->code[id] = (struct program){ops, lines};
    }
    if (read_streams(f, cells, measures * rows)) return -1;
    int len = expand(cells, measures, rows, order);
    if (len <= 0 || retro_grid(m, 8, len, 0, h[5])) return -1;
    mod->len = len;
    for (int c = 0; c < 8; ++c) {
        mod->xxc[c].pan = c < 2 || c > 5 ? 64 : 192;
        if (!(h[11] & (1 << c))) mod->xxc[c].flg |= XMP_CHANNEL_MUTE;
    }
    unsigned pos = hio_tell(f);
    for (int i = 0; i < mod->smp; ++i) {
        uint8 name[32];
        if (retro_read(f, names + 32 * i, name, 32)) return -1;
        if (!name[0]) continue;
        libxmp_instrument_name(mod, i, name, 30);
        if (!retro_fits(f, pos, 4) || hio_seek(f, pos, SEEK_SET)) return -1;
        unsigned loop = hio_read16b(f) * 2, span = hio_read16b(f) * 2;
        if (retro_sample(m, f, i, pos + 4, loop + span, loop, span ? loop + span : 0,
                         C4_NTSC_RATE, 64, 0, 0)) return -1;
        pos += 4 + loop + span;
    }
    if (compile_patterns(m, f, cells, s, order, rows)) return -1;
    if (h[13] & 2) EVENT(0, 7, 0).f2t = FX_EXTENDED;
    return 0;
}

const struct format_loader libxmp_loader_ftm = {"Face The Music", ftm_test, ftm_load};
