// SPDX-License-Identifier: MIT
#include "room.h"
#include <stdint.h>
#include <math.h>
#include <errno.h>
// The source reads memory. It cannot set an OS file error.
#undef errno
static int source_error;
#define errno source_error

static int ft_dc, ft_w, ft_h;
static unsigned symbols, ft_offset, ft_sequence;
static uint8_t *target, *srgb;
#define J40_MALLOC ft_malloc
#define J40_CALLOC ft_calloc
#define J40_REALLOC ft_realloc
#define J40_FREE ft_free
#define J40_CONFIRM_THAT_THIS_IS_EXPERIMENTAL_AND_POTENTIALLY_UNSAFE
#define J40_IMPLEMENTATION
#include "j40.h"

static int byte(float x) { return !(x>0) ? 0 : x>=255 ? 255 : (int)(x+.5f); }
static void ft_draw(j40__st *st,const j40__lf_group_st *gg,j40__plane *dc,float **samples) {
    const j40__image_st *im=st->image;
    const j40__frame_st *f=st->frame;
    float kx=f->base_corr_x+f->x_factor_lf*f->inv_colour_factor;
    float kb=f->base_corr_b+f->b_factor_lf*f->inv_colour_factor;
    float bias[3];
    for (int k=0;k<3;k++) bias[k]=cbrtf(im->opsin_bias[k]);
    int d=dc?8:1, pitch=(ft_w+d-1)/d;
    int w=dc?gg->width8:gg->width, h=dc?gg->height8:gg->height;
    int x0=gg->left/d,y0=gg->top/d;
    J40__ASSERT(x0>=0 && y0>=0 && w<=pitch-x0 && h<=(ft_h+d-1)/d-y0);
    for (int y=0;y<h;y++) {
        ft_poll();
        uint8_t *row=target+4*((y+y0)*pitch+x0);
        float *v[3];
        for (int k=0;k<3;k++) v[k]=dc?J40__F32_PIXELS(&dc[k],y):samples[k]+y*w;
        for (int x=0;x<w;x++) {
            float a=v[0][x],b=v[1][x],c=v[2][x];
            if (dc) { a+=kx*b; c+=kb*b; }
            uint8_t *p=row+4*x;
            if (f->do_ycbcr) {
                p[0]=byte(128+255*(b+1.402f*c));
                p[1]=byte(128+255*(b-.344136f*a-.714136f*c));
                p[2]=byte(128+255*(b+1.772f*a));
                continue;
            }
            float linear[3]={b+a,b-a,c};
            for (int k=0;k<3;k++) {
                float t=linear[k]-bias[k];
                linear[k]=(t*t*t+im->opsin_bias[k])*(255.f/im->intensity_target);
            }
            for (int k=0;k<3;k++) {
                const float *m=im->opsin_inv_mat[k];
                float t=linear[0]*m[0]+linear[1]*m[1]+linear[2]*m[2];
                p[k]=!(t>0)?0:t>=1?255:srgb[(int)(t*4096+.5f)];
            }
        }
    }
}

// Read the first full canvas. The caller has checked w*h and allocated RGBA.
static int first(const uint8_t *data,size_t size,unsigned *info,uint8_t *profile) {
    j40__inner *in=ft_calloc(1,sizeof(*in));
    j40__st st;
    j40__init_state(&st,in);
    if (j40__init_memory_source(&st,(uint8_t *)data,size,NULL,&in->source)) return 0;
    srgb=ft_malloc(4097);
    for (int i=0;i<=4096;i++) {
        float v=i/4096.f;
        srgb[i]=byte(255*(v<=.0031308f ? 12.92f*v : 1.055f*powf(v,1.f/2.4f)-.055f));
    }
    j40_err err=j40__advance(in,J40__ORIGIN_next_frame);
    if (err) return err==J40__4("nodc") ? -1 : 0;
    if (ft_dc) return 1;
    j40__image_st *im=&in->image;
    j40__frame_st *f=&in->frame;
    if (ft_sequence) {
        if (!im->anim_tps_num || !im->anim_tps_denom || !f->duration ||
            f->blend_info.mode!=J40__BLEND_REPLACE || in->toc.end_codeoff<=ft_offset ||
            in->toc.end_codeoff>=UINT32_MAX) return 0;
        for (int k=0;k<im->num_extra_channels;k++)
            if (f->ec_blend_info && f->ec_blend_info[k].mode!=J40__BLEND_REPLACE) return 0;
        info[4]=f->is_last?UINT32_MAX:(uint32_t)in->toc.end_codeoff;
        uint64_t ms=(uint64_t)f->duration*1000*im->anim_tps_denom/im->anim_tps_num;
        info[5]=ms>UINT32_MAX?UINT32_MAX:(unsigned)ms;
        info[6]=im->anim_nloops;
    }
    int colors=f->is_modular ? (im->cspace==J40__CS_GREY?1:3) : 0;
    if (f->gmodular.num_channels!=colors+im->num_extra_channels ||
        (colors && (im->xyb_encoded || f->do_ycbcr))) return 0;
    if (colors) {
        if (im->icc && im->encoded_size <= 65536) {
            info[0]=im->iccsize;
            info[1]=im->encoded_size;
            memcpy(profile,im->icc,im->encoded_size);
        } else if (!im->want_icc) {
            float red=im->cpoints[J40__CHROMA_RED][0], green=im->cpoints[J40__CHROMA_GREEN][0];
            info[2]=fabsf(red-.680f)<.001f ? 12 : fabsf(red-.708f)<.001f ? 9 :
                fabsf(green-.210f)<.001f ? 255 : 1;
            info[3]=im->gamma_or_tf<0 ? (unsigned)-im->gamma_or_tf : 13;
        }
    }
    for (int k=0;k<f->gmodular.num_channels;k++) {
        j40__plane *channel=&f->gmodular.channel[k];
        if (channel->width!=ft_w || channel->height!=ft_h || channel->type!=J40__PLANE_I16) return 0;
        int bits=im->bpp,dest=k;
        if (k>=colors) {
            j40__ec_info *extra=&im->ec_info[k-colors];
            if (extra->type!=J40__EC_ALPHA) continue;
            if (extra->data.alpha_associated || extra->exp_bits) return 0;
            bits=extra->bpp;
            dest=3;
        }
        if (bits<1 || bits>15) return 0;
        int max=(1<<bits)-1;
        for (int y=0;y<ft_h;y++) {
            ft_poll();
            int16_t *row=J40__I16_PIXELS(channel,y);
            for (int x=0;x<ft_w;x++) {
                uint8_t *q=target+4*(y*ft_w+x);
                q[dest]=j40__min32(max,j40__max32(0,row[x]))*255u/max;
                if (!dest && colors==1) q[1]=q[2]=q[0];
            }
        }
    }
    return 1;
}
int ft_jxl(const uint8_t *data,size_t size,size_t limit,uint8_t *out,const unsigned *args,unsigned *info,uint8_t *profile) {
    switch (setjmp(ft_stop)) {
    case 0: break;
    case 1: return ft_leave(-1);
    case 3: return ft_leave(-2);
    default: return ft_leave(0);
    }
    ft_room(limit);
    ft_w=args[0]; ft_h=args[1];ft_dc=args[2]; target=out; ft_offset=args[3]; ft_sequence=args[4];
    int status=first(data,size,info,profile);
    target=srgb=NULL;
    return ft_leave(status);
}
