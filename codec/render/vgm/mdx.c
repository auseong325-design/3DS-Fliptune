// SPDX-License-Identifier: GPL-3.0-only
// Sharp X68000, standard nine-channel MXDRV files. Decode the time line on
// open. PCM stays packed: the VGM stream reader feeds the rack's OKI chip.
#include "log.h"
#include <strings.h>

typedef struct {
    uint32_t at;
    int remaining, gate, pitch, slide, detune, note;
    uint8_t bank, volume, pan, quant, delay, freq, depth, times[8], loops;
    bool wait, tied, on, done;
} part_t;

static bool pdx(log_t *l, const uint8_t *name, unsigned len, unsigned *size)
{
    if (!len) return true;
    if (len > 250 || *name == '*') return false;
    char path[256];
    memcpy(path, name, len);
    if (len < 4 || strncasecmp(path + len - 4, ".pdx", 4)) memcpy(path + len, ".PDX", 5);
    else path[len] = 0;
    decoder_t *side = rnd_side(path);
    if (!side) { rnd_blame(RND_MISSING); return false; }
    unsigned n = side->file_size;
    uint8_t *dst = n >= 768 && n <= (4 << 20) ? log_space(l, n+17) : NULL;
    bool ok = dst && dio_read(side, dst+7, n) == n;
    free(side);
    if (!ok) return false;
    *size = n;
    put32(l->data+0x90, 8000000);
    memcpy(dst, "\x67\x66\x04", 3);
    put32(dst+3, n);
    memcpy(dst+7+n, "\x90\0\x17\0\1\x91\0\4\1\0", 10);
    return true;
}

static bool off(log_t *l, unsigned ch)
{
    if (ch < 8) return emit(l, 0x54, 8, ch);
    uint8_t *p = log_space(l, 5);
    if (p) memcpy(p, "\x94\0\xb7\0\1", 5);
    return p != NULL;
}

static bool sample(log_t *l, part_t *s, unsigned size)
{
    unsigned entry = (96*s->bank+s->note)*8;
    if (entry+8 > size || s->freq > 4) return false;
    const uint8_t *p = l->data+263+entry;
    unsigned at = be32(p), n = be32(p+4);
    if (!n) return true;
    if (at < 768 || at > size || n > size-at) return false;
    const unsigned div[] = {0,1,2,1,2}, rate[] = {1953,2604,3906,5208,7813};
    unsigned clock = s->freq < 3 ? 4000000 : 8000000;
    for (unsigned k = 0; k < 4; k++) if (!emit(l, 0xb7, 8+k, clock >> (k*8))) return false;
    if (!emit(l, 0xb7, 12, div[s->freq]) || !emit(l, 0xb7, 2, s->pan ^ 3) || !emit(l, 0xb7, 0, 2)) return false;
    uint8_t *cmd = log_space(l, 17);
    if (!cmd) return false;
    cmd[0] = 0x92; cmd[1] = 0;
    put32(cmd+2, rate[s->freq]);
    cmd[6] = 0x93; cmd[7] = 0;
    put32(cmd+8, at);
    cmd[12] = 1;
    put32(cmd+13, n);
    return true;
}

static bool tune(log_t *l, unsigned ch, int pitch)
{
    static const uint8_t kc[] = {0,1,2,4,5,6,8,9,10,12,13,14};
    int key = (pitch >> 14) + 2; // MDX starts on D#, key code zero is C#.
    if (key < 0) key = 0;
    if (key > 95) key = 95;
    return emit(l,0x54,0x28+ch,key/12*16+kc[key%12]) && emit(l,0x54,0x30+ch,pitch>>6 & 252);
}

static bool instrument(log_t *l, unsigned ch, const part_t *s, const uint8_t *v)
{
    static const uint8_t carriers[] = {8,8,8,8,12,14,14,15};
    static const uint8_t attenuation[] = {42,40,37,34,32,29,26,24,21,18,16,13,10,8,5,2};
    int add = s->volume >= 128 ? 255-s->volume : attenuation[s->volume & 15];
    if (!v || !emit(l,0x54,0x20+ch,(v[1]&63) | s->pan<<6)) return false;
    for (unsigned k = 0; k < 24; k++) {
        int x = v[3+k];
        if (k/4 == 1 && (carriers[v[1]&7] >> (k%4) & 1)) {
            x += add;
            if (x > 127) x = 127;
        }
        if (!emit(l,0x54,0x40+32*(k/4)+8*(k%4)+ch,x)) return false;
    }
    return true;
}

