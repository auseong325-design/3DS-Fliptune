// SPDX-License-Identifier: GPL-3.0-only
// ZX Spectrum. Decode orders once, on open. The VGM rack owns both AYs.
#include "log.h"

typedef struct {
    unsigned at, skip, delay, sample, ornament, s, o, note, volume;
    unsigned target, pitch, rate, timer, on, off, gate;
    int gain, noise, env, step, slide, goal;
    bool active, envelope, portamento;
    unsigned base_noise, sloop, oloop, initial;
    int shift, last_tone;
    bool release, release_orn, use_orn, control, repeat;
    unsigned saved, orn_noise;
} channel;

typedef struct {
    const uint8_t *p;
    unsigned size, order, row, speed, wait, noise, noise_add, env, rate, timer;
    unsigned version, table, mirror;
    int step;
    channel ch[3];
    uint8_t last[14], reg[14];
} tracker;

static int clamp(int x, int hi)
{
    return x < 0 ? 0 : x > hi ? hi : x;
}

#include "zx_tables.h"

// A bit per rounded entry above the first octave, plus four editor exceptions.
static int pitch(unsigned id, unsigned note)
{
    unsigned oct = note/12, key = note%12;
    const uint16_t *table = tuning[id];
    int n = table[key] >> oct;
    if (oct) n += (table[11+oct] >> key)&1;
    if (id == 2) n += note == 23 ? 13 : note == 46 ? -1 : 0;
    if (id == 3 && (note == 86 || note == 87)) n += 2;
    return n;
}

static int period(tracker *t, int note)
{
    return pitch(t->table,note);
}

static bool row(tracker *t, channel *c)
{
    if (c->skip) { --c->skip; return true; }
    const uint8_t *p = t->p;
    unsigned at = c->at, effects[8], count = 0, old = c->note;
    int prior = c->slide;
    // Effect arguments follow the note, last command first.
    for (unsigned budget = 64; ; --budget) {
        if (!budget || at >= t->size) return false;
        unsigned x = p[at++];
        if (x < 16) {
            if (!x || count == 8) return false;
            effects[count++] = x;
        } else if (x == 0xb1) {
            if (at >= t->size || !p[at]) return false;
            c->delay = p[at++];
        } else if (x < 32 || (x >= 0xb2 && x < 0xc0) || x >= 0xf0) {
            c->o = 0;
            c->envelope = x != 16 && x < 0xf0;
            if (c->envelope) {
                if (at+2 > t->size) return false;
                t->reg[13] = (x&15)-(x >= 0xb2);
                t->env = be16(p+at);
                at += 2;
                t->timer = 0;
            }
            if (x >= 0xf0) c->ornament = x&15;
            if (x < 32 || x >= 0xf0) {
                if (at >= t->size || p[at] >= 64) return false;
                c->sample = p[at++]/2;
            }
        } else if (x < 64) t->noise = x-32;
        else if (x < 80) { c->ornament = x&15; c->o = 0; }
        else if (x < 0xb0 || x == 0xc0) {
            c->portamento = false;
            c->active = x != 0xc0;
            if (c->active) c->note = x-80;
            c->s = c->o = c->pitch = c->slide = c->timer = c->gate = 0;
            c->noise = c->env = c->gain = 0;
            break;
        } else if (x == 0xb0) { c->envelope = false; c->o = 0; }
        else if (x < 0xd0) c->volume = x&15;
        else if (x == 0xd0) break;
        else c->sample = x-0xd0;
    }
    while (count) {
        static const uint8_t length[16] = {0,3,5,1,1,2,0,0,3,1};
        unsigned effect = effects[--count], n = length[effect];
        if (!n || at+n > t->size) return false;
        const uint8_t *a = p+at;
        at += n;
        switch (effect) {
        case 1: case 2:
            c->timer = c->rate = a[0];
            if (effect == 1 && !*a && t->version >= 7) c->timer = 1;
            c->gate = 0;
            c->step = (int16_t)le16(a+n-2);
            c->portamento = effect == 2;
            if (c->portamento) {
                c->goal = period(t,c->note)-period(t,old);
                c->target = c->note;
                c->note = old;
                if (t->version >= 6) c->slide = prior;
                if ((c->goal < c->slide) != (c->step < 0)) c->step = -c->step;
            }
            break;
        case 3: c->s = *a; break;
        case 4: c->o = *a; break;
        case 5: c->timer = c->slide = 0; c->gate = c->on = *a; c->off = a[1]; break;
        case 8: t->timer = t->rate = *a; t->step = (int16_t)le16(a+1); break;
        case 9: if (!*a) return false; t->speed = *a; break;
        }
    }
    c->at = at;
    c->skip = c->delay-1;
    return true;
}

static const uint8_t *line(tracker *t, unsigned offset, unsigned *pos, unsigned width)
{
    unsigned at = le16(t->p+offset);
    if (!at || at+2 > t->size) return NULL;
    const uint8_t *p = t->p+at;
    if (p[0] >= p[1] || at+2+width*p[1] > t->size) return NULL;
    if (*pos >= p[1]) *pos = p[0];
    const uint8_t *data = p+2+width*(*pos);
    if (++*pos == p[1]) *pos = p[0];
    return data;
}

