// SPDX-License-Identifier: GPL-3.0-only
// Four Paula channels, with independent pattern cursors. FC and Hippel
// formats share the two bytecode streams for waveform and envelope.
// Layout references and SMOD wave data: see NOTICES.md.
#include "formats.h"
#include "tags.h"
#include "synth.h"
#include "smod.h"
#include <string.h>

typedef struct {
    const int8_t *data;
    unsigned len, start, loop;
} sample;

typedef struct {
    unsigned track, row, hold, repeat, note, inst, pc, env, every, wait, sustain, pause;
    unsigned sound, pitch, depth, speed, delay, volume, slide_ticks;
    int transpose, st, vibrato, direction, slide, bend, add;
    const sample *wave;
    unsigned idx, frac, step;
    bool playing, active, looped;
} voice;

typedef struct {
    const uint8_t *raw, *order;
    unsigned length, table[3], count[3], first, end, initial;
    bool fc, coso, broken;
    synth_clock_t clock;
    unsigned wait, speed, left, fraction, loops, ticks;
    sample samples[256];
    voice v[4];
} player;

static bool fits(player *p, unsigned at, unsigned size)
{
    return at <= p->length && size <= p->length - at;
}

static bool add_wave(player *p, int i, unsigned at, unsigned length, unsigned start, unsigned loop)
{
    if (!length) return true;
    if (!fits(p, at, length)) return false;
    if (loop <= 2 || start >= length || loop > length - start) loop = 0;
    p->samples[i] = (sample){(const int8_t *)p->raw + at, length, start, loop};
    return true;
}

static bool composer(player *p)
{
    const uint8_t *s = p->raw;
    bool old = s[0] == 'S';
    unsigned header = old ? 100 : 180;
    if (p->length < header) return false;
    unsigned orders = be32(s+4);
    if (!orders && be32(s+8) >= header) orders = be32(s+8) - header;
    if (orders % 13 > 1 || orders < 13 || orders > 3329 || !fits(p,header,orders)) return false;
    p->fc = true;
    p->end = orders / 13;
    p->order = s+header;
    p->initial = 3;
    for (unsigned j = 0; j < 3; j++) {
        unsigned pos = be32(s+8+8*j), n = be32(s+12+8*j);
        if (!n || n > 16384 || (n & 63) || !fits(p,pos,n)) return false;
        p->table[j] = pos;
        p->count[j] = n/64;
    }
    unsigned at = be32(s+32);
    for (unsigned i = 0; i < 10; i++) {
        const uint8_t *a = s+40+6*i;
        unsigned n = 2*be16(a);
        if (!add_wave(p,i,at,n,be16(a+2),2*be16(a+4))) return false;
        if (n) at += n + (old ? 0 : 2);
    }
    if (old) {
        for (unsigned i = 0; i < 47; i++) {
            const uint16_t *a = wave_info + 4*i;
            p->samples[10+i] = (sample){(const int8_t *)waves+a[0],2*a[1],a[2],2*a[3]};
        }
    } else {
        at = be32(s+36);
        for (unsigned i = 0; i < 80; i++) {
            unsigned n = 2*s[100+i];
            if (!add_wave(p,10+i,at,n,0,n)) return false;
            at += n;
        }
    }
    return true;
}

