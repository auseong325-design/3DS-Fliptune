// SPDX-License-Identifier: GPL-3.0-only
#include "log.h"

static bool opl(log_t *l, unsigned kind, unsigned high, unsigned reg, unsigned val)
{
    if (kind == 2) return emit(l,0x5e + high,reg,val);
    if (high && !kind) return false;
    return emit(l,high ? 0xaa : 0x5a,reg,val);
}

bool dro(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n < 24 || memcmp(p,"DBRAWOPL",8)) return false;
    unsigned version = le32(p+8), kind = p[20];
    if (kind > 2) return false;
    if (version != 2 && kind) kind = 3-kind;
    if (kind == 2) put32(l->data+0x5c,14318180);
    else put32(l->data+0x50,3579545 | (kind ? 0x40000000 : 0));
    if (version == 2) {
        if (n < 26 || p[21] || p[22] || p[25] > 128 || n < 26u+p[25]) return false;
        unsigned at = 26+p[25], pairs = le32(p+12);
        if (pairs > (n-at)/2 || p[23] == p[24]) return false;
        for (; pairs; pairs--, at+=2) {
            unsigned code = p[at], val = p[at+1];
            if (code == p[23] || code == p[24]) {
                if (!elapse(l,(val+1) << (code == p[24] ? 8 : 0),1,1000)) return false;
            } else if ((code&127) >= p[25] || !opl(l,kind,code>>7,p[26+(code&127)],val)) return false;
        }
        return true;
    }
    if (version != 1 && version != 65536) return false;
    unsigned at = p[21] || p[22] || p[23] ? 21 : 24, size = le32(p+16), high = 0;
    if (size > n-at) return false;
    n = at+size;
    while (at < n) {
        unsigned reg = p[at++];
        if (reg < 2) {
            if (n-at < reg+1 || !elapse(l,1+(reg ? le16(p+at) : p[at]),1,1000)) return false;
            at += reg+1;
        } else if (reg <= 3) high = reg-2;
        else {
            if (reg == 4 && at < n) reg = p[at++];
            if (at == n || !opl(l,kind,high,reg,p[at++])) return false;
        }
    }
    return true;
}

static bool id_stream(log_t *l, const uint8_t *p, unsigned n, unsigned hz)
{
    if (n < 4) return false;
    unsigned size = le16(p);
    if (size && !(size%4) && size <= n-2) {
        p += 2;
        n = size;
    }
    if (n%4) return false;
    put32(l->data+0x50,3579545);
    if (!emit(l,90,1,32)) return false;
    // There is no time base in IMF. Follow AdPlug's extension convention.
    for (unsigned i = 0; i < n; i+=4)
        if (!emit(l,0x5a,p[i],p[i+1]) || !elapse(l,le16(p+i+2),1,hz)) return false;
    return true;
}

bool imf(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    return id_stream(l,p,n,560);
}

bool wlf(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    return id_stream(l,p,n,700);
}

// HSC-Tracker. Instruments alternate carrier and modulator parameters.
static const uint16_t fnum[] = {363,385,408,432,458,485,514,544,577,611,647,686};
static const uint8_t slot[] = {0,1,2,8,9,10,16,17,18};

static uint8_t level(unsigned x)
{
    return x^((x&64)<<1);
}

static bool patch(log_t *l, unsigned i, const uint8_t *a)
{
    static const uint8_t regs[] = {0x23,0x20,0x63,0x60,0x83,0x80,0xe3,0xe0};
    if (!emit(l,90,0xb0+i,0) || !emit(l,90,0xc0+i,a[8])) return false;
    for (unsigned j=0; j<8; j++)
        if (!emit(l,90,regs[j]+slot[i],a[j+(j>=2)*2+(j>=6)])) return false;
    return emit(l,90,0x43+slot[i],level(a[2])) && emit(l,90,0x40+slot[i],level(a[3]));
}