bool mdx(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    unsigned pos = 0, size = 0;
    while (pos+3 <= n && pos < 1024 && memcmp(p+pos,"\r\n\x1a",3)) pos++;
    if (pos+3 >= n || pos == 1024) return false;
    format_tag(info, "TITLE", TEXT_SJIS, p, pos);
    pos += 3;
    const uint8_t *zero = memchr(p+pos,0,n-pos);
    if (!zero || !pdx(l,p+pos,zero-p-pos,&size)) return false;
    n -= zero+1-p;
    p = zero+1;
    if (n < 20 || be16(p+2) != 20) { rnd_blame(RND_UNSUPPORTED); return false; }
    put32(l->data+0x30,4000000);
    const uint8_t *voice[256] = {0};
    for (unsigned v = be16(p); v+27 <= n; v += 27) voice[p[v]] = p+v;
    part_t part[9] = {0};
    for (unsigned i = 0; i < 9; i++) {
        unsigned at = be16(p+2+i*2);
        if (at < 20 || at >= n) return false;
        part[i] = (part_t){.at=at,.pan=3,.volume=12,.quant=8,.freq=4};
    }
    unsigned tempo = 200, budget = 1000000;
    for (unsigned ticks = 0; ticks < 400000; ticks++) {
        bool live = false;
        for (unsigned ch = 0; ch < 9; ch++) {
            part_t *s = part+ch;
            if (s->done || s->wait) continue;
            if (s->gate && !--s->gate && s->on) {
                if (!off(l,ch)) return false;
                s->on = false;
            }
            if (s->remaining) {
                if (s->slide && s->on && ch < 8 && !tune(l,ch,s->pitch += s->slide)) return false;
                s->remaining--;
            }
            while (!s->remaining && !s->done && !s->wait) {
                if (!budget-- || s->at >= n) return false;
                unsigned op = p[s->at++];
                const uint8_t *args = p+s->at;
                if (op < 128) {
                    if (s->on && !off(l,ch)) return false;
                    s->on = s->tied = false;
                    s->remaining = op+1;
                    s->slide = 0;
                    break;
                }
                if (op < 0xe0) {
                    if (s->at == n) return false;
                    s->remaining = p[s->at++]+1;
                    s->note = op-128;
                    s->pitch = (s->note*64+s->detune)*256;
                    int gate = s->quant > 128 ? s->remaining+s->quant-256 : s->remaining*s->quant/8;
                    s->gate = s->tied ? 0 : gate < 1 ? 1 : gate;
                    if (ch < 8) {
                        const uint8_t *v = voice[s->bank];
                        if (!instrument(l,ch,s,v) || !tune(l,ch,s->pitch) ||
                            (!s->on && !emit(l,0x54,8,ch | ((v[2]&15)<<3)))) return false;
                    } else if (!sample(l,s,size)) return false;
                    s->on = true;
                    s->tied = false;
                    break;
                }
                static const uint8_t lengths[] = {2,0,1,1,1,1,1,0,1,1,1,2,2,2,2,2,0,1,0,0,1,1,1,2,1};
                if (op < 0xe7) return false;
                unsigned need = lengths[op-0xe7];
                if (n-s->at < need) return false;
                int a = need ? args[0] : 0;
                if (op == 0xf1 && a) need = 2;
                if (op >= 0xea && op <= 0xec && a < 128) need = 5;
                if (n-s->at < need) return false;
                int b = need >= 2 ? (int16_t)be16(args) : 0;
                s->at += need;
                switch (op) {
                case 0xff: tempo = a; break;
                case 0xfe: if (!emit(l,0x54,a,args[1])) return false; break;
                case 0xfd: s->bank = a; break;
                case 0xfc: s->pan = a&3; break;
                case 0xfb: s->volume = a; break;
                case 0xfa: if (s->volume && s->volume != 128) s->volume--; break;
                case 0xf9: if (s->volume != 15 && s->volume < 255) s->volume++; break;
                case 0xf8: s->quant = a; break;
                case 0xf7: s->tied = true; break;
                case 0xf6:
                    if (s->depth == 8) return false;
                    s->times[s->depth++] = a;
                    break;
                case 0xf5:
                    if (!s->depth || b >= 0) return false;
                    if (--s->times[s->depth-1]) s->at += b;
                    else s->depth--;
                    break;
                case 0xf4:
                    if (!s->depth) return false;
                    if (s->times[s->depth-1] == 1) { s->depth--; s->at += b+2; }
                    break;
                case 0xf3: s->detune = b; break;
                case 0xf2: s->slide = b; break;
                case 0xf1:
                    if (a && b < 0 && !s->loops++) s->at += b;
                    else {
                        s->done = true;
                        if (s->on && !off(l,ch)) return false;
                    }
                    break;
                case 0xf0: s->delay = a; break;
                case 0xef: if (a < 9) part[a].wait = false; break;
                case 0xee: s->wait = true; break;
                case 0xed:
                    if (ch == 8) s->freq = a;
                    else if (!emit(l,0x54,15,a)) return false;
                    break;
                case 0xea:
                    if (need == 5 && ch < 8 &&
                        (!emit(l,0x54,0x1b,a&3) || !emit(l,0x54,0x18,args[1]) ||
                         !emit(l,0x54,0x19,args[2]|128) || !emit(l,0x54,0x19,args[3]&127) ||
                         !emit(l,0x54,0x38+ch,args[4]))) return false;
                    break;
                }
            }
            live |= !s->done && !s->wait;
        }
        if (!live) {
            for (unsigned i = 0; i < 9; i++) if (!part[i].done) return false;
            return true;
        }
        if (!elapse(l,1,256*(256-tempo),1000000)) return false;
    }
    return false;
}
