/* SPDX-License-Identifier: GPL-3.0-only */
/* The load the finished player would really put on the picture chip: a cassette on a desk, not a spinning cube. */
#include <3ds.h>
#include <citro3d.h>
#include <tex3ds.h>
#include <string.h>
#include "plat.h"
#include "scene_shbin.h"
#include "atlas_t3x.h"
#include "desk_t3x.h"
#include "room_t3x.h"
#include "shade_t3x.h"

typedef struct { float p[3], n[3], uv[2]; u8 c[4]; } Vtx;
typedef struct { char id[4]; u32 verts, solid, glass; } Head;
#define XFER (GX_TRANSFER_FLIP_VERT(0) | GX_TRANSFER_OUT_TILED(0) | GX_TRANSFER_RAW_COPY(0) | GX_TRANSFER_IN_FORMAT(GX_TRANSFER_FMT_RGBA8) | GX_TRANSFER_OUT_FORMAT(GX_TRANSFER_FMT_RGB8) | GX_TRANSFER_SCALING(GX_TRANSFER_SCALE_NO))
#define MAXQ 64

static DVLB_s *dvlb; static shaderProgram_s prog; static int u_proj, u_mv;
static C3D_RenderTarget *eye[2], *wide, *low;
static C3D_Tex t_atlas, t_desk, t_room, t_shade, t_low;
static C3D_LightEnv lenv; static C3D_Light key, fill; static C3D_LightLut phong;
static Vtx *model, *quads; static u16 *index_mem; static Head head; static int nquad;
static bool alive;
static const u16 *low_px;

static bool tex(C3D_Tex *t, const void *d, size_t n, bool mip)
{
    Tex3DS_Texture x = Tex3DS_TextureImport(d, n, t, NULL, true);
    if (!x) return false;
    Tex3DS_TextureFree(x);
    C3D_TexSetFilter(t, GPU_LINEAR, GPU_LINEAR);
    if (mip) C3D_TexSetFilterMipmap(t, GPU_LINEAR);
    C3D_TexSetWrap(t, GPU_CLAMP_TO_EDGE, GPU_CLAMP_TO_EDGE);
    return true;
}
static int quad(float x, float y, float w, float h, float u0, float v0, float u1, float v1, u32 c)
{
    if (nquad >= MAXQ) return MAXQ - 1;
    Vtx *q = quads + nquad * 6; const float at[6][2] = {{0, 0}, {0, 1}, {1, 0}, {1, 0}, {0, 1}, {1, 1}};
    for (int i = 0; i < 6; i++) q[i] = (Vtx){{x + w * at[i][0], y + h * at[i][1], -.5f}, {0, 0, 1}, {u0 + (u1 - u0) * at[i][0], v0 + (v1 - v0) * at[i][1]}, {c >> 24, c >> 16, c >> 8, c}};
    return nquad++;
}
enum { Q_DESK, Q_SHADE, Q_GLARE, Q_LOW, Q_ROWS };

