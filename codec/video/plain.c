// SPDX-License-Identifier: MIT
#include "plain.h"
#include <libavutil/mem.h>

/* Brightness of a point, times 256; and the two colours out of the sums of four points. All levels (JPEG), so that nothing is
 * lost and grey stays grey. */
#define LIGHT(r,g,b) (77*(r)+150*(g)+29*(b))
static uint8_t near(int c) { return c < 0 ? 0 : c > 255 ? 255 : c; }

/* Two lines at a time; GET reads the point behind `p`. */
#define ROWS(SIZE, GET)                                                          \
    for (int y=0;y<h;y+=2) {                                                     \
        const uint8_t *p = from+y*(ptrdiff_t)pitch, *q = p+pitch;                \
        uint8_t *a = l+y*w, *b = a+w;                                            \
        for (int x=0;x<w;x+=2,p+=2*(SIZE),q+=2*(SIZE)) {                         \
            int R=0, G=0, B=0, r, g, c;                                          \
            GET(p) a[x] = LIGHT(r,g,c) >> 8; R += r, G += g, B += c;             \
            GET((p+(SIZE))) a[x+1] = LIGHT(r,g,c) >> 8; R += r, G += g, B += c;  \
            GET(q) b[x] = LIGHT(r,g,c) >> 8; R += r, G += g, B += c;             \
            GET((q+(SIZE))) b[x+1] = LIGHT(r,g,c) >> 8; R += r, G += g, B += c;  \
            int s = LIGHT(R,G,B) >> 8;                                           \
            *u++ = near(128+((B-s)*36 >> 8));                                    \
            *v++ = near(128+((R-s)*46 >> 8));                                    \
        }                                                                        \
    }
#define FIVE(x) ((x) << 3 | (x) >> 2)
#define GET555(p) { int n = (p)[0]|(p)[1]<<8; r = FIVE(n>>10&31), g = FIVE(n>>5&31), c = FIVE(n&31); }
#define GETB555(p) { int n = (p)[0]|(p)[1]<<8; c = FIVE(n>>10&31), g = FIVE(n>>5&31), r = FIVE(n&31); }
#define GET565(p) { int n = (p)[0]|(p)[1]<<8; r = FIVE(n>>11), g = (n>>5&63)<<2|(n>>9&3), c = FIVE(n&31); }
#define GETRGB(p) r = (p)[0], g = (p)[1], c = (p)[2];
#define GETBGR(p) c = (p)[0], g = (p)[1], r = (p)[2];

