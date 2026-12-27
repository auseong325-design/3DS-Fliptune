// SPDX-License-Identifier: GPL-3.0-only
// Draws with the DSi edition's own code: how it was drawn and what came out, for `the_drawings_of_the_other_edition`.
#include "canvas.h"
#include "trail.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t r = 4711;
static int roll(int n) { r ^= r << 13; r ^= r >> 17; r ^= r << 5; return r % n; }
static pen_t pen(void)
{
    return (pen_t){.ink = roll(INK_COUNT), .size = roll(CV_MAX_SIZE) + 1, .mirror = !roll(4), .color = roll(32768) | 0x8000, .seed = roll(65536)};
}

int main(void)
{
    enum { W = 256, H = 192, RING = 4 << 20, TRAIL = 256 << 10 };
    canvas_t *c = calloc(1, sizeof(*c));
    trail_t t;
    uint8_t *trail = malloc(TRAIL);
    uint16_t px[40 * 30];
    canvas_init(c, malloc(canvas_bytes(W, H, 2)), W, H, 2, malloc(RING), RING);
    trail_start(&t, c, trail, TRAIL, 0);
    for (int i = 0; i < 400; i++)
    {
        c->active = roll(2);
        const pen_t p = pen();
        const int x = roll(W + 40) - 20, y = roll(H + 40) - 20, k = roll(24);
        if (k == 0) canvas_paper(c, roll(PAPER_CLEAR));
        else if (k == 1) canvas_undo(c);
        else if (k == 2) canvas_redo(c);
        else if (k < 10)
        {
            canvas_begin(c);
            if (k == 3) canvas_fill(c, x, y, p.color, NULL);
            else if (k == 4 && !roll(3)) canvas_flip(c, roll(2));
            else if (k == 5 && !roll(4)) canvas_merge(c);
            else if (k == 6 && !roll(6)) canvas_erase(c);
            else if (k == 7) { canvas_cut(c, px, x, y, 40, 30, true); canvas_paste(c, px, 40, 30, roll(W), roll(H), roll(4) + 1); }
            else canvas_shape(c, &p, roll(SHAPE_COUNT), x, y, roll(W), roll(H));
            canvas_end(c);
        }
        else
        {
            int a = x * 16, b = y * 16;
            canvas_pen_down(c, &p, a, b);
            for (int j = roll(30); j > 0; j--)
            {
                a += roll(400) - 200; b += roll(400) - 200;
                canvas_pen_move(c, a, b);
                canvas_pen_rest(c);
            }
            canvas_pen_up(c);
        }
    }
    FILE *f = fopen("paint.trail", "wb");
    fwrite(trail, 1, t.at, f);
    fclose(f);
    f = fopen("paint.dots", "wb");
    const uint16_t paper = c->paper;
    fwrite(&paper, 2, 1, f);
    fwrite(c->layer[0], 2, W * H, f);
    fwrite(c->layer[1], 2, W * H, f);
    fwrite(c->flat, 2, W * H, f);
    fclose(f);
    printf("%u bytes, %d steps lost\n", (unsigned)t.at, t.missed);
    return 0;
}