static bool tick(tracker *t, log_t *l, unsigned chip, bool first)
{
    uint8_t *r = t->reg;
    r[13] = 255;
    if (!t->wait) {
        if (!t->row) {
            unsigned index = t->p[201+t->order];
            if (t->mirror) {
                if (index >= t->mirror*3) return false;
                index = t->mirror*3-3-index;
            }
            unsigned at = le16(t->p+103) + 2*index;
            if (index%3 || at+6 > t->size) return false;
            for (unsigned i=0; i<3; i++) {
                t->ch[i].at = le16(t->p+at+2*i);
            }
            t->noise = 0;
        }
        for (unsigned i=0; i<3; i++) if (!row(t,t->ch+i)) return false;
        if (++t->row > 256) return false;
        t->wait = t->speed;
    }
    int env = 0;
    r[7] = 0;
    for (unsigned i=0; i<3; i++) {
        channel *c = t->ch+i;
        r[8+i] = 0;
        if (c->active) {
            const uint8_t *s = line(t,105+2*c->sample,&c->s,4);
            const uint8_t *o = line(t,169+2*c->ornament,&c->o,1);
            if (!s || (!o && c->ornament)) return false;
            int note = clamp((int8_t)(c->note + (o ? *o : 0)),95);
            unsigned delta = c->pitch + le16(s+2);
            if (s[1]&64) c->pitch = delta;
            unsigned tone = period(t,note)+delta+c->slide;
            r[2*i] = tone;
            r[2*i+1] = (tone>>8)&15;
            if (c->timer && !--c->timer) {
                c->timer = c->rate;
                c->slide = (int16_t)(c->slide+c->step);
                if (c->portamento && (c->step >= 0 ? c->slide >= c->goal : c->slide <= c->goal)) {
                    c->note = c->target;
                    c->slide = c->timer = 0;
                }
            }
            if (*s&128) c->gain = clamp(c->gain+((*s&64) ? 16 : 14),30)-15;
            unsigned level = clamp((s[1]&15)+c->gain,15);
            unsigned pair = levels[t->version >= 5][8*c->volume + level/2];
            r[8+i] = (pair >> (4*(level&1)))&15;
            if (c->envelope && !(*s&1)) r[8+i] |= 16;
            if (s[1]&16) r[7] |= 1<<i;
            int change = (*s>>1)&31;
            if (s[1]&128) {
                r[7] |= 8<<i;
                change = c->env + (change >= 16 ? change-32 : change);
                if (s[1]&32) c->env = (int8_t)change;
                env += change;
            } else {
                t->noise_add = c->noise+change;
                if (s[1]&32) c->noise = t->noise_add&31;
            }
        }
        if (c->gate && !--c->gate) {
            c->active = !c->active;
            c->gate = c->active ? c->on : c->off;
        }
    }
    r[6] = (t->noise+t->noise_add)&31;
    env = (int8_t)env;
    r[11] = t->env+env;
    r[12] = (t->env+env)>>8;
    if (t->timer && !--t->timer) { t->timer = t->rate; t->env += t->step; }
    for (unsigned i=0; i<14; i++) {
        if (i == 13 ? r[i] == 255 : !first && r[i] == t->last[i]) continue;
        if (!emit(l,0xa0,chip*128+i,r[i])) return false;
        t->last[i] = r[i];
    }
    channel *a = t->ch;
    if (!--t->wait && !a->skip && a->at < t->size && !t->p[a->at]) {
        ++t->order;
        t->row = 0;
    }
    return true;
}

static bool init(tracker *t, const uint8_t *p, unsigned n)
{
    if (n < 203 || n > 65536 || (memcmp(p,"ProTracker 3.",13) && memcmp(p,"Vortex Tracker II",17))
        || p[99] > 3 || !p[100] || p[102] >= p[101] || 201u+p[101] >= n || p[201+p[101]] != 255) return false;
    t->p = p;
    t->size = n;
    t->speed = p[100];
    t->version = p[13] >= '0' && p[13] <= '9' ? p[13]-'0' : 6;
    static const uint8_t ids[4][2] = {{0,1},{2,2},{3,4},{5,6}};
    t->table = ids[p[99]][t->version >= 4];
    for (unsigned i=0; i<3; i++) t->ch[i] = (channel){.volume=15,.delay=1,.sample=1};
    return true;
}

bool spectrum(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    put32(l->data+0x74,1773400);
    if (!memcmp(p,"PSG\x1a",4)) {
        if (n < 6) return false;
        unsigned at = p[4] == 255 ? 4 : 16, rate = at == 16 && p[5] ? p[5] : 50;
        unsigned writes = 0;
        bool started = false;
        while (at < n) {
            unsigned x = p[at++];
            if (x == 253) break;
            if (x != 255 && at >= n) return false;
            if (x >= 254) {
                unsigned frames = x == 255 ? 1 : 4*p[at++];
                if (!frames || !elapse(l,frames-!started,1,rate)) return false;
                started = true;
                writes = 0;
            } else {
                if (x > 15 || ++writes > 256 || !emit(l,0xa0,x,p[at++])) return false;
            }
        }
        return started && elapse(l,1,1,rate);
    }
    tracker t[2] = {0};
    bool dual = n >= 16 && !memcmp(p+n-4,"02TS",4);
    if (dual) {
        unsigned a = le16(p+n-12), b = le16(p+n-6);
        if (a+b != n-16 || memcmp(p+n-16,"PT3!",4) || memcmp(p+n-10,"PT3!",4)
            || !init(t+1,p+a,b)) return false;
        n = a;
        put32(l->data+0x74,1773400 | (1u<<30));
    }
    if (!init(t,p,n)) return false;
    if (!dual && p[98] && p[98] != 32) {
        t[1] = t[0];
        t[1].mirror = p[98];
        dual = true;
        put32(l->data+0x74,1773400 | (1u<<30));
    }
    format_tag(info,"TITLE",TEXT_LEGACY,p+30,32);
    format_tag(info,"ARTIST",TEXT_LEGACY,p+66,32);
    // Write both passes for a pair. Each player keeps its state as it
    // crosses its own loop. The longer first pass sets the duration.
    unsigned ended[2] = {0}, leader = 0;
    for (unsigned frame=0; frame<360000; frame++) {
        bool loop = dual ? ended[leader] && ended[1-leader] && !t[leader].row &&
                           t[leader].order == t[leader].p[102] && !le32(l->data+0x1c)
                         : !t->row && t->order == p[102];
        if (loop) put32(l->data+0x1c,l->used-0x1c);
        unsigned speed = t->speed;
        if (!tick(t,l,0,!frame || loop) || (dual && !tick(t+1,l,1,!frame || loop))) return false;
        if (t[1].mirror && t->speed != t[1].speed) {
            unsigned next = t[1].speed != speed ? t[1].speed : t->speed;
            t->wait = t[1].wait = next-1;
            t->speed = t[1].speed = next;
        }
        if (!elapse(l,1,1,50)) return false;
        for (unsigned i=0; i<=dual; i++) {
            if (t[i].order != t[i].p[101]) continue;
            if (!dual) return true;
            if (!ended[i] && !ended[1-i]) leader = 1-i;
            if (!ended[i] && ended[1-i]) leader = i;
            ++ended[i];
            t[i].order = t[i].p[102];
        }
        if (dual && ended[leader] >= 2 && ended[1-leader]) {
            l->data[0x7f] = 8; // VGM loop only during the fade
            return true;
        }
    }
    return false;
}

// Older editors use the same 50 Hz clock but different command alphabets.
// Keep all file offsets relative to the module. Never follow an unbounded jump.
enum { PT1=1, PT2, STC, STP, ASC, PSC, SQT, FTC, GTR };
typedef struct {
    tracker t;
    unsigned kind, orders, count, loop, patterns, samples, ornaments, end;
    int transpose;
    unsigned base, lines;
} song;

