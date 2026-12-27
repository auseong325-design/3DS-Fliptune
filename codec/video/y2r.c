// SPDX-License-Identifier: MIT
#include <3ds.h>
#include <string.h>
#include "hw.h"

static u8 *planes;
static void *target;
static size_t size;
static bool active;
static int columns, rows;
static u64 end;
/* A picture takes a few milliseconds. */
enum { LONGEST_MS=200 };
/* Every plane begins at a border of 128 bytes, as whatever a chip reads. */
#define WHOLE(n) (((n)+127)&~(size_t)127)

int ftv_y2r_open(int w,int h) {
    if (planes || w<2 || h<2 || w>1024 || h>512) return -1;
    bool there=false;
    if (R_SUCCEEDED(srvIsServiceRegistered(&there,"y2r:u")) && !there) return -1;
    /* a no at once and not a wait; the film before may have closed it just now */
    Result rc=0;
    srvSetBlockingPolicy(true);
    for (int i=0;i<200 && (u32)(rc=y2rInit())==0xD0401834;i++) svcSleepThread(1000000);
    srvSetBlockingPolicy(false);
    if (rc) return -1;
    columns=(w+7)&~7;
    rows=(h+7)&~7;
    planes=linearMemAlign(WHOLE(columns*rows)+2*WHOLE(columns*rows/4),128);
    if (!planes) {y2rExit();return -1;}
    return 0;
}

int ftv_y2r_close(void) {
    if (!planes) return 0;
    if (active) {
        bool busy=true;
        if (Y2RU_StopConversion() || Y2RU_IsBusyConversion(&busy) || busy) return -1;
    }
    y2rExit();
    linearFree(planes);
    planes=NULL;
    active=false;
    return 0;
}

int ftv_y2r_poll(void) {
    if (!active) return -1;
    bool busy=true;
    if (Y2RU_IsBusyConversion(&busy)) return -1;
    if (busy) return svcGetSystemTick()<end ? 0 : -1;
    bool done=false;
    if (Y2RU_IsDoneReceiving(&done)) return -1;
    if (!done) return svcGetSystemTick()<end ? 0 : -1;
    if (GSPGPU_InvalidateDataCache(target,size)) return -1;
    active=false;
    return 1;
}

int ftv_y2r_send(const FTPicture *pic,void *dst,int pitch,size_t cap) {
    if (!planes || active || !pic || !dst || ((uintptr_t)dst&127)) return -1;
    int w=pic->width,h=pic->height;
    int x=(w+7)&~7,y=(h+7)&~7;
    if (w<2 || h<2 || x>columns || y>rows || pitch<x || pitch>1024 || (pitch&(pitch-1)) || cap<(size_t)pitch*y*2) return -1;
    int n=x*y;
    u8 *plane[3]={planes,planes+WHOLE(n),planes+WHOLE(n)+WHOLE(n/4)};
    for (int i=0;i<3;i++) {
        u8 *p=plane[i];
        int shift=i!=0;
        int width=(w+shift)>>shift, height=(h+shift)>>shift, stride=x>>shift;
        if (!pic->plane[i] || pic->stride[i]<width || pic->stride[i]>8192) return -1;
        for (int j=0;j<(y>>shift);j++) {
            memcpy(p,pic->plane[i]+(j<height?j:height-1)*pic->stride[i],width);
            memset(p+width,p[width-1],stride-width);
            p+=stride;
        }
    }
    Y2RU_ConversionParams params={
        .input_format=INPUT_YUV420_INDIV_8,.output_format=OUTPUT_RGB_16_565,
        .rotation=ROTATION_NONE,.block_alignment=BLOCK_8_BY_8,
        .input_line_width=x,.input_lines=y,
        .standard_coefficient=(pic->bt709?1:0)+(pic->full_range?0:2),.alpha=255
    };
    target=dst;
    size=pitch*y*2;
    /* Stage once; Y2R advances by eight lines per tiled output unit. */
    if (GSPGPU_FlushDataCache(planes,WHOLE(n)+2*WHOLE(n/4)) || GSPGPU_FlushDataCache(dst,size) ||
        Y2RU_SetConversionParams(&params) ||
        Y2RU_SetSendingY(plane[0],n,x*8,0) ||
        Y2RU_SetSendingU(plane[1],n/4,x*2,0) ||
        Y2RU_SetSendingV(plane[2],n/4,x*2,0) ||
        Y2RU_SetReceiving(dst,n*2,x*16,(pitch-x)*16)) return -1;
    active=true;
    end=svcGetSystemTick()+(u64)LONGEST_MS*(SYSCLOCK_ARM11/1000);
    return Y2RU_StartConversion() ? -1 : 0;
}
