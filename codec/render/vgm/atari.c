// SPDX-License-Identifier: GPL-3.0-only
// A private Atari ST address space per open. No host OS or native calls.
// Replays only self-contained position-independent YM2149 drivers.
#include "log.h"
#include "../emu68/port.h"
#include "../emu68/emu68.h"
#include "../emu68/mem68.h"
#include "../emu68/error68.h"

extern linefunc68_t *const line_func[1024];

enum { RAM = 1<<20, CLOCK = 2457600, RETURN = RAM-2 };
typedef struct {
    emu68_t cpu;
    log_t *log;
    unsigned reg, writes, budget, counter[4];
    uint8_t ym[16], mfp[64], ram[RAM];
    bool fail;
} st;

static unsigned byte(st *a, unsigned addr)
{
    addr &= 0xffffff;
    if (addr < RAM) return a->ram[addr];
    if ((addr & 0xfffffc)==0xff8800) return a->ym[a->reg];
    if ((addr & 0xffffc0)==0xfffa00) return a->mfp[addr&63];
    return 0;
}

static void store(st *a, unsigned addr, unsigned x)
{
    addr &= 0xffffff;
    x &= 255;
    if (addr < RAM) a->ram[addr] = x;
    else if (addr==0xff8800) a->reg = x&15;
    else if (addr==0xff8802 && a->reg<14) {
        if (a->reg==13 || a->ym[a->reg]!=x || !a->writes) {
            if (!emit(a->log,0xa0,a->reg,x)) a->fail = true;
            a->writes++;
        }
        a->ym[a->reg] = x;
    } else if ((addr & 0xffffc0)==0xfffa00) a->mfp[addr&63] = x;
}

static unsigned read_mem(emu68_t *e, unsigned at, int n)
{
    unsigned x = 0;
    for (int i=0; i<n; i++) x = (x<<8) | byte(e->cookie,at+i);
    return x;
}
static void write_mem(emu68_t *e, unsigned at, unsigned x, int n)
{
    while (n) { store(e->cookie,at+--n,x); x >>= 8; }
}

void mem68_read_b(emu68_t *e) { e->bus_data = (int8_t)read_mem(e,e->bus_addr,1); }
void mem68_read_w(emu68_t *e) { e->bus_data = (int16_t)read_mem(e,e->bus_addr,2); }
void mem68_read_l(emu68_t *e) { e->bus_data = read_mem(e,e->bus_addr,4); }
void mem68_write_b(emu68_t *e) { write_mem(e,e->bus_addr,e->bus_data,1); }
void mem68_write_w(emu68_t *e) { write_mem(e,e->bus_addr,e->bus_data,2); }
void mem68_write_l(emu68_t *e) { write_mem(e,e->bus_addr,e->bus_data,4); }
int68_t mem68_nextw(emu68_t *e) { unsigned at = e->reg.pc; e->reg.pc += 2; return (int16_t)read_mem(e,at,2); }
int68_t mem68_nextl(emu68_t *e) { unsigned at = e->reg.pc; e->reg.pc += 4; return read_mem(e,at,4); }
void mem68_pushl(emu68_t *e,int68_t v) { write_mem(e,e->reg.a[7]-=4,v,4); }
void mem68_pushw(emu68_t *e,int68_t v) { write_mem(e,e->reg.a[7]-=2,v,2); }
int68_t mem68_popl(emu68_t *e) { unsigned at = e->reg.a[7]; e->reg.a[7]+=4; return read_mem(e,at,4); }
int68_t mem68_popw(emu68_t *e) { unsigned at = e->reg.a[7]; e->reg.a[7]+=2; return (int16_t)read_mem(e,at,2); }
void exception68(emu68_t *e,int vector,int level) { e->status = EMU68_HLT; }
int emu68_error_add(emu68_t *e,const char *fmt,...) { e->status = EMU68_HLT; return -1; }

static bool call(st *a, unsigned addr, bool irq)
{
    emu68_t *e = &a->cpu;
    e->reg.a[7] = RAM-16;
    e->reg.pc = addr;
    e->reg.sr = 0x2300;
    mem68_pushl(e,RETURN);
    if (irq) mem68_pushw(e,e->reg.sr);
    for (unsigned limit = 0; limit < 65536; limit++) {
        unsigned pc = e->reg.pc & 0xffffff;
        if (e->status || a->fail || pc >= RAM || (pc&1) || !a->budget) return false;
        if (pc==RETURN) return true;
        if (!(--a->budget & 4095) && !decoder_continue()) return false;
        unsigned op = be16(a->ram+pc);
        e->inst_pc = pc;
        e->inst_sr = e->reg.sr;
        e->reg.pc = pc+2;
        line_func[((op>>6)&960) | ((op>>3)&63)](e,(op>>9)&7,op&7);
    }
    return false;
}