static bool pt_row(song *z, channel *c)
{
    tracker *t = &z->t;
    const uint8_t *p = t->p;
    bool two = z->kind == PT2, gliss = false;
    unsigned at = c->at;
    for (unsigned budget=64; budget && at<t->size; --budget) {
        unsigned x = p[at++];
        if (two ? x >= 128 && x < 224 : x < 96) {
            unsigned n = x&127;
            c->active = true;
            c->s = c->o = c->slide = 0;
            if (!gliss) c->step = c->portamento = 0;
            if (c->portamento) {
                c->target = n;
                int diff = pitch(2,n)-pitch(2,c->note);
                c->goal = (int8_t)(diff < 0 ? -diff : diff);
                if (n > c->note) c->step = -c->step;
            } else c->note = n;
        } else if (x == (two ? 224 : 128)) {
            c->active = false;
            c->step = c->portamento = 0;
        } else if (x == (two ? 112 : 144)) {
            // Keep the current note.
        } else if (two ? x >= 113 && x < 127 : x >= 130 && x < 144) {
            if (at+2 > t->size) return false;
            t->reg[13] = x-(two ? 112 : 129);
            t->reg[11] = p[at++];
            t->reg[12] = p[at++];
            c->envelope = true;
            continue;
        } else if (!two) {
            if (x < 112) c->sample = x-96;
            else if (x < 128) c->ornament = x-112;
            else if (x == 129) c->envelope = false;
            else if (x <= 160) t->speed = x-145;
            else if (x <= 176) c->volume = x-161;
            else c->delay = x-177;
            continue;
        } else {
            if (x > 224) c->sample = x-224;
            else if (x == 127) c->envelope = false;
            else if (x >= 96) { c->ornament = x-96; c->o = 0; }
            else if (x >= 32) c->delay = x-32;
            else if (x >= 16) c->volume = x-16;
            else if (x == 12) c->step = c->portamento = 0;
            else {
                if (at >= t->size) return false;
                int param = p[at++];
                if (x == 15) t->speed = param;
                else if (x == 13 || x == 14) {
                    gliss = true;
                    c->step = (int8_t)param;
                    c->portamento = x == 13;
                    if (c->portamento) {
                        if (c->step < 0) c->step = -c->step;
                        at += 2;
                    }
                } else c->noise = param;
            }
            continue;
        }
        c->at = at;
        c->skip = c->delay;
        return true;
    }
    return false;
}

static const uint8_t *sequence(song *z, unsigned table, unsigned id, unsigned *pos, unsigned width)
{
    const uint8_t *p = z->t.p;
    unsigned size = z->t.size, slot = table + id*2;
    if (slot+2 > size) return NULL;
    unsigned at = le16(p+slot);
    if (!at || at+2 > size) return NULL;
    unsigned len = p[at], loop = p[at+1];
    if (!len || loop >= len || at+2+len*width > size) return NULL;
    if (*pos >= len) *pos = loop;
    const uint8_t *value = p+at+2+width*(*pos);
    if (++*pos == len) *pos = loop;
    return value;
}

static void sound(uint8_t *r, unsigned i, int tone, int volume, bool tone_off, bool noise_off, unsigned noise)
{
    r[2*i] = tone;
    r[2*i+1] = ((unsigned)tone>>8)&15;
    r[8+i] = volume;
    if (tone_off) r[7] |= 1<<i;
    if (noise_off) r[7] |= 8<<i;
    else r[6] = noise&31;
}

static bool pt_sound(song *z, channel *c, unsigned i)
{
    bool two = z->kind == PT2;
    unsigned index = c->s;
    const uint8_t *s = sequence(z,z->samples,c->sample,&c->s,3);
    if (!s) return false;
    unsigned shift;
    if (two) {
        const uint8_t *o = sequence(z,z->ornaments,c->ornament,&c->o,1);
        if (!o) return false;
        shift = *o;
    } else {
        unsigned off = le16(z->t.p+z->ornaments+2*c->ornament);
        if (!off || off+index >= z->t.size) return false;
        shift = z->t.p[off+index];
    }
    unsigned n = clamp((uint8_t)(c->note+shift),95);
    int delta = s[2] + (two ? (s[1]&15)*256 : (s[0]&240)*16);
    if (!(two ? s[0]&4 : s[1]&32)) delta = -delta;
    int tone = pitch(2,n)+(!two && n == 46)+delta+c->slide;
    if (c->portamento) {
        c->goal = (int8_t)(c->goal-(c->step < 0 ? -c->step : c->step));
        if (c->goal < 0) {
            c->note = c->target;
            c->slide = c->step = c->portamento = 0;
        }
    }
    c->slide = (int8_t)(c->slide+c->step);
    unsigned vol = ((17*c->volume+(c->volume>7))*(two ? s[1]>>4 : s[0]&15))>>8;
    if (c->envelope) vol |= 16;
    if (two) sound(z->t.reg,i,tone,vol,s[0]&2,s[0]&1,(s[0]>>3)+c->noise);
    else sound(z->t.reg,i,tone,vol,s[1]&64,s[1]&128,s[1]);
    return true;
}

static unsigned find_id(song *z, unsigned first, unsigned stride, unsigned id)
{
    for (unsigned i=0; i<64 && first+stride<=z->t.size; i++,first+=stride) {
        if (z->t.p[first] == id) return first+1;
    }
    return 0;
}

static bool st_row(song *z, channel *c)
{
    const uint8_t *p = z->t.p;
    unsigned at = c->at, n = z->t.size;
    for (unsigned budget=64; budget && at<n; --budget) {
        unsigned x = p[at++];
        if (z->kind == STC) {
            if (x<96) {
                c->note = x;
                c->active = true;
                c->timer = 32;
                c->s = 0;
            } else if (x == 128) c->active = false;
            else if (x != 129) {
                if (x<112) c->sample = find_id(z,27,99,x-96);
                else if (x<143) {
                    c->ornament = find_id(z,z->ornaments,33,x<128 ? x-112 : 0);
                    c->envelope = x>130;
                    if (c->envelope) {
                        if (at>=n) return false;
                        z->t.reg[13] = x-128;
                        z->t.reg[11] = p[at++];
                    }
                } else if (x>=161) c->delay = x-161;
                else return false;
                continue;
            }
        } else {
            if (!x) return false;
            if (x<=96) {
                c->note = x-1;
                c->active = true;
                c->s = c->o = c->slide = 0;
            } else if (x>=208 && x<240) {
                if (x<224) c->active = false;
            } else {
                if (x<112) c->sample = x-97;
                else if (x<128) { c->ornament = x-112; c->envelope = false; c->step = 0; }
                else if (x<192) c->delay = x-128;
                else if (x<208) {
                    if (x!=192) {
                        if (at>=n) return false;
                        z->t.reg[13] = x-192;
                        z->t.reg[11] = p[at++];
                    }
                    c->envelope = true;
                    c->step = 0;
                } else if (x==240) {
                    if (at>=n) return false;
                    c->step = (int8_t)p[at++];
                } else c->volume = x-241;
                continue;
            }
        }
        c->skip = c->delay;
        c->at = at;
        return true;
    }
    return false;
}

