// SPDX-License-Identifier: GPL-3.0-only
// Host test. Link the DSi edition's actual writer, reader and inflater.
#include "pack.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

size_t music_inflate_work(void);
size_t music_inflate(void *, const uint8_t *, size_t, uint8_t *, size_t, bool);
static size_t expand(void *work, const uint8_t *src, size_t n, uint8_t *dst, size_t cap, bool z) {
    memset(work, 0, music_inflate_work());
    return music_inflate(work, src, n, dst, cap, z);
}
static bool put(void *f, const void *bytes, size_t n) {
    return fwrite(bytes, 1, n, f) == n;
}
enum { width = 256, height = 384, plane = width * height, picture = 41 * width + 12,
       writing = 225 * width + 57, seal = 342 * width + 221 };
static uint16_t px[plane], layers[plane * 2];
static uint8_t bytes[1536 * 1024], raw[plane * 5];
static pack_t pack;

int main(int argc, char **argv) {
    (void) argv;
    if (argc == 1) {
        layers[picture] = 0x83e0;
        layers[writing] = 0x8001;
        layers[plane + seal] = 0x801f;
        for (int i = 0; i < plane; i++)
            px[i] = layers[plane + i] ? layers[plane + i] : (layers[i] ? layers[i] : 0xffff);
        png_page_t page = {.w = width, .h = height, .px = px, .count = 2, .active = 0, .paper = 1,
                           .layer = {layers, layers + plane}};
        FILE *f = fopen("dsi.png", "wb");
        assert(f && png_write(&pack, &page, put, f, NULL) && fclose(f) == 0);
        return 0;
    }
    png_info_t info;
    assert(music_inflate_work() <= sizeof(pack));
    for (int pass = 0; pass < 2; pass++) {
        FILE *f = fopen("ctr.png", "rb");
        assert(f);
        size_t n = fread(bytes, 1, sizeof(bytes), f);
        fclose(f);
        assert(png_info(bytes, n, &info) && info.w == width && info.h == height && info.layers == 2);
        assert(info.paper == 1 && info.active == 0 && png_find_thumb(bytes, n));
        if (!pass) {
            assert(png_raw_bytes(&info) <= sizeof(raw));
            assert(png_read(bytes, n, &info, expand, &pack, raw, px));
            assert(px[picture] == 0x83e0 && px[writing] == 0x8001 && px[seal] == 0x801f);
        } else {
            assert(png_read_layers(bytes, n, &info, expand, &pack, layers));
            assert(layers[picture] == 0x83e0 && layers[writing] == 0x8001 && layers[plane + seal] == 0x801f);
        }
    }
    puts("DSi -> 3DS diary -> DSi: two planes, paper, thumbnail, flat picture OK");
    return 0;
}
