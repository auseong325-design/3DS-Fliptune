// SPDX-License-Identifier: MIT
#include "dav1d/dav1d.h"
#ifndef CONFIG_16BPC
#define CONFIG_16BPC 0
#endif
#include "room.h"

static void release(const uint8_t *data, void *cookie) {}
static int clip(int n) { return n < 0 ? 0 : n > 255 ? 255 : n; }

static inline int sample(const uint8_t *row,unsigned col,int shift) {
#if CONFIG_16BPC
    if (shift) {
        unsigned v=((const uint16_t *)row)[col];
        return clip((v+(1u<<(shift-1)))>>shift);
    }
#endif
    return row[col];
}

// Centre-sited 4:2:0 and 4:2:2. Extend the outer chroma samples at the edges.
static inline int chroma(const uint8_t *row,const uint8_t *other,unsigned x,unsigned width,int shift) {
    unsigned i=x>>1;
    unsigned j=(x&1) ? (i+1<width ? i+1 : i) : (i ? i-1 : 0);
    int a=3*sample(row,i,shift)+sample(row,j,shift);
    int b=3*sample(other,i,shift)+sample(other,j,shift);
    return (3*a+b+8)>>4;
}

// x,y are the first samples within this tile. out points at their destination.
int ft_av1(const uint8_t *data, size_t size, size_t limit, uint8_t *out, const unsigned *a) {
    unsigned w=a[0], h=a[1], x=a[2], y=a[3], cols=a[4], rows=a[5], pitch=a[6], d=a[7];
    switch (setjmp(ft_stop)) {
    case 0: break;
    case 3: return ft_leave(-2);
    default: return ft_leave(-1);
    }
    ft_room(limit);
    Dav1dSettings s;
    dav1d_default_settings(&s);
    s.apply_grain = 0;
    s.n_threads = 1;
    s.frame_size_limit = w*h;
    Dav1dContext *c = NULL;
    Dav1dData in = {0};
    Dav1dPicture p = {0};
    if (dav1d_open(&c,&s) < 0 || dav1d_data_wrap(&in,data,size,release,NULL) < 0 ||
        dav1d_send_data(c,&in) < 0 || dav1d_get_picture(c,&p) < 0 ||
        p.p.w != w || p.p.h != h || (p.p.bpc != 8 && (!CONFIG_16BPC || (p.p.bpc != 10 && p.p.bpc != 12)))) return ft_leave(0);
    int shift=p.p.bpc-8;
    int mono = p.p.layout == DAV1D_PIXEL_LAYOUT_I400;
    int sx = p.p.layout != DAV1D_PIXEL_LAYOUT_I444, sy = p.p.layout == DAV1D_PIXEL_LAYOUT_I420;
    int mc = a[9] == 256 ? (int)p.seq_hdr->mtrx : (int)a[9];
    int full = a[8] || a[10] == 2 ? p.seq_hdr->color_range : a[10];
    int rv=22970,gu=5638,gv=11700,bu=29032;
    if (mc==1) {rv=25802;gu=3069;gv=7670;bu=30402;}
    if (mc==9) {rv=24160;gu=2696;gv=9361;bu=30825;}
    if (!full) {rv=rv*255/224;gu=gu*255/224;gv=gv*255/224;bu=bu*255/224;}
    for (unsigned j=0; j<rows; j++,y+=d) {
        ft_poll();
        const uint8_t *l = (uint8_t *)p.data[0]+y*p.stride[0];
        const uint8_t *u = mono ? NULL : (uint8_t *)p.data[1]+(y>>sy)*p.stride[1];
        const uint8_t *v = mono ? NULL : (uint8_t *)p.data[2]+(y>>sy)*p.stride[1];
        ptrdiff_t delta=0;
        if (sy && !mono) {
            if (y&1) { if ((y>>1)+1 < (h+1)/2) delta=p.stride[1]; }
            else if (y) delta=-p.stride[1];
        }
        for (unsigned i=0,k=x; i<cols; i++,k+=d) {
            uint8_t *q=out+4*(j*pitch+i);
            int value=sample(l,k,shift);
            int yy=(full ? value*16384 : (value-16)*19077)+8192;
            if (a[8]) {q[3]=clip(yy>>14);continue;}
            int cb=0,cr=0;
            if (!mono && sx) {
                cb=chroma(u,u+delta,k,(w+1)/2,shift)-128;
                cr=chroma(v,v+delta,k,(w+1)/2,shift)-128;
            } else if (!mono) {
                cb=sample(u,k,shift)-128;
                cr=sample(v,k,shift)-128;
            }
            if (!mc && !mono) {q[0]=cr+128;q[1]=value;q[2]=cb+128;}
            else {
                q[0]=clip((yy+rv*cr)>>14);
                q[1]=clip((yy-gu*cb-gv*cr)>>14);
                q[2]=clip((yy+bu*cb)>>14);
            }
        }
    }
    return ft_leave(1);
}