static bool hippel(player *p, unsigned song, track_info_t *info)
{
    const uint8_t *s = p->raw;
    p->coso = s[0] == 'C';
    if (p->length < (p->coso ? 64 : 32)) return false;
    const uint8_t *h = s + (p->coso ? 32 : 0);
    unsigned steps = be16(h+10)+1, songs = be16(h+16), samples = be16(h+18);
    if (!songs || songs > 32 || samples > 256 || steps > 4096 || (!p->coso && h[13] != 64)) return false;
    unsigned at = 32;
    for (unsigned j = 0; j < 3; j++) {
        unsigned k = (j+1)%3;
        p->count[k] = 1 + be16(h+4+j*2);
        p->table[k] = p->coso ? be32(s+4+j*4) : at;
        if (p->count[k] > 256 || !fits(p,p->table[k],p->count[k]*(p->coso?2:64))) return false;
        at += p->count[k]*64;
    }
    unsigned order = p->coso ? be32(s+16) : at;
    if (!fits(p,order,steps*12)) return false;
    p->order = s + order;
    unsigned list = p->coso ? be32(s+20) : order + steps*12;
    if (!fits(p,list,songs*6)) return false;
    info->songs = 0;
    for (unsigned j = 0; j < songs; j++) {
        const uint8_t *q = s+list+j*6;
        unsigned a = be16(q), b = be16(q+2);
        if (a >= b || b >= steps) continue;
        if (info->songs++ == song) {
            p->first = a;
            p->end = b+1;
            p->initial = be16(q+4);
        }
    }
    if (!p->end || !p->initial || p->initial > 255) return false;
    unsigned headers = p->coso ? be32(s+24) : list + (songs+1)*6, stride = p->coso ? 10 : 30;
    if (!fits(p,headers,stride*samples)) return false;
    unsigned data = p->coso ? be32(s+28) : headers + stride*samples;
    if (data > p->length) return false;
    for (unsigned j = 0; j < samples; j++) {
        const uint8_t *q = s+headers+j*stride + (p->coso ? 0 : 18);
        unsigned offset = be32(q), rep = p->coso ? 6 : 8;
        if (offset > p->length-data || !add_wave(p,j,data+offset,2*be16(q+4),be16(q+rep),2*be16(q+rep+2)))
            return false;
    }
    return true;
}

static const uint8_t *sequence(player *p, unsigned kind, unsigned id, unsigned index, unsigned bytes)
{
    if (id >= p->count[kind] || index > 1024) return NULL;
    unsigned at = p->table[kind];
    if (p->coso) at = be16(p->raw+at+id*2);
    else {
        if (index + bytes > 64) return NULL;
        at += id*64;
    }
    return fits(p,at+index,bytes) ? p->raw+at+index : NULL;
}

static void instrument(player *p, voice *v, unsigned id)
{
    const uint8_t *q = sequence(p,2,id,0,5);
    if (!q) { v->active = v->playing = false; return; }
    v->active = true;
    v->inst = id;
    v->every = q[0];
    v->wait = 0;
    v->env = 5;
    if (p->fc || q[1] != 128) {
        v->sound = q[1];
        v->pc = v->pause = 0;
    }
    v->speed = q[2];
    v->depth = q[3];
    v->delay = q[4];
    v->vibrato = v->bend = v->slide_ticks = v->sustain = 0;
    v->direction = 1;
}

static void row(player *p, voice *v, unsigned channel)
{
    if (v->hold) { v->hold--; return; }
    for (int attempt = 0; attempt < 32; attempt++) {
        if (v->track >= p->end) {
            v->track = p->first;
            if (!channel) p->loops++;
        }
        const uint8_t *order = p->order + v->track * (p->fc?13:12);
        const uint8_t *a = order + channel * 3;
        if (!v->row) {
            v->transpose = (int8_t)a[1];
            v->st = (int8_t)a[2];
            if (!channel && p->fc && order[12]) p->speed = order[12];
        }
        const uint8_t *q = sequence(p,0,a[0],v->row,1);
        if (!q || *q == (p->coso ? 255 : 73)) {
            v->track++;
            v->row = v->repeat = 0;
            continue;
        }
        q = sequence(p,0,a[0],v->row,2);
        if (!q) break;
        v->row += 2;
        if (p->coso && (q[0] == 254 || q[0] == 253)) {
            v->repeat = q[1];
            if (q[0] == 254) continue;
            v->hold = v->repeat;
            return;
        }
        v->hold = v->repeat;
        if (p->coso || (q[0] & 127)) {
            v->note = q[0] & 127;
            if (p->fc || !(q[0] & 128))
                instrument(p,v,((q[1] & (p->fc ? 63 : 31)) + v->st) & (p->fc ? 63 : 255));
        }
        if (q[1] & 64) v->add = 0;
        if (q[1] & (p->coso ? 224 : 128)) {
            const uint8_t *speed = sequence(p,0,a[0],v->row + (p->coso ? 0 : 1),1);
            if (speed) v->add = (int8_t)*speed;
            if (p->coso) v->row++;
        }
        return;
    }
    p->broken = true;
}

