// SPDX-License-Identifier: GPL-3.0-only
// Standalone bridge to compare ARM11 output and count instructions with codec/count.c.
// Input LE words [codec, rate, channels, us, hr, samples/unit, units], then [byte count, bytes].
// Output stereo S32LE followed by the touched stack size and status. Non-musical vectors only.
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern size_t ft_lc3_size(int,int,int,int);
extern int ft_lc3_init(void *,size_t,int,int,int,int);
extern int ft_lc3_decode(void *,const uint8_t *,size_t,int32_t *,size_t);
extern int ft_wvc_decode(void *,size_t,const uint8_t *,size_t,int,int32_t *,size_t);
#ifdef __arm__
static int io(int fd, void *p, unsigned n) {
    register int a asm("r0") = fd;
    register void *b asm("r1") = p;
    register unsigned c asm("r2") = n;
    register int op asm("r7") = fd ? 4 : 3;
    asm volatile("svc 0" : "+r"(a) : "r"(b),"r"(c),"r"(op) : "memory","cc");
    return a;
}
asm(".arm\n.global _start\n_start:\n bl main\n mov r7,#1\n svc 0\n");
#else
static int io(int fd, void *p, unsigned n) {
    return fd ? (int)fwrite(p,1,n,stdout) : (int)fread(p,1,n,stdin);
}
#endif
static int transfer(int fd, void *p, unsigned n) {
    while (n) {
        int got = io(fd,p,n);
        if (got <= 0) return 0;
        n -= (unsigned)got;
        p = (uint8_t *)p+got;
    }
    return 1;
}
#ifdef FT_BENCH_XAAC
extern int ft_xaac_init(void *,size_t,const uint8_t *,size_t,uint32_t,uint32_t,uint32_t);
extern int ft_xaac_frame(void *,const uint8_t *,size_t,int32_t *,size_t);
static uint64_t mem[(10u<<20)/8];
#else
static uint64_t mem[(3u<<20)/8];
#endif
static uint8_t packet[2u<<20];
static int32_t out[2*192000];
__attribute__((noinline)) static int play(void) {
    uint32_t h[7];
    if (!transfer(0,h,sizeof h)) return 1;
    const unsigned rate=h[1], ch=h[2], us=h[3], hr=h[4], per=h[5];
    if (h[0] == 1) {
        size_t bytes = ft_lc3_size(hr,us,rate,ch);
        if (!bytes || bytes>sizeof mem || ft_lc3_init(mem,bytes,hr,us,rate,ch)!=(int)per) return 2;
#ifdef FT_BENCH_XAAC
    } else if (h[0] == 3) {
        if (us > 2048 || !transfer(0,packet,us)
            || !ft_xaac_init(mem,sizeof mem,packet,us,rate,ch,per)) return 7;
#endif
    } else if (h[0] != 2) return 3;
    for (unsigned i=0;i<h[6];i++) {
        uint32_t n;
        if (!transfer(0,&n,4) || n>sizeof packet || !transfer(0,packet,n)) return 4;
        int k =
#ifdef FT_BENCH_XAAC
                h[0]==3 ? ft_xaac_frame(mem,packet,n,out,192000) :
#endif
                h[0]==1 ? ft_lc3_decode(mem,packet,n,out,192000)
                         : ft_wvc_decode(mem,3u<<20,packet,n,ch,out,192000);
        if (k<=0 || k>192000 || !transfer(1,out,(unsigned)k*8)) return 5;
    }
    return 0;
}
int main(void) {
    uint32_t stats[2] = {0,0};
#ifdef __arm__
    uintptr_t sp;
    asm volatile("mov %0, sp":"=r"(sp));
    volatile uint32_t *lo = (uint32_t *)(sp-(256<<10));
    for (unsigned n=0; n<(256<<10)/4; ++n) lo[n]=0x81513f27;
#endif
    stats[1]=play();
#ifdef __arm__
    while ((uintptr_t)lo<sp && *lo==0x81513f27) ++lo;
    stats[0]=sp-(uintptr_t)lo;
#endif
    return transfer(1,stats,sizeof stats) ? stats[1] : 6;
}
