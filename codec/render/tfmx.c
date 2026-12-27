// SPDX-License-Identifier: GPL-3.0-only
// Four-channel TFMX. The track sequencer starts patterns, which in turn
// launch macros on any voice. Each level has its own bounded jump budget.
// Format and period reference: libtfmxaudiodecoder (see NOTICES.md).
#include "formats.h"
#include "tags.h"
#include "synth.h"
#include <string.h>
#include <strings.h>

typedef struct {
    unsigned base, pc, back, resume, wait, count;
} stream;

typedef struct {
    stream code;
    unsigned note, prev, level, vol, period, goal, glide, pitch, offset, len;
    unsigned pos, left, frac, dma, attack, rate, count, target, depth, vibr;
    int detune, delta;
    bool run, key;
} voice;

typedef struct {
    synth_clock_t clock;
    const uint8_t *m, *s;
    uint8_t *owned;
    unsigned n, bytes, order, patterns, macros, first, last, tempo;
    stream pat[8];
    int trans[8];
    voice ch[4];
    unsigned row, loops, times, speed, wait, bpm, rem, left;
    bool broken;
} player;

static bool samples(player *p, const char *path)
{
    if (!path || *path == '*') return false;
    const char *dot = strrchr(path,'.');
    if (!dot || dot-path > 250) return false;
    char name[256];
    memcpy(name,path,dot-path);
    memcpy(name+(dot-path),".smpl",6);
    decoder_t *d = rnd_side(name);
    if (!d) {
        memcpy(name+(dot-path),".SMPL",6);
        d = rnd_side(name);
    }
    if (!d && !strncasecmp(path,"mdat.",5) && strlen(path)<sizeof(name)) {
        strcpy(name,path);
        memcpy(name,"smpl",4);
        d = rnd_side(name);
        if (!d) { memcpy(name,"SMPL",4); d = rnd_side(name); }
    }
    if (!d) { rnd_blame(RND_MISSING); return false; }
    p->bytes = d->file_size;
    if (p->bytes && p->bytes <= 4194304) p->owned = malloc(p->bytes);
    p->s = p->owned;
    bool ok = p->owned && dio_read(d,p->owned,p->bytes) == p->bytes;
    free(d);
    return ok;
}

static bool load(player *p, decoder_t *d, track_info_t *info)
{
    const uint8_t *s = d->data;
    unsigned n = d->file_size;
    if (!s || n < 512) return false;
    if (!memcmp(s,"TFHD",4) || !memcmp(s,"TFMX-MOD",8)) {
        bool hd = s[1] == 'F' && s[2] == 'H';
        unsigned h = hd ? be32(s+4) : 20;
        if (h < 18 || h > n) return false;
        unsigned m = hd ? be32(s+10) : le32(s+8)-h;
        if (m < 512 || m > n-h) return false;
        p->bytes = hd ? be32(s+14) : n-h-m;
        if (!p->bytes || p->bytes > n-h-m) return false;
        s += h;
        p->s = s+m;
        n = m;
    }
    if (memcmp(s,"TFMX-SONG",9) && memcmp(s,"TFMX ",5)) return false;
    // First line of the six Amiga Latin-1 comment lines.
    char title[81];
    unsigned k = 0;
    for (int j = 16; j < 56 && s[j] >= 32; j++) {
        if (s[j] < 128) title[k++] = s[j];
        else { title[k++] = 192 | (s[j]>>6); title[k++] = 128 | (s[j]&63); }
    }
    while (k && title[k-1]==' ') k--;
    title[k] = 0;
    format_tag(info,"ALBUM",TEXT_UTF8,title,k);
    p->m = s;
    p->n = n;
    p->order = be32(s+464);
    p->patterns = be32(s+468);
    p->macros = be32(s+472);
    if (!(p->order|p->patterns|p->macros)) {
        p->order = 2048;
        p->patterns = 1024;
        p->macros = 1536;
    }
    if (p->order > n-16 || p->patterns > n-4 || p->macros > n-4) return false;
    unsigned song = d->song ? d->song-1 : 0;
    info->songs = 0;
    for (unsigned i = 0; i < 32; i++) {
        unsigned a = be16(s+256+i*2), b = be16(s+320+i*2), t = be16(s+384+i*2);
        if (a > b || b > 511 || (i && (b == 511 || !(b|t))) || t > 511 || (b+1)*16 > n-p->order) continue;
        if (info->songs++ == song) {
            p->first = a;
            p->last = b;
            p->tempo = t;
        }
    }
    return song < info->songs && (p->s || samples(p,d->path));
}

