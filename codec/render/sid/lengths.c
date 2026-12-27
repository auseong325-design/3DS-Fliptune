// Songlengths.md5 of the High Voltage SID Collection: a line for each file, found by the MD5 of the file.
//   0123456789abcdef0123456789abcdef=1:25 0:07.250 3:41
#include <stdlib.h>
#include <string.h>
#include "decoder.h"
#include "tags.h"

uint32_t sid_length(const uint8_t *file, uint32_t size, int song);

static void md5_part(uint32_t h[4], const uint8_t *p)
{
    // The whole part of 2^32 |sin(i + 1)|
    static const uint32_t add[64] = {
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391};
    static const uint8_t turn[4][4] = {{7, 12, 17, 22}, {5, 9, 14, 20}, {4, 11, 16, 23}, {6, 10, 15, 21}};
    uint32_t a = h[0], b = h[1], c = h[2], d = h[3];
    for (int i = 0; i < 64; i++)
    {
        uint32_t f;
        int k;
        if (i < 16) f = (b & c) | (~b & d), k = i;
        else if (i < 32) f = (d & b) | (~d & c), k = 5 * i + 1;
        else if (i < 48) f = b ^ c ^ d, k = 3 * i + 5;
        else f = c ^ (b | ~d), k = 7 * i;
        f += a + add[i] + le32(p + (k & 15) * 4);
        a = d, d = c, c = b;
        int by = turn[i >> 4][i & 3];
        b += f << by | f >> (32 - by);
    }
    h[0] += a, h[1] += b, h[2] += c, h[3] += d;
}

static void md5(const uint8_t *file, uint32_t size, char text[32])
{
    uint32_t h[4] = {0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476}, at = 0;
    for (; at + 64 <= size; at += 64) md5_part(h, file + at);
    uint8_t rest[128] = {0};
    uint32_t left = size - at, end = left < 56 ? 64 : 128;
    memcpy(rest, file + at, left);
    rest[left] = 0x80;
    for (int i = 0; i < 5; i++) rest[end - 8 + i] = (uint64_t)size * 8 >> (8 * i);
    for (at = 0; at < end; at += 64) md5_part(h, rest + at);
    for (int i = 0; i < 32; i++) text[i] = "0123456789abcdef"[h[i >> 3] >> ((i & 7) * 4 ^ 4) & 15];
}

// m:ss or m:ss.mmm, the song-th of them. Marks like (G) behind a time do not matter.
static uint32_t time_of(const char *p, const char *end, int song)
{
    while (p < end)
    {
        while (p < end && *p == ' ') p++;
        uint32_t part[3] = {0}, digits = 0;
        int k = 0;
        for (; p < end && *p != ' '; p++)
        {
            if (*p == ':' || *p == '.') { if (++k > 2) return 0; digits = 0; }
            else if (*p >= '0' && *p <= '9') { if (++digits < 6) part[k] = part[k] * 10 + *p - '0'; }
            else { while (p < end && *p != ' ') p++; break; }
        }
        for (; k == 2 && digits < 3; digits++) part[2] *= 10;
        if (!--song) return part[0] < 100 ? (part[0] * 60 + part[1]) * 1000 + part[2] % 1000 : 0;
    }
    return 0;
}

uint32_t sid_length(const uint8_t *file, uint32_t size, int song)
{
    enum { PART = 32 << 10, LINE = 4096, BEFORE = 4 * PART };   // Read at once; the longest line
    // The list has 5 MB and is in the order of the folders: the next song is mostly near the one before.
    static uint32_t place;
    decoder_t *list = rnd_side("Songlengths.md5");
    char *text = list ? malloc(LINE + PART) : NULL, name[32];
    uint32_t from = place > BEFORE && list && place < list->file_size ? place - BEFORE : 0, ms = 0;
    bool found = false;
    if (text) md5(file, size, name);
    for (int turn = 0; text && turn < 2 && !found; turn++)
    {
        // From there to the end, then the part in front of it
        uint32_t at = turn ? 0 : from, stop = turn ? from + LINE : UINT32_MAX, held = 0;
        if ((turn && !from) || dio_seek(list, at, SEEK_SET)) break;
        for (bool more = true; more && !found && at < stop && decoder_continue();)
        {
            size_t got = dio_read(list, text + held, PART);
            more = got == PART;
            const char *p = text, *end = text + held + got, *next;
            for (; p < end; p = next)
            {
                next = memchr(p, '\n', end - p);
                if (!next && more && end - p < LINE) break;     // The rest of this line comes with the next part
                next = next ? next + 1 : end;
                if (next - p < 36 || p[32] != '=' || memcmp(p, name, 32)) continue;
                const char *last = next;
                while (last > p && (last[-1] == '\n' || last[-1] == '\r')) last--;
                ms = time_of(p + 33, last, song);
                place = at;
                found = true;
                break;
            }
            at += got;
            held = end - p;
            if (more) memmove(text, p, held);
        }
    }
    free(text);
    free(list);
    return ms;
}
