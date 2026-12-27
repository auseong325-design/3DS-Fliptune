// SPDX-License-Identifier: GPL-3.0-only
// Game sequencers. Original event readers. Merge tracks and note durations
// directly into the same time line as SMF, without an intermediate MIDI file.
#include "seq.h"
#include "synth.h"
#include "tags.h"
#include <string.h>

typedef struct {
    const uint8_t *p, *end;
    uint32_t tick;
    unsigned running;
} lane;
typedef struct { unsigned tick, ch, key; } stop;
enum { XMI, HMP, HMI, LANES = 32, RINGING = 256 };

static bool integer(lane *t, bool reverse, unsigned *result)
{
    unsigned n = 0;
    for (unsigned i = 0; i < 4 && t->p < t->end; i++) {
        unsigned x = *t->p++;
        n = reverse ? n | ((x&127) << (7*i)) : (n<<7) | (x&127);
        if (!!(x&128) == reverse) { *result = n; return true; }
    }
    return false;
}

static int mus(const uint8_t *p, unsigned n, seq_t *q)
{
    static const uint8_t ctrl[] = {0,0,1,7,10,11,91,93,64,67,120,123,126,127,121};
    unsigned velocity[16], tick = 0;
    for (unsigned i = 0; i < 16; i++) velocity[i] = 100;
    if (n < 16 || le16(p+6) < 16+2*le16(p+12) || le16(p+6)+le16(p+4) > n) return SMF_BAD;
    lane t = {p+le16(p+6),p+le16(p+6)+le16(p+4)};
    while (t.p < t.end && tick <= 140*21600 && !q->failed) {
        unsigned code = *t.p++, ch = code&15, kind = code>>4 & 7;
        ch = ch == 15 ? 9 : ch >= 9 ? ch+1 : ch;
        uint64_t frame = (uint64_t)tick*SYNTH_RATE/140;
        if (kind == 6) {
            seq_finish(q,frame);
            return q->notes ? SMF_OK : SMF_BAD;
        }
        if (t.p == t.end) return SMF_BAD;
        unsigned a = *t.p++;
        switch (kind) {
        case 0: seq_put(q,frame,EV_OFF,ch,a&127,0); break;
        case 1:
            if (a&128) {
                if (t.p == t.end) return SMF_BAD;
                velocity[ch] = *t.p++ & 127;
            }
            seq_put(q,frame,EV_ON,ch,a&127,velocity[ch]);
            break;
        case 2: seq_put(q,frame,EV_BEND,ch,(a&1)*64,a>>1); break;
        case 3:
            if (a < 10 || a > 14) return SMF_BAD;
            seq_put(q,frame,EV_CC,ch,ctrl[a],a == 12 ? (le16(p+8)&127) : 0);
            break;
        case 4:
            if (a > 9 || t.p == t.end) return SMF_BAD;
            if (a) seq_put(q,frame,EV_CC,ch,ctrl[a],*t.p++ & 127);
            else seq_put(q,frame,EV_PROGRAM,ch,*t.p++ & 127,0);
            break;
        default: return SMF_BAD;
        }
        if (code&128) {
            unsigned delta;
            if (!integer(&t,false,&delta)) return SMF_BAD;
            tick += delta;
        }
    }
    return SMF_BAD;
}

static bool delay(lane *t, int mode)
{
    unsigned dt = 0;
    if (t->p == t->end) { t->tick = UINT32_MAX; return true; }
    if (mode == XMI) {
        while (t->p < t->end && *t->p < 128) dt += *t->p++;
    } else if (!integer(t,mode == HMP,&dt)) return false;
    t->tick += dt;
    return t->p < t->end;
}

static bool event(lane *t, int mode, seq_t *q, uint64_t frame, stop *off, unsigned *held)
{
    unsigned code = *t->p, size;
    if (code >= 128) {
        t->p++;
        if (code < 240) t->running = code;
    } else if ((code = t->running) < 128) return false;
    if (code == 255 || code == 240 || code == 247) {
        if (t->p == t->end) return false;
        unsigned type = code == 255 ? *t->p++ : 0;
        if (!integer(t,false,&size) || size > t->end-t->p) return false;
        if (code == 240 && size) seq_exclusive(q,frame,0,t->p,size-(t->p[size-1] == 247));
        t->p += size;
        if (type == 47) t->p = t->end;
        return true;
    }
    if (code == 254 && mode == HMI && t->end-t->p >= 4) {
        size = *t->p == 16 ? 8+t->p[3] : *t->p == 21 ? 7 : 3;
        if (size > t->end-t->p) return false;
        t->p += size;
        return true;
    }
    static const uint8_t kinds[] = {EV_OFF,EV_ON,EV_POLY,EV_CC,EV_PROGRAM,EV_PRESSURE,EV_BEND};
    if (code >= 240 || t->p == t->end) return false;
    unsigned kind = kinds[(code>>4)-8], ch = code&15, a = *t->p++, b = 0;
    if (kind != EV_PROGRAM && kind != EV_PRESSURE) {
        if (t->p == t->end) return false;
        b = *t->p++;
    }
    if (a > 127 || b > 127) return false;
    if (kind == EV_ON && mode != HMP) {
        if (!integer(t,false,&size) || *held == RINGING) return false;
        if (b) off[(*held)++] = (stop){t->tick+size,ch,a};
    }
    if (kind == EV_ON && !b) kind = EV_OFF;
    seq_put(q,frame,kind,ch,a,b);
    return true;
}