bool hsc(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n<2739 || n>59188 || (n-1587)%1152>1) return false;
    unsigned patterns = (n-1587)/1152;
    put32(l->data+0x50,3579545);
    if (!emit(l,90,1,32) || !emit(l,90,8,128) || !emit(l,90,189,0)) return false;
    const uint8_t *ins[9];
    uint8_t key[9] = {0};
    uint16_t freq[9] = {0};
    int8_t slide[9] = {0};
    for (unsigned i=0; i<9; i++) {
        ins[i] = p+12*i;
        if (!patch(l,i,ins[i])) return false;
    }
    uint32_t offsets[50] = {0};
    unsigned speed = 2, order = 0, fade = 0, drums = 0;
    bool rhythm = false;
    for (unsigned count=0; count<=50; count++) {
        unsigned pat = p[1536+order];
        if (pat>=128 || offsets[order]) {
            unsigned target = pat>=178 ? 0 : pat>=128 ? pat-128 : order;
            if (target>=50 || !offsets[target]) return false;
            put32(l->data+0x1c,offsets[target]-0x1c);
            return true;
        }
        if (pat>=patterns) return false;
        offsets[order] = l->used;
        const uint8_t *src = p+1587+1152*pat;
        bool next = false;
        for (unsigned row=0; row<64 && !next; row++) {
            if (fade) --fade;
            for (unsigned i=0; i<9; i++,src+=2) {
                unsigned note = src[0], fx = src[1], v = fx&15, op = slot[i];
                if (note&128) {
                    if (fx>=128) return false;
                    ins[i] = p+12*fx;
                    if (!patch(l,i,ins[i])) return false;
                    continue;
                }
                const uint8_t *a = ins[i];
                if (note) slide[i] = 0;
                bool change = false;
                switch (fx>>4) {
                case 0:
                    if (v==1) next = true;
                    if (v==3) fade = 31;
                    if (v==5 || v==6) rhythm = v==5;
                    break;
                case 1: case 2: {
                    int d = fx&16 ? (int)v : -(int)v;
                    slide[i] += d;
                    freq[i] += d;
                    change = true;
                    break;
                }
                case 6:
                    if (!emit(l,90,0xc0+i,(a[8]&1)+2*v)) return false;
                    break;
                case 10: case 11: case 12:
                    if ((fx>>4)!=11 && !emit(l,90,0x43+op,(level(a[2])&192)+4*v)) return false;
                    if (((fx>>4)==11 || ((fx>>4)==12 && (a[8]&1))) &&
                        !emit(l,90,0x40+op,(level(a[3])&192)+4*v)) return false;
                    break;
                case 13: next = true; order = v; break;
                case 15: speed = v+1; break;
                }
                if (fade) {
                    if (!emit(l,90,0x43+op,(level(a[2])&192)+2*fade) ||
                        !emit(l,90,0x40+op,(a[8]&1) ? (level(a[3])&192)+2*fade : level(a[3]))) return false;
                }
                if (note>96) {
                    key[i] &= ~32;
                    if (!emit(l,90,0xb0+i,key[i])) return false;
                    continue;
                }
                if (note) {
                    --note;
                    freq[i] = fnum[note%12]+(a[11]>>4)+slide[i];
                    key[i] = 4*(note/12)+((rhythm && i>=6) ? 0 : 32);
                    if (!emit(l,90,0xb0+i,0)) return false;
                } else if (!change) continue;
                key[i] = (key[i]&252)|(freq[i]>>8);
                if (!emit(l,90,0xa0+i,freq[i]) || !emit(l,90,0xb0+i,key[i])) return false;
                if (rhythm && src[0]) {
                    if (i>=6) {
                        unsigned bit = i==6 ? 16 : i==7 ? 1 : 2;
                        if (!emit(l,90,189,drums&~bit)) return false;
                        drums |= 32|bit;
                    }
                    if (!emit(l,90,189,drums)) return false;
                }
            }
            if (!elapse(l,speed,10,182)) return false;
        }
        order = (order+1)%50;
    }
    return false;
}

