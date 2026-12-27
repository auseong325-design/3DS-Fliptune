// SPDX-License-Identifier: GPL-3.0-only
// Feed exact-length allocations. Half the trials keep intact packet lengths.
#include "dec.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned seed = 17;
static unsigned pick(unsigned n) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed % n;
}

static int32_t out[131073];

// More of the packet, or what is held back: at most a megabyte of it, a damaged one may claim anything.
static void rest(Dec *d, int end, int *rate) {
    for (int i=0; i<256; ++i) {
        out[2*4608]=12345678;
        int n=dec_more(d,end,out,4608,rate);
        if (n>4608 || out[2*4608]!=12345678) abort();
        if (n<=0) break;
    }
}

int main(int argc, char **argv) {
    const unsigned trials = argc>1 ? atoi(argv[1]) : 100000;
    unsigned h[8], size[256];
    uint8_t *packet[256];
    if (fread(h,4,8,stdin)!=8 || h[7]>1048576 || !h[4]) return 1;
    unsigned extra=(h[7]+3)&~3u;
    uint8_t *x=malloc(extra);
    if (fread(x,1,extra,stdin)!=extra) return 2;
    int err, rate=0;
    Dec *d=dec_open(h[1],h[2],h[3],x,h[7],&err);
    free(x);
    if (!d) return 3;
    unsigned count=h[4]>256?256:h[4];
    for (unsigned i=0; i<count; ++i) {
        if (!fread(&size[i],4,1,stdin) || !size[i] || size[i]>1048576) return 4;
        packet[i]=malloc(size[i]);
        if (fread(packet[i],1,size[i],stdin)!=size[i]) return 5;
    }
    unsigned errors=0;
    for (unsigned j=0; j<trials; ++j) {
        unsigned i=pick(count), n=size[i];
        if (j&1) n=1+pick(n);
        uint8_t *p=malloc(n);
        memcpy(p,packet[i],n);
        p[pick(n)] ^= 1u << pick(8);
        if ((j&3)==3) memset(p,pick(256),1+pick(n));
        int cap=(j%17) ? 65536 : 1;
        out[2*cap]=12345678;
        int result=dec_packet(d,p,n,out,cap,&rate);
        if (result>cap || out[2*cap]!=12345678) abort();
        errors+=result<0;
        free(p);
        if (h[1]>=DEC_TTA) rest(d,0,&rate);
        if (!(j%8)) {
            if (!(j%16)) rest(d,1,&rate);
            dec_flush(d);
        }
    }
    dec_close(d);
    for (unsigned i=0; i<count; ++i) free(packet[i]);
    printf("ID %u: %u mutations, %u errors returned\n",h[1],trials,errors);
}
