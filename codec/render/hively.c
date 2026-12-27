// SPDX-License-Identifier: GPL-3.0-only
// AHX/HVL synthesis. Track rows run at the song speed, instrument programs
// and envelopes at the interrupt rate. No bank of prefiltered waves.
#include "formats.h"
#include "tags.h"
#include "synth.h"
#include <string.h>

typedef struct {
    const uint8_t *ins;
    unsigned phase, step, wave, width, age, row, wait, speed, pan, level, gain;
    int note, base, transpose, pitch, slide, fine, duty, volume;
    bool fixed;
} voice;
typedef struct {
    const uint8_t *positions, *instruments[65], *tracks[256];
    bool hvl;
    unsigned channels, rows, count, restart, first, rate;
    synth_clock_t clock;
    unsigned pos, row, speed, wait, fraction, left, endings, jump, target;
    voice v[16];
} player;

static void reset(player *p)
{
    p->clock.pos = p->fraction = p->left = p->row = p->wait = p->endings = 0;
    p->pos = p->first;
    p->speed = 6;
    p->jump = UINT32_MAX;
    p->target = 0;
    memset(p->v,0,sizeof(p->v));
    for (unsigned i = 0; i < p->channels; i++) {
        p->v[i].pan = (i%4 == 1 || i%4 == 2) ? 208 : 48;
        p->v[i].gain = 64;
    }
}

static void effect(player *p, voice *v, unsigned fx, unsigned x)
{
    switch (fx) {
    case 1: v->slide = -(int)x; break;
    case 2: v->slide = x; break;
    case 7: v->pan = x^128; break;
    case 9: v->duty = x; break;
    case 11: p->jump = 10*(x>>4)+(x&15); break;
    case 12: if (x <= 64) v->volume = x; break;
    case 13: p->jump = p->pos+1; p->target = 10*(x>>4)+(x&15); break;
    case 15: if (x) p->speed = x; else p->endings++; break;
    }
}

static void row(player *p)
{
    const uint8_t *pos = p->positions+2*p->channels*p->pos;
    for (unsigned i = 0; i < p->channels; i++,pos+=2) {
        voice *v = p->v+i;
        v->slide = 0;
        v->transpose = (int8_t)pos[1];
        const uint8_t *s = p->tracks[pos[0]];
        if (!s) continue;
        if (p->hvl) {
            for (unsigned j = 0; j < p->row; j++) s += *s == 63 ? 1 : 5;
            if (s[0] == 63) continue;
        } else s += p->row*3;
        unsigned note = p->hvl ? s[0] : s[0]>>2;
        unsigned ins = p->hvl ? s[1] : (s[0]&3)*16+(s[1]>>4);
        if (note) v->note = note, v->pitch = 0;
        if (ins && ins <= 64 && p->instruments[ins]) {
            v->ins = p->instruments[ins];
            v->width = v->ins[1]&7;
            v->volume = v->ins[0];
            v->speed = v->ins[20];
            v->age = v->wait = v->row = v->fine = 0;
            v->gain = 64;
            v->duty = 32;
        }
        if (p->hvl) {
            effect(p,v,s[2]>>4,s[3]);
            effect(p,v,s[2]&15,s[4]);
        } else effect(p,v,s[1]&15,s[2]);
    }
    p->wait = p->speed;
}

static unsigned envelope(const uint8_t *s, unsigned t)
{
    unsigned last = 0;
    for (unsigned stage = 2; stage <= 7; stage += stage == 6 ? 1 : 2) {
        unsigned duration = s[stage], next = stage == 6 ? last : s[stage+1];
        if (t < duration) return (last*(duration-t-1)+next*(t+1))/duration;
        t -= duration;
        last = next;
    }
    return last;
}

static void instrument(voice *v, unsigned fx, int x)
{
    switch (fx) {
    case 1: v->fine = -x; break;
    case 2: v->fine = x; break;
    case 3: v->duty = x; break;
    case 5: v->row = x; break;
    case 9: v->pan = x^128; break;
    case 12: if (x <= 64) v->gain = x; break;
    case 15: v->speed = x; break;
    }
}

static void advance(voice *v, bool hvl)
{
    const uint8_t *s = v->ins;
    if (!s) return;
    if (v->wait) v->wait--;
    if (!v->wait && v->row < s[21]) {
        const uint8_t *a = s+22+(hvl ? 5 : 4)*v->row++;
        unsigned wave = hvl ? a[1]&7 : ((a[0]&3)<<1)+(a[1]>>7);
        unsigned note = a[hvl ? 2 : 1];
        if (wave) v->wave = wave, v->fine = 0;
        if (note&63) v->base = note&63, v->fixed = (note&64) != 0;
        for (unsigned i = 0; i < 2; i++) {
            unsigned fx = hvl ? (a[i]>>(3*i))&15 : (a[0]>>(2+i*3))&7;
            if (!hvl && fx >= 6) fx = fx == 6 ? 12 : 15;
            instrument(v,fx,a[(hvl ? 3 : 2)+i]);
        }
        v->wait = v->speed;
    }
    int n = v->base + (v->fixed ? 0 : v->note+v->transpose-1);
    if (n < 1) n = 1;
    if (n > 60) n = 60;
    static const unsigned period[] = {3424,3232,3048,2880,2712,2560,2416,2280,2152,2032,1920,1812};
    v->pitch += v->slide+v->fine;
    int d = (int)(period[(n-1)%12] >> ((n-1)/12))+v->pitch;
    if (d < 113) d = 113;
    if (d > 3424) d = 3424;
    v->step = ((uint64_t)3546895<<32)/((uint64_t)d*SYNTH_RATE*(4u<<v->width));
    v->level = envelope(s,v->age++)*v->volume*v->gain >> 12;
    if (v->level > 64) v->level = 64;
}

