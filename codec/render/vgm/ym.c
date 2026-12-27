// SPDX-License-Identifier: GPL-3.0-only
#include "log.h"

// VTX has an LHA payload without the LHA header. The demuxer supplies
// its uncompressed, register-major bytes, after the original five strings.
bool ym(log_t *l, track_info_t *info, const uint8_t *p, unsigned n)
{
    unsigned hz = 2000000, rate = 50, loop = 0, width = 14, frames, at, strings = 0, stereo = 0;
    bool columns = true, yamaha = true;
    if (n < 4) return false;
    if (!memcmp(p, "YM3!", 4) || !memcmp(p, "YM3b", 4) || !memcmp(p, "YM2!", 4)) {
        if (p[3] == 'b') {
            if (n < 8) return false;
            n -= 4;
            loop = be32(p+n);
        }
        at = 4;
        if ((n-at)%14) return false;
        frames = (n-at)/14;
    } else if (n >= 34 && (!memcmp(p,"YM5!",4) || !memcmp(p,"YM6!",4)) && !memcmp(p+4,"LeOnArD!",8)) {
        frames = be32(p+12);
        columns = be32(p+16)&1;
        hz = be32(p+22);
        rate = be16(p+26);
        loop = be32(p+28);
        at = 34 + be16(p+32);
        if (at > n) return false;
        for (unsigned k = be16(p+20); k; k--) {
            if (n-at < 4 || be32(p+at) > n-at-4) return false;
            at += 4+be32(p+at);
        }
        width = 16;
        strings = 3;
    } else if (n >= 16 && (!memcmp(p,"ay",2) || !memcmp(p,"ym",2))) {
        yamaha = p[0] == 'y';
        stereo = p[2];
        loop = le16(p+3);
        hz = le32(p+5);
        rate = p[9];
        if (le32(p+12)%14 || stereo > 6) return false;
        frames = le32(p+12)/14;
        at = 16;
        strings = 5;
    } else return false;
    for (unsigned i = 0; i < strings; i++) {
        const uint8_t *end = memchr(p+at,0,n-at);
        if (!end) return false;
        if (i < 2) format_tag(info,i ? "ARTIST" : "TITLE",TEXT_LEGACY,p+at,end-(p+at));
        at = end-p+1;
    }
    if (frames > (n-at)/width || !frames || !rate || rate > 1000 || hz < 100000 || hz > 16000000) return false;
    put32(l->data+0x74,hz);
    if (yamaha) l->data[0x78] = 0x10;
    if (stereo) {
        static const uint8_t pan[] = {63,45,57,39,54,27,30};
        uint8_t *q = log_space(l,2);
        if (!q) return false;
        q[0] = 0x31;
        q[1] = pan[stereo];
    }
    uint8_t prev[14] = {0};
    for (unsigned t = 0; t < frames; t++) {
        if (loop && t == loop) put32(l->data+0x1c,l->used-0x1c);
        for (unsigned r = 0; r < 14; r++) {
            unsigned x = p[at + (columns ? t+frames*r : width*t+r)];
            if (r == 13 ? x == 255 : t && t != loop && prev[r] == x) continue;
            prev[r] = x;
            if (!emit(l,0xa0,r,x)) return false;
        }
        if (!elapse(l,1,1,rate)) return false;
    }
    return true;
}