static int st_period(unsigned note)
{
    unsigned n = clamp((uint8_t)note,95);
    return tuning[2][n%12] >> (n/12);
}

static bool st_sound(song *z, channel *c, unsigned i)
{
    const uint8_t *p = z->t.p;
    unsigned note = c->note+z->transpose;
    if (z->kind == STC) {
        if (!c->sample || !c->ornament) return false;
        const uint8_t *s = p+c->sample;
        c->s = (c->s+1)&31;
        if (!--c->timer) {
            if (!s[96]) { c->active = false; return true; }
            c->s = s[96]&31;
            c->timer = 1+s[97];
        }
        unsigned k = (c->s-1)&31;
        s += 3*k;
        int d = s[2]+(s[0]&240)*16;
        int tone = st_period(note+p[c->ornament+k]) + ((s[1]&32) ? d : -d);
        sound(z->t.reg,i,tone,(s[0]&15)+16*c->envelope,s[1]&64,s[1]&128,s[1]);
    } else {
        unsigned slot = z->samples+2*c->sample;
        if (slot+2>z->t.size || z->ornaments+2*c->ornament+2>z->t.size) return false;
        unsigned at = le16(p+slot);
        if (!at || at+2>z->t.size || !p[at+1] || at+2+4*p[at+1]>z->t.size) return false;
        if (c->s>=p[at+1]) c->s = 0;
        const uint8_t *s = p+at+2+4*c->s;
        if (++c->s>=p[at+1]) {
            c->s = p[at];
            if (c->s>=128) c->active = false;
        }
        if (!c->envelope) {
            const uint8_t *o = line(&z->t,z->ornaments+2*c->ornament,&c->o,1);
            if (!o) return false;
            note += *o;
        }
        c->slide = (int16_t)(c->slide+c->step);
        int tone = st_period(note)+c->slide+le16(s+2);
        unsigned vol = clamp((int)(s[0]&15)-(int)c->volume,15);
        if (c->envelope && (s[1]&1)) vol |= 16;
        sound(z->t.reg,i,tone,vol,s[0]&16,s[0]&128,s[1]>>1);
    }
    return true;
}


// ASC and PSC keep the loop markers in the body of each instrument.
static int asm_tone(unsigned note)
{
    if (!note) return 3804;
    if (note == 1) return 3591;
    return note >= 85 ? 28 : pitch(3,note-2);
}

static unsigned relative(song *z, unsigned base, unsigned id)
{
    if (base+2*id+2 > z->t.size) return 0;
    unsigned offset = base+le16(z->t.p+base+2*id);
    return offset < z->t.size ? offset : 0;
}

static bool asc_row(song *z, channel *c)
{
    const uint8_t *p = z->t.p;
    unsigned at = c->at, n = z->t.size, keep = 0;
    c->timer = c->gate = 0;
    for (unsigned budget=64; budget && at<n; --budget) {
        unsigned x = p[at++];
        if (x<=95) {
            if (x<=85) {
                c->note = x;
                c->noise = c->base_noise;
                if ((int8_t)c->timer<=0) c->slide = 0;
                if (!(keep&1)) {
                    c->gain = c->pitch = 0;
                    c->s = c->sample;
                    c->active = true;
                    c->release = false;
                }
                if (!(keep&2)) { c->o = c->ornament; c->shift = 0; }
                if (c->envelope) {
                    if (at>=n) return false;
                    z->t.reg[11] = p[at++];
                }
            } else if (x==94) c->release = true;
            else if (x==95) c->active = false;
            c->at = at;
            c->skip = c->delay;
            return true;
        }
        if (x<160) c->delay = x-96;
        else if (x<192) c->sample = relative(z,z->samples,x-160);
        else if (x<224) c->ornament = relative(z,z->ornaments,x-192);
        else if (x<240) { c->envelope = x==224; c->volume = x==224 ? 15 : x-224; }
        else if (x>=241 && x<=243) keep |= x&3;
        else if (x>=248 && !(x&1)) z->t.reg[13] = x&15;
        else if (x!=253 && x!=255) {
            if (at>=n) return false;
            unsigned v = p[at++];
            if (x==240) c->base_noise = v;
            else if (x==244) z->t.speed = v;
            else if (x==245 || x==246) {
                c->step = (int8_t)v*(x==245 ? -16 : 16);
                c->timer = 255;
            } else if (x==247 || x==249) {
                if (!v || at>=n) return false;
                int d = c->slide/16;
                if (p[at]<=85) d = asm_tone(c->note)-asm_tone(p[at])+(x==247 ? d : 0);
                if (x==247) keep |= 1;
                c->timer = v;
                c->step = -(int16_t)(d*16)/(int8_t)v;
                c->slide = -c->step*(int8_t)v;
            } else if (x==251) {
                c->gate = c->rate = (uint8_t)((v&32) ? ((v<<3)^248)+9 : v<<3);
            }
        }
    }
    return false;
}

static bool asc_sound(song *z, channel *c, unsigned i)
{
    tracker *t = &z->t;
    if (!c->s || !c->o || c->s+3>t->size || c->o+2>t->size) return false;
    const uint8_t *s = t->p+c->s, *o = t->p+c->o;
    if (c->gate>=16) c->gate -= 8;
    else if (c->gate) {
        c->gain = clamp(c->gain+((c->gate&1) ? 14 : 16),30)-15;
        c->gate = c->rate;
    }
    unsigned mode = s[2]&6;
    if (mode>=4) c->gain = clamp(c->gain+(mode==4 ? 14 : 16),30)-15;
    int vol = clamp(c->gain+(s[2]>>4),15)*(c->volume+1)/16;
    if (c->envelope && mode==2) vol |= 16;
    c->pitch += (int8_t)s[1];
    int change = (int8_t)(s[0]<<3)/8;
    if (mode==2 && (s[2]&8)) t->reg[11] += change;
    else c->noise += change;
    c->shift = (int8_t)(c->shift+o[1]);
    c->noise = (uint8_t)(c->noise+o[0]);
    int tone = asm_tone(clamp((int8_t)(c->note+c->shift),85))+c->pitch+c->slide/16;
    sound(t->reg,i,tone,vol,s[2]&1,s[2]&8,(c->slide>>8)+c->noise);
    if (s[0]&128) c->sloop = c->s;
    if (o[0]&128) c->oloop = c->o;
    c->o = o[0]&64 ? c->oloop : c->o+2;
    if ((s[0]&64) && !c->release) c->s = c->sloop;
    else {
        c->s += 3;
        if (s[0]&32) c->active = false;
    }
    if (c->timer) {
        if (c->timer<128) --c->timer;
        c->slide = (int16_t)(c->slide+c->step);
    }
    return true;
}

