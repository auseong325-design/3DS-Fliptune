#!/bin/bash
# New-console cost trial. Pass the private Highly Theoretical Core directory
# listed in NOTICES.md. No files are fetched or added to the player.
set -eu
src=$1
t=$CARGO_TARGET_DIR/dc
mkdir -p "$t/arm"
cat > "$t/voices.c" <<'HARNESS'
#include <string.h>
#include <stdlib.h>
#include <stdio.h>

#ifdef __arm__
static unsigned char heap[12<<20] __attribute__((aligned(4096)));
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
#endif
#include "yam.h"
#include "arm.h"
#include "dcsound.h"
static unsigned ram[0x20000];
int main(void){
    unsigned opts[5];
    if(io(0,opts,20)!=20)return 1;
    int dc=opts[0];
    int voices=opts[1];
    arm_init(); yam_init(); dcsound_init();
    unsigned size=dc?dcsound_get_state_size():yam_get_state_size(1);
    void *s=malloc(size);
    if(!s)return 2;
    if(dc)dcsound_clear_state(s);else{yam_clear_state(s,1);yam_setram(s,ram,sizeof(ram),0,0);}
    void *y=dc?dcsound_get_yam_state(s):s;
    if(dc)dcsound_setword(s,0,0xeafffffe);
    for (int i=0;i<128;i++){
        unsigned v=(i<64)?0x1000100:0xff00ff00;
        if(dc)dcsound_setword(s,4096+i*4,v);else ram[1024+i]=v;
    }
    #define D(a,v) yam_aica_store_reg(y,a,v,65535,NULL)
    #define S(a,v) yam_scsp_store_reg(y,a,v,65535,NULL)
    if(dc)D(0x2800,15);else S(0x400,15);
    for(int i=0;i<voices;i++){
        unsigned a=i*(dc?128:32);
        if(dc){D(a+4,4096);D(a+12,256);D(a+16,31);D(a+24,i*20);D(a+36,0xf00);D(a+40,0x20);D(a,0xc200);}
        else{S(a+2,4096);S(a+6,256);S(a+8,31);S(a+16,i*20);S(a+22,0xe000);S(a,0x1820);}
    }
    short data[256];
    for(int i=0;i<opts[3] && i<40;i++){
        unsigned n=128;
        if(dc){if(dcsound_execute(s,128*128,data,&n)<0||n!=128)return 3;}
        else{yam_beginbuffer(y,data);yam_advance(y,n);yam_flush(y);}
    }
    int nz=0;
    for(int i=0;i<256;i++)if(data[i])nz++;
    unsigned result[]={size,nz};io(1,result,8);
    return !nz;
}
HARNESS
arm-none-eabi-gcc -O2 -g1 -fno-strict-aliasing -fwrapv -ffunction-sections -fdata-sections -march=armv6k -mtune=mpcore -mfloat-abi=hard -mfpu=vfp -mtp=soft -marm -nostartfiles -specs=nosys.specs -Wl,-e,_start,-Ttext-segment=0x10000 -Wl,--gc-sections -DEMU_COMPILE -DEMU_LITTLE_ENDIAN -I"$src" "$src"/{arm,yam,dcsound}.c "$t/voices.c" -o "$t/arm/test" -lm
sed '/^SECOND =/,$d;s/ \/ "render"$/ \/ "dc"/' codec/render/cost.py > "$t/measure.py"
cat >> "$t/measure.py" <<'PY'
for dc in [1,0]:
    for voices in [16,32]:
        s=struct.pack("<5I",dc,voices,44100,3,0)
        r=sp.run(["qemu-arm","-cpu","arm11mpcore",root / "arm/test"],input=s,capture_output=True,timeout=10)
        print(dc,voices,r.returncode,r.stdout)
        r.check_returncode()
        a=count(s,1)
        b=count(s,9)
        b.subtract(a)
        m=sum(b.values())*44100/(8*128*1e6)
        print(dc,voices,m, m*250/804, b.most_common(3),flush=True)
PY
timeout 120 python3 "$t/measure.py"
