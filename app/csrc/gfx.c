/* SPDX-License-Identifier: GPL-3.0-only */
/* citro3d looks after the screens, the render targets and the queue of frames. What lies inside a frame is written here, register
 * by register and in the order citro3d keeps, because its own way costs about ten times as much for each order (it looks through
 * all it knows every time), and because both eyes can share the words then: the second gets a copy, only its first number
 * differs, unless a list shows what the cameras see, where each eye has a lens of its own. The numbers of the registers are explained in gpu.h and on 3dbrew. */
#include <3ds.h>
#include <assert.h>
#include <citro3d.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include "gfx.h"
#include "sys.h"
#include "gfx_shbin.h"

enum { HIGH = 240, TOP = 400, LOW = 320 };
enum { LEFT, RIGHT, BOTTOM, TARGETS };
enum { MESH = 0x80, NOTHING = 0xFF };                   /* kinds beside GPU_TEXCOLOR */
enum { SMOOTH = 1, WRAP_X = 2, WRAP_Y = 4, SMALLER = 8 };
enum { PAGE = 256, OWN = 256, GROUPS = 255 };
enum { LENS = 252, LENS_RIGHT = 253 };                   /* Tex::EYE and Tex::EYE_RIGHT */
enum { GROUND = 3 };                                    /* corners in front of those of each list: a triangle in the colour of its ground */
#define TRANSFER (GX_TRANSFER_IN_FORMAT(GX_TRANSFER_FMT_RGBA8) | GX_TRANSFER_OUT_FORMAT(GX_TRANSFER_FMT_RGB8))
#define BASE 0x18000000u                                /* where the chip counts corners from: the start of its own memory */

/* A picture or a shape in the memory of the chip */
typedef struct {
    u8 kind;
    union {
        struct { u32 dim, param, lod, at; float su, sv; } pic;          /* registers, and one 16th of a point */
        struct { u32 corners, numbers, count[2]; } mesh;                /* places counted from BASE */
    };
} Thing;
typedef struct { u8 *mem; u32 n; Thing e[]; } Group;

static C3D_RenderTarget *target[TARGETS], other; /* borrowed second half, not an owning target */
static bool paired, fine;
static DVLB_s *code; static shaderProgram_s program[2];
static int u_eye, u_screen, u_picture, u_lens, u_gap, u_place, u_tint;
static struct { GfxCorner *mem; u32 room; } pool[2];    /* one is read by the chip while the other is filled */
static int turn;
static Group *group[GROUPS];
static Thing own[OWN]; static u8 *own_mem[OWN];         /* letters, covers and what the drawer's pages paint, by number */
static Thing blank; static u8 *blank_mem;               /* a small white picture, see `pictures` */
static bool alive, two;
static struct { const GfxList *list[2]; u32 first[2]; bool cut, code; float depth; u64 since, busy; } frame;    /* code: sent already */

/* ---------------------------------------------------------------- words for the chip */

static u32 *out;                                        /* the next free word */
static inline void put(u32 header, u32 v) { out[0] = v; out[1] = header; out += 2; }
#define PUT(reg, v) put(GPUCMD_HEADER(0u, 0xF, reg), v)
#define PUT_PART(reg, bytes, v) put(GPUCMD_HEADER(0u, bytes, reg), v)
/* Several values, into one register or (`step` 1) into those that follow it */
static inline __attribute__((always_inline)) void put_n(u32 step, u32 reg, const void *v, u32 n)
{
    memcpy(out, v, 4);
    out[1] = GPUCMD_HEADER(step, 0xF, reg) | (n - 1) << 20;
    memcpy(out + 2, (const u8 *)v + 4, 4 * (n - 1));
    if (n % 2 == 0) out[n + 1] = 0;                     /* always an even number of words */
    out += (n + 2) & ~1u;
}
#define PUT_ROW(reg, ...) do { const u32 row_[] = {__VA_ARGS__}; put_n(1, reg, row_, sizeof row_ / 4); } while (0)
/* A number that is none, or one beyond the 7 bits that the chip has for its size, can stop it for good. */
static bool sound(const void *v, u32 n)
{
    for (u32 i = 0; i < n; i++) {
        u32 bits;
        memcpy(&bits, (const u8 *)v + 4 * i, 4);
        if ((bits >> 23 & 0xFF) >= 127 + 60) return false;
    }
    return true;
}
static void put_vectors(int at, const C3D_FVec *v, u32 n)
{
    assert(sound(v, 4 * n));
    PUT(GPUREG_VSH_FLOATUNIFORM_CONFIG, 0x80000000 | at);
    put_n(0, GPUREG_VSH_FLOATUNIFORM_DATA, v, 4 * n);
}
static void put_vector(int at, float x, float y, float z, float w)
{
    const C3D_FVec v = {{.x = x, .y = y, .z = z, .w = w}};
    put_vectors(at, &v, 1);
}

/* ---------------------------------------------------------------- how colours are put together */

