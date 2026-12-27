/* SPDX-License-Identifier: GPL-3.0-only */
/* The program around src/console.rs: files in sdmc:/pages, and what the screens show. */
#include <3ds.h>
#include <citro3d.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void pages_run(void);
u32 __stacksize__ = 256 * 1024;

static FILE *open_file(u32 n, const char *kind, const char *how)
{
    char name[40];
    snprintf(name, sizeof name, "sdmc:/pages/%02lu.%s", n, kind);
    return fopen(name, how);
}
int pages_size(u32 n)
{
    FILE *f = open_file(n, "step", "rb");
    if (!f) return -1;
    fseek(f, 0, SEEK_END);
    int size = ftell(f);
    fclose(f);
    return size;
}
bool pages_read(u32 n, u8 *to, u32 len)
{
    FILE *f = open_file(n, "step", "rb");
    bool good = f && fread(to, 1, len, f) == len;
    if (f) fclose(f);
    return good;
}
/* app/csrc/sys.c: nobody measures this program */
void sys_rests(bool begins) { (void)begins; }
void pages_wait(void) { gspWaitForVBlank(); }
u32 pages_free(void) { return linearSpaceFree() + vramSpaceFree(); }
/* The picture chip fetches the picture, with a gap after each row. Azahar mixes up the rows of a screen when it is read piece by
 * piece, and a copy with such a gap is the one thing for which it brings back the whole screen at once. */
enum { ROW = 240 * 3, GAP = 16 };
void pages_save(u32 n)
{
    static const struct { gfxScreen_t screen; gfx3dSide_t side; const char *kind; } from[] = {
        {GFX_TOP, GFX_LEFT, "left"}, {GFX_TOP, GFX_RIGHT, "right"}, {GFX_BOTTOM, GFX_LEFT, "low"}};
    u8 *copy = linearAlloc(400 * (ROW + GAP));
    if (!copy) return;
    for (int i = 0; i < 4; i++) gspWaitForVBlank();
    for (int i = 0; i < 3; i++) {
        if (from[i].side == GFX_RIGHT && !gfxIs3D()) continue;
        u16 rows;
        u8 *p = gfxGetFramebuffer(from[i].screen, from[i].side, NULL, &rows);
        C3D_SyncTextureCopy((u32 *)p, GX_BUFFER_DIM(ROW / 16, 0), (u32 *)copy, GX_BUFFER_DIM(ROW / 16, GAP / 16), rows * ROW, BIT(3));
        GSPGPU_InvalidateDataCache(copy, rows * (ROW + GAP));
        FILE *f = open_file(n, from[i].kind, "wb");
        for (int y = 0; f && y < rows; y++) fwrite(copy + y * (ROW + GAP), 1, ROW, f);
        if (f) fclose(f);
    }
    linearFree(copy);
}
void pages_say(const char *s, u32 n)
{
    FILE *f = fopen("sdmc:/pages/said.txt", "ab");
    if (f) { fprintf(f, "%.*s\n", (int)n, s); fclose(f); }
}
void pages_stop(void) { pages_say("over", 4); exit(1); }
/* A failed assert in gfx.c */
void __assert_func(const char *file, int line, const char *where, const char *what)
{
    char s[200];
    pages_say(s, snprintf(s, sizeof s, "%s:%d %s: %s", file, line, where, what));
    pages_stop();
    __builtin_unreachable();
}
int main(void)
{
    pages_run();
    pages_say("over", 4);
    return 0;
}