static void rgb(uint8_t *l, uint8_t *u, uint8_t *v, const uint8_t *from, int pitch, int w, int h, int format) {
    switch (format) {
    case AV_PIX_FMT_BGR555LE: ROWS(2,GETB555) break;
    case AV_PIX_FMT_RGB555LE: ROWS(2,GET555) break;
    case AV_PIX_FMT_RGB565LE: ROWS(2,GET565) break;
    case AV_PIX_FMT_RGB24: ROWS(3,GETRGB) break;
    case AV_PIX_FMT_BGR24: ROWS(3,GETBGR) break;
    case AV_PIX_FMT_BGRA: case AV_PIX_FMT_BGR0: ROWS(4,GETBGR) break;
    default: from++; ROWS(4,GETRGB) break;
    }
}
/* Palette: the sums for the 256 colours are made once. A word holds Y, and U and V with room for four of them. */
static void painted(FTPlain *s, uint8_t *l, uint8_t *u, uint8_t *v, const AVFrame *f, int w, int h) {
    if (!s->ready || memcmp(s->palette,f->data[1],1024)) {
        memcpy(s->palette,f->data[1],1024);
        for (int i=0;i<256;i++) {
            uint32_t c = s->palette[i];
            int r = c>>16&255, g = c>>8&255, b = c&255, y = LIGHT(r,g,b) >> 8;
            s->mixed[i] = y | near(128+((b-y)*144 >> 8)) << 10 | (uint32_t)near(128+((r-y)*183 >> 8)) << 20;
        }
        s->ready = 1;
    }
    const uint32_t *mixed = s->mixed;
    for (int y=0;y<h;y+=2) {
        const uint8_t *p = f->data[0]+y*(ptrdiff_t)f->linesize[0], *q = p+f->linesize[0];
        uint8_t *a = l+y*w, *b = a+w;
        for (int x=0;x<w;x+=2) {
            uint32_t m = mixed[p[x]], n = mixed[p[x+1]], o = mixed[q[x]], k = mixed[q[x+1]];
            a[x] = m, a[x+1] = n, b[x] = o, b[x+1] = k;
            m = (m & 0x3FCFFC00)+(n & 0x3FCFFC00)+(o & 0x3FCFFC00)+(k & 0x3FCFFC00);
            *u++ = m >> 12, *v++ = m >> 22;
        }
    }
}
int ftv_plain(FTPlain *s, AVFrame *f, FTPicture *p) {
    int w = f->width&~1, h = f->height&~1, cw = w/2, ch = h/2; /* what the screen takes */
    int apart = 0; /* the brightness is a plane already, only colour has to be made */
    int wide = 0, high = 0; /* halves of the width and the height of the picture that the planes of colour have */
    switch (f->format) {
    case AV_PIX_FMT_YUV420P: case AV_PIX_FMT_YUVJ420P: case AV_PIX_FMT_YUVA420P: return 0;
    case AV_PIX_FMT_YUV422P: case AV_PIX_FMT_YUVJ422P: case AV_PIX_FMT_YUVA422P: high = 1; break;
    case AV_PIX_FMT_YUV440P: case AV_PIX_FMT_YUVJ440P: wide = 1; break;
    case AV_PIX_FMT_YUV444P: case AV_PIX_FMT_YUVJ444P: case AV_PIX_FMT_YUVA444P: wide = high = 1; break;
    case AV_PIX_FMT_YUV411P: high = 1; /* fall through */
    case AV_PIX_FMT_YUV410P: wide = -1; apart = 1; break;
    case AV_PIX_FMT_GRAY8: apart = 1; break;
    case AV_PIX_FMT_PAL8: case AV_PIX_FMT_BGR555LE: case AV_PIX_FMT_RGB555LE: case AV_PIX_FMT_RGB565LE: case AV_PIX_FMT_RGB24: case AV_PIX_FMT_BGR24:
    case AV_PIX_FMT_ARGB: case AV_PIX_FMT_BGRA: case AV_PIX_FMT_0RGB: case AV_PIX_FMT_BGR0: case AV_PIX_FMT_GBRP: case AV_PIX_FMT_GBRAP:
        apart = -1; break;
    default: return -1;
    }
    if (!cw || !ch) return -1;
    p->plane[0] = f->data[0];
    p->stride[0] = f->linesize[0];
    if (!apart) { /* every second line of the colour goes, and of neighbours in a line the middle stays */
        if (wide && av_frame_make_writable(f) < 0) return -1;
        for (int i=1;i<3;i++) {
            p->plane[i] = f->data[i];
            p->stride[i] = f->linesize[i] << high;
            for (int y=0;wide && y<ch;y++) {
                uint8_t *line = f->data[i] + p->stride[i]*y;
                for (int x=0;x<cw;x++) line[x] = (line[2*x]+line[2*x+1]+1) >> 1;
            }
        }
        p->plane[0] = f->data[0];
        return 0;
    }
    int light = apart < 0 ? w*h : 0, need = light+2*cw*ch;
    if (s->size < need) {
        av_freep(&s->room);
        s->size = 0;
        if (!(s->room = av_malloc(need))) return -1;
        s->size = need;
    }
    uint8_t *u = s->room+light, *v = u+cw*ch;
    if (apart < 0) {
        if (f->format == AV_PIX_FMT_PAL8) painted(s,s->room,u,v,f,w,h);
        else if (f->format == AV_PIX_FMT_GBRP || f->format == AV_PIX_FMT_GBRAP) {
            for (int y=0;y<h;y++) {
                const uint8_t *g = f->data[0]+y*(ptrdiff_t)f->linesize[0], *b = f->data[1]+y*(ptrdiff_t)f->linesize[1], *r = f->data[2]+y*(ptrdiff_t)f->linesize[2];
                uint8_t *to = s->room+y*w;
                for (int x=0;x<w;x++) {
                    to[x] = LIGHT(r[x],g[x],b[x]) >> 8;
                    if ((x|y)&1) continue;
                    u[y/2*cw+x/2] = near(128+((b[x]-to[x])*144 >> 8));
                    v[y/2*cw+x/2] = near(128+((r[x]-to[x])*183 >> 8));
                }
            }
        } else rgb(s->room,u,v,f->data[0],f->linesize[0],w,h,f->format);
        p->plane[0] = s->room;
        p->stride[0] = w;
        p->full_range = 1;
    } else if (f->format == AV_PIX_FMT_GRAY8) {
        memset(u,128,2*cw*ch);
    } else {
        for (int i=1;i<3;i++) {
            uint8_t *to = i == 1 ? u : v;
            for (int y=0;y<ch;y++,to+=cw) {
                const uint8_t *line = f->data[i]+(ptrdiff_t)f->linesize[i]*FFMIN(high ? 2*y : y/2,AV_CEIL_RSHIFT(f->height,2*!high)-1);
                for (int x=0;x<cw;x++) to[x] = line[x/2];
            }
        }
    }
    p->plane[1] = u;
    p->plane[2] = v;
    p->stride[1] = p->stride[2] = cw;
    return 0;
}