// MKJamz addresses commands in a column at channel-sized intervals. The
// pointer wraps even without an end marker, so bound both walks separately.
bool mkj(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n<14 || memcmp(p,"MKJamz",6) || le32(p+6)>0x3f8f5c29) return false;
    unsigned channels = le16(p+10);
    if (!channels || channels>9 || n<14+18*channels) return false;
    unsigned rows = le16(p+12+16*channels);
    unsigned total = (channels+1)*rows;
    if (!rows || total>32767 || n<14+18*channels+2*total) return false;
    const uint8_t *defined = p+14+16*channels, *words = defined+2*channels;
    struct { unsigned delay, octave, speed, index; } state[9] = {0};
    put32(l->data+0x50,3579545);
    if (!emit(l,90,1,32)) return false;
    for (unsigned i=0; i<channels; i++) {
        state[i].index = i;
        state[i].octave = 4;
        const uint8_t *a = p+12+16*i;
        for (unsigned j=0; j<4; ++j) {
            unsigned reg = 32*(j+1)+slot[i];
            if (!emit(l,90,reg,a[8+2*j]) || !emit(l,90,reg+3,a[2*j])) return false;
        }
    }
    unsigned steps = 0;
    for (unsigned tick=0; tick<360000; tick++) {
        for (unsigned i=0; i<channels; ++i) {
            if (!le16(defined+2*i)) continue;
            if (state[i].delay) { --state[i].delay; continue; }
            if (!emit(l,90,176+i,0)) return false;
            do {
                unsigned at = state[i].index;
                if (++steps>500000 || at>=total) return false;
                unsigned note = le16(words+2*at);
                if (at-i>channels && note && note<250) state[i].delay = state[i].speed;
                if (note==251) return tick!=0;
                if (note>=252 && note<=255) {
                    at += channels;
                    if (at>=total) return false;
                    unsigned v = le16(words+2*at);
                    if (v>32767) return false;
                    switch (note) {
                    case 255: state[i].delay = v; break;
                    case 254: if (v>7) return false; state[i].octave = v; break;
                    case 253: state[i].speed = v; break;
                    case 252:
                        if (v<300 || v>555 || !emit(l,90,224+i+(i>2 ? i+6 : 0),v-300)) return false;
                        break;
                    }
                } else {
                    static const uint8_t key[] = {17,68,18,69,70,20,71,21,65,15,66,67};
                    for (unsigned j=0; j<12; ++j) if (key[j]==note) {
                        unsigned f = fnum[j];
                        if (!emit(l,90,160+i,f) || !emit(l,90,176+i,32+4*state[i].octave+(f>>8))) return false;
                    }
                }
                state[i].index = at-i<rows ? at+channels : i;
            } while (!state[i].delay);
        }
        if (!elapse(l,1,1,100)) return false;
    }
    return false;
}