static bool psc_row(song *z, channel *c)
{
    tracker *t = &z->t;
    unsigned at = c->at, n = t->size;
    const uint8_t *p = t->p;
    bool stop = false, no_orn = false, port = false, glide = false, reset = false;
    int step = 0;
    unsigned volume_rate = 0;
    for (unsigned budget=64; budget && at<n; --budget) {
        unsigned x = p[at++];
        if (x>=192) {
            c->at = at;
            c->skip = x-192;
            if (reset) {
                c->active = c->use_orn = true;
                c->release = c->release_orn = false;
                c->pitch = c->s = c->o = c->gate = 0;
                c->slide = c->noise = c->step = 0;
                c->volume = c->initial;
            }
            if (glide || port) {
                c->portamento = port;
                if (port) {
                    c->slide = c->last_tone-asm_tone(c->note);
                    if (c->slide>=0) step = -step;
                }
                c->step = step;
            }
            if (volume_rate) {
                c->gain = volume_rate&64 ? -1 : 1;
                c->gate = c->rate = c->gain<0 ? -(int8_t)(volume_rate|128) : volume_rate;
            }
            if (stop) c->active = false;
            if (no_orn) c->use_orn = false;
            return true;
        }
        if (x>=160) c->ornament = relative(z,z->ornaments,x-160);
        else if (x>=128) c->sample = relative(z,z->samples,x-128);
        else if (x>=126) continue;
        else if (x==125) c->release = true;
        else if (x==124) stop = true;
        else if (x<=86) { c->note = x; reset = true; }
        else if (x<=102) {
            c->envelope = x==87;
            c->volume = c->initial = x==87 ? 15 : x-87;
        } else {
            if (at>=n) return false;
            unsigned v = p[at++];
            if (x>=107 && x<=109) {
                step = x==108 ? -(int8_t)v : (int)v;
                glide = true;
                port = x==109;
            } else if (x==110) t->speed = v;
            else if (x==111) no_orn = true;
            else if (x==112) volume_rate = v;
            else if (x==113) c->release_orn = true;
            else if (x==122 && c==t->ch+1) {
                if (at+2>n) return false;
                t->reg[13] = v&15;
                t->reg[11] = p[at++];
                t->reg[12] = p[at++];
            } else if (x==123 && c==t->ch+1) t->noise = v;
        }
    }
    return false;
}

static void psc_next(unsigned b, unsigned *pos, unsigned *loop, bool *release, bool *active)
{
    if (!(b&128)) *loop = *pos;
    if (!(b&64) && !*release) *pos = *loop;
    else {
        if (!(b&64)) *release = false;
        if (!(b&32)) *active = false;
        ++*pos;
    }
}

static bool psc_sound(song *z, channel *c, unsigned i)
{
    tracker *t = &z->t;
    if (c->use_orn) {
        unsigned at = c->ornament+2*c->o;
        if (!c->ornament || at+2>t->size) return false;
        const uint8_t *o = t->p+at;
        c->noise = (uint8_t)(c->noise+o[0]);
        int note = (int8_t)(c->note+o[1]);
        c->note = clamp(note<0 ? note+86 : note>85 ? note-86 : note,85);
        psc_next(*o,&c->o,&c->oloop,&c->release_orn,&c->use_orn);
    }
    unsigned at = c->sample+6*c->s;
    if (!c->sample || at+6>t->size) return false;
    const uint8_t *s = t->p+at;
    c->pitch += le16(s);
    int tone = asm_tone(c->note)+c->pitch;
    if (c->step) {
        c->slide = (int16_t)(c->slide+c->step);
        tone += c->slide;
        if (c->portamento && (c->step<0 ? c->slide<0 : c->slide>=0)) c->step = 0;
    }
    c->last_tone = tone&4095;
    unsigned b = s[4];
    int delta = !!(b&2)-!!(b&4);
    if (c->gate && !--c->gate) { delta += c->gain; c->gate = c->rate; }
    c->volume = clamp((int)c->volume+delta,15);
    unsigned vol = (c->volume+1)*(s[3]&15)/16;
    if (c->envelope && !(b&16)) vol |= 16;
    if ((vol&16) && (b&8)) {
        unsigned env = le16(t->reg+11)+(int8_t)s[2];
        t->reg[11] = env;
        t->reg[12] = env>>8;
    } else c->noise = (uint8_t)(c->noise+s[2]);
    sound(t->reg,i,tone,vol,b&1,b&8,c->noise);
    psc_next(b,&c->s,&c->sloop,&c->release,&c->active);
    return true;
}


// SQ-Tracker stores absolute addresses. The word at +2 points at the
// loop-position word, which doubles as the unused sample zero.
static unsigned sq_ptr(song *z, unsigned table, unsigned id)
{
    if (table+2*id+2>z->t.size) return 0;
    unsigned off = le16(z->t.p+table+id*2)-z->base;
    return off < z->t.size ? off : 0;
}

static bool sq_order(song *z)
{
    const uint8_t *p = z->t.p+z->orders+7*z->t.order;
    for (unsigned k=0; k<3; k++,p+=2) {
        channel *c = z->t.ch+2-k;
        unsigned addr = sq_ptr(z,z->patterns,p[0]&127);
        if (!addr) return false;
        if (!k) z->lines = z->t.p[addr];
        c->at = addr+1;
        c->control = !!(p[0]&128);
        c->volume = p[1]&15;
        c->shift = (p[1]>>4)<9 ? p[1]>>4 : 8-(p[1]>>4);
        c->skip = 0;
    }
    z->t.speed = *p;
    return z->lines && z->t.speed;
}

