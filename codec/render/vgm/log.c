// SPDX-License-Identifier: GPL-3.0-only
#include "log.h"
#include <strings.h>

enum { LIMIT = 8 << 20 };

static bool reserve(log_t *l, unsigned n)
{
    if (l->cap - l->used >= n) return true;
    if (l->cap == LIMIT) return false;
    unsigned cap = l->cap ? l->cap * 2 : 4096;
    uint8_t *p = realloc(l->data, cap + 16);
    if (!p) return false;
    l->data = p;
    l->cap = cap;
    return true;
}

uint8_t *log_space(log_t *l, unsigned n)
{
    if (n > LIMIT - l->used) return NULL;
    while (l->cap - l->used < n) if (!reserve(l,n)) return NULL;
    l->used += n;
    return l->data+l->used-n;
}

bool emit(log_t *l, unsigned cmd, unsigned a, unsigned b)
{
    if (!reserve(l, 3)) return false;
    l->data[l->used++] = cmd;
    l->data[l->used++] = a;
    l->data[l->used++] = b;
    return true;
}

bool elapse(log_t *l, uint32_t count, uint32_t num, uint32_t den)
{
    uint64_t time = (uint64_t)count * num;
    if (!den || time > (uint64_t)den * 21600) return false;
    time = time * 44100 + l->fraction;
    uint32_t n = time / den;
    l->fraction = time % den;
    if (n > 21600 * 44100 - l->ticks) return false;
    l->ticks += n;
    while (n) {
        unsigned step = n > 65535 ? 65535 : n;
        if (!emit(l, 0x61, step, step >> 8)) return false;
        n -= step;
    }
    return true;
}

static void s98_tags(track_info_t *info, const uint8_t *p, unsigned n)
{
    if (n < 5 || memcmp(p, "[S98]", 5)) {
        format_tag(info, "TITLE", TEXT_SJIS, p, n);
        return;
    }
    unsigned at = 5;
    if (n >= 8 && !memcmp(p + at, "\xef\xbb\xbf", 3)) at += 3;
    while (at < n && p[at]) {
        unsigned start = at;
        while (at < n && p[at] && p[at] != '\n') at++;
        unsigned end = at;
        if (end > start && p[end-1] == '\r') end--;
        static const char *const keys[] = {"title=", "artist=", "game="};
        static const char *const fields[] = {"TITLE", "ARTIST", "ALBUM"};
        for (unsigned i = 0; i < 3; i++) {
            unsigned k = strlen(keys[i]);
            if (end - start > k && !strncasecmp((const char *)p + start, keys[i], k))
                format_tag(info, fields[i], TEXT_SJIS, p + start + k, end - start - k);
        }
        if (at < n && p[at]) at++;
    }
}

// S98 v1 and v3. Each port has its own command, but both ports share a clock.
static bool s98(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    static const struct { uint8_t clock, op, ports; } types[] = {
        [1]={0x74,0xa0,1}, [2]={0x44,0x55,1}, [3]={0x2c,0x52,2}, [4]={0x48,0x56,2},
        [5]={0x30,0x54,1}, [6]={0x10,0x51,1}, [7]={0x54,0x5b,1}, [8]={0x50,0x5a,1},
        [9]={0x5c,0x5e,2}, [15]={0x74,0xa0,1}
    };
    if (n < 32 || (p[3] != '1' && p[3] != '3') || le32(p+12)) return false;
    uint32_t num = le32(p+4), den = p[3] == '3' ? le32(p+8) : 0;
    uint32_t tag = le32(p+16), at = le32(p+20), loop = le32(p+24);
    uint32_t chips = p[3] == '3' ? le32(p+28) : 0;
    if (chips > 16 || at < 32 + chips * 16 || at >= n) return false;
    if (!num) num = 10;
    if (!den) den = 1000;
    if (tag >= 32 && tag < n) {
        s98_tags(info, p + tag, (at > tag ? at : n) - tag);
        if (tag > at) n = tag;
    }
    uint8_t cmds[32] = {0};
    for (unsigned i = 0; i < (chips ? chips : 1); i++) {
        unsigned type = chips ? le32(p+32+i*16) : 4, hz = chips ? le32(p+36+i*16) : 7987200;
        if (type >= sizeof(types)/sizeof(*types) || !types[type].op || hz < 1000 || hz > 100000000) return false;
        uint8_t *clock = l->data + types[type].clock;
        unsigned old = le32(clock);
        if (old && (old != hz || types[type].op == 0xa0)) return false;
        put32(clock, hz | (old ? 0x40000000 : 0));
        if (type == 1) l->data[0x78] = 0x10, l->data[0x79] = 16;
        for (unsigned port = 0; port < types[type].ports; port++)
            cmds[2*i + port] = types[type].op + port + (old ? 0x50 : 0);
    }
    while (at < n) {
        if (at == loop) put32(l->data+0x1c, l->used-0x1c);
        unsigned code = p[at++];
        if (code == 0xfd) return !loop || le32(l->data+0x1c);
        if (code >= 0xfe) {
            uint32_t count = 1;
            if (code == 0xfe) {
                count = 2;
                for (unsigned shift = 0;; shift += 7) {
                    if (at == n || shift > 28 || (shift == 28 && p[at] > 7)) return false;
                    unsigned v = p[at++];
                    count += (v & 127u) << shift;
                    if (!(v & 128)) break;
                }
            }
            if (!elapse(l, count, num, den)) return false;
        } else {
            if (code >= sizeof(cmds) || !cmds[code] || n-at < 2 || !emit(l, cmds[code], p[at], p[at+1])) return false;
            at += 2;
        }
    }
    return false;
}