static int merge(lane *lanes, unsigned count, int mode, unsigned hz, seq_t *q)
{
    if (!count || !hz || hz > 2000) return SMF_BAD;
    for (unsigned i = 0; i < count; i++) if (!delay(lanes+i,mode)) return SMF_BAD;
    stop *off = malloc(RINGING*sizeof(*off));
    if (!off) { q->failed = true; return SMF_BAD; }
    int result = SMF_BAD;
    unsigned held = 0;
    uint64_t frame = 0;
    for (unsigned budget = 250000; budget && !q->failed; budget--) {
        unsigned tick = UINT32_MAX, j = 0;
        lane *next = NULL;
        for (unsigned i = 0; i < count; i++)
            if (lanes[i].tick < tick) tick = lanes[i].tick, next = lanes+i;
        for (unsigned i = 0; i < held; i++)
            if (off[i].tick <= tick) tick = off[i].tick, j = i, next = NULL;
        if (tick == UINT32_MAX) {
            seq_finish(q,frame);
            if (q->notes) result = SMF_OK;
            break;
        }
        if (tick > 21600*hz) break;
        frame = (uint64_t)tick*SYNTH_RATE/hz;
        if (next) {
            if (!event(next,mode,q,frame,off,&held) || !delay(next,mode)) break;
        } else {
            seq_put(q,frame,EV_OFF,off[j].ch,off[j].key,0);
            off[j] = off[--held];
        }
    }
    free(off);
    return result;
}

int dos_parse(const uint8_t *p, uint32_t n, seq_t *q, track_info_t *info, unsigned song)
{
    if (n < 12) return SMF_NONE;
    if (!memcmp(p,"MUS\x1a",4)) return mus(p,n,q);
    lane tracks[LANES] = {0};
    if (!memcmp(p,"FORM",4) && (!memcmp(p+8,"XDIR",4) || !memcmp(p+8,"XMID",4))) {
        // Walk IFF headers in physical order. A FORM/CAT starts with its four-byte type.
        unsigned count = 0;
        for (unsigned at = 0; n-at >= 8;) {
            const uint8_t *h = p+at;
            unsigned size = be32(h+4);
            at += 8;
            if (size > n-at) return SMF_BAD;
            if ((!memcmp(h,"FORM",4) || !memcmp(h,"CAT ",4)) && size >= 4) { at += 4; continue; }
            if (!memcmp(h,"EVNT",4)) {
                if (++count > 256) return SMF_BAD;
                if (count == (song ? song : 1)) tracks[0] = (lane){p+at,p+at+size};
            }
            at += size;
            if (at < n) at += size&1;
        }
        info->songs = count;
        return tracks[0].p ? merge(tracks,1,XMI,120,q) : SMF_BAD;
    }
    if (n >= 64 && !memcmp(p,"HMIMIDIP",8)) {
        unsigned count = le32(p+48), at = !memcmp(p+8,"013195",6) ? 904 : 776;
        if (count > LANES) return SMF_BAD;
        for (unsigned i = 0; i < count; i++) {
            if (at > n || n-at < 12) return SMF_BAD;
            unsigned size = le32(p+at+4);
            if (size < 12 || size > n-at) return SMF_BAD;
            tracks[i] = (lane){p+at+12,p+at+size};
            at += size;
        }
        return merge(tracks,count,HMP,le32(p+56),q);
    }
    if (n >= 370 && !memcmp(p,"HMI-MIDISONG061595",18)) {
        unsigned count = p[228];
        if (count > LANES || n < 370+count*4) return SMF_BAD;
        for (unsigned i = 0; i < count; i++) {
            unsigned at = le32(p+370+i*4), end = i+1 < count ? le32(p+374+i*4) : n;
            if (end > n || at > end || end-at < 91 || memcmp(p+at,"HMI-MIDITRACK",13)) return SMF_BAD;
            unsigned offset = le32(p+at+87);
            if (offset < 91 || offset >= end-at) return SMF_BAD;
            tracks[i] = (lane){p+at+offset,p+end};
        }
        return merge(tracks,count,HMI,p[212],q);
    }
    return SMF_NONE;
}
