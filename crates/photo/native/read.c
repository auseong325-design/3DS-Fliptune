// SPDX-License-Identifier: MIT
#define WUFFS_IMPLEMENTATION
#define WUFFS_CONFIG__STATIC_FUNCTIONS
#define WUFFS_CONFIG__AVOID_CPU_ARCH
#define WUFFS_CONFIG__MODULES
#define WUFFS_CONFIG__MODULE__BASE
#define WUFFS_CONFIG__MODULE__GIF
#define WUFFS_CONFIG__MODULE__LZW
#define WUFFS_CONFIG__MODULE__PNG
#define WUFFS_CONFIG__MODULE__ADLER32
#define WUFFS_CONFIG__MODULE__CRC32
#define WUFFS_CONFIG__MODULE__DEFLATE
#define WUFFS_CONFIG__MODULE__ZLIB
#define WUFFS_CONFIG__MODULE__VP8
#define WUFFS_CONFIG__MODULE__WEBP
#include "wuffs.inc"

typedef struct {
    wuffs_base__frame_config frame;
    wuffs_base__image_config image;
    uint64_t offset;
    uint32_t stage;
    uint64_t decoder[];
} Photo;

static size_t size_for(unsigned kind) {
    switch(kind) {
        case 1: return sizeof(wuffs_gif__decoder);
        case 2: return sizeof(wuffs_png__decoder);
        default: return sizeof(wuffs_webp__decoder);
    }
}
size_t ft_photo_size(unsigned kind) {
    return sizeof(Photo) + size_for(kind);
}

// 0 more input, 1 allocate work, 2 frame header, 3 frame, 4 end.
int ft_photo_decode(Photo *p, unsigned kind, uint8_t *src, size_t n, int closed, uint32_t *info,
                    uint8_t *dest, size_t capacity, uint8_t *work, size_t len) {
    wuffs_base__image_decoder *d = (void *)p->decoder;
    wuffs_base__io_buffer input = {.data = wuffs_base__make_slice_u8(src,n),
                                    .meta = {.wi=n, .pos=p->offset, .closed=closed}};
    wuffs_base__status s;
    if (!p->stage) {
        #define INIT(codec) wuffs_##codec##__decoder__initialize((void *)d,size_for(kind),WUFFS_VERSION,0)
        if (kind==1) s=INIT(gif);
        else if (kind==2) s=INIT(png);
        else s=INIT(webp);
        #undef INIT
        if (s.repr) return -1;
        p->stage=1;
    }
    if (p->stage==1) {
        s=wuffs_base__image_decoder__decode_image_config(d,&p->image,&input);
    } else if (p->stage==2) {
        s=wuffs_base__image_decoder__decode_frame_config(d,&p->frame,&input);
    } else {
        wuffs_base__pixel_config cfg;
        wuffs_base__pixel_buffer buf;
        wuffs_base__pixel_config__set(&cfg,WUFFS_BASE__PIXEL_FORMAT__BGRA_NONPREMUL,
                WUFFS_BASE__PIXEL_SUBSAMPLING__NONE,info[1],info[2]);
        if (wuffs_base__pixel_buffer__set_from_slice(&buf,&cfg,wuffs_base__make_slice_u8(dest,capacity)).repr)
            return -1;
        unsigned blend=wuffs_base__frame_config__overwrite_instead_of_blend(&p->frame)
            ? WUFFS_BASE__PIXEL_BLEND__SRC : WUFFS_BASE__PIXEL_BLEND__SRC_OVER;
        s=wuffs_base__image_decoder__decode_frame(d,&buf,&input,blend,wuffs_base__make_slice_u8(work,len),NULL);
    }
    info[0]=input.meta.ri;
    p->offset+=input.meta.ri;
    if (s.repr==wuffs_base__suspension__short_read) return closed ? -1 : 0;
    if (s.repr==wuffs_base__note__end_of_data) return 4;
    if (s.repr) return -1;
    if (p->stage==1) {
        info[1]=wuffs_base__pixel_config__width(&p->image.pixcfg);
        info[2]=wuffs_base__pixel_config__height(&p->image.pixcfg);
        uint64_t need=wuffs_base__image_decoder__workbuf_len(d).min_incl;
        if (need>UINT32_MAX) return -1;
        info[3]=(uint32_t)need;
        p->stage=2;
        return 1;
    }
    if (p->stage==2) {
        wuffs_base__rect_ie_u32 r=wuffs_base__frame_config__bounds(&p->frame);
        info[4]=r.min_incl_x; info[5]=r.min_incl_y;
        info[6]=r.max_excl_x; info[7]=r.max_excl_y;
        info[8]=wuffs_base__frame_config__disposal(&p->frame);
        info[9]=wuffs_base__frame_config__duration(&p->frame)/(WUFFS_BASE__FLICKS_PER_SECOND/1000);
        info[10]=wuffs_base__image_decoder__num_animation_loops(d);
        p->stage=3;
        return 2;
    }
    p->stage=2;
    return 3;
}