static unsigned code(player *p, unsigned table, unsigned num)
{
    unsigned at = table+4*(num&127);
    unsigned pos = at <= p->n-4 ? be32(p->m+at) : 0;
    return pos >= 512 && pos <= p->n-4 ? pos : 0;
}

static const uint8_t *next(player *p, stream *s)
{
    if (!s->base || s->pc > (p->n-4-s->base)/4) { s->base = 0; return NULL; }
    return p->m + s->base + 4*s->pc++;
}

static bool repeat(unsigned *left, unsigned count)
{
    if (!*left) *left = count+1;
    return --*left != 0;
}

static void jump(stream *s, unsigned to, unsigned pc, bool call)
{
    if (call) { s->back = s->base; s->resume = s->pc; }
    s->base = to;
    s->pc = pc;
}

static int period(unsigned note)
{
    static const uint16_t table[] = {
        1710,1614,1524,1438,1357,1281,1209,1141,1077,1017,960,908,
        856,810,764,720,680,642,606,571,539,509,480,454,
        428,404,381,360,340,320,303,286,270,254,240,227,
        214,202,191,180,170,160,151,143,135,127,120,113
    };
    note &= 63;
    return table[note < 48 ? note : 36+note%12];
}

static void note(voice *v, int n, int detune)
{
    int value = period(n)*(256+v->detune+detune)/256;
    v->goal = value < 113 ? 113 : value > 4095 ? 4095 : value;
    if (!v->glide || !v->period) v->period = v->goal;
}

static void macro(player *p, voice *v)
{
    stream *s = &v->code;
    if (s->wait) { s->wait--; return; }
    if (v->dma && v->run) return;
    for (int limit = 0; limit < 64; limit++) {
        const uint8_t *q = next(p,s);
        if (!q) return;
        unsigned op = q[0], b = q[1], c = q[2], d = q[3], w = be16(q+2), x = (b<<16)|w;
        switch (op) {
        case 0: case 19:
            if (!op) v->glide = v->depth = v->rate = 0;
            v->run = false;
            if (c || d) v->vol = c ? d : 3*v->level+d;
            if (b) return;
            break;
        case 1: v->run = true; v->left = v->frac = 0; break;
        case 2: v->offset = x & ~1u; break;
        case 3: v->len = w*2; break;
        case 4: s->wait = w; return;
        case 5: case 16:
            if ((op==5 || v->key) && repeat(&s->count,b)) s->pc = w;
            break;
        case 6: case 21: jump(s,code(p,p->macros,b),w,op==21); break;
        case 7: s->base = 0; return;
        case 8: case 9: case 31:
            note(v,b+(op==8?v->note:op==31?v->prev:0),(int16_t)w);
            break;
        case 10: v->glide = v->depth = v->rate = 0; break;
        case 11: v->glide = w; break;
        case 12: v->vibr = b/2; v->depth = b; v->delta = (int8_t)d; break;
        case 13: case 14:
            if (c==254) note(v,v->note+b,0);
            v->vol = d + (op==13 ? 3*v->level : 0);
            break;
        case 15: v->attack = b; v->rate = v->count = c; v->target = d; break;
        case 17: v->offset = (v->offset+(int16_t)w)&0xffffff; break;
        case 18: v->len = (v->len+2*(int16_t)w)&0x1fffe; break;
        case 20: if (v->key && repeat(&s->count,d)) { s->pc--; return; } break;
        case 22: jump(s,s->back,s->resume,false); break;
        case 23: v->period = v->goal = w; break;
        case 24: v->offset += x; v->len = v->len > x ? v->len-x : 0; break;
        case 25: v->len = 0; break;
        case 26: v->dma = w+1; return;
        case 28: case 29: if ((op==28?v->note:v->vol)>b) s->pc = w; break;
        }
    }
    p->broken = true;
}

