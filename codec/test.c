/* One FPK1 file on stdin, PCM followed by three u32 counters on stdout. */
#include "dec.h"
#include <string.h>
#include <stdlib.h>
#include <stdio.h>

#ifdef __arm__
static unsigned char heap[8<<20] __attribute__((aligned(4096)));
static unsigned used, peak;
void *_sbrk_r(struct _reent *unused, int delta) {
    if (used + delta > sizeof(heap)) return (void *)-1;
    void *p = heap + used;
    used += delta;
    if (used > peak) peak = used;
    return p;
}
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
static unsigned peak;
static int io(int fd, void *p, unsigned n) {
    return fd ? fwrite(p,1,n,stdout) : fread(p,1,n,stdin);
}
#endif

static void transfer(int fd, void *p, unsigned n) {
    while (n) {
        int k = io(fd,p,n);
        if (k <= 0) abort();
        p = (char *)p + k;
        n -= k;
    }
}

// The 192 kHz TTA test needs one full 256/245 second block per channel.
// This is the standalone test executable, not the player output buffer.
enum { CAP = 192000 * 256 / 245 };
static int32_t out[2*CAP + 1];
static uint8_t buf[1<<20];
static uint32_t h[8];
static int exercise(void) {
    transfer(0,h,sizeof h);
    if (memcmp(h,"FPK1",4) || h[7] > sizeof buf || h[6] > sizeof buf) return 1;
    transfer(0,buf,(h[7]+3)&~3u);
    int err, rate = 0;
    Dec *d = dec_open(h[1],h[2],h[3],buf,h[7],&err);
    if (!d) return 2;
#ifdef MUTATE
    int aac = h[1] == DEC_AAC;
    unsigned char extra[256];
    if (h[7] > sizeof extra) abort();
    memcpy(extra,buf,h[7]);
    if (dec_open(0,h[2],2,NULL,0,&err) || err >= 0) abort();
    if (dec_packet(d,buf,0,out,CAP,&rate) >= 0 || dec_packet(d,buf,INT32_MAX,out,CAP,&rate) >= 0) abort();
#endif
    unsigned total = 0;
    for (unsigned i=0; i<h[4]; i++) {
        unsigned n;
        transfer(0,&n,4);
        if (!n || n>h[6]) return 3;
        transfer(0,buf,n);
#ifdef MUTATE
        if (!i) {
            if (aac) {
                // These HE-AAC clips have a 22.05 kHz AAC-LC core.
                const char *profile = getenv("FT_CODECS");
                const int core_only = !profile || !strcmp(profile, "free");
                int expected = core_only ? 1024 : 2048;
                Dec *core = dec_open(h[1],h[2]/(core_only ? 1 : 2),h[3],extra,h[7],&err);
                if (!core || dec_packet(core,buf,n,out,CAP,&rate) != expected || rate != (int)h[2]) abort();
                dec_close(core);
            }
            memset(out, 0x55, sizeof out);
            if (dec_packet(d,buf,n,out,1,&rate) >= 0) abort();
            for (unsigned k=0; k<2*CAP+1; ++k)
                if (out[k] != 0x55555555) abort();
            dec_flush(d);
        }
        for (unsigned j=0; j<2; ++j) {
            unsigned m = j ? n : n/2;
            uint8_t *copy = malloc(m);
            memcpy(copy,buf,m);
            if (j) copy[(i*137+11)%n] ^= 1u << (i%8);
            int rc = dec_packet(d,copy,m,out,CAP,&rate);
            if (rc > CAP) abort();
            free(copy);
            dec_flush(d);
        }
#else
#ifdef TIMELINE
        if (getenv("RESET") && i>=3 && i<(unsigned)atoi(getenv("RESET"))) {
            fprintf(stderr,"0 ");
            continue;
        }
        if (getenv("RESET") && i==(unsigned)atoi(getenv("RESET"))) dec_flush(d);
#endif
        int count = dec_packet(d,buf,n,out,CAP,&rate);
#ifdef CTR_FPSCR
        unsigned fpscr;
        asm volatile("vmrs %0,fpscr" : "=r"(fpscr));
        if ((fpscr & 0x03f70000u)!=0x03000000u) return 7;
#endif
#ifdef TIMELINE
        fprintf(stderr,"%d ",count);
#endif
        if (count < 0 || count > CAP) return 4;
        if (count && rate != (int)h[2]) return 5;
        for (int j=0; ; ++j) {
            if (j>1024 || count<0 || count>CAP) return 4;
            transfer(1,out,8*count);
            total += count;
            if (h[1]<DEC_TTA) break;
            count=dec_more(d,0,out,CAP,&rate);
            if (!count && i+1==h[4]) count=dec_more(d,1,out,CAP,&rate);
            if (!count) break;
#ifdef TIMELINE
            fprintf(stderr,"%d ",count);
#endif
        }
#endif
    }
    dec_flush(d);
    dec_close(d);
#ifdef MUTATE
    return 0;
#else
    return h[5] && total != h[5] ? 6 : 0;
#endif
}

int main(void) {
    unsigned stack = 0;
#ifdef __arm__
#ifdef CTR_FPSCR
    asm volatile("vmsr fpscr,%0" :: "r"(0x03000000) : "memory");
#endif
    uintptr_t sp;
    asm volatile("mov %0,sp":"=r"(sp));
    volatile unsigned *lo = (unsigned *)(sp - (512<<10));
    for (unsigned i=0; i<(512<<10)/4; i++) lo[i] = 0xa55ac33c;
#endif
    int rc = exercise();
#ifdef __arm__
    while ((uintptr_t)lo < sp && *lo == 0xa55ac33c) ++lo;
    stack = sp - (uintptr_t)lo;
#endif
    uint32_t info[] = {peak, stack, rc};
    transfer(1,info,sizeof info);
    return rc;
}
