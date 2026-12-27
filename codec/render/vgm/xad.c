// SPDX-License-Identifier: GPL-3.0-only
// XAD wrappers around the Hypnosis, PSI and Flash players.
#include "log.h"

static const uint8_t xad_slot[] = {0,1,2,8,9,10,16,17,18};

static bool set(log_t *l, unsigned i, unsigned type, const uint8_t *a)
{
    static const uint8_t reg[3][11] = {
        {32,35,64,67,96,99,128,131,160,176,192},
        {32,35,64,67,96,99,128,131,224,227,192},
        {35,32,67,64,99,96,131,128,192,227,224},
    };
    for (unsigned j=0; j<11; ++j) {
        unsigned r = reg[type-1][j];
        if (!emit(l,90,r+(r>=160 && r<=192 ? i : xad_slot[i]),a[j])) return false;
    }
    return true;
}

static bool pair(log_t *l, unsigned i, unsigned freq)
{
    return emit(l,90,160+i,freq) && emit(l,90,176+i,freq>>8);
}

static bool hyp(log_t *l, const uint8_t *p, unsigned n)
{
    if (n<114 || !p[5] || !emit(l,90,189,192)) return false;
    uint8_t key[9];
    for (unsigned i=0; i<9; ++i) {
        key[i] = p[15+11*i];
        if (!set(l,i,1,p+6+11*i)) return false;
    }
    put32(l->data+28,l->used-28);
    static const uint16_t base[] = {342,363,384,408,433,457,485,515,545,577,611,646};
    for (unsigned at=105; at+9<=n; at+=12) {
        for (unsigned i=0; i<9; ++i) {
            unsigned b = p[at+i], k = b&63;
            if (!b) continue;
            if (!emit(l,90,176+i,key[i])) return false;
            if (!(b&64)) {
                unsigned f = k ? (2+(k-1)/12)*1024+base[(k-1)%12] : 0;
                key[i] = f>>8;
                if (!pair(l,i,f|8192)) return false;
            }
            key[i] &= ~32;
        }
        if (!elapse(l,p[5],1,60)) return false;
    }
    return true;
}

static bool psi(log_t *l, const uint8_t *p, unsigned n, unsigned speed)
{
    if (n<4 || !speed || !emit(l,90,1,32) || !emit(l,90,8,0) || !emit(l,90,189,0)) return false;
    unsigned ins = le16(p), seq = le16(p+2), looped = 0;
    if (ins+16>n || seq+32>n) return false;
    unsigned pos[8], delay[8], left[8], loxad_slot[8];
    for (unsigned i=0; i<8; ++i) {
        unsigned at = le16(p+ins+2*i);
        pos[i] = le16(p+seq+4*i);
        loxad_slot[i] = le16(p+seq+4*i+2);
        delay[i] = left[i] = 1;
        if (at+11>n || pos[i]>=n || loxad_slot[i]>=n || !set(l,i,2,p+at) || !pair(l,i,0)) return false;
    }
    put32(l->data+28,l->used-28);
    static const uint16_t base[16] = {363,385,408,432,458,485,514,544,577,611,647,868};
    for (unsigned tick=0; tick<120000; tick++) {
        unsigned start = l->used;
        for (unsigned i=0; i<8; i++) {
            if (--left[i]) continue;
            if (!pair(l,i,0) || pos[i]>=n) return false;
            unsigned b = p[pos[i]++];
            if (!b) {
                pos[i] = loxad_slot[i];
                b = p[pos[i]++];
                looped |= 1u<<i;
            }
            if (b&128) {
                delay[i] = b&127;
                if (!delay[i] || pos[i]>=n) return false;
                b = p[pos[i]++];
            }
            left[i] = delay[i];
            unsigned f = base[b&15];
            if (!pair(l,i,(f ? f+8192 : 0)+((b>>4)<<10))) return false;
        }
        if (looped==255) { l->used = start; return true; }
        if (!elapse(l,speed,1,70)) return false;
    }
    return false;
}

static bool flash(log_t *l, const uint8_t *p, unsigned n, unsigned speed)
{
    if (n<1605 || !speed || !emit(l,90,8,0) || !emit(l,90,189,0)) return false;
    for (unsigned i=0; i<9; ++i) if (!pair(l,i,0)) return false;
    for (unsigned i=0; i<9; ++i) if (!set(l,i,3,p+12*i)) return false;
    put32(l->data+28,l->used-28);
    static const uint16_t base[] = {343,363,385,408,432,458,485,514,544,577,611,647};
    uint16_t freq[9] = {0};
    for (unsigned order=0; order<51 && p[1536+order]!=255; ++order) {
        unsigned at = 1587+1152*p[1536+order];
        bool next = false;
        for (unsigned row=0; row<64 && !next; ++row) {
            if (at+18>n) return false;
            unsigned duration = speed;
            for (unsigned i=0; i<9; i++,at+=2) {
                unsigned k = p[at], fx = p[at+1], v = fx&15;
                if (k==128) {
                    if (fx>=128 || !set(l,i,3,p+12*fx)) return false;
                    continue;
                }
                if (fx==1) next = true;
                fx >>= 4;
                if (fx==15) speed = v+1;
                if ((fx==10 || fx==12) && !emit(l,90,67+xad_slot[i],4*v)) return false;
                if ((fx==11 || fx==12) && !emit(l,90,64+xad_slot[i],4*v)) return false;
                if (k) {
                    freq[i] &= ~8192;
                    if (!pair(l,i,freq[i])) return false;
                    if (k!=127) {
                        if (k>96) return false;
                        freq[i] = base[(k-1)%12]+1024*((k-1)/12)+8192;
                        if (!pair(l,i,freq[i])) return false;
                    }
                }
                if (fx==1 || fx==2) {
                    freq[i] += fx==1 ? 2*(int)v : -2*(int)v;
                    if (!pair(l,i,freq[i])) return false;
                }
            }
            if (!elapse(l,duration,2,35)) return false;
        }
    }
    return true;
}

bool xad(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n<80 || memcmp(p,"XAD!",4)) return false;
    format_tag(info,"TITLE",TEXT_LEGACY,p+4,36);
    format_tag(info,"ARTIST",TEXT_LEGACY,p+40,36);
    put32(l->data+0x50,3579545);
    switch (le16(p+76)) {
    case 1: return hyp(l,p+80,n-80);
    case 2: return psi(l,p+80,n-80,p[78]);
    case 3: return flash(l,p+80,n-80,p[78]);
    default: return false;
    }
}
