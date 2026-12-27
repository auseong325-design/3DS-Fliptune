"""Compare the synthetic YM writes with AtariAudio's Musashi (pin in SOURCES).
Pass its private src/external/Musashi directory. Only run our own fixtures.
"""
from pathlib import Path
import os
import subprocess as sp
import sys

root = Path(os.environ["CARGO_TARGET_DIR"])/"render"
mus = Path(sys.argv[1])
ref = r"""
#include <cstdio>
#include <cstdlib>
#include "m68kops.h"
static unsigned char ram[1<<20];
static unsigned reg;
void *AtariAudioMalloc(size_t n) { return malloc(n); }
void AtariAudioFree(void *p) { free(p); }
unsigned M68k_Read8(void*,unsigned a) { return ram[a&0xfffff]; }
unsigned M68k_Read16(void* u,unsigned a) { return M68k_Read8(u,a)*256+M68k_Read8(u,a+1); }
unsigned M68k_Read32(void* u,unsigned a) { return M68k_Read16(u,a)*65536+M68k_Read16(u,a+2); }
void M68k_Write8(void*,unsigned a,unsigned x) {
    if (a==0xff8800) reg=x&15;
    if (a==0xff8802) { putchar(reg); putchar(x); }
    ram[a&0xfffff]=x;
}
void M68k_Write16(void* u,unsigned a,unsigned x) { M68k_Write8(u,a,x>>8); M68k_Write8(u,a+1,x); }
void M68k_Write32(void* u,unsigned a,unsigned x) { M68k_Write16(u,a,x>>16); M68k_Write16(u,a+2,x); }
int M68k_Illegal_Callback(void*,int) { abort(); }
void M68k_Reset_Callback(void*) { abort(); }
int M68k_TrapN_Callback(void*,int) { abort(); }
int main(int argc,char**) {
    M68k c;
    c.m68k_set_cpu_type(M68K_CPU_TYPE_68000);
    c.m68k_pulse_reset();
    if (!fread(ram+65536,1,4096,stdin)) return 1;
    auto call = [&](unsigned pc,bool irq) {
        c.m68k_set_reg(M68K_REG_SR,0x2300);
        c.m68k_set_reg(M68K_REG_SP,0xfff0-2*irq);
        M68k_Write32(nullptr,0xfff0,0x800);
        M68k_Write16(nullptr,0xffee,0x2300);
        c.m68k_set_reg(M68K_REG_PC,pc);
        for (int n=0;n<256;n++) {
            c.Execute(1);
            if (c.m68k_get_reg(M68K_REG_PC)==0x800) return;
        }
        abort();
    };
    call(65536,false);
    bool timer=argc==2;
    for (int i=0;i<300;i++) call(65544,false);
    // The generated timer uses 2457600 / 200 / 192 = 64 Hz.
    if (timer) for (int i=0;i<384;i++) call(M68k_Read32(nullptr,0x134),true);
}
"""
own = r"""
#include <stdio.h>
#include <stdlib.h>
#include "vgm/log.c"
bool decoder_continue(void) { return true; }
int main(void) {
    unsigned char b[4096];
    size_t n = fread(b,1,sizeof(b),stdin);
    log_t l = {0};
    track_info_t info = {0};
    if (!reserve(&l,256)) return 1;
    l.used=256;
    if (!atari(&l,&info,b,n,1)) return 2;
    for (unsigned i=256; i<l.used; i+=3)
        if (l.data[i]==0xa0) fwrite(l.data+i+1,1,2,stdout);
    free(l.data);
}
"""
def build(name,args,body):
    exe = root/name
    sp.run([*args,"-o",exe,"-"],input=body.encode(),check=True)
    return exe
hers = build("musashi",["c++","-I",mus,*mus.glob("m68k*.cpp"),"-x","c++"],ref)
ours = build("atari",["cc","-O2","-fwrapv","-ffunction-sections","-Wl,--gc-sections","-Icodec/render",
    *Path("codec/render/emu68").glob("*.c"),"codec/render/vgm/atari.c","-x","c"],own)
for name in ("sndh","sc68","mfp"):
    raw = (root/"fixtures"/name).read_bytes()[20:]
    data = raw[raw.index(b"SCDA")+8:] if name=="sc68" else raw
    a = sp.check_output([ours],input=raw,timeout=5)
    b = sp.check_output([hers]+(["timer"] if name=="mfp" else []),input=data,timeout=5)
    assert a==b and len(b)==(388 if name=="mfp" else 304)*2,(name,len(a),len(b),a[:20],b[:20])
    print(name,len(a)//2,"YM register writes matched")