bool transcribe(decoder_t *d, track_info_t *info, uint8_t **file, uint32_t *size)
{
    const uint8_t *p = *file;
    unsigned n = *size;
    if (n < 4 || !memcmp(p,"Vgm ",4) || !memcmp(p,"GYMX",4)) return true;
    bool zx = !memcmp(p,"PSG\x1a",4) || (n >= 17 && (!memcmp(p,"ProTracker 3.",13) || !memcmp(p,"Vortex Tracker II",17)));
    bool sharp = false;
    const char *ext = d->path ? strrchr(d->path,'.') : NULL;
    unsigned tracker = zx_kind(ext);
    bool reality = n >= 16 && !memcmp(p,"RAD by REALiTY!!",16);
    bool amd = n>=1072 && (!memcmp(p+1062,"<o\xefQU\xeeRoR",9) || !memcmp(p+1062,"MaDoKaN96",9));
    bool silverman = ext && !strcasecmp(ext,".ksm");
    bool wrapper = !memcmp(p,"XAD!",4);
    bool jam = n>=6 && !memcmp(p,"MKJamz",6);
    bool mod = amd || !memcmp(p,"DFM\x1a",4) || !memcmp(p,"MAD+",4) || (n>=10 && !memcmp(p,"_A2module_",10));
    bool softstar = ext && (!strcasecmp(ext,".rix") || !strcasecmp(ext,".mkf"));
    bool edlib = (n>=6 && !memcmp(p,"JCH\x26\x02\x66",6)) || (ext && !strcasecmp(ext,".d00"));
    bool visual_composer = ext && !strcasecmp(ext,".rol") && le32(p)==0x40000;
    bool loud = ext && !strcasecmp(ext,".lds");
    bool hs = ext && !strcasecmp(ext,".hsc");
    bool wolf = ext && !strcasecmp(ext,".wlf");
    bool id = ext && !strcasecmp(ext,".imf");
    bool dos = n >= 8 && !memcmp(p,"DBRAWOPL",8);
    bool creative = !memcmp(p,"CTMF",4);
    bool ay = !memcmp(p,"YM",2) || !memcmp(p,"ym",2) || !memcmp(p,"ay",2);
    for (unsigned i = 0; i+3 <= n && i < 1024; i++)
        if (!memcmp(p+i,"\r\n\x1a",3)) { sharp = true; break; }
    bool adlib = softstar || edlib || visual_composer || reality || silverman || wrapper || jam || mod || loud || hs || wolf || id || creative || dos;
    bool st = (n>=16 && !memcmp(p+12,"SNDH",4)) || !memcmp(p,"SC68",4);
    if (!st && !adlib && !tracker && !zx && !ay && !sharp && memcmp(p,"S98",3)) return true;
    if (!adlib && !tracker && sharp && p[0] <= 3 && (!ext || strcasecmp(ext,".mdx"))) return true;
    log_t l = {0};
    if (!reserve(&l, 256)) return false;
    memset(l.data, 0, 256);
    memcpy(l.data, "Vgm ", 4);
    put32(l.data+8, 0x171);
    put32(l.data+0x34, 256-0x34);
    l.used = 256;
    bool ok;
    if (st) ok = atari(&l,info,p,n,d->song);
    else if (softstar) ok = rix(&l,info,p,n,d->song);
    else if (edlib) ok = d00(&l,info,p,n,d->song);
    else if (visual_composer) ok = rol(&l,d->path,p,n);
    else if (tracker) ok = zx_tracker(&l,info,p,n,tracker);
    else {
        bool (*read_log)(log_t *,track_info_t *,const uint8_t *,unsigned) =
            reality ? rad : silverman ? ksm : wrapper ? xad : jam ? mkj : mod ? admod : loud ? lds : hs ? hsc : wolf ? wlf :
            zx ? spectrum : creative ? cmf : dos ? dro : id ? imf : ay ? ym : memcmp(p,"S98",3) ? mdx : s98;
        ok = read_log(&l,info,p,n);
    }
    if (!ok || !l.ticks || !reserve(&l, 1)) {
        free(l.data);
        return false;
    }
    l.data[l.used++] = 0x66;
    memset(l.data+l.used, 0, 16);
    put32(l.data+4, l.used-4);
    put32(l.data+0x18, l.ticks);
    // Nonzero enables loop handling. The scanner counts actual ticks at that offset.
    if (le32(l.data+0x1c)) put32(l.data+0x20, 1);
    free(*file);
    *file = l.data;
    *size = l.used;
    return true;
}