// Ken Silverman's Music. Resolve channel allocation once. Events carry
// absolute time on a 240 Hz clock and each track has its own grid.
static bool ken(log_t *l, const uint8_t *p, unsigned n, const uint8_t *bank, unsigned size)
{
    if (n<86 || size<256*33 || p[43]>1) return false;
    unsigned count = le16(p+80);
    if (!count || count>(n-82)/4) return false;
    const uint8_t *patches[16], *vol = p+64;
    unsigned rhythm = p[43]*32, channels = rhythm ? 6 : 9;
    uint8_t owner[9] = {0}, note[9] = {0};
    uint32_t age[9] = {0};
    for (unsigned i=0, num=0; i<16; i++) {
        if (vol[i]>63 || p[i+16]>240) return false;
        patches[i] = bank+33*p[i]+20;
        for (unsigned j=0; j<p[i+32] && num<channels; j++) owner[num++] = i;
    }
    put32(l->data+0x50,3579545);
    if (!emit(l,90,1,32) || !emit(l,90,4,0) || !emit(l,90,8,0) || !emit(l,90,189,rhythm)) return false;
    for (unsigned pos=0; pos<9; pos++) {
        unsigned i = rhythm ? (pos+6)%9 : pos;
        unsigned carrier = i<channels ? owner[i] : i==6 ? 11 : i==7 ? 12 : 14;
        unsigned modulator = i<channels || i==6 ? carrier : i==7 ? 15 : 13;
        if (!emit(l,90,160+i,0) || !emit(l,90,176+i,0) || !emit(l,90,192+i,patches[modulator][10])) return false;
        for (unsigned part=0; part<2; part++) {
            unsigned t = part ? carrier : modulator;
            const uint8_t *a = patches[t]+(part ? 0 : 5);
            static const uint8_t regs[] = {32,64,96,128,224};
            for (unsigned j=0; j<5; j++) {
                unsigned x = a[j];
                if (j==1 && (part || (i>6 && rhythm))) x = (x&192)+(63-vol[t]);
                if (!emit(l,90,regs[j]+slot[i]+part*3,x)) return false;
            }
        }
    }
    unsigned start = l->used;
    uint32_t clock = le32(p+82)>>12;
    for (unsigned k=0; k<count; k++) {
        unsigned word = le32(p+82+4*k), track = (word>>8)&15, key = word&63, gain = (word>>6)&3;
        unsigned quant = p[16+track] ? 240/p[16+track] : 240;
        uint32_t at = k ? ((word>>12)+quant/2)/quant*quant : clock-1;
        if (k && at>clock) {
            if (!elapse(l,at-clock,1,240)) return false;
            clock = at;
        }
        static const uint16_t octave[] = {342,363,386,408,432,458,485,514,544,577,611,647};
        unsigned f = key && key<=61 ? (2+(key-1)/12)*1024+octave[(key-1)%12] : 0;
        unsigned volume = vol[track];
        if (gain==2) volume = volume>4 ? volume-4 : 0;
        if (gain==3) volume = volume<59 ? volume+4 : 63;
        if (!gain) {
            for (unsigned i=0; i<channels; ++i) if (owner[i]==track && note[i]==key) {
                if (!emit(l,90,176+i,(f>>8)&223)) return false;
                note[i] = age[i] = 0;
                break;
            }
        } else if (track<11) {
            unsigned selected = channels, oldest = 0;
            for (unsigned i=0; i<channels; ++i) if (owner[i]==track && at-age[i]>=oldest) {
                selected = i;
                oldest = at-age[i];
            }
            if (selected==channels) continue;
            unsigned i = selected;
            if (!emit(l,90,176+i,0) || !emit(l,90,67+slot[i],(patches[track][1]&192)+63-volume) ||
                !emit(l,90,160+i,f) || !emit(l,90,176+i,(f>>8)|32)) return false;
            note[i] = key;
            age[i] = at;
        } else if (rhythm) {
            unsigned i = track==11 ? 6 : track==12 || track==15 ? 7 : 8;
            if (i!=8) f -= 2048;
            unsigned bit = 1u<<(15-track);
            bool mod = track==13 || track==15;
            if (!emit(l,90,160+i,f) || !emit(l,90,176+i,(f>>8)&223) || !emit(l,90,189,rhythm&~bit) ||
                !emit(l,90,(mod ? 64 : 67)+slot[i],(patches[track][mod ? 6 : 1]&192)+63-volume) ||
                !emit(l,90,189,rhythm |= bit)) return false;
        }
    }
    put32(l->data+0x1c,start-0x1c);
    return l->ticks!=0;
}

bool ksm(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    decoder_t *side = rnd_side("insts.dat");
    if (!side) side = rnd_side("INSTS.DAT");
    if (!side) { rnd_blame(RND_MISSING); return false; }
    unsigned size = 256*33;
    uint8_t *bank = side->file_size>=size ? malloc(size) : NULL;
    bool ok = bank && dio_read(side,bank,size)==size && ken(l,p,n,bank,size);
    free(bank);
    free(side);
    return ok;
}