static void tick(player *p)
{
    if (!p->wait) row(p);
    for (unsigned i = 0; i < p->channels; i++) advance(p->v+i,p->hvl);
    if (!--p->wait && (++p->row >= p->rows || p->jump != UINT32_MAX)) {
        unsigned next = p->jump == UINT32_MAX ? p->pos+1 : p->jump;
        if (next >= p->count || next <= p->pos) p->endings++;
        p->pos = next >= p->count ? p->restart : next;
        p->row = p->target < p->rows ? p->target : 0;
        p->target = 0;
        p->jump = UINT32_MAX;
    }
    p->fraction += SYNTH_RATE;
    p->left = p->fraction / p->rate;
    p->fraction %= p->rate;
}

static bool start(decoder_t *d, track_info_t *info)
{
    const uint8_t *s = d->data;
    unsigned n = d->file_size;
    if (!s || n < 16) return false;
    player *p = d->priv = calloc(1,sizeof(*p));
    if (!p) return false;
    p->hvl = s[0] == 'H';
    p->channels = p->hvl ? 4+(s[8]>>2) : 4;
    p->count = be16(s+6)&4095;
    p->rows = s[10];
    p->rate = 50*(1+((s[6]>>5)&3));
    p->restart = be16(s+8)&1023;
    info->songs = 1+s[13];
    unsigned sub = d->song ? d->song-1 : 0;
    unsigned at = p->hvl ? 16 : 14;
    if (!p->count || p->count > 1000 || !p->rows || p->rows > 64 || s[12] > 64 || p->channels > 16 ||
        p->restart >= p->count || sub > s[13] || n-at < s[13]*2+p->channels*2*p->count) return false;
    p->first = sub ? be16(s+at+sub*2-2) : 0;
    if (p->first >= p->count) return false;
    at += 2*s[13];
    p->positions = s+at;
    at += 2*p->channels*p->count;
    for (unsigned i = s[6]>>7; i <= s[11]; i++) {
        p->tracks[i] = s+at;
        for (unsigned j = 0; j < p->rows; j++) {
            if (at >= n) return false;
            at += p->hvl ? s[at] == 63 ? 1 : 5 : 3;
            if (at > n) return false;
        }
    }
    for (unsigned i = 1; i <= s[12]; i++) {
        if (n-at < 22 || (s[at+1]&7) > 5) return false;
        p->instruments[i] = s+at;
        at += 22+s[at+21]*(p->hvl ? 5 : 4);
        if (at > n) return false;
    }
    unsigned names = be16(s+4);
    if (names >= at && names < n) format_tag(info,"TITLE",TEXT_LEGACY,s+names,n-names);
    reset(p);
    unsigned frames = 0;
    while (p->endings < 2 && frames < SYNTH_RATE*SYNTH_SECONDS) {
        tick(p);
        frames += p->left;
    }
    synth_length(&p->clock,frames,SYNTH_FADE*SYNTH_RATE);
    info->rate = SYNTH_RATE;
    info->channels = 2;
    info->loops = true;
    info->total_frames = p->clock.end;
    reset(p);
    return true;
}

static int play(decoder_t *d, int32_t *out, int frames)
{
    player *p = d->priv;
    int n = synth_want(&p->clock,frames);
    memset(out,0,n*8);
    for (int done = 0; done < n;) {
        if (!p->left) tick(p);
        unsigned k = p->left < n-done ? p->left : n-done;
        for (unsigned i = 0; i < p->channels; i++) {
            voice *v = p->v+i;
            if (!v->wave || !v->level) continue;
            int l = v->level*(256-v->pan)*48, r = v->level*v->pan*48;
            for (unsigned j = 0; j < k; j++,v->phase+=v->step) {
                unsigned phase = v->phase >> 24;
                int sample = v->wave == 1 ? (phase < 128 ? (int)phase*2-128 : 383-(int)phase*2) :
                    v->wave == 2 ? (int)phase-128 : v->wave == 3 ? (int)phase < v->duty*4 ? 127 : -128 :
                    (int)(((v->phase>>12)*2654435761u)>>24)-128;
                out[2*(done+j)] += sample*l;
                out[2*(done+j)+1] += sample*r;
            }
        }
        done += k;
        p->left -= k;
    }
    synth_advance32(&p->clock,out,n,2);
    return n;
}

static uint64_t seek(decoder_t *d, uint64_t frame)
{
    player *p = d->priv;
    if (frame < p->clock.pos) reset(p);
    if (frame > p->clock.end) frame = p->clock.end;
    while (p->clock.pos < frame && decoder_continue()) {
        if (!p->left) tick(p);
        unsigned k = frame-p->clock.pos < p->left ? frame-p->clock.pos : p->left;
        for (unsigned i = 0; i < p->channels; i++) {
            voice *v = p->v+i;
            if (v->level && v->wave) v->phase += k*v->step;
        }
        p->left -= k;
        p->clock.pos += k;
    }
    return p->clock.pos;
}

static void close_player(decoder_t *d) { free(d->priv); }
const decoder_ops_t hively_ops = {.open=start, .read=play, .seek=seek, .close=close_player};