static void pitch(player *p, voice *v)
{
    if (v->pause) { v->pause--; return; }
    for (int limit = 0; limit < 32; limit++) {
        const uint8_t *q = sequence(p,1,v->sound,v->pc,1);
        if (!q || *q == 225) return;
        unsigned cmd = *q;
        if (cmd < 224 || cmd > 234) { v->pitch = cmd; v->pc++; return; }
        q = sequence(p,1,v->sound,v->pc,cmd == 227 ? 3 : 2);
        if (!q) return;
        v->pc += 2;
        if (cmd == 224) v->pc = q[1] & 63;
        else if (cmd == 226 || cmd == 228) {
            v->wave = p->samples + q[1];
            v->idx = v->frac = v->looped = 0;
            v->playing = v->wave->len != 0;
            if (cmd == 226) { v->env = 5; v->wait = 0; }
        } else if (cmd == 227) {
            v->speed = q[1]; v->depth = q[2]; v->pc++;
        } else if (cmd == 231) {
            v->sound = q[1]; v->pc = 0;
        } else if (cmd == 232) { v->pause = q[1]; return; }
        else return;
    }
    p->broken = true;
}

static void level(player *p, voice *v)
{
    if (v->sustain) { v->sustain--; return; }
    if (v->slide_ticks) {
        int value = (int)v->volume + v->slide;
        v->volume = value < 0 ? 0 : value > 64 ? 64 : value;
        v->slide_ticks--;
        return;
    }
    if (v->wait) { v->wait--; return; }
    v->wait = v->every ? v->every-1 : 0;
    for (int limit = 0; limit < 32; limit++) {
        const uint8_t *q = sequence(p,2,v->inst,v->env,1);
        if (!q || *q == 225) return;
        unsigned cmd = *q;
        if (cmd < 224) {
            v->volume = cmd > 64 ? 64 : cmd;
            if (v->every) v->env++;
            return;
        }
        q = sequence(p,2,v->inst,v->env,cmd == 234 ? 3 : 2);
        if (!q) return;
        if (cmd == 224) { v->env = q[1] & 63; if (v->env < 5) v->env = 5; }
        else if (cmd == 232) { v->sustain = q[1] ? q[1]-1 : 0; v->env += 2; return; }
        else if (cmd == 234) { v->slide = (int8_t)q[1]; v->slide_ticks = q[2]; v->env += 3; return; }
        else return;
    }
    p->broken = true;
}