static void order(player *p)
{
    for (int limit = 0; limit < 32; limit++) {
        if (p->row > p->last) { p->row = p->first; p->loops++; }
        const uint8_t *q = p->m+p->order+16*p->row++;
        unsigned cmd = be16(q), a = be16(q+4), b = be16(q+6);
        if (cmd == 0xeffe || (cmd & 0xfffc) == 0xfa00) {
            if (cmd != 0xeffe) { a = be16(q+2); b = be16(q+4); cmd &= 3; }
            else cmd = be16(q+2);
            if (!cmd) p->row = p->last+1;
            else if (cmd==1 && a >= p->first && a <= p->last) {
                if (!b || b==65535) { p->loops++; p->row = a; }
                else if (repeat(&p->times,b)) p->row = a;
            } else if (cmd==2) {
                p->speed = a & 255;
                if (b >= 16 && b <= 511) p->bpm = b;
            }
            continue;
        }
        for (int i = 0; i < 8; i++,q+=2) {
            if (*q == 0x80) continue;
            p->trans[i] = (int8_t)q[1];
            p->pat[i] = (stream){.base = *q < 128 ? code(p,p->patterns,*q) : 0};
        }
        return;
    }
    p->broken = true;
}

// True advances the whole sequencer, not just this pattern.
static bool pattern(player *p, int i)
{
    stream *s = p->pat+i;
    if (s->wait) { s->wait--; return false; }
    for (int limit = 0; limit < 64; limit++) {
        const uint8_t *q = next(p,s);
        if (!q) return false;
        unsigned a = q[0], b = q[1], c = q[2], d = q[3], w = be16(q+2);
        voice *v = &p->ch[c&3];
        if (a < 192) {
            v->prev = v->note;
            v->note = (a+p->trans[i])&63;
            v->level = c>>4;
            v->detune = a < 127 ? (int8_t)d : 0;
            v->code = (stream){.base=code(p,p->macros,b)};
            v->key = true;
            v->dma = 0;
            if (a >= 127) { s->wait = d; return false; }
        } else if (a < 240) {
            v->glide = d;
            note(v,a+p->trans[i],0);
        } else switch (a) {
        case 240: return true;
        case 241: if (repeat(&s->count,b)) s->pc = w; break;
        case 242: case 248: jump(s,code(p,p->patterns,b),w,a==248); break;
        case 243: s->wait = b; return false;
        case 244: case 254: s->base = 0; return false;
        case 245: v->key = false; break;
        case 246: v->vibr = b/2; v->depth = b; v->delta = (int8_t)d; break;
        case 247: v->attack = b; v->rate = v->count = c>>4; v->target = d; break;
        case 249: jump(s,s->back,s->resume,false); break;
        }
    }
    p->broken = true;
    return false;
}

static void reset(player *p)
{
    p->broken = false;
    p->clock.pos = p->loops = p->times = p->rem = p->wait = p->left = 0;
    p->row = p->first;
    p->bpm = p->tempo >= 16 ? p->tempo : 125;
    p->speed = p->tempo >= 16 ? 5 : p->tempo;
    memset(p->pat,0,sizeof(p->pat));
    memset(p->ch,0,sizeof(p->ch));
    order(p);
}