// MFP delay mode. Split a replay frame at the next enabled timer interrupt.
static bool timers(st *a, unsigned clocks)
{
    static const uint8_t div[] = {0,4,10,16,50,64,100,200}, vec[] = {13,8,5,4};
    for (int limit = 0; clocks && limit < 512; limit++) {
        unsigned span = clocks, period[4] = {0};
        for (int i = 0; i < 4; i++) {
            unsigned ctrl = i==0 ? a->mfp[25] : i==1 ? a->mfp[27] : i==2 ? a->mfp[29]>>4 : a->mfp[29]&7;
            unsigned group = i<2 ? 7 : 9;
            if (ctrl>7 || !(a->mfp[group] & a->mfp[group+12] & (1<<(vec[i]&7)))) continue;
            unsigned d = a->mfp[31+i*2];
            period[i] = div[ctrl]*(d ? d : 256);
            if (!period[i]) continue;
            if (a->counter[i]>=period[i]) a->counter[i]=0;
            if (period[i]-a->counter[i]<span) span = period[i]-a->counter[i];
        }
        if (!elapse(a->log,span,1,CLOCK)) return false;
        clocks -= span;
        for (int i = 0; i < 4; i++) if (period[i]) {
            a->counter[i] += span;
            if (a->counter[i]>=period[i]) {
                a->counter[i] = 0;
                unsigned handler = be32(a->ram+4*((a->mfp[23]&240)+vec[i]));
                if (handler && !call(a,handler,true)) return false;
            }
        }
    }
    return !clocks;
}

typedef struct {
    const uint8_t *data;
    unsigned size, base, d0, rate, frames, seconds, loop;
    bool external;
} tune;

static unsigned digits(const uint8_t *s, unsigned n)
{
    unsigned x = 0;
    while (n-- && *s>='0' && *s<='9' && x<10000) x = x*10+*s++-'0';
    return x;
}

static bool sndh(tune *t, track_info_t *info, unsigned song)
{
    const uint8_t *s = t->data;
    unsigned n = t->size < 8192 ? t->size : 8192;
    info->songs = 1;
    for (unsigned at = 16; at+4<=n; at++) {
        const uint8_t *q = s+at;
        if (!memcmp(q,"HDNS",4)) break;
        if (!memcmp(q,"##",2)) info->songs = digits(q+2,2);
        if (!memcmp(q,"TIME",4) && 4+song*2<=n-at) t->seconds = be16(q+2+song*2);
        if (!memcmp(q,"FRMS",4) && 4+song*4<=n-at) t->frames = be32(q+song*4);
        if ((q[0]=='T' && q[1]>='A' && q[1]<='D') || !memcmp(q,"!V",2)) {
            unsigned rate = digits(q+2,n-at-2);
            if (rate) t->rate = rate;
        }
    }
    return song<=info->songs;
}

static bool sc68(tune *t, track_info_t *info, unsigned song)
{
    const uint8_t *p = t->data;
    unsigned n = t->size;
    unsigned at = !memcmp(p,"SC68 M2",7) ? 8 : 56;
    if (at+8>n || memcmp(p+at,"SC68",4)) return false;
    at += 8;
    t->data = NULL;
    info->songs = 0;
    for (unsigned k = 0; at+8<=n && k<4096; k++) {
        const uint8_t *q = p+at;
        unsigned size = le32(q+4);
        if (memcmp(q,"SC",2) || size>n-at-8) return false;
        unsigned id = be16(q+2), v = size>=4 ? le32(q+8) : 0;
        at += 8+size;
        if (id==0x4546) break; // EF
        if (id==0x4d55) { if (++info->songs>99) return false; continue; } // MU
        if (info->songs>song) continue;
        if (id==0x4441) { t->data = q+8; t->size = size; } // DA is inherited
        if (info->songs!=song) continue;
        switch (id) {
        case 0x5245: t->external = size && q[8]; break;
        case 0x4430: t->d0 = v; break;
        case 0x4154: t->base = v; break;
        case 0x5449: t->seconds = v; break;
        case 0x4652: t->frames = v; break;
        case 0x4651: t->rate = v; break;
        case 0x4c46: t->loop = v; break;
        }
    }
    return t->data && !t->external && song<=info->songs;
}

bool atari(log_t *l, track_info_t *info, const uint8_t *p, unsigned n, unsigned song)
{
    if (!song) song = 1;
    if (song>99 || n<20) return false;
    tune t = {p,n,0x10000,song,50};
    bool native = !memcmp(p+12,"SNDH",4);
    if (!(native ? sndh(&t,info,song) : sc68(&t,info,song))) return false;
    if (t.size<10 || t.base<1024 || t.base>RAM-8192 || t.size>RAM-8192-t.base ||
        t.rate<10 || t.rate>1000 || t.seconds>1800 || t.frames>1800*t.rate) return false;
    bool unknown = !t.frames && !t.seconds;
    if (!t.frames) t.frames = (unknown ? 150 : t.seconds)*t.rate;
    if (t.loop>t.frames || t.frames>100000) return false;
    if (unknown && !t.loop) {
        // Let the rack fade directly after the fallback duration.
        t.loop = t.frames;
        l->data[0x7e] = 1;
    }
    st *a = calloc(1,sizeof(*a));
    if (!a) return false;
    a->cpu.cookie = a;
    a->log = l;
    a->mfp[23] = 0x40;
    a->cpu.reg.d[0] = t.d0;
    a->cpu.reg.a[0] = t.base;
    a->cpu.reg.d[2] = t.size;
    a->budget = 12000000;
    memcpy(a->ram+t.base,t.data,t.size);
    put32(l->data+0x74,2000000);
    l->data[0x78] = 0x10;
    bool ok = call(a,t.base,false);
    unsigned rem = 0;
    for (unsigned i=0; ok && i<t.frames; i++) {
        if (i==t.frames-t.loop) put32(l->data+0x1c,l->used-0x1c);
        rem += CLOCK;
        ok = call(a,t.base+8,false) && timers(a,rem/t.rate);
        rem %= t.rate;
        if (i==t.rate*5 && !a->writes) ok = false;
    }
    ok = ok && a->writes;
    free(a);
    return ok;
}
