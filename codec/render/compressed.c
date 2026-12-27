// SPDX-License-Identifier: GPL-3.0-only
// Decode individual samples at load time. The standalone renderer tests can
// also run without the recorded-music libraries.
#include "decoder.h"
#include "compressed.h"
#include "../dec.h"
#include <string.h>

#pragma weak dec_open
#pragma weak dec_packet
#pragma weak dec_close

static unsigned little(const uint8_t *p)
{
    return p[0] | (unsigned)p[1] << 8 | (unsigned)p[2] << 16 | (unsigned)p[3] << 24;
}

typedef struct {
    const uint8_t *ptr, *end, *lace;
    unsigned segments;
} Ogg;

// Pages can split packets and a packet can end with a zero-sized segment.
static int packet(Ogg *o, uint8_t *dst, unsigned capacity)
{
    unsigned n = 0;
    for (;;) {
        if (!o->segments) {
            if (o->end - o->ptr < 27 || memcmp(o->ptr, "OggS\0", 5)) return -1;
            o->segments = o->ptr[26];
            o->lace = o->ptr + 27;
            if (o->end - o->lace < o->segments) return -1;
            o->ptr = o->lace + o->segments;
            if (!o->segments) continue;
        }
        unsigned part = *o->lace++;
        o->segments--;
        if (o->end - o->ptr < part || part > capacity - n) return -1;
        memcpy(dst + n, o->ptr, part);
        o->ptr += part;
        n += part;
        if (part < 255) return n;
    }
}

static int layer3(const uint8_t *p, int size, unsigned channels, int *rate)
{
    static const uint16_t kbps[2][16] = {
        {0,8,16,24,32,40,48,56,64,80,96,112,128,144,160},
        {0,32,40,48,56,64,80,96,112,128,160,192,224,256,320}
    };
    static const int rates[] = {44100,48000,32000,0};
    if (size < 4 || p[0] != 255 || (p[1] & 230) != 226 || channels != (p[3] >= 192 ? 1 : 2)) return -1;
    unsigned version = (p[1] >> 3) & 3;
    *rate = rates[(p[2] >> 2) & 3] >> (version == 3 ? 0 : version == 2 ? 1 : 2);
    int br = kbps[version == 3][p[2] >> 4];
    if (version == 1 || !*rate || !br) return -1;
    int n = (version == 3 ? 144000 : 72000) * br / *rate + ((p[2] >> 1) & 1);
    return n <= size ? n : -1;
}

// The final granule counts PCM frames. Used only to size the SF3 buffer.
unsigned compressed_length(const uint8_t *src, unsigned size)
{
    unsigned frames = 0;
    while (size >= 27 && !memcmp(src, "OggS\0", 5)) {
        unsigned n = 27 + src[26];
        if (n > size) return 0;
        for (unsigned i = 0; i < src[26]; i++) n += src[27 + i];
        if (n > size) return 0;
        frames = little(src + 10) ? 0 : little(src + 6);
        size -= n;
        src += n;
    }
    return frames;
}

bool compressed_read(const uint8_t *src, unsigned size, int16_t *out, unsigned frames,
                     unsigned channels, bool mpeg, unsigned skip)
{
    if (!dec_open || !dec_packet || !dec_close || !size || size > 4194304 || !frames ||
        frames > 4194304 || !channels || channels > 2) return false;
    int rate = 0, error = 0;
    unsigned extra = 0, done = 0;
    Ogg o = {src, src + size};
    unsigned capacity = mpeg ? 0 : (size > 262144 ? 262144 : size) + 12;
    uint8_t *data = malloc(capacity + 8192 * 8);
    if (!data) return false;
    int32_t *pcm = (int32_t *)data;
    uint8_t *buf = data + 8192 * 8;
    Dec *dec = NULL;
    if (!mpeg) {
        for (int i = 0; i < 3; i++) {
            if (capacity - extra < 4) goto end;
            int n = packet(&o, buf + extra + 4, capacity - extra - 4);
            if (n < 7) goto end;
            memcpy(buf + extra, &n, 4);
            extra += 4 + n;
        }
        if (little(buf) != 30 || buf[15] != channels) goto end;
        rate = little(buf + 16);
    } else if (layer3(src, size, channels, &rate) < 0) goto end;
    dec = dec_open(mpeg ? DEC_MP3 : DEC_VORBIS, rate, channels, extra ? buf : NULL, extra, &error);
    if (!dec) goto end;
    for (int iter = 0; iter < 65536 && done < frames && decoder_continue(); iter++) {
        int n = mpeg ? layer3(src, size, channels, &rate) : packet(&o, buf, capacity);
        if (n <= 0) break;
        int count = dec_packet(dec, mpeg ? src : buf, n, pcm, 8192, &rate);
        if (count < 0) break;
        if (mpeg) { src += n; size -= n; }
        for (int k = 0; k < count && done < frames; k++) {
            if (skip) { skip--; continue; }
            out[done] = pcm[2 * k] >> 16;
            if (channels == 2) out[frames + done] = pcm[2 * k + 1] >> 16;
            done++;
        }
    }
end:
    if (dec) dec_close(dec);
    free(data);
    return done == frames;
}
