/* SPDX-License-Identifier: MIT
 * Tick semantics cross-checked with OpenMPT InstrumentSynth.cpp (LICENSE.openmpt).
 * Each script is an array of validated 4-byte tracker commands. No interpreter
 * input, allocations or file reads take place after the module is loaded.
 */
#include "puma_extras.h"
#include "player.h"
#include "virtual.h"

static int ramp(int a, int b, int left, int duration)
{
    if (!duration) return a;
    int d = (a - b) * left;
    return b + (d + (d < 0 ? -duration / 2 : duration / 2)) / duration;
}

static void wave(struct context_data *ctx, struct channel_data *xc, int chn, int index)
{
    if (xc->smp == index) return;
    xc->smp = index;
    libxmp_virt_setsmp(ctx, chn, index);
}

static void drive(struct context_data *ctx, struct channel_data *xc, int chn,
                  const struct puma_program *prog, int pitch)
{
    struct puma_channel *s = PUMA_CHAN(xc);
    if (s->left[pitch]) {
        int i = s->pc[pitch] - 1;
        const uint8 *op = prog->op[i];
        int left = s->left[pitch]--;
        if (op[0] == 0xa0) {
            if (pitch) s->period = ramp((int8)op[1], (int8)op[2], left, op[3]);
            else s->level = ramp(op[1], op[2], left, op[3]);
        }
        return;
    }
    for (int steps = 0; steps < 65; ++steps) {
        unsigned i = s->pc[pitch];
        if (i >= prog->count) return;
        s->pc[pitch] = i + 1;
        const uint8 *op = prog->op[i];
        switch (op[0]) {
        case 0xa0:
            if (pitch) {
                s->bend = 0;
                s->period = (int8)op[1];
                s->left[1] = MAX(op[3], 1) - 1;
            } else {
                s->level = op[1];
                s->left[0] = op[3];
            }
            return;
        case 0xb0:
            s->pc[pitch] = op[1] / 4;
            break;
        case 0xc0:
            s->first = s->wave = op[1];
            s->step = s->first < 10 ? 0 : (int8)op[2];
            s->last = s->first + op[3];
            wave(ctx, xc, chn, s->wave);
            break;
        case 0xd0:
            s->period = 0;
            s->bend = (int8)op[1] * 6400;
            s->left[1] = MAX(op[3], 1) - 1;
            return;
        case 0xe0:
            if (!pitch) {
                s->level = 0;
                libxmp_virt_resetchannel(ctx, chn);
            }
            return;
        }
    }
}

void ft_puma_tick(struct context_data *ctx, struct channel_data *xc, int chn)
{
    struct puma_module *m = ctx->m.extra;
    struct puma_channel *s = PUMA_CHAN(xc);
    if (!s || (unsigned)xc->ins >= (unsigned)ctx->m.mod.ins) return;
    if (!ctx->p.frame && (TEST(NEW_NOTE) || TEST(NEW_INS))) {
        *s = (struct puma_channel){.magic = PUMA_EXTRAS_MAGIC, .level = 64};
    } else if (s->step) {
        s->wave += s->step;
        CLAMP(s->wave, s->first, s->last);
        if (s->wave == s->first || s->wave == s->last) s->step = -s->step;
        wave(ctx, xc, chn, s->wave);
    }
    drive(ctx, xc, chn, &m->program[xc->ins][0], 0);
    drive(ctx, xc, chn, &m->program[xc->ins][1], 1);
}
