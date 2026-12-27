// SPDX-License-Identifier: GPL-3.0-only
// Creative Music File. Interleave MIDI-style events with OPL2 writes.
#include "log.h"

typedef struct {
    uint8_t chan, note, high;
    unsigned since;
} tone_t;

static bool number(const uint8_t **pos, const uint8_t *end, unsigned *value)
{
    *value = 0;
    for (unsigned i = 0; i < 4 && *pos < end; i++) {
        uint8_t b = *(*pos)++;
        *value = (*value << 7) | (b & 127);
        if (b < 128) return true;
    }
    return false;
}

static unsigned pitch(int note, int fine)
{
    // C through B, at 49716 Hz. Linear interpolation within a semitone.
    static const unsigned f[] = {345,365,387,410,435,460,488,517,548,580,615,652,690};
    int n = 128*note + fine;
    if (n < 0) n = 0;
    unsigned i = n/128%12, octave = n/1536;
    unsigned x = f[i] + ((f[i+1]-f[i])*(n%128)+64)/128;
    if (!octave) return x/2;
    if (octave > 8) return 0x1fff;
    return x | ((octave-1)<<10);
}

static bool instrument(log_t *l, const uint8_t *p, unsigned slot, unsigned drum, unsigned vel)
{
    static const uint8_t offsets[] = {0,1,2,8,9,10,16,17,18};
    static const uint8_t regs[] = {0x20,0x40,0x60,0x80,0xe0};
    // Bass drum has both operators, the other drums only one.
    unsigned first = drum == 12 || drum == 14;
    for (unsigned op = first; op < (drum > 11 ? first+1 : 2); op++) {
        for (unsigned i = 0; i < 5; i++) {
            unsigned x = p[i*2+(drum > 11 ? 0 : op)];
            if (i == 1 && (op || drum > 11 || (p[10]&1))) {
                unsigned loss = 0;
                for (unsigned a = vel; a && a < 64; a <<= 1) loss += 8;
                loss += (x&63);
                x = (x&192) | (loss < 63 ? loss : 63);
            }
            if (!emit(l,0x5a,regs[i]+offsets[slot]+op*3,x)) return false;
        }
    }
    return emit(l,0x5a,0xc0+slot,p[10]);
}

bool cmf(log_t *l, track_info_t *info, const uint8_t *file, unsigned n)
{
    if (n < 40 || file[5] != 1 || file[4] > 1) return false;
    unsigned bank = le16(file+6), at = le16(file+8), rate = le16(file+12);
    unsigned patches = file[4] ? le16(file+36) : file[36];
    if (bank > n || patches > (n-bank)/16 || !rate || at < 37 || at >= n) return false;
    for (unsigned i = 0; i < 2; i++) {
        unsigned pos = le16(file+14+2*i);
        if (pos && pos < n) format_tag(info, i ? "ARTIST" : "TITLE", TEXT_LEGACY, file+pos, n-pos);
    }
    put32(l->data+0x50,3579545);
    if (!emit(l,0x5a,1,32) || !emit(l,0x5a,0xbd,192)) return false;
    const uint8_t *p = file+at, *end = file+n;
    unsigned running = 0, mode = 192, serial = 0;
    uint8_t prog[16] = {0};
    int fine[16] = {0};
    tone_t voice[9] = {0};
    while (p < end) {
        unsigned delay;
        if (!number(&p,end,&delay) || p == end || !elapse(l,delay,1,rate)) return false;
        if (*p >= 128) running = *p++;
        if (!running || p == end) return false;
        if (running >= 0xf0) {
            if (running == 0xfc) return true;
            if (running == 0xff) {
                if (*p++ == 0x2f) return true;
            } else if (running != 0xf0 && running != 0xf7) return false;
            unsigned size;
            if (!number(&p,end,&size) || size > (unsigned)(end-p)) return false;
            p += size;
            running = 0;
            continue;
        }
        unsigned cmd = running>>4, ch = running&15;
        unsigned a = *p++, b = 0;
        if (cmd != 12 && cmd != 13) {
            if (p == end) return false;
            b = *p++;
        }
        if ((a|b) > 127) return false;
        if (cmd == 12) prog[ch] = a;
        if (cmd == 11 && (a == 99 || a == 103)) {
            if (a == 99) mode = (mode&63) | ((b&3)<<6);
            else {
                for (unsigned s = 6; s < 9; s++) {
                    voice[s].since = 0;
                    if (!emit(l,0x5a,0xb0+s,0)) return false;
                }
                mode = (mode&192) | (b ? 32 : 0);
            }
            if (!emit(l,0x5a,0xbd,mode)) return false;
        }
        unsigned count = mode&32 ? 6 : 9;
        if (cmd == 14 || (cmd == 11 && (a == 104 || a == 105))) {
            fine[ch] = cmd == 14 ? ((int)(a+128*b)-8192)/32 : (int)b*(a == 104 ? 1 : -1);
            for (unsigned s = 0; s < count; s++) if (voice[s].since && voice[s].chan == ch) {
                unsigned f = pitch(voice[s].note,fine[ch]);
                voice[s].high = f>>8;
                if (!emit(l,0x5a,0xa0+s,f) || !emit(l,0x5a,0xb0+s,(f>>8)|32)) return false;
            }
        }
        if (cmd != 8 && cmd != 9) continue;
        bool on = cmd == 9 && b;
        unsigned slot = 0, drum = 0, bit = 0;
        if (count == 6 && ch >= 11) {
            static const uint8_t map[] = {6,7,8,8,7};
            slot = map[ch-11];
            drum = ch;
            bit = 1u << (15-ch);
            mode &= ~bit;
            if (!emit(l,0x5a,0xbd,mode)) return false;
        } else {
            for (unsigned s = 0; s < count; s++) {
                if (voice[s].since && voice[s].chan == ch && voice[s].note == a) {
                    slot = s;
                    break;
                }
                if (voice[s].since < voice[slot].since) slot = s;
            }
            if (!on && (!voice[slot].since || voice[slot].chan != ch || voice[slot].note != a)) continue;
            if (!emit(l,0x5a,0xb0+slot,voice[slot].high)) return false;
            voice[slot].since = 0;
        }
        if (!on) continue;
        // A simple local patch when the file expects Creative's built-in bank.
        static const uint8_t fallback[11] = {1,1,28,4,0xf2,0xf2,0x74,0x74,0,0,0};
        const uint8_t *patch = prog[ch] < patches ? file+bank+16*prog[ch] : fallback;
        unsigned f = pitch(a,fine[ch]);
        if (!instrument(l,patch,slot,drum,b) || !emit(l,0x5a,0xa0+slot,f) ||
            !emit(l,0x5a,0xb0+slot,(f>>8)|(bit ? 0 : 32))) return false;
        if (bit) {
            mode |= bit;
            if (!emit(l,0x5a,0xbd,mode)) return false;
        } else voice[slot] = (tone_t){ch,a,f>>8,++serial};
    }
    return false;
}
