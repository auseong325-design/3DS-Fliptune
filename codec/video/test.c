// SPDX-License-Identifier: MIT
#include "video.h"
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include "test_io.h"

static unsigned char buf[1048576];
int main(void) {
    unsigned h[4], len, count=0;
#ifdef __arm__
    const int loose=1;
#else
    /* old files have damaged pictures, which FFmpeg steps over, and pictures with odd sizes, which lose their last line */
    const int loose=getenv("FTV_LOOSE")!=NULL;
#endif
    transfer(0,h,16);
    if (h[3]>65536) return 1;
    transfer(0,buf,h[3]);
    const unsigned half=h[0]>>16&1;
    FTVideo *v=ftv_open(h[0],h[1],h[2],buf,h[3]);
    if (!v) return 2;
    while (1) {
        int64_t pts=0;
        int n=io(0,&len,4);
        if (!n) len=0;
        else if (n!=4 || !len || len>sizeof buf) return 3;
        if (len) {
            transfer(0,&pts,8);
            transfer(0,buf,len);
        }
#ifdef __SANITIZE_ADDRESS__
        if (!count && len && getenv("FTV_DAMAGE")) {
            FTPicture scratch;
            if (ftv_send(v,buf,-1,pts)>=0 || ftv_send(v,NULL,2,pts)>=0) abort();
            for (int k=0;k<8;k++) {
                unsigned j=(k*173u)%len;
                buf[j]^=1u<<k;
                ftv_skip(v,k%3,k%3);
                ftv_send(v,buf,len/(1+k%2),pts);
                ftv_receive(v,&scratch);
                ftv_flush(v);
                buf[j]^=1u<<k;
            }
            ftv_close(v);
            v=ftv_open(h[0],h[1],h[2],NULL,0);
            ftv_close(v);
            return 0;
        }
#endif
        int took=ftv_send(v,len?buf:NULL,len,pts);
        if (took!=1 && !loose) { ftv_close(v); return 4; }
        if (took<0) fprintf(stderr,"refused %d\n",took);
        FTPicture p;
        int rc;
        while ((rc=ftv_receive(v,&p))>0) {
            if (!loose && (p.width!=(int)h[1] || p.height!=(int)h[2])) {ftv_close(v);return 5;}
            if (loose && (p.width>>1!=(int)((h[1]+half)>>half)>>1 || p.height>>1!=(int)((h[2]+half)>>half)>>1)) {ftv_close(v);return 5;}
#ifndef __arm__
            for (int i=0;i<3;i++)
                for (int y=0;y<(p.height>>(i!=0));y++)
                    transfer(1,(void *)(p.plane[i]+p.stride[i]*y),p.width>>(i!=0));
#endif
            count++;
        }
        if (rc<0 && !loose) { ftv_close(v); return 6; }
        if (!len) break;
    }
    ftv_flush(v);
    ftv_close(v);
#ifdef __arm__
    transfer(1,&count,4);
    transfer(1,&peak,4);
#endif
    return 0;
}
