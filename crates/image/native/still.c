// SPDX-License-Identifier: MIT
#include "openjpeg.h"
#include <stdint.h>
#include <string.h>

// One synchronous call under the Rust guard. No thread pool, no retained pointers.
// Track every allocation, even when a partially constructed codec cannot be closed.
typedef struct Block {
    struct Block *prev, *next;
    size_t length;
} Block;
enum { PREFIX = 32 };
_Static_assert(sizeof(Block) <= PREFIX, "block header");
static Block *first;
static size_t room;
static int shortfall;
extern void *ft_image_alloc(size_t);
extern void ft_image_free(void *, size_t);

void *opj_malloc(size_t n) {
    if (!n) return NULL;
    if (n > room || room - n < PREFIX) { shortfall = 1; return NULL; }
    Block *b = ft_image_alloc(n + PREFIX);
    if (!b) { shortfall = 1; return NULL; }
    room -= n + PREFIX;
    b->length = n;
    b->prev = NULL;
    b->next = first;
    if (first) first->prev = b;
    first = b;
    return (uint8_t *)b + PREFIX;
}
void opj_free(void *p) {
    if (!p) return;
    Block *b = (Block *)((uint8_t *)p - PREFIX);
    if (b->prev) b->prev->next = b->next;
    else first = b->next;
    if (b->next) b->next->prev = b->prev;
    room += b->length + PREFIX;
    ft_image_free(b, b->length + PREFIX);
}
void *opj_calloc(size_t count, size_t n) {
    if (!n || count > SIZE_MAX / n) return NULL;
    void *p = opj_malloc(count*n);
    return p ? memset(p,0,count*n) : NULL;
}
void *opj_realloc(void *p, size_t n) {
    if (!p) return opj_malloc(n);
    size_t old = ((Block *)((uint8_t *)p - PREFIX))->length;
    if (n <= old) return p;
    void *q = opj_malloc(n);
    if (q) { memcpy(q,p,old); opj_free(p); }
    return q;
}
void *opj_aligned_malloc(size_t n) { return opj_malloc(n); }
void *opj_aligned_32_malloc(size_t n) { return opj_malloc(n); }
void *opj_aligned_realloc(void *p,size_t n) { return opj_realloc(p,n); }
void *opj_aligned_32_realloc(void *p,size_t n) { return opj_realloc(p,n); }
void opj_aligned_free(void *p) { opj_free(p); }

typedef struct { const uint8_t *src; size_t n,pos; } Reader;
static size_t pull(void *p, size_t n, void *arg) {
    Reader *r = arg;
    if (n > r->n-r->pos) n = r->n-r->pos;
    if (!n) return (size_t)-1;
    memcpy(p,r->src+r->pos,n);
    r->pos += n;
    return n;
}
static OPJ_OFF_T skip(OPJ_OFF_T n, void *arg) {
    Reader *r = arg;
    if (n < 0 || (uint64_t)n > r->n-r->pos) return -1;
    r->pos += (size_t)n;
    return n;
}
static OPJ_BOOL seek(OPJ_OFF_T n, void *arg) {
    Reader *r = arg;
    if (n < 0 || (uint64_t)n > r->n) return OPJ_FALSE;
    r->pos = (size_t)n;
    return OPJ_TRUE;
}
static unsigned sample(opj_image_comp_t *c, size_t pos) {
    int v = c->data[pos];
    unsigned bits = c->prec;
    if (c->sgnd) v += 1 << (bits-1);
    if (v < 0) return 0;
    if ((unsigned)v >= (1u << bits)) return 255;
    return bits >= 8 ? (unsigned)v >> (bits-8) : (unsigned)v*255 / ((1u<<bits)-1);
}

int ft_j2k(const uint8_t *data, size_t n, uint8_t *rgb, size_t w, size_t h, unsigned reduce, size_t limit) {
    room = limit;
    shortfall = 0;
    Reader r = {data,n,0};
    int ok = 0;
    opj_codec_t *codec = opj_create_decompress(OPJ_CODEC_J2K);
    opj_stream_t *stream = opj_stream_create(8192, OPJ_TRUE);
    opj_image_t *im = NULL;
    opj_dparameters_t params;
    if (!codec || !stream) goto end;
    opj_stream_set_user_data(stream,&r,NULL);
    opj_stream_set_user_data_length(stream,n);
    opj_stream_set_read_function(stream,pull);
    opj_stream_set_skip_function(stream,skip);
    opj_stream_set_seek_function(stream,seek);
    opj_set_default_decoder_parameters(&params);
    params.cp_reduce = reduce;
    if (!opj_setup_decoder(codec,&params) || !opj_read_header(stream,codec,&im) || !im ||
        im->numcomps < 1 || im->numcomps > 4 || !opj_decode(codec,stream,im)) goto end;
    for (unsigned k=0; k<im->numcomps; ++k) {
        opj_image_comp_t *c = &im->comps[k];
        if (!c->data || !c->prec || c->prec > 16 || c->w != w || c->h != h) goto end;
    }
    for (size_t j=0; j<w*h; ++j) {
        unsigned alpha = im->numcomps%2 ? 255 : sample(&im->comps[im->numcomps-1],j);
        for (unsigned k=0; k<3; ++k) {
            unsigned v = sample(&im->comps[im->numcomps<3 ? 0 : k],j);
            *rgb++ = 255 - ((255-v)*alpha + 127)/255;
        }
    }
    ok = 1;
end:
    opj_image_destroy(im);
    opj_stream_destroy(stream);
    opj_destroy_codec(codec);
    while (first) opj_free((uint8_t *)first + PREFIX);
    return ok ? 1 : shortfall ? -1 : 0;
}
