/* SPDX-License-Identifier: GPL-3.0-only */
/* Draws the lists of ft_draw on the two screens. What a list means is written at the head of crates/draw/src/list.rs; the Rust
 * side of this file is app/src/gfx.rs. Everything here belongs to the main thread.
 *
 *     gfx_begin(top, low, depth, wide)      a screen whose list is NULL keeps its picture
 *     gfx_drop, gfx_group, gfx_letters, gfx_cover, gfx_swap,
 *     gfx_make, gfx_part, gfx_forget     now the chip reads no memory of ours
 *     gfx_end(&times)
 *
 * A frame without lists is allowed: it only takes over new pictures. A frame that comes too early for the screens waits in
 * gfx_end, so that nothing is written into a picture that is still shown. */
#pragma once
#include <stdbool.h>
#include <stdint.h>

/* ft_draw::Vtx */
typedef struct { int16_t x, y, z, pad, u, v; uint8_t rgba[4]; } GfxCorner;

enum { GFX_TRIS, GFX_CLIP, GFX_CAMERA, GFX_MESH };
enum { GFX_SOLID, GFX_ALPHA, GFX_ADD, GFX_MULTIPLY, GFX_BLENDS };
typedef struct {
    uint8_t  op;
    uint8_t  how;                                       /* blending; for a mesh 0 the opaque part, 1 the glass */
    uint16_t tex;                                       /* ft_draw::Tex, 0 for none */
    union {
        struct { uint32_t first, count; } tris;
        struct { int16_t x0, y0, x1, y1; } clip;        /* whole points, 0 to 400 and 0 to 240 when there is none */
        uint32_t camera;
        struct { uint16_t mesh, look, at, pad; uint8_t tint[4]; } mesh;
    };
} GfxCmd;

typedef struct { float m[3][4]; } GfxMat;               /* ft_draw::Mat */
typedef struct { GfxMat view; float fov, near, far, glass, eyes; } GfxCamera;   /* ft_draw::Camera */

/* ft_draw::Look as `Look::chip` gives it */
typedef struct {
    uint8_t  around[3], key[3], fill[3], spot[3];
    float    key_at[3], fill_at[3];                     /* length 1 */
    uint32_t room;
    uint32_t highlight[256], mirror[256];
} GfxLook;

typedef struct {
    const GfxCorner      *corners;
    const GfxCmd         *cmds;
    const GfxCamera      *cameras;
    const GfxMat         *mats;
    const GfxLook *const *looks;
    uint32_t n_corners, n_cmds, n_cameras, n_mats, n_looks;
    uint8_t  ground[4];
} GfxList;

/* One entry of a group, ft_draw::asset::Texture */
typedef struct { uint8_t kind, flags; uint16_t w, h, pad; uint32_t at, len; } GfxEntry;

/* The words for the chip that one screen may take, enough for more than 400 orders of which each has another picture */
enum { GFX_WORDS = 40000 };
/* cpu: from gfx_begin to gfx_end without the waiting. chip: the frame before this one. cut: a list took more than GFX_WORDS,
 * and its end is missing; or there was no memory for the corners, and nothing was drawn. */
typedef struct { uint32_t cpu_us, chip_us; bool cut; } GfxTimes;

/* Opens the screens. False: no memory or no right to draw; nothing has to be closed then. */
bool gfx_open(void);
void gfx_close(void);

/* `depth`: 0 to 1, 0 draws one picture for both eyes. When it changes the upper list has to be given, too.
 * False: nothing was begun, the screens belong to somebody else, or the chip has not come back (`gfx_lost`). */
bool gfx_begin(const GfxList *top, const GfxList *low, float depth, bool wide);
void gfx_pause(void);

/* The chip has not come back from a frame for a whole second. `words`: what it had been given, good until the next gfx_begin;
 * `over`: this was the second time in a row, and it gets no more to do. */
typedef struct { const uint32_t *words; uint32_t n; bool over; } GfxLost;
/* True once after each time */
bool gfx_lost(GfxLost *what);
/* Without the chip: flat rectangles and letters, painted by the processor on both screens. For the few words after `over`. */
void gfx_by_hand(const GfxList *top, const GfxList *low);
/* The chip's own word about which of its parts are at work, ~0 for none. gsp may be gone together with its chip and never answer:
 * the last thing to ask, after everything that helps. */
uint32_t gfx_busy(void);
/* After `over`: it has done everything after all, by itself. */
bool gfx_back(void);
/* It has come back, or somebody else has had it since: it gets one more frame. */
void gfx_try_again(void);
#ifndef NDEBUG
void gfx_pretend(int how);
#endif
/* A group comes in without the main thread copying it. Any thread asks for room, writes the file there and has it looked through;
 * `gfx_place` then puts it in place of the old one between gfx_begin and gfx_end. After `gfx_ready` the room belongs to what that
 * returns. NULL: no memory, or a size or a place in it is wrong; then the room is still the caller's. */
uint8_t *gfx_room(uint32_t len);
void gfx_no_room(uint8_t *mem);
void *gfx_ready(uint8_t *mem, uint32_t len, const GfxEntry *e, uint32_t n);
void gfx_unready(void *ready);
bool gfx_place(uint32_t group, void *ready);
/* Copies a group into the memory of the chip; `n` up to 256. False: no memory, or a size or a place in it is wrong. */
bool gfx_group(uint32_t group, const uint8_t *data, uint32_t len, const GfxEntry *e, uint32_t n);
void gfx_drop(uint32_t group);
/* Opacity for a part of a page of letters, row by row */
bool gfx_letters(uint32_t tex, uint32_t x, uint32_t y, uint32_t w, uint32_t h, const uint8_t *rows);
/* A square picture, RGB565 in tiles, `side` 8 to 1024. Smaller copies are made here. */
bool gfx_cover(uint32_t tex, uint32_t side, const uint8_t *tiles);
/* Two pictures of letters, covers or pages change their numbers. */
void gfx_swap(uint32_t a, uint32_t b);
/* A new empty picture in place of the one with this number: RGBA5551 if `clear`, otherwise RGB565; sides powers of two, 8 to 1024 */
bool gfx_make(uint32_t tex, uint32_t w, uint32_t h, bool clear, bool smooth);
/* Tiles for a part of a picture that was made; `x`, `y`, `w`, `h` are multiples of 8, `tiles` holds 2 * w * h bytes */
bool gfx_part(uint32_t tex, uint32_t x, uint32_t y, uint32_t w, uint32_t h, const uint8_t *tiles);
void gfx_forget(uint32_t tex);
/* A picture that somebody else has written into the memory of the chip, RGB565 in tiles. It is not copied. */
bool gfx_borrow(uint32_t tex, uint32_t w, uint32_t h, const uint16_t *tiles);
void gfx_end(GfxTimes *t);