static void tick(player *p, bool scan)
{
    if (!p->wait) {
        for (int pass = 0; pass < 16; pass++) {
            int i;
            for (i = 0; i < 8; i++) if (pattern(p,i)) break;
            if (i == 8) break;
            if (pass == 15) { p->broken = true; return; }
            order(p);
        }
        p->wait = p->speed;
    } else p->wait--;
    p->rem += SYNTH_RATE*5;
    p->left = p->rem/(2*p->bpm);
    p->rem %= 2*p->bpm;
    if (scan) return;
    for (int i = 0; i < 4; i++) {
        voice *v = p->ch+i;
        macro(p,v);
        if (v->rate && v->count && !--v->count) {
            v->count = v->rate;
            int diff = (int)v->target-(int)v->vol;
            if (diff > (int)v->attack) v->vol += v->attack;
            else if (diff < -(int)v->attack) v->vol -= v->attack;
            else { v->vol = v->target; v->rate = 0; }
        }
        if (v->glide && v->period != v->goal) {
            unsigned step = 1+(v->period*v->glide>>8);
            if (v->period > v->goal) v->period -= step < v->period-v->goal ? step : v->period-v->goal;
            else v->period += step < v->goal-v->period ? step : v->goal-v->period;
        }
        int per = v->period;
        if (v->depth) {
            if (!v->vibr) { v->vibr = v->depth; v->delta = -v->delta; }
            per += ((int)v->vibr-(int)v->depth/2)*v->delta;
            v->vibr--;
        }
        if (per < 113) per = 113;
        v->pitch = ((uint64_t)3546895<<24)/((unsigned)per*SYNTH_RATE);
    }
}

static bool start(decoder_t *d, track_info_t *info)
{
    player *p = d->priv = calloc(1,sizeof(*p));
    if (!p || !load(p,d,info)) return false;
    reset(p);
    unsigned body = 0;
    for (int i = 0; i < 60000 && !p->broken && p->loops < 2; i++) {
        if (!(i&127) && !decoder_continue()) return false;
        tick(p,true);
        body += p->left;
        if (body > SYNTH_RATE*1200) break;
    }
    if (p->broken) return false;
    if (p->loops < 2) body = SYNTH_RATE*SYNTH_SECONDS;
    synth_length(&p->clock,body,SYNTH_FADE*SYNTH_RATE);
    info->total_frames = p->clock.end;
    info->rate = SYNTH_RATE;
    info->channels = 2;
    info->loops = true;
    reset(p);
    return true;
}

static void mix(player *p, voice *v, unsigned n, int32_t *out, int pan)
{
    int gain = (v->vol > 64 ? 64 : v->vol)*240;
    for (unsigned i = 0; i < n && v->run; i++) {
        if (!v->left) {
            if (!v->len || v->offset > p->bytes || v->len > p->bytes-v->offset) { v->run = false; return; }
            v->pos = v->offset;
            v->left = v->len;
        }
        if (out) {
            int x = (int8_t)p->s[v->pos]*gain;
            out[2*i] += x*(256-pan);
            out[2*i+1] += x*pan;
        }
        v->frac += v->pitch;
        if (v->frac >= 1u<<24) {
            v->frac -= 1u<<24;
            v->pos++;
            if (!--v->left && v->dma) v->dma--;
        }
    }
}

static int play(decoder_t *d, int32_t *out, int frames)
{
    player *p = d->priv;
    int n = synth_want(&p->clock,frames);
    if (out) memset(out,0,n*8);
    for (int done = 0; done < n;) {
        if (!p->left) tick(p,false);
        if (p->broken) return 0;
        unsigned k = p->left < n-done ? p->left : n-done;
        for (int i = 0; i < 4; i++)
            mix(p,p->ch+i,k,out ? out+2*done : NULL,i == 1 || i == 2 ? 208 : 48);
        p->left -= k;
        done += k;
    }
    if (out) synth_advance32(&p->clock,out,n,2);
    else p->clock.pos += n;
    return n;
}

static uint64_t seek(decoder_t *d, uint64_t frame)
{
    player *p = d->priv;
    if (frame < p->clock.pos) reset(p);
    if (frame > p->clock.end) frame = p->clock.end;
    while (p->clock.pos < frame && decoder_continue()) {
        uint64_t n = frame - p->clock.pos;
        if (!play(d,NULL,n > 4096 ? 4096 : n)) break;
    }
    return p->clock.pos;
}

static void release_player(decoder_t *d) { player *p = d->priv; if (p) free(p->owned); free(p); }

const decoder_ops_t tfmx_ops = {.open=start, .read=play, .seek=seek, .close=release_player};