typedef struct { u32 source, operand, function; } Stage;
/* colour: function of three sources, the ones named in `by` give their opacity; then the same for the opacity */
#define STAGE(f, a, b, c, by, g, d, e) \
    {GPU_TEVSOURCES(a, b, c) | GPU_TEVSOURCES(d, e, 0) << 16, by, GPU_##f | GPU_##g << 16}
#define PICTURE GPU_TEXTURE0
#define ROOM    GPU_TEXTURE1
#define CORNER  GPU_PRIMARY_COLOR
#define LIGHT   GPU_FRAGMENT_PRIMARY_COLOR
#define SPOT    GPU_FRAGMENT_SECONDARY_COLOR
#define LAST    GPU_PREVIOUS
#define WHITE   GPU_CONSTANT
enum { FIRST_BY = GPU_TEVOP_RGB_SRC_ALPHA, SECOND_BY = GPU_TEVOP_RGB_SRC_ALPHA << 4, THIRD_BY = GPU_TEVOP_RGB_SRC_ALPHA << 8 };

/* What the picture is: none, one with colours, one that holds only opacity */
enum { BARE, COLOURED, MASK, LOOKS };
static const Stage PASS = STAGE(REPLACE, LAST, 0, 0, 0, REPLACE, LAST, 0);
static const Stage FLAT[LOOKS] = {
    [BARE]     = STAGE(REPLACE,  CORNER,  0,      0, 0, REPLACE,  CORNER,  0),
    [COLOURED] = STAGE(MODULATE, PICTURE, CORNER, 0, 0, MODULATE, PICTURE, CORNER),
    [MASK]     = STAGE(REPLACE,  CORNER,  0,      0, 0, MODULATE, PICTURE, CORNER),
};
static const Stage DARKEN = STAGE(INTERPOLATE, LAST, WHITE, LAST, THIRD_BY, REPLACE, LAST, 0);
static const Stage BODY[LOOKS] = {
    [BARE]     = STAGE(REPLACE,  CORNER,  0,      0, 0, MODULATE, CORNER, LIGHT),
    [COLOURED] = STAGE(MODULATE, PICTURE, CORNER, 0, 0, MODULATE, CORNER, LIGHT),
    [MASK]     = STAGE(REPLACE,  CORNER,  0,      0, 0, MODULATE, CORNER, LIGHT),
};
static const Stage LIT       = STAGE(MODULATE,     LAST, LIGHT,  0,    0,         REPLACE,  LAST,  0);
static const Stage SHINE     = STAGE(MULTIPLY_ADD, SPOT, CORNER, LAST, SECOND_BY, REPLACE,  LAST,  0);
static const Stage MIRROR    = STAGE(MULTIPLY_ADD, ROOM, LAST,   LAST, SECOND_BY, REPLACE,  WHITE, 0);
static const Stage NO_MIRROR = STAGE(REPLACE,      LAST, 0,      0,    0,         REPLACE,  WHITE, 0);
static const Stage THIN      = STAGE(MODULATE,     LAST, LAST,   0,    SECOND_BY, REPLACE,  LAST,  0);
static const Stage SPARKLE   = STAGE(ADD,          LAST, SPOT,   0,    0,         ADD,      LAST,  LIGHT);
static const Stage PANE      = STAGE(MULTIPLY_ADD, ROOM, LIGHT,  LAST, SECOND_BY, REPLACE,  LAST,  0);
static const Stage FADE      = STAGE(MODULATE,     LAST, WHITE,  0,    SECOND_BY, MODULATE, LAST,  WHITE);

#define MIX(from, to) (GPU_BLEND_ADD | GPU_BLEND_ADD << 8 | (from) << 16 | (to) << 20 | GPU_ONE << 24 | GPU_ZERO << 28)
static const u32 MIXTURE[GFX_BLENDS] = {
    [GFX_SOLID]    = MIX(GPU_ONE, GPU_ZERO),
    [GFX_ALPHA]    = MIX(GPU_SRC_ALPHA, GPU_ONE_MINUS_SRC_ALPHA),
    [GFX_ADD]      = MIX(GPU_SRC_ALPHA, GPU_ONE),
    [GFX_MULTIPLY] = MIX(GPU_DST_COLOR, GPU_ZERO),
};
static const u32 MIX_GLASS = MIX(GPU_ONE, GPU_ONE_MINUS_SRC_ALPHA);
#define DEPTH(on, test, write) ((on) | (test) << 4 | (write) << 8)

/* ---------------------------------------------------------------- what the chip has been told in this view */

enum { NO_MODE, FLAT_MODE, SOLID_MODE };
static struct {
    int mode;
    const Stage *stage[6]; u32 white;
    const Thing *pic[2];
    const GfxLook *look; u32 way;
    u32 mix;
    const GfxCamera *camera;
    bool hidden;                                        /* nothing of the clip lies on this screen */
    bool drawn;                                         /* anything at all */
} now;

static void combine(const Stage *const s[6], u32 white)
{
    static const u16 reg[6] = {GPUREG_TEXENV0_SOURCE, GPUREG_TEXENV1_SOURCE, GPUREG_TEXENV2_SOURCE, GPUREG_TEXENV3_SOURCE, GPUREG_TEXENV4_SOURCE, GPUREG_TEXENV5_SOURCE};
    for (int i = 0; i < 6; i++) {
        if (now.stage[i] == s[i] && now.white == white) continue;
        now.stage[i] = s[i];
        PUT_ROW(reg[i], s[i]->source, s[i]->operand, s[i]->function, white, 0);
    }
    now.white = white;
}
/* What stands straight behind a draw is not always heard by a real chip, and no emulator shows it. On an old console the last point
 * of a draw waits for the next word about mixing and is mixed as that one says, so the old word comes first once more
 * (undertale-3ds, ctr_renderer.c, setBlendFunc). On a New one settings, and numbers for the program, went missing now and then until
 * they were said twice (Diddy-Kong-Racing-3DS, gfx_c3d.c, drain_before_draw); not the program itself, which stopped the chip there. */
static void let_go(void) { if (now.drawn) PUT(GPUREG_BLEND_FUNC, now.mix); }
static void again(const u32 *from)
{
    u32 n = out - from;
    memcpy(out, from, 4 * n);
    out += n;
}
/* Always all three and before the pictures: with nothing but a new picture between two draws a New 3DS stopped twice (the same,
 * set_all_state). `part`: of a solid thing */
static void tests(bool solid, int part, u32 mix)
{
    PUT(GPUREG_FACECULLING_CONFIG, solid && part == 0 ? GPU_CULL_BACK_CCW : GPU_CULL_NONE);
    PUT(GPUREG_DEPTH_COLOR_MASK, solid ? DEPTH(1, GPU_GREATER, part ? GPU_WRITE_COLOR : GPU_WRITE_ALL) : DEPTH(0, GPU_ALWAYS, GPU_WRITE_COLOR));
    PUT(GPUREG_BLEND_FUNC, now.mix = mix);
    PUT(GPUREG_LIGHTING_ENABLE0, solid);
    PUT(GPUREG_LIGHTING_ENABLE1, !solid);
}
static int look_of(const Thing *t) { return !t ? BARE : t->kind == GPU_A8 || t->kind == GPU_A4 ? MASK : COLOURED; }
/* The first unit takes the picture, the second the room. Both are always on, as in the diagnosis app: what was drawn first after
 * units had been switched off came out wrong on consoles (undertale-3ds, ctr_renderer.c, drawMultiBatch). One that has nothing to
 * read keeps what it had, and no stage asks it. */
static void pictures(const Thing *a, const Thing *b)
{
    const Thing *want[2] = {a, b};
    bool fresh = false;
    for (int i = 0; i < 2; i++) {
        const Thing *t = want[i] ? want[i] : now.pic[i] ? now.pic[i] : &blank;
        if (now.pic[i] == t) continue;
        now.pic[i] = t;
        fresh = true;
        /* A point of a letter covers two columns. Filtering between them would blur the joins. */
        u32 param = fine && t->kind == GPU_A8 ? t->pic.param & ~(GPU_TEXTURE_MAG_FILTER(1) | GPU_TEXTURE_MIN_FILTER(1)) : t->pic.param;
        PUT_ROW(i ? GPUREG_TEXUNIT1_BORDER_COLOR : GPUREG_TEXUNIT0_BORDER_COLOR, 0, t->pic.dim, param, t->pic.lod, t->pic.at);
        PUT(i ? GPUREG_TEXUNIT1_TYPE : GPUREG_TEXUNIT0_TYPE, t->kind);
        if (i == 0) put_vector(u_picture, t->pic.su, t->pic.sv, 0, 1);
    }
    if (!fresh) return;
    PUT_PART(GPUREG_TEXUNIT_CONFIG, 0xB, BIT(12) | 1 | 2);
    PUT_PART(GPUREG_TEXUNIT_CONFIG, 0x4, BIT(16));      /* forget what was read of the old ones */
}
/* One of the two programs with its own numbers. `code`: the code of both, they lie in one file. */
static void put_program(int i, bool code)
{
    const shaderInstance_s *v = program[i].vertexShader;
    gpuCmdBufOffset = out - gpuCmdBuf;
    shaderProgramConfigure(&program[i], code, false);
    out = gpuCmdBuf + gpuCmdBufOffset;
    for (int k = 0; k < v->numFloat24Uniforms; k++) put_n(1, GPUREG_VSH_FLOATUNIFORM_CONFIG, &v->float24Uniforms[k], 4);
}
/* Program and kind of corners for one of the two kinds of things. The corners come after the program: it tells the fourth unit to
 * wait for one value, and a draw that gives it more stops the chip (Diddy-Kong-Racing-3DS, port/README.md, DKR_PROG_SWITCH). */
static void enter(int mode)
{
    if (now.mode == mode) return;
    now.mode = mode;
    bool solid = mode == SOLID_MODE;
    put_program(solid, false);
    u32 formats = solid
        ? GPU_ATTRIBFMT(0, 3, GPU_FLOAT) | GPU_ATTRIBFMT(1, 3, GPU_FLOAT) | GPU_ATTRIBFMT(2, 2, GPU_FLOAT) | GPU_ATTRIBFMT(3, 4, GPU_UNSIGNED_BYTE)
        : GPU_ATTRIBFMT(0, 4, GPU_SHORT) | GPU_ATTRIBFMT(1, 2, GPU_SHORT) | GPU_ATTRIBFMT(2, 4, GPU_UNSIGNED_BYTE);
    u32 n = solid ? 4 : 3;
    PUT_ROW(GPUREG_ATTRIBBUFFERS_FORMAT_LOW, formats, (0xFFFu & ~(BIT(n) - 1)) << 16 | (n - 1) << 28);
    PUT_PART(GPUREG_VSH_INPUTBUFFER_CONFIG, 0xB, 0xA0000000 | (n - 1));
    PUT(GPUREG_VSH_NUM_ATTR, n - 1);
    PUT_ROW(GPUREG_VSH_ATTRIBUTES_PERMUTATION_LOW, 0x3210 & (BIT(4 * n) - 1), 0);
}
static void corners(u32 at, u32 size, u32 attributes)
{
    PUT_ROW(GPUREG_ATTRIBBUFFER0_OFFSET, at, 0x3210 & (BIT(4 * attributes) - 1), size << 16 | attributes << 28);
}
/* `numbers`: place of the list of corners, or 0 to take them as they lie */
static void draw(u32 numbers, u32 first, u32 count)
{
    bool listed = numbers != 0;
    now.drawn = true;
    PUT_PART(GPUREG_PRIMITIVE_CONFIG, 2, listed ? GPU_GEOMETRY_PRIM : GPU_TRIANGLES);
    PUT(GPUREG_RESTART_PRIMITIVE, 1);
    PUT(GPUREG_INDEXBUFFER_CONFIG, 0x80000000 | numbers);               /* two bytes each */
    PUT(GPUREG_NUMVERTICES, count);
    PUT(GPUREG_VERTEX_OFFSET, first);
    if (listed) {
        PUT_PART(GPUREG_GEOSTAGE_CONFIG, 2, 0x100);
        PUT_PART(GPUREG_GEOSTAGE_CONFIG2, 2, 0x100);
    } else PUT_PART(GPUREG_GEOSTAGE_CONFIG2, 1, 1);
    PUT_PART(GPUREG_START_DRAW_FUNC0, 1, 0);
    PUT(listed ? GPUREG_DRAWELEMENTS : GPUREG_DRAWARRAYS, 1);
    PUT_PART(GPUREG_START_DRAW_FUNC0, 1, 1);
    if (listed) {
        PUT_PART(GPUREG_GEOSTAGE_CONFIG, 2, 0);
        PUT_PART(GPUREG_GEOSTAGE_CONFIG2, 2, 0);
    } else PUT_PART(GPUREG_GEOSTAGE_CONFIG2, 1, 0);
    PUT(GPUREG_VTX_FUNC, 1);
    if (listed) {                                       /* twice: after one alone the next draw without a list may stop (ctr64, pica_state.c) */
        PUT_PART(GPUREG_PRIMITIVE_CONFIG, 8, 0);
        PUT_PART(GPUREG_PRIMITIVE_CONFIG, 8, 0);
    }
}
static u32 light_colour(const u8 c[3]) { return c[2] | c[1] << 10 | c[0] << 20; }
static void table(u32 which, const u32 *v)
{
    PUT(GPUREG_LIGHTING_LUT_INDEX, GPU_LIGHTLUTIDX(GPU_LUTSELECT_COMMON, which, 0));
    for (int i = 0; i < 256; i += 8) put_n(0, GPUREG_LIGHTING_LUT_DATA0, v + i, 8);
}
static void lamp(int i, u32 spot, const u8 rgb[3], const float at[3])
{
    PUT_ROW(GPUREG_LIGHT0_SPECULAR0 + 0x10 * i, spot, 0, light_colour(rgb), 0, f32tof16(at[0]) | f32tof16(at[1]) << 16, f32tof16(at[2]));
    PUT_ROW(GPUREG_LIGHT0_ATTENUATION_BIAS + 0x10 * i, 0, 0);
}
static void light(const GfxLook *k, bool both_sides)
{
    if (now.look != k) {
        PUT(GPUREG_LIGHTING_AMBIENT, light_colour(k->around));
        PUT_ROW(GPUREG_LIGHTING_NUM_LIGHTS, 2 - 1,
                GPU_PRI_ALPHA_FRESNEL << 2 | GPU_LIGHT_ENV_LAYER_CONFIG(3) << 4 | 4 << 8 | BIT(27) | BIT(31),       /* 27: no spot on the far side */
                ~(GPU_LC1_LUTBIT(GPU_LUT_D0) | GPU_LC1_LUTBIT(GPU_LUT_FR)));
        /* the tables D0 and FR go from 0 to 1, the ones that are not used from -1 to 1 */
        PUT_ROW(GPUREG_LIGHTING_LUTINPUT_ABS, 0x2220220,
                GPU_LIGHTLUTINPUT(GPU_LUT_D0, GPU_LUTINPUT_NH) | GPU_LIGHTLUTINPUT(GPU_LUT_FR, GPU_LUTINPUT_NV) | GPU_LIGHTLUTINPUT(GPU_LUT_SP, GPU_LUTINPUT_SP), 0);
        PUT(GPUREG_LIGHTING_LIGHT_PERMUTATION, GPU_LIGHTPERM(0, 0) | GPU_LIGHTPERM(1, 1));
        table(GPU_LUT_D0, k->highlight);
        table(GPU_LUT_FR, k->mirror);
        lamp(0, light_colour(k->spot), k->key, k->key_at);
        lamp(1, 0, k->fill, k->fill_at);
        now.look = k;
    }
    u32 way = BIT(0) | (both_sides ? BIT(1) : 0);       /* bit 0: from a direction, however far */
    if (now.way == way) return;
    now.way = way;
    PUT(GPUREG_LIGHT0_CONFIG, way);
    PUT(GPUREG_LIGHT1_CONFIG, way);
}

/* ---------------------------------------------------------------- the orders of a list */

static bool right_eye;                                  /* the orders of now are for that one */
static const Thing *find(u32 tex)
{
    if (right_eye && tex == LENS && own[LENS_RIGHT].kind != NOTHING) tex = LENS_RIGHT;
    u32 g = tex >> 8, i = tex & 0xFF;
    if (g == 0) return own[i].kind != NOTHING ? &own[i] : NULL;
    return g <= GROUPS && group[g - 1] && i < group[g - 1]->n ? &group[g - 1]->e[i] : NULL;
}
static const Thing *find_picture(u32 tex) { const Thing *t = find(tex); return t && t->kind < MESH ? t : NULL; }

/* Corners of the pool, `t` and the colour of the corners */
static void draw_flat(const Thing *t, int how, u32 first, u32 count)
{
    let_go();
    if (now.mode != FLAT_MODE) {
        enter(FLAT_MODE);
        corners(osConvertVirtToPhys(pool[turn].mem) - BASE, sizeof(GfxCorner), 3);
    }
    const u32 *from = out;
    const Stage *s[6] = {&FLAT[look_of(t)], how == GFX_MULTIPLY ? &DARKEN : &PASS, &PASS, &PASS, &PASS, &PASS};
    tests(false, 0, MIXTURE[how]);
    combine(s, 0xFFFFFFFF);
    pictures(t, NULL);
    again(from);
    draw(0, first, count);
}
static void order_tris(const GfxList *l, const GfxCmd *c, u32 base)
{
    const Thing *t = c->tex ? find_picture(c->tex) : NULL;
    if (c->tris.count < 3) return;                      /* with none at all the chip would never come back */
    bool good = c->how < GFX_BLENDS && c->tris.count % 3 == 0 && c->tris.first <= l->n_corners && c->tris.count <= l->n_corners - c->tris.first;
    assert(good);
    if (good && (t || !c->tex)) draw_flat(t, c->how, base + c->tris.first, c->tris.count);
}
static void order_clip(const GfxCmd *c, int wide)
{
    int scale = wide == TOP * 2 ? 2 : 1;
    int x0 = c->clip.x0 * scale, y0 = c->clip.y0, x1 = c->clip.x1 * scale, y1 = c->clip.y1 < HIGH ? c->clip.y1 : HIGH;
    if (x1 > wide) x1 = wide;
    now.hidden = x0 < 0 || y0 < 0 || x0 >= x1 || y0 >= y1;
    if (now.hidden) return;
    const u32 *from = out;
    /* the screen lies on its side, and its first row is the last one of the chip */
    PUT_ROW(GPUREG_SCISSORTEST_MODE, GPU_SCISSOR_NORMAL, (u32)(wide - x1) << 16 | (HIGH - y1), (u32)(wide - x0 - 1) << 16 | (HIGH - y0 - 1));
    again(from);
}
static void order_camera(const GfxList *l, const GfxCmd *c, int wide)
{
    assert(c->camera < l->n_cameras);
    if (c->camera >= l->n_cameras) return;
    const GfxCamera *k = l->cameras + c->camera;
    float f = 1 / tanf(k->fov / 2), deep = k->near - k->far;
    const float lens[4] = {f, -f * HIGH / wide, k->near / deep, k->near * k->far / deep}, gap[2] = {-k->eyes / (2 * k->glass), -k->eyes / 2};
    now.camera = sound(lens, 4) && sound(gap, 2) ? k : NULL;
    assert(now.camera);
    if (!now.camera) return;
    const u32 *from = out;
    put_vector(u_lens, lens[0], lens[1], lens[2], lens[3]);
    put_vector(u_gap, gap[0], gap[1], 0, 0);
    /* Every camera has a slice of the depth in front of the last one's, so nothing has to be cleared in between. */
    float slice = 1.f / l->n_cameras;
    PUT_ROW(GPUREG_DEPTHMAP_SCALE, f32tof24(-slice), f32tof24(slice * c->camera));
    again(from);
}
static void order_mesh(const GfxList *l, const GfxCmd *c)
{
    int part = c->how;
    bool good = now.camera && part < 2 && c->mesh.look < l->n_looks && c->mesh.at < l->n_mats;
    assert(good);
    const Thing *m = find(c->mesh.mesh), *t = c->tex ? find_picture(c->tex) : NULL;
    if (!good || !m || m->kind != MESH || m->mesh.count[part] == 0 || (c->tex && !t)) return;
    const GfxLook *k = l->looks[c->mesh.look];
    if (!k) return;                                     /* a light containing NaN cannot be found even by its own value */
    const Thing *room = k->room ? find_picture(k->room) : NULL;
    const u8 *tint = c->mesh.tint;
    C3D_FVec v[4];
    const float (*a)[4] = now.camera->view.m, (*b)[4] = l->mats[c->mesh.at].m;
    for (int i = 0; i < 3; i++) {
        float r[4];
        for (int j = 0; j < 4; j++) r[j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        v[i] = (C3D_FVec){{.x = r[0], .y = r[1], .z = r[2], .w = r[3] + a[i][3]}};
    }
    v[3] = (C3D_FVec){{.x = tint[0] / 255.f, .y = tint[1] / 255.f, .z = tint[2] / 255.f, .w = 1}};
    assert(sound(v, 12));
    if (!sound(v, 12)) return;

    let_go();
    enter(SOLID_MODE);
    corners(m->mesh.corners, 36, 4);
    const u32 *from = out;
    tests(true, part, part ? MIX_GLASS : MIXTURE[GFX_ALPHA]);
    light(k, part == 1);
    const Stage *body[6] = {&BODY[look_of(t)], &LIT, &SHINE, room ? &MIRROR : &NO_MIRROR, &PASS, &PASS};
    const Stage *glass[6] = {&FLAT[look_of(t)], &LIT, &THIN, &SPARKLE, room ? &PANE : &PASS, &FADE};
    combine(part ? glass : body, 0xFFFFFF | (u32)tint[3] << 24);
    pictures(t, room);
    put_vectors(u_place, v, 4);
    again(from);
    draw(m->mesh.numbers + (part ? 2 * m->mesh.count[0] : 0), 0, m->mesh.count[part]);
}

/* ---------------------------------------------------------------- one picture for one eye */

/* Everything that stays the same for the whole view. The chip may have been in other hands since the last one. */
static void start_view(const C3D_RenderTarget *t, float eye, bool deep)
{
    const C3D_FrameBuf *f = &t->frameBuf;
    u32 dim = BIT(24) | (u32)(f->height - 1) << 12 | f->width;
    PUT(GPUREG_FRAMEBUFFER_INVALIDATE, 1);
    PUT_ROW(GPUREG_DEPTHBUFFER_LOC, osConvertVirtToPhys(f->depthBuf) >> 3, osConvertVirtToPhys(f->colorBuf) >> 3, dim);
    PUT(GPUREG_RENDERBUF_DIM, dim);
    PUT(GPUREG_DEPTHBUFFER_FORMAT, f->depthFmt);
    PUT(GPUREG_COLORBUFFER_FORMAT, 2 | (u32)f->colorFmt << 16);         /* 2: four bytes */
    PUT(GPUREG_FRAMEBUFFER_BLOCK32, 0);
    PUT_ROW(GPUREG_COLORBUFFER_READ, 0xF, 0xF, deep ? 3 : 0, deep ? 3 : 0);
    const u32 *from = out;
    PUT_ROW(GPUREG_VIEWPORT_WIDTH, f32tof24(f->width / 2.f), f32tof31(2.f / f->width) << 1, f32tof24(f->height / 2.f), f32tof31(2.f / f->height) << 1);
    PUT(GPUREG_VIEWPORT_XY, 0);
    PUT_ROW(GPUREG_SCISSORTEST_MODE, GPU_SCISSOR_DISABLE, 0, 0);
    again(from);
    /* Before all numbers for the programs: it takes the fourth unit back from the geometry stage, where somebody before us may have
     * left it. Until then only three of the four hear what is written for them. The code goes along only once in a frame, so that
     * nothing is written over it while corners of the view before are still on their way through. */
    put_program(0, !frame.code);
    frame.code = true;

    from = out;
    PUT(GPUREG_DEPTHMAP_ENABLE, 1);
    PUT_ROW(GPUREG_DEPTHMAP_SCALE, f32tof24(-1), 0);    /* until there is a camera */
    PUT_ROW(GPUREG_FRAGOP_ALPHA_TEST, GPU_ALWAYS << 4, GPU_ALWAYS << 4 | 0xFFu << 24, 0);       /* no test of opacity, no stencil */
    PUT_PART(GPUREG_GAS_DELTAZ_DEPTH, 8, 0);
    PUT(GPUREG_BLEND_COLOR, 0);
    PUT(GPUREG_LOGIC_OP, 0);
    PUT_PART(GPUREG_COLOR_OPERATION, 7, 0xE40100);      /* mixes with what is there */
    PUT(GPUREG_FRAGOP_SHADOW, 0x80003C00);
    PUT_PART(GPUREG_EARLYDEPTH_TEST1, 1, 0);
    PUT(GPUREG_EARLYDEPTH_TEST2, 0);
    PUT_PART(GPUREG_EARLYDEPTH_FUNC, 1, 1);
    PUT_PART(GPUREG_EARLYDEPTH_DATA, 7, 0);
    PUT(GPUREG_TEXUNIT0_SHADOW, 1);
    PUT_PART(GPUREG_TEXENV_UPDATE_BUFFER, 7, 0);        /* no fog */
    PUT(GPUREG_TEXENV_BUFFER_COLOR, 0xFFFFFFFF);
    PUT(GPUREG_FOG_COLOR, 0);

    PUT(GPUREG_ATTRIBBUFFERS_LOC, BASE >> 3);
    static const u32 none[12 * 3];
    put_n(1, GPUREG_ATTRIBBUFFER0_OFFSET, none, 12 * 3);
    PUT(GPUREG_VSH_BOOLUNIFORM, 0x7FFF0000);
    fine = f->height == TOP * 2;
    put_vector(u_screen, -2.f / (16 * HIGH), -2.f / (16 * (fine ? TOP : f->height)), 0, 0);
    put_vector(u_eye, eye, eye / 2, 0, 0);
    put_vector(u_picture, 0, 0, 0, 1);                  /* read even when there is none */
    again(from);
}
static void end_view(void)
{
    PUT(GPUREG_FRAMEBUFFER_FLUSH, 1);
    PUT(GPUREG_FRAMEBUFFER_INVALIDATE, 1);
    PUT(GPUREG_EARLYDEPTH_CLEAR, 1);
}
/* False: there was no room for all of them. */
static bool orders(const GfxList *l, u32 first, int wide)
{
    enum { LONGEST = 2000 };                            /* words of one order with everything new, the tables of the light too, twice */
    const u32 *end = out + GFX_WORDS - LONGEST;
    memset(&now, 0, sizeof now);
    for (const GfxCmd *c = l->cmds; c < l->cmds + l->n_cmds; c++) {
        if (out > end) return false;
        const u32 *most = out + LONGEST;
        switch (c->op) {
        case GFX_TRIS:   if (!now.hidden) order_tris(l, c, first); break;
        case GFX_MESH:   if (!now.hidden) order_mesh(l, c); break;
        case GFX_CLIP:   order_clip(c, wide); break;
        case GFX_CAMERA: order_camera(l, c, wide); break;
        default: assert(false);
        }
        assert(out <= most); (void)most;
    }
    /* The diagnosis app has drawn something into every picture; so do we, if only a triangle on a ground of the same colour. */
    if (!now.drawn) {
        PUT(GPUREG_SCISSORTEST_MODE, GPU_SCISSOR_DISABLE);
        draw_flat(NULL, GFX_SOLID, first - GROUND, GROUND);
    }
    return true;
}
static bool shows_lens(const GfxList *l)
{
    for (u32 i = 0; i < l->n_cmds; i++) if (l->cmds[i].op == GFX_TRIS && l->cmds[i].tex == LENS) return true;
    return false;
}
static bool screen(int first_target, const GfxList *l, u32 first, bool both)
{
    const u32 *words = NULL;
    bool all = true;
    u32 n = 0, ground = (u32)l->ground[0] << 24 | (u32)l->ground[1] << 16 | (u32)l->ground[2] << 8 | 0xFF;
    for (int i = 0; i < (both ? 2 : 1); i++) {
        C3D_RenderTarget *t = target[first_target + i];
        C3D_RenderTargetClear(t, C3D_CLEAR_ALL, ground, 0);                 /* both at once, the way that is proven on consoles */
        C3D_FrameDrawOn(t);                             /* only so that it is shown; the chip hears of it from us */
        start_view(t, both ? (i ? frame.depth : -frame.depth) : 0, l->n_cameras != 0);
        if (i == 0) {
            words = out;
            all = orders(l, first, t->frameBuf.height);
            n = out - words;
        } else if (shows_lens(l)) {
            right_eye = true;
            all = orders(l, first, t->frameBuf.height) && all;
            right_eye = false;
        } else {
            memcpy(out, words, 4 * n);
            out += n;
        }
        end_view();
    }
    return all;
}

/* ---------------------------------------------------------------- pictures and shapes */

static bool good_side(u32 v) { return v >= 8 && v <= 1024 && (v & (v - 1)) == 0; }
static u32 picture_size(u32 kind, u32 w, u32 h)
{
    static const u8 bits[] = {32, 24, 16, 16, 16, 16, 0, 8, 8, 8, 4, 4, 4, 8};
    return kind < sizeof bits ? w * h / 8 * bits[kind] : 0;
}
static u32 copies(u32 w, u32 h) { return __builtin_ctz(w < h ? w : h) - 3; }           /* down to 8 points */
/* Bytes with the smaller copies; 0 if there is no such picture */
static u32 whole_size(u32 kind, u32 flags, u32 w, u32 h)
{
    if (!good_side(w) || !good_side(h)) return 0;
    u32 size = 0, last = flags & SMALLER ? copies(w, h) : 0;
    for (u32 i = 0; i <= last; i++) size += picture_size(kind, w >> i, h >> i);
    return size;
}
static Thing picture(const u8 *mem, u32 kind, u32 flags, u32 w, u32 h)
{
    bool smooth = flags & SMOOTH, smaller = flags & SMALLER;
    return (Thing){.kind = kind, .pic = {
        .dim = h | w << 16,
        .param = GPU_TEXTURE_MAG_FILTER(smooth) | GPU_TEXTURE_MIN_FILTER(smooth) | GPU_TEXTURE_MIP_FILTER(smaller) | (kind == GPU_ETC1 ? GPU_TEXTURE_ETC1_PARAM : 0)
               | GPU_TEXTURE_WRAP_S(flags & WRAP_X ? GPU_REPEAT : GPU_CLAMP_TO_EDGE) | GPU_TEXTURE_WRAP_T(flags & WRAP_Y ? GPU_REPEAT : GPU_CLAMP_TO_EDGE),
        .lod = smaller ? copies(w, h) << 16 : 0,
        .at = osConvertVirtToPhys(mem) >> 3,
        .su = 1.f / (16 * w), .sv = -1.f / (16 * h)}};
}
/* A wrong size or place would stop the console, so nothing is taken on trust, not even from Rust. */
static bool read_entry(Thing *t, const u8 *mem, u32 len, const GfxEntry *e)
{
    if (e->at % 128 || e->at > len || e->len > len - e->at) return false;
    const u8 *d = mem + e->at;
    if (e->kind == MESH) {
        u32 n[2], at = 8 + 36 * e->w;
        if (e->len < 8) return false;
        memcpy(n, d, 8);
        if (n[0] > len || n[1] > len || n[0] % 3 || n[1] % 3 || at + 2 * (n[0] + n[1]) > e->len) return false;
        const u16 *v = (const void *)(d + at);          /* `at` is a multiple of 4 */
        for (u32 i = 0; i < n[0] + n[1]; i++) if (v[i] >= e->w) return false;
        for (u32 i = 0; i < e->w; i++) if (!sound(d + 8 + 36 * i, 8)) return false;
        u32 place = osConvertVirtToPhys(d) - BASE;
        *t = (Thing){.kind = MESH, .mesh = {place + 8, place + at, {n[0], n[1]}}};
        return true;
    }
    u32 size = whole_size(e->kind, e->flags, e->w, e->h);
    if (size == 0 || size != e->len) return false;
    *t = picture(d, e->kind, e->flags, e->w, e->h);
    return true;
}
void gfx_drop(uint32_t g)
{
    if (g >= GROUPS || !group[g]) return;
    linearFree(group[g]->mem);
    free(group[g]);
    group[g] = NULL;
}
uint8_t *gfx_room(uint32_t len) { return len ? linearAlloc(len) : NULL; }     /* starts at a multiple of 128, as the entries want it */
void gfx_no_room(uint8_t *mem) { linearFree(mem); }
void *gfx_ready(uint8_t *mem, uint32_t len, const GfxEntry *e, uint32_t n)
{
    if (n > 256 || len == 0) return NULL;
    Group *new = malloc(sizeof *new + n * sizeof *new->e);
    bool good = new != NULL;
    for (u32 i = 0; good && i < n; i++) good = read_entry(&new->e[i], mem, len, e + i);
    if (!good) {
        free(new);
        return NULL;
    }
    GSPGPU_FlushDataCache(mem, len);                    /* it may have been written on another core */
    new->mem = mem;
    new->n = n;
    return new;
}
void gfx_unready(void *ready)
{
    linearFree(((Group *)ready)->mem);
    free(ready);
}
bool gfx_place(uint32_t g, void *ready)
{
    if (g >= GROUPS) {
        gfx_unready(ready);
        return false;
    }
    gfx_drop(g);
    group[g] = ready;
    return true;
}
bool gfx_group(uint32_t g, const uint8_t *data, uint32_t len, const GfxEntry *e, uint32_t n)
{
    if (g >= GROUPS) return false;
    gfx_drop(g);                                        /* first, its memory may be needed */
    u8 *mem = gfx_room(len);
    if (!mem) return false;
    memcpy(mem, data, len);
    void *ready = gfx_ready(mem, len, e, n);
    if (!ready) {
        linearFree(mem);
        return false;
    }
    return gfx_place(g, ready);
}
void gfx_forget(uint32_t tex)
{
    if (tex >= OWN || own[tex].kind == NOTHING) return;
    if (own_mem[tex]) linearFree(own_mem[tex]);         /* not what is only borrowed */
    own_mem[tex] = NULL;
    own[tex].kind = NOTHING;
}
/* Memory for one of our own pictures. A picture of the same shape keeps what it has, another one makes room. */
static void *own_picture(u32 tex, u32 kind, u32 flags, u32 w, u32 h)
{
    u32 size = whole_size(kind, flags, w, h);
    if (tex == 0 || tex >= OWN || size == 0) return NULL;
    Thing *t = &own[tex], new = picture(own_mem[tex], kind, flags, w, h);
    if (t->kind == kind && t->pic.dim == new.pic.dim && t->pic.param == new.pic.param) return own_mem[tex];
    gfx_forget(tex);
    u8 *mem = linearAlloc(size);
    if (!mem) return NULL;
    memset(mem, 0, size);
    own_mem[tex] = mem;
    *t = picture(mem, kind, flags, w, h);
    return mem;
}
/* Where the points of a page of letters lie: in tiles, and in each tile in Z order */
static const u8 Z[8] = {0, 1, 4, 5, 16, 17, 20, 21};
static u32 letters_row(u32 y) { return (y >> 3) * PAGE * 8 + 2 * Z[y & 7]; }
static u32 letters_point(u32 x) { return (x >> 3) * 64 + Z[x & 7]; }
bool gfx_letters(uint32_t tex, uint32_t x, uint32_t y, uint32_t w, uint32_t h, const uint8_t *rows)
{
    if (x > PAGE || w > PAGE - x || y > PAGE || h > PAGE - y) return false;
    u8 *mem = own_picture(tex, GPU_A8, SMOOTH, PAGE, PAGE);
    if (!mem) return false;
    for (u32 i = y; i < y + h; i++) {
        u8 *row = mem + letters_row(i);
        for (u32 j = x; j < x + w; j++) row[letters_point(j)] = *rows++;
    }
    return true;
}
/* Half as wide and high. Four points that follow each other are a square, so each four become one. */
static void shrink(u16 *to, const u16 *from, u32 side)
{
    u32 tiles = side / 8;
    for (u32 y = 0; y < tiles; y += 2) for (u32 x = 0; x < tiles; x += 2) for (u32 part = 0; part < 4; part++) {
        const u16 *p = from + ((y + part / 2) * tiles + x + part % 2) * 64;
        for (int i = 0; i < 16; i++, p += 4) {
            u32 rb = (p[0] & 0xF81F) + (p[1] & 0xF81F) + (p[2] & 0xF81F) + (p[3] & 0xF81F) + 0x1002;
            u32 g = (p[0] & 0x07E0) + (p[1] & 0x07E0) + (p[2] & 0x07E0) + (p[3] & 0x07E0) + 0x0040;
            *to++ = (rb >> 2 & 0xF81F) | (g >> 2 & 0x07E0);
        }
    }
}
bool gfx_cover(uint32_t tex, uint32_t side, const uint8_t *tiles)
{
    u16 *mem = own_picture(tex, GPU_RGB565, SMOOTH | SMALLER, side, side);
    if (!mem) return false;
    memcpy(mem, tiles, 2 * side * side);
    for (; side > 8; side >>= 1) { shrink(mem + side * side, mem, side); mem += side * side; }
    return true;
}
void gfx_swap(uint32_t a, uint32_t b)
{
    if (a >= OWN || b >= OWN) return;
    Thing t = own[a]; own[a] = own[b]; own[b] = t;
    u8 *mem = own_mem[a]; own_mem[a] = own_mem[b]; own_mem[b] = mem;
}
bool gfx_make(uint32_t tex, uint32_t w, uint32_t h, bool clear, bool smooth)
{
    gfx_forget(tex);
    return own_picture(tex, clear ? GPU_RGBA5551 : GPU_RGB565, smooth ? SMOOTH : 0, w, h) != NULL;
}
bool gfx_borrow(uint32_t tex, uint32_t w, uint32_t h, const uint16_t *tiles)
{
    if (tex == 0 || tex >= OWN) return false;
    gfx_forget(tex);                                    /* the camera or film may already be filling the old one */
    if (!good_side(w) || !good_side(h)) return false;
    if (!tiles) return true;
    /* Only this heap is written back by C3D_FrameEnd. The owner knows the size of its allocation. */
    extern u32 __ctru_linear_heap, __ctru_linear_heap_size;
    uintptr_t at = (uintptr_t)tiles, offset = at - __ctru_linear_heap;
    if (at % 128 || offset > __ctru_linear_heap_size || 2 * w * h > __ctru_linear_heap_size - offset) return false;
    own[tex] = picture((const u8 *)tiles, GPU_RGB565, SMOOTH, w, h);
    return true;
}
bool gfx_part(uint32_t tex, uint32_t x, uint32_t y, uint32_t w, uint32_t h, const uint8_t *tiles)
{
    if (tex >= OWN || !own_mem[tex] || (own[tex].kind != GPU_RGBA5551 && own[tex].kind != GPU_RGB565)) return false;
    u32 high = own[tex].pic.dim & 0xFFFF, wide = own[tex].pic.dim >> 16;
    if (((x | y | w | h) & 7) || x > wide || w > wide - x || y > high || h > high - y) return false;
    /* A final step by a whole row would pass the end of the allocation for a strip at the bottom with x > 0. */
    if (!w || !h) return true;
    for (u32 row = 0; row < h; row += 8) {
        u32 at = 2 * ((y + row) * wide + 8 * x);
        memcpy(own_mem[tex] + at, tiles + 2 * row * w, 16 * w);
    }
    return true;
}

/* ---------------------------------------------------------------- when the chip does not come back */

/* What it was given for the last frame, and whether it still has to come back from that */
static struct { const u32 *words; u32 n; bool out; } last;
static struct { GfxLost what; bool news; int in_a_row; } lost;
static gxCmdQueue_s *watched;
#ifndef NDEBUG
static int pretend;                                     /* for tests: 1 once, more than that until it is 0 again */
void gfx_pretend(int how) { pretend = how; }
#else
enum { pretend = 0 };
#endif

/* All waits of citro3d for the chip come here (linked with --wrap): before a frame, when a target changes, at HOME, at the end.
 * The longest picture takes a few hundredths of a second. If a whole second goes by, the chip has met something it cannot get
 * over, and nothing that follows would ever be drawn; without an end to this wait the console would have to be switched off.
 * Counted in looks, because the clock goes on while Rosalina's menu holds everything up. */
bool __real_gxCmdQueueWait(gxCmdQueue_s *queue, s64 timeout);
bool __wrap_gxCmdQueueWait(gxCmdQueue_s *queue, s64 timeout)
{
    if (timeout >= 0) return __real_gxCmdQueueWait(queue, timeout);
    watched = queue;
    for (int i = 0; i < 10000; i++) {
        if (!(pretend && last.out) && __real_gxCmdQueueWait(queue, 0)) return true;
        sys_rests(true);
        svcSleepThread(100000);
        sys_rests(false);
    }
#ifndef NDEBUG
    if (pretend == 1) pretend = 0;
#endif
    last.out = false;
    lost.news = true;
    /* An invented interrupt would submit more work and eventually swap screens while the chip still reads this list.
     * C3D_FrameBegin honours false and leaves the queue intact for the next attempt. */
    return false;
}
bool gfx_lost(GfxLost *what)
{
    if (!lost.news) return false;
    lost.news = false;
    lost.what.words = last.words;
    lost.what.n = last.n;
    lost.what.over = ++lost.in_a_row > 1;
    *what = lost.what;
    return true;
}
void gfx_try_again(void) { if (lost.what.over) { lost.what.over = false; lost.in_a_row = 1; } }
/* Keep the one zero-time queue poll identifiable in the linked wait audit. */
__attribute__((noinline)) bool gfx_back(void) { return !pretend && (!watched || __real_gxCmdQueueWait(watched, 0)); }
uint32_t gfx_busy(void)
{
    uint32_t parts;
    return R_SUCCEEDED(GSPGPU_ReadHWRegs(0x400034, &parts, 4)) ? parts : UINT32_MAX;
}

/* A VBlank wait can expire. Only GSP knows whether the old front buffer is free to write. */
static bool available(int screen)
{
    if (!gspIsPresentPending(screen)) return true;
    gspWaitForEvent(screen ? GSPGPU_EVENT_VBlank1 : GSPGPU_EVENT_VBlank0, true);
    return !gspIsPresentPending(screen);
}

/* Flat rectangles, plain or out of a page of letters: all that a few words need. */
static void paint(u8 *to, int wide, const GfxList *l)
{
    for (int i = 0; i < 3 * HIGH * wide; i++) to[i] = l->ground[2 - i % 3];
    for (const GfxCmd *c = l->cmds; c < l->cmds + l->n_cmds; c++) {
        const u8 *page = c->tex && c->tex < OWN && own[c->tex].kind == GPU_A8 ? own_mem[c->tex] : NULL;
        if (c->op != GFX_TRIS || (c->tex && !page) || c->tris.first > l->n_corners || c->tris.count > l->n_corners - c->tris.first) continue;
        for (const GfxCorner *v = l->corners + c->tris.first, *end = v + c->tris.count; end - v >= 6; v += 6) {
            const GfxCorner *a = v, *b = v;             /* its upper left and its lower right corner */
            for (int i = 1; i < 6; i++) {
                if (v[i].x + v[i].y < a->x + a->y) a = v + i;
                if (v[i].x + v[i].y > b->x + b->y) b = v + i;
            }
            int x0 = (a->x + 8) >> 4, y0 = (a->y + 8) >> 4, w = ((b->x + 8) >> 4) - x0, h = ((b->y + 8) >> 4) - y0;
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                int px = x0 + x, py = y0 + y, part = v->rgba[3];
                if (px < 0 || px >= wide || py < 0 || py >= HIGH) continue;
                if (page) part = part * page[letters_row((a->v + (b->v - a->v) * y / h) >> 4 & 0xFF) + letters_point((a->u + (b->u - a->u) * x / w) >> 4 & 0xFF)] / 255;
                u8 *p = to + 3 * (px * HIGH + HIGH - 1 - py);           /* the screen lies on its side */
                for (int i = 0; i < 3; i++) p[i] += (v->rgba[2 - i] - p[i]) * part / 255;
            }
        }
    }
}
/* A chip that is gone for good leaves its queue full for ever. What the queue still holds reads letters and writes whole pictures,
 * all in memory that stays ours: if it comes back after all it paints over these words, and gfx_back() tells.
 * gsp may be gone with it. So it is asked for nothing here, and both pictures of each screen get the words, whichever is shown and
 * whether or not the screens still take a new one. */
void gfx_by_hand(const GfxList *top, const GfxList *low)
{
    gfxSet3D(two = false);
    target[LEFT]->frameBuf.height = TOP;
    for (int i = 0; i < 4; i++) {
        gfxScreen_t s = i % 2 ? GFX_BOTTOM : GFX_TOP;
        int wide = i % 2 ? LOW : TOP;
        if (i >= 2) available(s);                       /* the other one was still shown until now */
        u8 *to = gfxGetFramebuffer(s, GFX_LEFT, NULL, NULL);
        paint(to, wide, i % 2 ? low : top);
        sys_clean(to, 3 * HIGH * wide);
        gfxScreenSwapBuffers(s, false);
    }
}

/* ---------------------------------------------------------------- frames */

/* One picture for the upper screen or two. The chip has finished the last one, and the thread that hands it to the screen has done
 * so before the next VBlank. */
static void set_top(bool on, bool wide)
{
    C3D_RenderTargetSetOutput(NULL, GFX_TOP, GFX_LEFT, 0);
    C3D_RenderTargetSetOutput(NULL, GFX_TOP, GFX_RIGHT, 0);
    gspWaitForVBlank();
    if (wide) gfxSetWide(true); else gfxSet3D(on);
    target[LEFT]->frameBuf.height = wide ? TOP * 2 : TOP;
    C3D_RenderTargetSetOutput(target[LEFT], GFX_TOP, GFX_LEFT, TRANSFER);
    if (on) C3D_RenderTargetSetOutput(target[RIGHT], GFX_TOP, GFX_RIGHT, TRANSFER);
    two = on;
}
/* No wait and no swap in the hook. A presentation already submitted owns its mode until VBlank.
 * An outstanding queue still needs it for its completion callback. The next frame reconciles both. */
void gfx_pause(void)
{
    if (alive && gfxIsWide() && gspHasGpuRight() && gfx_back()) gfxSetWide(false);
}
bool gfx_begin(const GfxList *top, const GfxList *low, float depth, bool wide)
{
    if (!alive || lost.what.over || !gspHasGpuRight()) return false;
    u64 t = svcGetSystemTick();
    const GfxList *l[2] = {top, low};
    u32 n[2] = {top ? top->n_corners : 0, low ? low->n_corners : 0}, all = GROUND + n[0] + GROUND + n[1];
    int next = turn ^ 1;                                /* the chip may still read the other one */
    if (pool[next].room < all) {
        if (pool[next].mem) linearFree(pool[next].mem);
        pool[next].room = (all + all / 4 + 0xFFF) & ~0xFFFu;
        pool[next].mem = linearAlloc(pool[next].room * sizeof(GfxCorner));
        if (!pool[next].mem) pool[next].room = 0;
    }
    frame.cut = pool[next].room < all;                  /* then only pictures come and go, which may give memory back */
    for (int i = 0; i < 2; i++) {
        frame.list[i] = frame.cut ? NULL : l[i];
        frame.first[i] = GROUND + (i ? n[0] + GROUND : 0);
        if (!frame.list[i]) continue;
        GfxCorner *c = pool[next].mem + frame.first[i];
        for (int k = 0; k < GROUND; k++)
            c[k - GROUND] = (GfxCorner){.x = k == 1 ? 16 * LOW : 0, .y = k == 2 ? 16 * HIGH : 0, .rgba = {l[i]->ground[0], l[i]->ground[1], l[i]->ground[2], 0xFF}};
        if (n[i]) memcpy(c, l[i]->corners, n[i] * sizeof(GfxCorner));
    }
    frame.depth = depth > 0 ? (depth < 1 ? depth : 1) : 0;
    frame.busy = svcGetSystemTick() - t;
    if (!C3D_FrameBegin(0)) return false;
    if (lost.news || (frame.list[0] && !available(GFX_TOP)) || (frame.list[1] && !available(GFX_BOTTOM))) {
        C3D_FrameEnd(0);                                /* no orders or uploads yet; Rust keeps both for the next frame */
        return false;
    }
    if (last.out) lost.in_a_row = 0;
    last.out = false;
    if (frame.list[0]) {
        wide = wide && paired && !frame.list[0]->n_cameras && !frame.depth;
        if (two != (frame.depth > 0) || gfxIsWide() != wide || (target[LEFT]->frameBuf.height == TOP * 2) != wide)
            set_top(frame.depth > 0, wide);
    }
    turn = next;
    frame.since = svcGetSystemTick();
    return true;
}
void gfx_end(GfxTimes *t)
{
    t->chip_us = C3D_GetDrawingTime() * 1000;
    out = gpuCmdBuf;
    frame.code = false;
    t->cut = frame.cut;
    t->cut |= frame.list[0] && !screen(LEFT, frame.list[0], frame.first[0], two);
    t->cut |= frame.list[1] && !screen(BOTTOM, frame.list[1], frame.first[1], false);
    gpuCmdBufOffset = out - gpuCmdBuf;
    last.words = gpuCmdBuf;
    last.n = gpuCmdBufOffset;
    last.out = true;
    C3D_FrameEnd(0);                                    /* writes back the cache for all of the chip's memory, too */
    t->cpu_us = (svcGetSystemTick() - frame.since + frame.busy) / CPU_TICKS_PER_USEC;
}

/* ---------------------------------------------------------------- open and close */

static bool open_programs(void)
{
    code = DVLB_ParseFile((void *)gfx_shbin, gfx_shbin_size);
    if (!code || code->numDVLE != 2) return false;
    for (int i = 0; i < 2; i++) {
        shaderProgramInit(&program[i]);
        if (R_FAILED(shaderProgramSetVsh(&program[i], &code->DVLE[i]))) return false;
        /* libctru 2.7.0 can report success with a count but no storage for the constants. */
        const shaderInstance_s *v = program[i].vertexShader;
        if (v->numFloat24Uniforms && !v->float24Uniforms) return false;
    }
    static const struct { int *at; const char *name; } u[] = {
        {&u_eye, "eye"}, {&u_screen, "screen"}, {&u_picture, "picture"}, {&u_lens, "lens"}, {&u_gap, "gap"}, {&u_place, "place"}, {&u_tint, "tint"}};
    for (u32 i = 0; i < sizeof u / sizeof *u; i++) {
        *u[i].at = shaderInstanceGetUniformLocation(program[0].vertexShader, u[i].name);
        if (*u[i].at < 0 || *u[i].at != shaderInstanceGetUniformLocation(program[1].vertexShader, u[i].name)) return false;
    }
    return u_tint == u_place + 3;                       /* they are sent together */
}
bool gfx_open(void)
{
    if (alive) return false;
    if (R_FAILED(gspInit())) return false;              /* gfxInit does not look, and would write to a screen that is not there */
    gfxInit(GSP_BGR8_OES, GSP_BGR8_OES, false);
    memset(own, NOTHING, sizeof own);
    if (!C3D_Init((3 * GFX_WORDS + 0x1000) * 4)) { gfxExit(); gspExit(); return false; }
    memset(&last, 0, sizeof last);
    memset(&lost, 0, sizeof lost);
    alive = true;
    bool good = open_programs() && (blank_mem = linearAlloc(128)) != NULL;
    if (good) {
        memset(blank_mem, 0xFF, 128);
        blank = picture(blank_mem, GPU_RGB565, 0, 8, 8);
    }
    /* One allocation per bank, exactly the old two eyes. A non-owning view of the second half is
     * linked only for stereo. RenderQueueExit frees the original target and both complete buffers. */
    target[LEFT] = C3D_RenderTargetCreate(HIGH, TOP * 2, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    paired = target[LEFT] != NULL;
    if (paired) {
        C3D_FrameBuf *fb = &target[LEFT]->frameBuf;
        other = (C3D_RenderTarget){.frameBuf = *fb};
        other.frameBuf.height = TOP;
        other.frameBuf.colorBuf = (u8 *)fb->colorBuf + HIGH * TOP * 4;
        other.frameBuf.depthBuf = (u8 *)fb->depthBuf + HIGH * TOP * 4;
        target[RIGHT] = &other;
    } else {
        for (int i = LEFT; i <= RIGHT; i++)
            good = (target[i] = C3D_RenderTargetCreate(HIGH, TOP, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8)) && good;
    }
    target[BOTTOM] = C3D_RenderTargetCreate(HIGH, LOW, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    good = good && target[BOTTOM];
    if (!good) { gfx_close(); return false; }
    C3D_RenderTargetSetOutput(target[BOTTOM], GFX_BOTTOM, GFX_LEFT, TRANSFER);
    set_top(false, false);
    return true;
}
void gfx_close(void)
{
    if (!alive) return;
    alive = false;
    last.out = false;
    /* RenderQueueExit discards the result of the wait. Never release live queue entries, screens or textures on timeout.
     * The two GSP references are ours and gfxInit's. The process is ending. */
    if (watched && !gxCmdQueueWait(watched, -1)) {
        gxCmdQueueStop(watched);
        gspExit();
        gspExit();
        return;
    }
    C3D_Fini();                                         /* waits for the chip and gives the targets back */
    watched = NULL;
    for (int i = 0; i < 2; i++) { shaderProgramFree(&program[i]); if (pool[i].mem) linearFree(pool[i].mem); }
    memset(program, 0, sizeof program);
    memset(pool, 0, sizeof pool);
    if (blank_mem) linearFree(blank_mem);
    blank_mem = NULL;
    if (code) DVLB_Free(code);
    for (u32 i = 0; i < GROUPS; i++) gfx_drop(i);
    for (u32 i = 0; i < OWN; i++) gfx_forget(i);
    gfxExit();
    gspExit();
}