static bool sq_row(song *z, channel *c)
{
    tracker *t = &z->t;
    const uint8_t *p = t->p;
    unsigned at = c->at, n = t->size, fx = 0, sample = 0, orn = 0;
    bool replay = c->skip != 0;
    if (replay) {
        --c->skip;
        if (!c->repeat) return true;
        at = c->saved;
    }
    if (at>=n) return false;
    unsigned x = p[at++];
    if (x>=128 && x<192) {
        if (replay) return false;
        c->at = at;
        if (x<160) c->note = (uint8_t)(c->note+((x&16) ? -(int)(x&15) : (int)(x&15)));
        c->skip = x>=160 ? x&15 : 0;
        c->repeat = x<160 || x>=176;
        if (!c->repeat) return true;
        replay = true;
        at = c->saved;
        if (!at || at>=n) return false;
        x = p[at++];
    }
    if (x<=95 || x>=192) {
        c->saved = at-1;
        if (x>=192) sample = x&31;
        else {
            if (!replay) c->note = x;
            if (at>=n) return false;
            unsigned flags = p[at++];
            if (flags<128) fx = flags;
            else {
                sample = (flags>>1)&31;
                if (flags&64) {
                    if (at>=n) return false;
                    orn = (p[at]>>4)+16*(flags&1);
                    fx = p[at++]&15;
                }
            }
        }
    } else if (x<111) fx = x-96;
    else if (x<128) { fx = x-111; c->active = false; }
    else return false;
    if (sample) {
        c->sample = sq_ptr(z,z->samples,sample);
        if (!c->sample || c->sample+98>n) return false;
        c->s = c->step = c->slide = 0;
        c->timer = 32;
        c->active = true;
        c->use_orn = c->envelope = false;
    }
    if (orn) {
        c->ornament = sq_ptr(z,z->ornaments,orn);
        if (!c->ornament || c->ornament+34>n) return false;
        c->o = 0;
        c->gate = 32;
        c->use_orn = true;
    }
    if (fx) {
        if (at>=n) return false;
        unsigned v = p[at++];
        if (fx<=4 && c->control) {
            for (unsigned i=0; i<3; i++) {
                channel *other = t->ch+i;
                if (other==c || fx>2) other->volume = ((fx&1 ? 0 : other->volume)+v)&15;
            }
        } else if (fx<=6 && fx>=5 && c->control) {
            t->speed = ((fx==6 ? t->speed : 0)+v)&31;
            if (!t->speed) t->speed = 32;
        } else if (fx==7 || fx==8) {
            c->slide = 0;
            c->step = fx==7 ? -(int)v : (int)v;
        } else if (fx>8) {
            c->envelope = true;
            t->reg[13] = (fx-1)&15;
            t->reg[11] = v;
        }
    }
    if (!replay) c->at = at;
    return true;
}

static bool sq_sound(song *z, channel *c, unsigned i)
{
    static const uint16_t scale[] = {3421,3228,3047,2876,2715,2562,2419,2283,2155,2034,1920,1812,
                                    20,500,15,411,2651,972,965};
    if (!c->sample || c->s>=32) return false;
    const uint8_t *base = z->t.p+c->sample, *s = base+2+3*c->s;
    unsigned note = c->note+c->shift;
    if (c->use_orn) {
        if (c->o>=32) return false;
        const uint8_t *o = z->t.p+c->ornament;
        note += o[2+c->o++];
        if (!--c->gate) {
            if (*o==32) o = base;
            c->o = *o;
            c->gate = o[1];
        }
    }
    unsigned k = clamp((uint8_t)note,95), oct = k/12, key = k%12;
    int tone = (scale[key]>>oct)+(oct ? (scale[11+oct]>>key)&1 : 0)+(k==16);
    int delta = (s[1]&15)*256+s[2];
    tone += c->slide+((s[1]&16) ? delta : -delta);
    c->slide = (int16_t)(c->slide+c->step);
    int vol = (s[0]&15) ? clamp((int)(s[0]&15)-(int)c->volume,15) : c->envelope ? 16 : 0;
    sound(z->t.reg,i,tone,vol,!(s[1]&64),!(s[1]&32),((s[0]&240)>>3)+(s[1]>>7));
    ++c->s;
    if (!--c->timer) {
        c->s = base[0];
        c->timer = base[1];
        if (c->s==32) c->active = false;
    }
    return true;
}


static int ft_pitch(song *z, int note)
{
    static const uint16_t first[] = {3344,3160,2976,2816,2656,2504,2368,2232,2112,1984,1872,1776};
    unsigned n = clamp(note,95);
    if (z->t.table == 1) return st_period(n);
    if (z->t.table == 2) return first[n%12]>>(n/12);
    return pitch(2,n);
}

static bool ft_row(song *z, channel *c)
{
    tracker *t = &z->t;
    unsigned at = c->at, n = t->size;
    const uint8_t *p = t->p;
    int step = 0;
    bool port = false;
    for (unsigned budget=64; budget && at<n; --budget) {
        unsigned x = p[at++];
        if (z->kind == GTR) {
            if (x<96) {
                c->active = true;
                c->note = x;
                c->s = c->o = 0;
            } else if (x<112) { c->sample = x-96; continue; }
            else if (x<128) {
                c->ornament = x-112;
                c->o = 0;
                if (p[4]!=16) c->envelope = false;
                continue;
            } else if (x<192) { c->skip = x-128; continue; }
            else if (x<208) {
                if (at>=n) return false;
                c->envelope = true;
                t->reg[13] = x-192;
                t->reg[11] = p[at++];
                continue;
            } else if (x==224) {
                c->active = false;
                if (p[4]==16) continue;
            } else if (x>224 && x<240) { c->volume = 239-x; continue; }
            else if (x>=240) return false;
        } else if (x<32) { c->sample = x; continue; }
        else if (x<48) { c->volume = x-32; continue; }
        else if (x==48 || (x>=96 && x<204)) {
            int old = c->note;
            c->active = x!=48;
            if (c->active) c->note = clamp((int)x-96+z->transpose,95);
            c->s = c->o = c->pitch = c->noise = c->shift = c->env = c->gain = c->orn_noise = 0;
            c->slide = c->step = 0;
            c->portamento = false;
            if (port) c->slide = ft_pitch(z,old)-ft_pitch(z,c->note);
        } else if (x<63) {
            if (at+2>n) return false;
            c->envelope = true;
            c->initial = le16(p+at);
            at += 2;
            t->reg[13] = t->env = x-48;
            continue;
        } else if (x==63) { c->envelope = false; continue; }
        else if (x<96) c->skip = x-64;
        else if (x<=236) {
            c->ornament = x-204;
            c->o = c->shift = c->orn_noise = 0;
            continue;
        } else {
            if (at>=n) return false;
            unsigned v = p[at++];
            if (x==237) {
                if (at>=n) return false;
                step = (int16_t)(v+256*p[at++]);
            } else if (x==238) { port = true; step = v; }
            else if (x==239) {
                if (v==254 && t->version>=8) t->reg[13] = t->env;
                else c->base_noise = v;
            } else t->speed = v;
            continue;
        }
        if (step) {
            c->step = port && c->slide>=0 ? -step : step;
            c->portamento = port;
        }
        c->at = at;
        return true;
    }
    return false;
}