static void tick(player *p)
{
    static const unsigned short period[] = {
        1712,1616,1524,1440,1356,1280,1208,1140,1076,1016,960,906,
        856,808,762,720,678,640,604,570,538,508,480,453,
        428,404,381,360,339,320,302,285,269,254,240,226,
        214,202,190,180,170,160,151,143,135,127,120,113
    };
    if (!p->wait) {
        for (int i = 0; i < 4; i++) row(p,p->v+i,i);
        p->wait = p->speed;
    }
    p->wait--;
    for (int i = 0; i < 4; i++) {
        voice *v = p->v+i;
        if (!v->active) continue;
        pitch(p,v);
        level(p,v);
        unsigned note = (v->pitch + (v->pitch < 128 ? v->note + v->transpose : 0)) & 127;
        int per = note < 48 ? period[note] : note >= 60 && note < 72 ? 2*period[note-60] : 113;
        if (v->delay) v->delay--;
        else if (v->depth) {
            v->vibrato += v->speed * v->direction;
            if (v->vibrato >= (int)v->depth) { v->vibrato = v->depth; v->direction = -1; }
            if (v->vibrato <= -(int)v->depth) { v->vibrato = -(int)v->depth; v->direction = 1; }
            per += v->vibrato * (note < 12 ? 4 : note < 24 ? 2 : 1);
        }
        if (p->ticks & 1) v->bend += v->add;
        if (v->bend > 4096) v->bend = 4096;
        if (v->bend < -4096) v->bend = -4096;
        per -= v->bend;
        if (per < 113) per = 113;
        if (per > 3424) per = 3424;
        v->step = ((uint64_t)3546895 << 24) / ((unsigned)per * SYNTH_RATE);
    }
    p->ticks++;
    p->fraction += SYNTH_RATE;
    p->left = p->fraction / 50;
    p->fraction %= 50;
}

static void reset(player *p)
{
    p->speed = p->initial;
    p->clock.pos = p->loops = p->ticks = p->fraction = p->left = p->wait = 0;
    memset(p->v,0,sizeof(p->v));
    for (int i = 0; i < 4; i++) p->v[i].track = p->first;
}

static bool start(decoder_t *d, track_info_t *info)
{
    if (!d->data || d->file_size < 32) return false;
    player *p = d->priv = calloc(1,sizeof(*p));
    if (!p) return false;
    p->raw = d->data;
    p->length = d->file_size;
    unsigned song = d->song ? d->song-1 : 0;
    info->songs = 1;
    if (p->raw[0] == 'F' || p->raw[0] == 'S') {
        if (song || !composer(p)) return false;
    } else if (!hippel(p,song,info)) return false;
    reset(p);
    unsigned body = 0;
    while (!p->broken && p->loops < 2 && p->ticks < 50*60*20) {
        if (!(p->ticks & 127) && !decoder_continue()) return false;
        tick(p);
        body += p->left;
    }
    if (p->broken) return false;
    if (p->loops < 2) body = SYNTH_RATE * SYNTH_SECONDS;
    synth_length(&p->clock,body,SYNTH_FADE*SYNTH_RATE);
    info->rate = SYNTH_RATE;
    info->channels = 2;
    info->loops = true;
    info->total_frames = p->clock.end;
    reset(p);
    return true;
}

static void mix(voice *v, unsigned n, int32_t *out, int pan)
{
    if (!v->playing) return;
    const sample *s = v->wave;
    unsigned end = v->looped ? s->start+s->loop : s->len;
    int l = (256-pan)*v->volume*240, r = pan*v->volume*240;
    for (unsigned i = 0; i < n; i++) {
        if (out) {
            int x = s->data[v->idx];
            out[2*i] += x*l;
            out[2*i+1] += x*r;
        }
        v->frac += v->step;
        v->idx += v->frac >> 24;
        v->frac &= 0xffffff;
        if (v->idx >= end) {
            if (!s->loop) { v->playing = false; return; }
            v->idx = s->start + (v->idx-end) % s->loop;
            v->looped = true;
            end = s->start+s->loop;
        }
    }
}

static int play(decoder_t *d, int32_t *out, int frames)
{
    player *p = d->priv;
    int n = synth_want(&p->clock,frames);
    if (out) memset(out,0,n*8);
    for (int done = 0; done < n;) {
        if (!p->left) tick(p);
        unsigned k = p->left < n-done ? p->left : n-done;
        for (int i = 0; i < 4; i++)
            mix(p->v+i,k,out ? out+2*done : NULL,i == 1 || i == 2 ? 208 : 48);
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

static void release_player(decoder_t *d) { free(d->priv); }

const decoder_ops_t hippel_ops = {.open=start, .read=play, .seek=seek, .close=release_player};