bool g_open(const void *mesh, uint32_t len)
{
    const Head *h = mesh;
    if (len < sizeof *h || memcmp(h->id, "MSH1", 4)) return false;
    u32 n = h->solid + h->glass;
    if (h->verts > 65536 || sizeof *h + (u64)h->verts * sizeof(Vtx) + (u64)n * 2 > len) return false;
    head = *h;
    if (!C3D_Init(C3D_DEFAULT_CMDBUF_SIZE)) return false;
    alive = true;
    for (int i = 0; i < 2; i++) eye[i] = C3D_RenderTargetCreate(240, 400, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    wide = C3D_RenderTargetCreate(240, 800, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    low = C3D_RenderTargetCreate(240, 320, GPU_RB_RGBA8, GPU_RB_DEPTH24_STENCIL8);
    model = linearAlloc(h->verts * sizeof(Vtx)); index_mem = linearAlloc(n * 2); quads = linearAlloc(MAXQ * 6 * sizeof(Vtx));
    if (!eye[0] || !eye[1] || !wide || !low || !model || !index_mem || !quads) { g_close(); return false; }
    C3D_RenderTargetSetOutput(low, GFX_BOTTOM, GFX_LEFT, XFER);
    memcpy(model, h + 1, h->verts * sizeof(Vtx)); memcpy(index_mem, (const u8 *)(h + 1) + h->verts * sizeof(Vtx), n * 2);
    dvlb = DVLB_ParseFile((u32 *)scene_shbin, scene_shbin_size); shaderProgramInit(&prog);
    if (!dvlb || shaderProgramSetVsh(&prog, &dvlb->DVLE[0]) != 0) { g_close(); return false; }
    u_proj = shaderInstanceGetUniformLocation(prog.vertexShader, "projection"); u_mv = shaderInstanceGetUniformLocation(prog.vertexShader, "modelView");
    if (!tex(&t_atlas, atlas_t3x, atlas_t3x_size, true) || !tex(&t_desk, desk_t3x, desk_t3x_size, false) || !tex(&t_room, room_t3x, room_t3x_size, false) || !tex(&t_shade, shade_t3x, shade_t3x_size, false) || !C3D_TexInit(&t_low, 512, 256, GPU_RGB565)) { g_close(); return false; }
    nquad = 0;
    quad(0, 0, 400, 240, 0, 1, 400 / 512.f, 1 - 240 / 256.f, 0xFFFFFFFF);
    quad(-9, 12, 400, 240, 0, 1, 1, 0, 0xFFFFFF96);
    quad(-40, -40, 480, 320, 0, 1, 1, 0, 0xFFFFFF18);
    quad(0, 0, 320, 240, 0, 1, 320 / 512.f, 1 - 240 / 256.f, 0xFFFFFFFF);
    for (int i = 0; i < 30; i++) quad(12 + i % 10 * 30, 216 + i / 10 * 7, 24, 5, .01f, .99f, .4f, .8f, 0xFFFFFF00);
    GSPGPU_FlushDataCache(model, h->verts * sizeof(Vtx)); GSPGPU_FlushDataCache(index_mem, n * 2); GSPGPU_FlushDataCache(quads, MAXQ * 6 * sizeof(Vtx));

    static const C3D_Material mat = {{1, 1, 1}, {1, 1, 1}, {.9f, .9f, .9f}, {0, 0, 0}, {0, 0, 0}};
    C3D_LightEnvInit(&lenv); C3D_LightEnvMaterial(&lenv, &mat); C3D_LightEnvAmbient(&lenv, .40f, .41f, .43f);
    LightLut_Phong(&phong, 30.f); C3D_LightEnvLut(&lenv, GPU_LUT_D0, GPU_LUTINPUT_NH, false, &phong);
    C3D_LightInit(&key, &lenv); C3D_LightInit(&fill, &lenv);
    C3D_FVec a = FVec4_New(-.42f, .74f, .62f, 0), b = FVec4_New(.78f, .05f, .55f, 0);
    C3D_LightPosition(&key, &a); C3D_LightPosition(&fill, &b);
    C3D_LightAmbient(&key, 0, 0, 0); C3D_LightDiffuse(&key, .74f, .69f, .60f); C3D_LightSpecular0(&key, .74f, .69f, .60f);
    C3D_LightAmbient(&fill, 0, 0, 0); C3D_LightDiffuse(&fill, .13f, .17f, .25f); C3D_LightSpecular0(&fill, 0, 0, 0);
    return true;
}
/* The last picture is shown by the picture chip's own queue, in whatever mode the screen is in by then.
   Taking the targets off the screen waits for that queue, so this comes before any change of mode. */
static void detach(void) { C3D_RenderTargetSetOutput(NULL, GFX_TOP, GFX_LEFT, 0); C3D_RenderTargetSetOutput(NULL, GFX_TOP, GFX_RIGHT, 0); }
void g_close(void)
{
    if (!alive) return;
    if (!p_gone()) { C3D_FrameSync(); detach(); gfxSetWide(false); gfxSet3D(false); C3D_FrameRate(60); }
    alive = false; low_px = NULL;
    C3D_Fini();                                 /* takes the render targets with it */
    C3D_Tex *t[] = {&t_atlas, &t_desk, &t_room, &t_shade, &t_low};
    for (int i = 0; i < 5; i++) if (t[i]->data) { C3D_TexDelete(t[i]); memset(t[i], 0, sizeof *t[i]); }
    if (dvlb) { shaderProgramFree(&prog); DVLB_Free(dvlb); dvlb = NULL; }
    void *m[] = {model, index_mem, quads};
    for (int i = 0; i < 3; i++) if (m[i]) linearFree(m[i]);
    model = quads = NULL; index_mem = NULL; eye[0] = eye[1] = wide = low = NULL;
}
void g_mode(int stereo, int w, int half)
{
    if (!alive || p_gone()) return;
    C3D_FrameSync(); detach();
    gfxSetWide(false); gfxSet3D(false);
    if (w) gfxSetWide(true); else if (stereo) gfxSet3D(true);
    C3D_FrameRate(half ? 30 : 60);
    if (w) C3D_RenderTargetSetOutput(wide, GFX_TOP, GFX_LEFT, XFER);
    else { C3D_RenderTargetSetOutput(eye[0], GFX_TOP, GFX_LEFT, XFER); if (stereo) C3D_RenderTargetSetOutput(eye[1], GFX_TOP, GFX_RIGHT, XFER); }
}
void g_bottom(const uint16_t *px) { if (alive) low_px = px; }
/* inside a frame, when the picture chip is through with the one before */
static void take_bottom(void)
{
    static const u8 z[8] = {0, 1, 4, 5, 16, 17, 20, 21};      /* 8x8 tiles, first tile at the top left, points in Z order */
    const u16 *px = low_px; u16 *d = t_low.data;
    if (!px) return;
    low_px = NULL;
    for (int y = 0; y < 240; y++) for (int x = 0; x < 320; x++) d[(y >> 3) * 512 * 8 + (x >> 3) * 64 + z[x & 7] + z[y & 7] * 2] = px[y * 320 + x];
    C3D_TexFlush(&t_low);
}

static void env2(void)
{   /* flat things: picture times colour */
    C3D_TexEnv *e = C3D_GetTexEnv(0); C3D_TexEnvInit(e); C3D_TexEnvSrc(e, C3D_Both, GPU_TEXTURE0, GPU_PRIMARY_COLOR, 0); C3D_TexEnvFunc(e, C3D_Both, GPU_MODULATE);
    for (int i = 1; i < 4; i++) C3D_TexEnvInit(C3D_GetTexEnv(i));
    C3D_LightEnvBind(NULL); C3D_DepthTest(false, GPU_ALWAYS, GPU_WRITE_COLOR); C3D_CullFace(GPU_CULL_NONE);
}
static void env3(bool glass)
{
    GPU_TEVSRC gloss = glass ? GPU_CONSTANT : GPU_PRIMARY_COLOR;
    C3D_TexEnv *e = C3D_GetTexEnv(0); C3D_TexEnvInit(e); C3D_TexEnvSrc(e, C3D_RGB, GPU_TEXTURE0, GPU_PRIMARY_COLOR, 0); C3D_TexEnvFunc(e, C3D_RGB, GPU_MODULATE); C3D_TexEnvColor(e, 0xFFFFFFFF); C3D_TexEnvSrc(e, C3D_Alpha, gloss == GPU_CONSTANT ? GPU_PRIMARY_COLOR : GPU_CONSTANT, 0, 0); C3D_TexEnvFunc(e, C3D_Alpha, GPU_REPLACE);
    e = C3D_GetTexEnv(1); C3D_TexEnvInit(e); C3D_TexEnvSrc(e, C3D_RGB, GPU_PREVIOUS, GPU_FRAGMENT_PRIMARY_COLOR, 0); C3D_TexEnvFunc(e, C3D_RGB, GPU_MODULATE);
    for (int i = 2; i < 4; i++) {
        e = C3D_GetTexEnv(i); C3D_TexEnvInit(e); C3D_TexEnvColor(e, 0xFFFFFFFF);
        C3D_TexEnvSrc(e, C3D_RGB, i == 2 ? GPU_FRAGMENT_SECONDARY_COLOR : GPU_TEXTURE1, gloss, GPU_PREVIOUS); C3D_TexEnvOpRgb(e, GPU_TEVOP_RGB_SRC_COLOR, GPU_TEVOP_RGB_SRC_ALPHA, GPU_TEVOP_RGB_SRC_COLOR); C3D_TexEnvFunc(e, C3D_RGB, GPU_MULTIPLY_ADD);
    }
    C3D_LightEnvBind(&lenv); C3D_DepthTest(true, GPU_GREATER, glass ? GPU_WRITE_COLOR : GPU_WRITE_ALL); C3D_CullFace(glass ? GPU_CULL_NONE : GPU_CULL_BACK_CCW);
}
static void buffer(void *v) { C3D_BufInfo *b = C3D_GetBufInfo(); BufInfo_Init(b); BufInfo_Add(b, v, sizeof(Vtx), 4, 0x3210); }
static void flat(float w, float h, float shift)
{
    C3D_Mtx p, m; Mtx_OrthoTilt(&p, 0, w, h, 0, 0, 1, false); Mtx_Identity(&m); Mtx_Translate(&m, shift, 0, 0, true);
    C3D_FVUnifMtx4x4(GPU_VERTEX_SHADER, u_proj, &p); C3D_FVUnifMtx4x4(GPU_VERTEX_SHADER, u_mv, &m);
}
static void view(const GpuJob *j, float turn, float side)
{
    env2(); buffer(quads); flat(400, 240, side * 3.f);
    C3D_TexBind(0, &t_desk); C3D_DrawArrays(GPU_TRIANGLES, Q_DESK * 6, 6);
    if (j->copies == 1) { C3D_TexBind(0, &t_shade); C3D_DrawArrays(GPU_TRIANGLES, Q_SHADE * 6, 6); }
    const float fov = C3D_AngleFromDegrees(20.5f), wide = tanf(fov / 2) * 400 / 240;                         // the library leaves this width out of its screen distance
    C3D_Mtx p; Mtx_PerspStereoTilt(&p, fov, 400.f / 240, 4, 80, side * 3.9f, 24.4f / wide, false);           // things at 24.4 lie on the screen, the case a point behind it, the desk three
    C3D_FVUnifMtx4x4(GPU_VERTEX_SHADER, u_proj, &p); C3D_TexBind(0, &t_atlas); C3D_TexBind(1, &t_room); buffer(model);
    for (int glass = 0; glass < 2; glass++) {
        env3(glass);
        for (int i = 0; i < j->copies; i++) {
            float k = j->copies > 1 ? .56f : 1.f, dx = j->copies > 1 ? (i & 1 ? 3.3f : -3.3f) : 0, dy = j->copies > 2 ? (i & 2 ? -2.1f : 2.1f) : 0;
            C3D_Mtx m; Mtx_Identity(&m); Mtx_Translate(&m, dx - .75f * k, dy - .55f * k, -26, true); Mtx_Scale(&m, k, k, k);
            Mtx_RotateX(&m, C3D_AngleFromDegrees(-26), true); Mtx_RotateY(&m, C3D_AngleFromDegrees(-17 + 14 * sinf(turn + i)), true); Mtx_RotateZ(&m, C3D_AngleFromDegrees(5), true);
            C3D_FVUnifMtx4x4(GPU_VERTEX_SHADER, u_mv, &m);
            if (glass) C3D_DrawElements(GPU_TRIANGLES, head.glass, C3D_UNSIGNED_SHORT, index_mem + head.solid);
            else C3D_DrawElements(GPU_TRIANGLES, head.solid, C3D_UNSIGNED_SHORT, index_mem);
        }
    }
    if (j->layers) { env2(); buffer(quads); C3D_TexBind(0, &t_shade); for (int i = 0; i < j->layers; i++) { flat(400, 240, 20 * sinf(turn * .7f + i * 2)); C3D_DrawArrays(GPU_TRIANGLES, Q_GLARE * 6, 6); } }
}
void g_frame(const GpuJob *j, float turn, float *cpu_ms, float *gpu_ms)
{
    *cpu_ms = *gpu_ms = 0;
    if (!alive || p_gone() || !C3D_FrameBegin(C3D_FRAME_SYNCDRAW)) return;
    *gpu_ms = C3D_GetDrawingTime();             /* of the picture before this one */
    take_bottom();
    u64 t = svcGetSystemTick();
    C3D_BindProgram(&prog);
    C3D_AttrInfo *a = C3D_GetAttrInfo(); AttrInfo_Init(a); AttrInfo_AddLoader(a, 0, GPU_FLOAT, 3); AttrInfo_AddLoader(a, 1, GPU_FLOAT, 3); AttrInfo_AddLoader(a, 2, GPU_FLOAT, 2); AttrInfo_AddLoader(a, 3, GPU_UNSIGNED_BYTE, 4);
    C3D_AlphaBlend(GPU_BLEND_ADD, GPU_BLEND_ADD, GPU_SRC_ALPHA, GPU_ONE_MINUS_SRC_ALPHA, GPU_ONE, GPU_ZERO);
    float deep = osGet3DSliderState();          /* as deep as the owner likes it; both eyes are drawn all the same, that is what is measured */
    for (int i = 0; i < (j->wide ? 1 : j->views); i++) {
        C3D_RenderTarget *r = j->wide ? wide : eye[i];
        C3D_RenderTargetClear(r, C3D_CLEAR_ALL, 0x2E7662FF, 0); C3D_FrameDrawOn(r);
        view(j, turn, j->views > 1 && !j->wide ? (i ? deep : -deep) : 0);
    }
    C3D_RenderTargetClear(low, C3D_CLEAR_ALL, 0xF9F2E0FF, 0); C3D_FrameDrawOn(low);
    env2(); buffer(quads); flat(320, 240, 0); C3D_TexBind(0, &t_low); C3D_DrawArrays(GPU_TRIANGLES, Q_LOW * 6, 6);
    C3D_TexBind(0, &t_atlas); C3D_DrawArrays(GPU_TRIANGLES, Q_ROWS * 6, 30 * 6);
    C3D_FrameEnd(0);                            /* part of the cost: it hands everything over */
    *cpu_ms = (svcGetSystemTick() - t) / 268111.856f;
}
int g_tris(const GpuJob *j) { return (head.solid + head.glass) / 3 * j->copies; }