static const uint8_t *ft_line(song *z, unsigned table, unsigned id, unsigned *pos, unsigned width)
{
    unsigned at = sq_ptr(z,table,id);
    bool fast = z->kind==FTC;
    if (!at || at+3>z->t.size) return NULL;
    const uint8_t *p = z->t.p+at;
    unsigned loop = fast ? p[1] : p[0]/width;
    unsigned len = fast ? 1+p[2] : (p[1] ? p[1] : 256)/width;
    if (!len || (fast && p[2]>p[0]) || at+2+fast+len*width>z->t.size) return NULL;
    if (*pos>=len) *pos = loop;
    if (*pos>=len) return NULL;
    const uint8_t *line = p+2+fast+width*(*pos);
    if (++*pos>=len) *pos = loop;
    return line;
}

static bool ft_sound(song *z, channel *c, unsigned i)
{
    bool fast = z->kind==FTC;
    uint8_t *r = z->t.reg;
    if (!fast && c->sample>=15) return false;
    const uint8_t *s = c->active ? ft_line(z,z->samples,c->sample,&c->s,fast ? 5 : 4) : NULL;
    const uint8_t *o = ft_line(z,z->ornaments,c->ornament,&c->o,fast ? 2 : 1);
    if ((!s && c->active) || (!o && c->ornament)) return false;
    if (!fast) {
        int tone = ft_pitch(z,(int)c->note+(o ? (int8_t)*o : 0))+le16(s+2);
        int vol = clamp((int)s[0]-(int)c->volume,255)&15;
        if (c->envelope && (s[1]&128)) vol |= 16;
        r[6] |= s[1]&31;
        sound(r,i,tone,vol,s[1]&32,s[1]&64,r[6]);
        return true;
    }
    int shift = c->shift+(o ? (int8_t)o[1] : 0);
    unsigned noise = c->orn_noise+(o ? o[0]&31 : 0);
    if (o && (o[0]&64)) c->shift = shift;
    if (o && (o[0]&128)) c->orn_noise = noise;
    if (!s) {
        // Fast Tracker advances the ornament even on muted channels.
        sound(r,i,ft_pitch(z,(int)c->note+shift)+c->last_tone,0,true,true,0);
        return true;
    }
    unsigned sample_noise = c->noise+(s[0]&31);
    if (s[0]&128) c->noise = sample_noise;
    unsigned delta = c->pitch+(le16(s+1)&4095);
    c->last_tone = delta&4095;
    if (s[2]&128) c->pitch = delta;
    if (s[3]&32) c->gain += s[3]&16 ? -1 : 1;
    int vol = ((17*c->volume+(c->volume>7))*clamp((s[3]&15)+c->gain,15)+128)/256;
    int env = c->env+(int8_t)s[4];
    if (s[3]&128) c->env = env;
    if ((s[3]&64) && c->envelope) {
        vol |= 16;
        r[11] = c->initial-env;
        r[12] = (c->initial-env)>>8;
    }
    c->slide = (int16_t)(c->slide+c->step);
    if (c->portamento && (c->step<0 ? c->slide<0 : c->slide>=0)) c->step = c->slide = 0;
    int tone = ft_pitch(z,(int)c->note+shift)+delta+c->slide;
    sound(r,i,tone,vol,s[2]&64,s[0]&64,c->base_noise+noise+sample_noise);
    return true;
}

static bool next_order(song *z)
{
    tracker *t = &z->t;
    const uint8_t *p = t->p;
    unsigned at;
    if (z->kind == SQT) return sq_order(z);
    if (z->kind == FTC || z->kind == GTR) {
        unsigned off = z->orders+t->order*(z->kind==FTC ? 2 : 1);
        unsigned index = p[off];
        if (z->kind==FTC) {
            z->transpose = (int8_t)p[off+1];
            index *= 6;
        }
        if (index>=192 || index%6) return false;
        for (unsigned i=0; i<3; i++) {
            unsigned addr = sq_ptr(z,z->patterns+index,i);
            if (!addr) return false;
            t->ch[i].at = addr;
            t->ch[i].skip = 0;
        }
        return true;
    }
    if (z->kind == PSC) at = z->orders+8*t->order+2;
    else if (z->kind == ASC) at = z->patterns+6*p[z->orders+t->order];
    else if (z->kind <= PT2) at = z->patterns + 6*p[z->orders+t->order];
    else {
        unsigned off = z->orders+2*t->order;
        z->transpose = (int8_t)p[off+1];
        at = z->kind == STC ? find_id(z,z->patterns,7,p[off]) : z->patterns+p[off];
    }
    if (!at || at+6>t->size) return false;
    for (unsigned i=0; i<3; i++) {
        t->ch[i].at = le16(p+at+2*i)+(z->kind==ASC ? z->patterns : 0);
        t->ch[i].base_noise = 0;
        if (z->kind==PSC) t->ch[i].skip = 0;
    }
    return true;
}

static bool early(log_t *l, song *z)
{
    tracker *t = &z->t;
    const uint8_t *p = t->p;
    if (!z->count || z->loop>=z->count || !t->speed) return false;
    put32(l->data+0x74,1773400);
    bool (*read_row)(song *,channel *) = z->kind>=FTC ? ft_row : z->kind==PSC ? psc_row :
        z->kind==ASC ? asc_row : z->kind<=PT2 ? pt_row : st_row;
    bool (*play)(song *,channel *,unsigned) = z->kind>=FTC ? ft_sound : z->kind==PSC ? psc_sound :
        z->kind==ASC ? asc_sound : z->kind<=PT2 ? pt_sound : st_sound;
    for (unsigned frame=0; frame<180000; frame++) {
        uint8_t *r = t->reg;
        r[13] = 255;
        bool first = !frame;
        if (!t->wait) {
            channel *a = t->ch;
            if (z->kind==PSC || z->kind==SQT) {
                if (frame && t->row == (z->kind==SQT ? z->lines : p[z->orders+8*t->order+1])) {
                    if (++t->order==z->count) return true;
                    t->row = 0;
                }
            } else if (frame && !a->skip) {
                if (a->at>=t->size) return false;
                if (p[a->at]==z->end) {
                    if (++t->order==z->count) return true;
                    t->row = 0;
                }
            }
            if (!t->row) {
                if (!next_order(z)) return false;
                if (t->order == z->loop) {
                    put32(l->data+0x1c,l->used-0x1c);
                    first = true;
                }
            }
            if (++t->row > 256) return false;
            for (unsigned i=0; i<3; i++) {
                channel *c = t->ch+i;
                if (z->kind==SQT) {
                    if (!sq_row(z,t->ch+2-i)) return false;
                } else if (c->skip) --c->skip;
                else if (!read_row(z,c)) return false;
            }
            if (z->kind==PSC) for (unsigned i=0; i<3; i++) t->ch[i].noise += t->noise;
            if (!t->speed) return false;
            t->wait = t->speed;
        }
        --t->wait;
        r[7] = 0;
        if (z->kind==GTR) r[6] = 0;
        for (unsigned i=0; i<3; i++) {
            unsigned ch = z->kind==SQT ? 2-i : i;
            channel *c = t->ch+ch;
            r[8+ch] = 0;
            if (z->kind==SQT) {
                if (!c->active) r[7] |= 9<<ch;
                else if (!sq_sound(z,c,ch)) return false;
                continue;
            }
            if (c->active || z->kind==FTC) {
                if (!play(z,c,i)) return false;
            } else if (z->kind == STP || z->kind>=FTC) r[7] |= 9<<i;
        }
        for (unsigned i=0; i<14; i++) {
            if (i==13 ? r[i]==255 : !first && r[i]==t->last[i]) continue;
            if (!emit(l,0xa0,i,r[i])) return false;
            t->last[i] = r[i];
        }
        if (!elapse(l,1,1,50)) return false;
    }
    return false;
}

