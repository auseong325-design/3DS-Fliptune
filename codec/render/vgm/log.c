// SPDX-License-Identifier: GPL-3.0-only
#include "log.h"
#include <strings.h>

enum { LIMIT = LOG_LIMIT };

static bool reserve(log_t *l, unsigned n)
{
    if (l->cap - l->used >= n) return true;
    if (l->cap == LIMIT) return false;
    unsigned cap = l->cap ? l->cap * 2 : 4096;
    if (cap > LIMIT) cap = LIMIT;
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

static bool bom(const uint8_t *p, uint32_t n)
{
    return n >= 3 && !memcmp(p, "\xef\xbb\xbf", 3);
}

static void logs_text(track_info_t *info, const char *key, const uint8_t *data, uint32_t n, int encoding)
{
    if (bom(data, n)) data += 3, n -= 3, encoding = TEXT_UTF8;
    if (key && n) format_tag(info, key, encoding, data, n);
}

// S98 permits full-width tag names. Fold only the key, leaving the value
// untouched for the shared UTF-8 / Shift-JIS decoder.
static const uint8_t *s98_key(const uint8_t *p, const uint8_t *end, char key[9])
{
    unsigned n = 0;
    while (p < end)
    {
        unsigned c = *p++;
        if (c == 0xef && end - p >= 2 && (p[0] == 0xbc || p[0] == 0xbd) && (p[1] & 0xc0) == 0x80)
        {
            c = (p[0] == 0xbc ? 32 : 96) + (p[1] & 63);
            p += 2;
        }
        else if (c == 0x82 && p < end && *p >= 0x60 && *p <= 0x79) c = 'A' + *p++ - 0x60;
        else if (c == 0x82 && p < end && *p >= 0x81 && *p <= 0x9a) c = 'a' + *p++ - 0x81;
        else if (c == 0x81 && p < end && *p == 0x81) c = '=', p++;
        if (c == '=')
        {
            key[n] = 0;
            while (p < end && (*p == ' ' || *p == '\t')) p++;
            return p;
        }
        if (c == ' ' || c == '\t') continue;
        if (c >= 'a' && c <= 'z') c -= 'a' - 'A';
        if (n == 8 || c < 'A' || c > 'Z') break;
        key[n++] = c;
    }
    return NULL;
}

static void s98_tags(track_info_t *info, const uint8_t *p, uint32_t n, int version)
{
    if (n > 65536) n = 65536;
    int encoding = TEXT_SJIS;          // Also detects unmarked UTF-8
    if (bom(p, n)) p += 3, n -= 3, encoding = TEXT_UTF8;
    if (n < 5 || memcmp(p, "[S98]", 5))
    {
        if (version < 3) logs_text(info, "TITLE", p, n, encoding);
        return;
    }
    p += 5, n -= 5;
    if (bom(p, n)) p += 3, n -= 3, encoding = TEXT_UTF8;
    const uint8_t *end = p + n;
    while (p < end && *p)
    {
        const uint8_t *line = p;
        while (p < end && *p && *p != '\n') p++;
        const uint8_t *stop = p;
        if (p < end && *p) p++;
        if (bom(line, stop - line)) line += 3, encoding = TEXT_UTF8;
        while (stop > line && (stop[-1] == '\r' || stop[-1] == ' ' || stop[-1] == '\t')) stop--;
        char key[9];
        const uint8_t *value = s98_key(line, stop, key);
        if (!value) continue;
        static const char *const keys[] = {"TITLE", "ARTIST", "ALBUM", "GENRE", "GAME", "COMPOSER"};
        for (unsigned k = 0; k < sizeof(keys) / sizeof(keys[0]); k++)
            if (!strcmp(keys[k], key))
            {
                logs_text(info, k == 4 ? "ALBUM" : k == 5 ? "ARTIST" : keys[k], value, stop - value, encoding);
                break;
            }
    }
}

static bool short_write(log_t *l, unsigned cmd, unsigned data)
{
    uint8_t *p = log_space(l, 2);
    if (!p) return false;
    p[0] = cmd;
    p[1] = data;
    return true;
}

// Keep the two clocks separate, including mixed AY/YM pairs. Only the first
// device's clock fits in the VGM header. setup lives through rack creation.
static bool s98(log_t *l, track_info_t *info, const uint8_t *p, unsigned n, s98_setup_t *setup)
{
    static const struct { uint8_t clock, op, ports; } types[] = {
        [1]={0x74,0xa0,1}, [2]={0x44,0x55,1}, [3]={0x2c,0x52,2}, [4]={0x48,0x56,2},
        [5]={0x30,0x54,1}, [6]={0x10,0x51,1}, [7]={0x54,0x5b,1}, [8]={0x50,0x5a,1},
        [9]={0x5c,0x5e,2}, [15]={0x74,0xa0,1}, [16]={0x0c,0x50,1}
    };
    if (n < 28 || p[3] < '1' || p[3] > '3' || le32(p+12)) return false;
    unsigned version = p[3] - '0';
    uint32_t num = le32(p+4), den = version >= 2 ? le32(p+8) : 0;
    uint32_t tag = le32(p+16), at = le32(p+20), loop = le32(p+24);
    unsigned min = version == 1 ? 28 : 32;
    unsigned table_end = tag && tag < at ? tag : at;
    if (at >= n || table_end < min || tag >= n || tag == at) return false;
    unsigned chips = version == 3 ? le32(p+28) : 0;
    if (version == 2) {
        // V2 uses a type-zero sentinel in the device table, not a count.
        while (32 + 16 * (chips + 1) <= table_end && le32(p+32+16*chips))
            if (++chips > S98_DEVICES) return false;
    }
    if (chips > S98_DEVICES || (chips && 32 + chips * 16 > table_end)) return false;
    if (!num) num = 10;
    if (!den) den = 1000;
    if (tag) {
        s98_tags(info, p+tag, (at > tag ? at : n)-tag, version);
        if (tag > at) n = tag;
    }
    if (loop && (loop < at || loop >= n)) return false;
    uint8_t cmds[2*S98_DEVICES] = {0};
    setup->count = chips ? chips : 1;
    for (unsigned i = 0; i < setup->count; i++) {
        unsigned type = chips ? le32(p+32+i*16) : 4, hz = chips ? le32(p+36+i*16) : 7987200;
        if (!type) continue;  // V3 placeholder: consume but ignore its writes.
        if (type == 1) hz /= 2;
        if (type >= sizeof(types)/sizeof(*types) || !types[type].op || hz < 1000 || hz > 100000000) return false;
        unsigned slot = types[type].clock, pan = chips ? p[40+i*16] : 0;
        uint32_t old = le32(l->data + slot);
        if (old & 0x40000000) return false;
        unsigned second = !!old;
        put32(l->data + slot, old ? old | 0x40000000 : hz);
        setup->device[i] = (s98_device_t){hz, slot, second, pan, type == 1};
        for (unsigned port = 0; port < types[type].ports; port++)
            cmds[2*i + port] = types[type].op + port;
        if (pan && (type == 1 || type == 15 || type == 2)) {
            if (!short_write(l, 0x31, (type == 2 ? 128 : 0) | second << 6 | (~pan & 63))) return false;
        } else if (pan && type == 16) {
            unsigned mask = (pan & 1 ? 0 : 0xf0) | (pan & 2 ? 0 : 15);
            if (!short_write(l, second ? 0x3f : 0x4f, mask)) return false;
        }
    }
    uint32_t loop_tick = 0, window = 0;
    unsigned burst = 0, upload = 0, commands = 0;
    while (at < n) {
        if (!(commands++ & 1023) && !decoder_continue()) return false;
        if (at == loop) {
            put32(l->data+0x1c, l->used-0x1c);
            loop_tick = l->ticks;
        }
        unsigned code = p[at++];
        // Bound the work inherited by an audio callback. OPNA sample RAM
        // may be filled before the first tick, once per chip outside a loop.
        if (code < sizeof(cmds) && cmds[code] == 0x57 && n-at >= 2 && p[at] == 8 &&
            !l->ticks && !le32(l->data+0x1c)) {
            if (++upload > 2 * 0x40000) return false;
        } else if (++burst > 8192) return false;
        if (code == 0xfd) {
            if (!loop) return true;
            if (!le32(l->data+0x1c) || l->ticks == loop_tick) return false;
            put32(l->data+0x20, l->ticks-loop_tick);
            return true;
        }
        if (code >= 0xfe) {
            uint32_t count = 1;
            if (code == 0xfe) {
                count = 0;
                for (unsigned shift = 0;; shift += 7) {
                    if (at == n || shift > 28 || (shift == 28 && p[at] > 15)) return false;
                    unsigned v = p[at++];
                    count |= (v & 127u) << shift;
                    if (!(v & 128)) break;
                }
                if (count > UINT32_MAX-2) return false;
                count += 2;
            }
            if (!elapse(l, count, num, den)) return false;
            if (l->ticks - window >= 221) window = l->ticks, burst = 0;
        } else {
            if (code/2 >= setup->count || n-at < 2) return false;
            const s98_device_t *dev = setup->device + code/2;
            unsigned cmd = cmds[code], reg = p[at++], value = p[at++];
            if (!dev->slot) continue;
            if (!cmd) return false;
            if (cmd == 0x50) {
                if (reg > 1) return false;
                if (reg && (dev->pan & 1)) value &= 15;
                if (reg && (dev->pan & 2)) value &= 0xf0;
                unsigned op = reg ? (dev->second ? 0x3f : 0x4f) : (dev->second ? 0x30 : 0x50);
                if (!short_write(l, op, value)) return false;
            } else {
                if (cmd == 0xa0) reg = (reg & 127) | dev->second << 7;
                else if (dev->second) cmd += 0x50;
                if (!emit(l, cmd, reg, value)) return false;
            }
        }
    }
    return false;
}

bool transcribe(decoder_t *d, track_info_t *info, uint8_t **file, uint32_t *size, s98_setup_t *setup)
{
    const uint8_t *p = *file;
    unsigned n = *size;
    const char *ext = d->path ? strrchr(d->path,'.') : NULL;
    bool is_mdx = ext && !strcasecmp(ext,".mdx");
    bool fm_score = (n >= 11 && !memcmp(p,"FMTracker\1\1",11)) ||
        (n >= 2 && !memcmp(p,"gf",2) && ext && !strcasecmp(ext,".667"));
    if (n < 4 || (!is_mdx && (!memcmp(p,"Vgm ",4) || !memcmp(p,"GYMX",4)))) return true;
    bool zx = !memcmp(p,"PSG\x1a",4) || (n >= 17 && (!memcmp(p,"ProTracker 3.",13) || !memcmp(p,"Vortex Tracker II",17)));
    bool sharp = is_mdx;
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
    for (unsigned i = 0; !sharp && i+3 <= n && i < 4096; i++)
        if (!memcmp(p+i,"\r\n\x1a",3)) { sharp = true; break; }
    bool adlib = fm_score || softstar || edlib || visual_composer || reality || silverman || wrapper || jam || mod || loud || hs || wolf || id || creative || dos;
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
    if (fm_score) ok = dosfm(&l,info,p,n);
    else if (is_mdx) ok = mdx(&l,info,p,n);
    else if (!memcmp(p,"S98",3)) ok = s98(&l,info,p,n,setup);
    else if (st) ok = atari(&l,info,p,n,d->song);
    else if (softstar) ok = rix(&l,info,p,n,d->song);
    else if (edlib) ok = d00(&l,info,p,n,d->song);
    else if (visual_composer) ok = rol(&l,d->path,p,n);
    else if (tracker) ok = zx_tracker(&l,info,p,n,tracker);
    else {
        bool (*read_log)(log_t *,track_info_t *,const uint8_t *,unsigned) =
            reality ? rad : silverman ? ksm : wrapper ? xad : jam ? mkj : mod ? admod : loud ? lds : hs ? hsc : wolf ? wlf :
            zx ? spectrum : creative ? cmf : dos ? dro : id ? imf : ay ? ym : mdx;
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
    if (le32(l.data+0x1c) && !le32(l.data+0x20)) put32(l.data+0x20, 1);
    if (!fm_score && (is_mdx || setup->count)) strcpy(info->codec, is_mdx ? "MDX" : "S98");
    free(*file);
    *file = l.data;
    *size = l.used;
    return true;
}
