// SPDX-License-Identifier: GPL-3.0-only
// Host test for the exact two layers of a DSi sticker sheet.
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "pack.h"

size_t music_inflate_work(void);
size_t music_inflate(void *, const uint8_t *, size_t, uint8_t *, size_t, bool);
static bool put(void *f, const void *p, size_t n) { return fwrite(p, 1, n, f) == n; }
static size_t inflate(void *work, const uint8_t *src, size_t n, uint8_t *dst, size_t cap, bool z) {
    memset(work, 0, music_inflate_work());
    return music_inflate(work, src, n, dst, cap, z);
}
enum { N = 256 * 192 };
static uint16_t layers[2*N], flat[N];
static pack_t pack;
static uint8_t bytes[512*1024], work[1024*1024];
int main(int argc, char **argv) {
    if (argc > 1) {
        for (int i = 0; i < N; i++) flat[i] = layers[i] = 0x83e0;
        flat[38] = layers[N+38] = 0xfc00;
        png_page_t p = {.w=256, .h=192, .px=flat, .layer={layers,layers+N}, .count=2, .active=1, .paper=7};
        FILE *f = fopen("dsi.png","wb");
        assert(f && png_write(&pack, &p, put, f, NULL));
        return fclose(f);
    }
    FILE *f = fopen("ctr.png","rb");
    assert(f);
    size_t n = fread(bytes, 1, sizeof(bytes), f);
    fclose(f);
    png_info_t i;
    assert(png_info(bytes, n, &i) && i.w==256 && i.h==192 && i.layers==2 && i.active==1 && i.paper==7);
    assert(png_find_thumb(bytes,n) && music_inflate_work() <= sizeof(work));
    assert(png_read_layers(bytes,n,&i,inflate,work,layers));
    assert(layers[38]==0x83e0 && layers[N+38]==0xfc00);
    int count=0;
    for (int k=N; k<2*N; k++) count += !!layers[k];
    assert(count > 1);
    puts("DSi to CTR to DSi: two layers and new stamp");
    return 0;
}