#include <strings.h>
unsigned zx_kind(const char *ext)
{
    static const char *const types[] = {".pt1",".pt2",".stc",".stp",".asc",".psc",".sqt",".ftc",".gtr"};
    if (ext && !strcasecmp(ext,".as0")) return ASC;
    if (ext) for (unsigned i=0; i<sizeof(types)/sizeof(*types); i++)
        if (!strcasecmp(ext,types[i])) return i+1;
    return 0;
}

bool zx_tracker(log_t *l, track_info_t *info, const uint8_t *p, unsigned n, unsigned kind)
{
    if (n < 16 || n>65536) return false;
    song z = {.kind=kind,.t={.size=n,.p=p,.speed=p[0]}};
    if (kind == PT1 || kind == PT2) {
        z.orders = kind == PT1 ? 99 : 131;
        z.count = p[1];
        z.loop = p[2];
        z.end = kind == PT1 ? 255 : 0;
        if (n<=z.orders+z.count || p[z.orders+z.count]!=255) return false;
        z.patterns = le16(p+z.orders-32);
        z.samples = 3;
        z.ornaments = z.orders-64;
        for (unsigned i=0; i<3; i++) z.t.ch[i].volume = 15;
        format_tag(info,"TITLE",TEXT_LEGACY,p+z.orders-30,30);
    } else if (kind == STC || kind == STP) {
        unsigned a = le16(p+1);
        if (a+2>n) return false;
        if (kind == STC) {
            if (n<27) return false;
            z.orders = a+1;
            z.count = 1+p[a];
            z.end = 255;
            z.ornaments = le16(p+3);
            z.patterns = le16(p+5);
            if (z.ornaments+33>n) return false;
            for (unsigned i=0; i<3; i++) z.t.ch[i].ornament = z.ornaments+1;
            format_tag(info,"TITLE",TEXT_LEGACY,p+7,18);
        } else {
            z.orders = a+2;
            z.count = p[a];
            z.loop = p[a+1];
            z.patterns = le16(p+3);
            z.ornaments = le16(p+5);
            z.samples = le16(p+7);
        }
        if (z.orders+2*z.count>n) return false;
    } else if (kind == ASC) {
        unsigned offset = le16(p+1)==8u+p[7] ? 1 : 2;
        z.orders = offset+7;
        z.count = p[z.orders-1];
        z.loop = offset == 1 ? 0 : p[1];
        z.patterns = le16(p+offset);
        z.samples = le16(p+offset+2);
        z.ornaments = le16(p+offset+4);
        z.end = 255;
        if (z.orders+z.count>z.patterns || z.patterns>=z.samples || z.samples+64>z.ornaments || z.ornaments+64>n) return false;
    } else if (kind == PSC) {
        if (n<78) return false;
        z.t.speed = p[73];
        z.orders = le16(p+71);
        z.samples = 76;
        z.ornaments = le16(p+74);
        unsigned at = z.orders;
        while (at+8<=n && p[at+1]!=255 && z.count<256) {
            if (!p[at+1]) return false;
            ++z.count;
            at += 8;
        }
        if (at+4>n || p[at+1]!=255) return false;
        unsigned loop = le16(p+at+2);
        if (loop<z.orders || (loop-z.orders)%8) return false;
        z.loop = (loop-z.orders)/8;
        for (unsigned i=0; i<3; i++) {
            z.t.ch[i].sample = relative(&z,z.samples,0);
            z.t.ch[i].ornament = relative(&z,z.ornaments,0);
        }
    } else if (kind == SQT) {
        if (le16(p+2)<10) return false;
        z.base = le16(p+2)-10;
        z.samples = 10;
        z.ornaments = sq_ptr(&z,4,0);
        z.patterns = sq_ptr(&z,6,0);
        z.orders = sq_ptr(&z,8,0);
        unsigned loop = sq_ptr(&z,10,0);
        if (!z.orders || !z.patterns || !z.ornaments || loop<z.orders || (loop-z.orders)%7) return false;
        z.loop = (loop-z.orders)/7;
        unsigned at = z.orders;
        while (at+7<=n && p[at] && z.count<256) {
            at += 7;
            ++z.count;
        }
        if (at>=n || p[at]) return false;
        z.t.speed = 1;
    } else if (kind == GTR) {
        if (n<296 || p[4]<16 || p[4]>18) return false;
        z.base = le16(p+5);
        z.samples = 39;
        z.ornaments = 69;
        z.patterns = 101;
        z.count = p[293];
        z.loop = p[294];
        z.orders = 295;
        if (z.orders+z.count>n) return false;
        z.end = 255;
        format_tag(info,"TITLE",TEXT_LEGACY,p+7,32);
    } else if (kind == FTC) {
        if (n<222) return false;
        z.t.speed = p[69];
        z.loop = p[70];
        z.patterns = le16(p+75);
        z.samples = 82;
        z.ornaments = 146;
        z.orders = 212;
        z.end = 255;
        unsigned at = z.orders;
        while (at<n && p[at]<32 && z.count<255) { ++z.count; at += 2; }
        if (at>=n || p[at]!=255 || z.patterns<=at) return false;
        at = z.patterns;
        unsigned first = 0;
        while (at+6<=n && at<z.patterns+192 && le16(p+at)!=65535) {
            if (!first) first = le16(p+at);
            at += 6;
        }
        if (at+2>n || le16(p+at)!=65535 || first<at+2) return false;
        z.base = first-at-2;
        if (p[67]>='0' && p[67]<='9' && p[68]>='0' && p[68]<='9')
            z.t.version = 10*(p[67]-'0')+p[68]-'0';
        if (z.t.version>=7 && p[50]<=2) z.t.table = p[50];
        for (unsigned i=0; i<3; i++) z.t.ch[i].volume = 15;
        if (!memcmp(p,"Module: ",8)) format_tag(info,"TITLE",TEXT_LEGACY,p+8,42);
    } else return false;
    return early(l,&z);
}
