#include "decoder.h"
#include <zlib.h>
#include <stdlib.h>
#include <string.h>
extern size_t music_inflate_work(void);
extern size_t music_inflate(void *work, const uint8_t *src, size_t len, uint8_t *dst, size_t cap, bool zlib);

static void *take(void *ctx, unsigned n, unsigned size) { return calloc(n, size); }
static void give(void *ctx, void *buf) { free(buf); }

// Bytes before the deflate stream of a gzip member, or 0.
static uint32_t gzip_header(const uint8_t *p, uint32_t n)
{
    if (n < 18 || p[0] != 0x1f || p[1] != 0x8b || p[2] != 8) return 0;
    uint32_t at = 10;
    if (p[3] & 4)
    {
        at += 2 + p[10] + p[11] * 256;
        if (at >= n) return 0;
    }
    for (unsigned flag = 8; flag <= 16; flag *= 2)
        if (p[3] & flag)
            do if (at >= n) return 0; while (p[at++]);
    if (p[3] & 2) at += 2;
    return at + 8 < n ? at : 0;
}

// Whether more than max bytes come out: the size at the end of a file that is cut off is any number.
static bool longer(const uint8_t *src, uint32_t len, uint32_t max)
{
    enum { PART = 16384 };
    uint8_t *part = malloc(PART);
    z_stream s = {.zalloc = take, .zfree = give, .next_in = (Bytef *)src, .avail_in = len};
    bool ok = part && inflateInit2(&s, -15) == Z_OK;
    if (ok)
    {
        do s.next_out = part, s.avail_out = PART;
        while (inflate(&s, Z_NO_FLUSH) == Z_OK && s.total_out <= max);
        inflateEnd(&s);
    }
    free(part);
    return ok && s.total_out > max;
}

uint8_t *dio_load(decoder_t *d, uint32_t max, uint32_t *size)
{
    enum { SPARE = 16 };
    uint32_t n = d->file_size;
    if (n > max)
    {
        rnd_blame(RND_MEMORY);
        snprintf(d->error, sizeof(d->error), "File too large");
        return NULL;
    }
    // Packed bytes that are in memory need no copy.
    uint32_t head = d->data ? gzip_header(d->data, n) : 0;
    uint8_t *own = head ? NULL : malloc(n + SPARE);
    const uint8_t *raw = head ? d->data : own;
    if (!raw || (own && (dio_seek(d, 0, SEEK_SET) || dio_read(d, own, n) != n)))
    {
        if (!raw) snprintf(d->error, sizeof(d->error), "Out of memory");
        free(own);
        return NULL;
    }
    if (!d->data) head = gzip_header(raw, n);
    if (head)
    {
        uint32_t full = raw[n-4] | raw[n-3] << 8 | raw[n-2] << 16 | (uint32_t)raw[n-1] << 24;
        uint8_t *out = full && full <= max ? malloc(full + SPARE) : NULL;
        void *work = out ? calloc(1, music_inflate_work()) : NULL;
        const uint8_t *end = raw + n - 8;
        bool ok = work && music_inflate(work, raw + head, n - head - 8, out, full, false) == full &&
            crc32(0, out, full) == (end[0] | end[1] << 8 | end[2] << 16 | (uint32_t)end[3] << 24);
        free(work);
        if (!ok && full > max && longer(raw + head, n - head - 8, max)) rnd_blame(RND_MEMORY);
        free(own);
        if (!ok)
        {
            snprintf(d->error, sizeof(d->error), out ? "Damaged gzip data" : "Out of memory");
            free(out);
            return NULL;
        }
        own = out;
        n = full;
    }
    memset(own + n, 0, SPARE);
    *size = n;
    return own;
}

int dio_seek(decoder_t *d, long offset, int whence)
{
    if (whence != SEEK_SET && whence != SEEK_CUR && whence != SEEK_END)
        return -1;
    long base = whence == SEEK_SET ? 0 : whence == SEEK_CUR ? d->io_pos : d->file_size;
    if (offset < -base || offset > d->file_size - base)
        return -1;
    long p = base + offset;
    d->io_pos = p;
    return 0;
}

long dio_tell(decoder_t *d) { return d->io_pos; }

size_t dio_read(decoder_t *d, void *dst, size_t n)
{
    size_t left = d->file_size - d->io_pos;
    if (n > left) n = left;
    if (d->data)
    {
        if (n) memcpy(dst, d->data + d->io_pos, n);
        d->io_pos += n;
        return n;
    }
    uint8_t *to = dst;
    for (size_t want = n; want;)
    {
        long in = d->io_pos - d->io_base;
        if (in >= 0 && in < d->io_len)
        {
            size_t k = d->io_len - in;
            if (k > want) k = want;
            memcpy(to, d->iobuf + in, k);
            to += k;
            want -= k;
            d->io_pos += k;
            continue;
        }
        // Large pieces go straight to their place.
        bool direct = want >= d->capacity;
        uint32_t k = direct ? want : d->capacity;
        if (k > d->file_size - d->io_pos) k = d->file_size - d->io_pos;
        if (!rnd_fetch(d->file, d->io_pos, direct ? to : d->iobuf, k))
        {
            d->io_failed = true;
            return n - want;
        }
        if (direct) { d->io_pos += k; break; }
        d->io_base = d->io_pos;
        d->io_len = k;
    }
    return n;
}

const uint8_t *dio_view(decoder_t *d, size_t n, void *scratch)
{
    if (n > (size_t)(d->file_size - d->io_pos)) return NULL;
    if (!d->data) return dio_read(d, scratch, n) == n ? scratch : NULL;
    d->io_pos += n;
    return d->data + d->io_pos - n;
}

size_t music_inflate_work(void) { return sizeof(z_stream); }
size_t music_inflate(void *work, const uint8_t *src, size_t len, uint8_t *dst, size_t cap, bool wrapped)
{
    z_stream *s = work;
    *s = (z_stream){.zalloc = take, .zfree = give, .next_in = (Bytef *)src, .avail_in = len,
                    .next_out = dst, .avail_out = cap};
    if (inflateInit2(s, wrapped ? 15 : -15) != Z_OK) return 0;
    int ret = inflate(s, Z_FINISH);
    inflateEnd(s);
    return ret == Z_STREAM_END ? s->total_out : 0;
}
