/* SPDX-License-Identifier: GPL-3.0-only */
/* The scene of the diagnosis app, which both consoles have drawn from beginning to end: probe/csrc/gpu.c as it is, with pictures of
 * the same sizes and kinds and a mesh of two triangles. */
#include <3ds.h>
#include <stdlib.h>
#include <string.h>
#include "plat.h"

u8 atlas_t3x[1 << 20], desk_t3x[1 << 20], room_t3x[1 << 20], shade_t3x[1 << 20];
u32 atlas_t3x_size, desk_t3x_size, room_t3x_size, shade_t3x_size;
u64 p_tick(void) { return svcGetSystemTick(); }
bool p_gone(void) { return false; }

/* The head of a .t3x (citro3d, tex3ds.c), no parts, points of one value that are not packed */
static u32 file(u8 *to, int w, int h, u8 kind, u8 smaller, u32 bits)
{
    u32 size = 0;
    for (int i = 0; i <= smaller; i++) size += (w >> i) * (h >> i) * bits / 8;
    const u8 head[] = {0, 0, (__builtin_ctz(w) - 3) | (__builtin_ctz(h) - 3) << 3, kind, smaller, 0, size, size >> 8, size >> 16};
    memcpy(to, head, sizeof head);
    memset(to + sizeof head, 0x77, size);
    return sizeof head + size;
}
/* n pictures on both screens; views 1 or 2, or wide */
void chip_probe(int views, int copies, int layers, int wide)
{
    static struct { char id[4]; u32 corners, solid, glass; float v[4][9]; u16 numbers[8]; } mesh = {
        {'M', 'S', 'H', '1'}, 4, 3, 3, {{0, 0, 0, 0, 0, 1}, {1, 0, 0, 0, 0, 1}, {0, 1, 0, 0, 0, 1}, {1, 1, 0, 0, 0, 1}}, {0, 1, 2, 1, 3, 2}};
    static u16 low[320 * 240];
    atlas_t3x_size = file(atlas_t3x, 512, 512, GPU_RGB565, 6, 16);
    desk_t3x_size = file(desk_t3x, 512, 256, GPU_ETC1, 0, 4);
    room_t3x_size = file(room_t3x, 64, 64, GPU_RGB8, 0, 24);
    shade_t3x_size = file(shade_t3x, 256, 128, GPU_RGBA8, 0, 32);
    const GpuJob job = {views, copies, layers, wide};
    float cpu, chip;
    /* as probe/csrc/plat.c does it */
    if (R_FAILED(gspInit())) abort();
    gfxInit(GSP_BGR8_OES, GSP_BGR8_OES, false);
    if (!g_open(&mesh, sizeof mesh)) abort();
    g_mode(views == 2, wide, 0);
    g_bottom(low);
    for (int i = 0; i < 3; i++) g_frame(&job, i * .03f, &cpu, &chip);
    g_close();
    gfxExit();
    gspExit();
}
