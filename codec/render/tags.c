#include <string.h>
#include <strings.h>
#include "tags.h"

enum { TEXT = 1024 };


extern const uint8_t sjis_row[128];
extern const uint16_t sjis_table[][188];

static bool is_utf8(const uint8_t *p, uint32_t n)
{
    for (uint32_t i = 0; i < n;)
    {
        unsigned c = p[i++], more = c < 0x80 ? 0 : c >= 0xc2 && c < 0xe0 ? 1 :
                     (c & 0xf0) == 0xe0 ? 2 : c >= 0xf0 && c < 0xf5 ? 3 : 4;
        if (more == 4 || i + more > n) return false;
        while (more--) if ((p[i++] & 0xc0) != 0x80) return false;
    }
    return true;
}

static uint32_t from_sjis(uint8_t *out, uint32_t cap, const uint8_t *p, uint32_t n)
{
    uint32_t used = 0;
    for (uint32_t i = 0; i < n && used + 3 <= cap; i++)
    {
        uint32_t c = p[i];
        if (c >= 0xa1 && c <= 0xdf) c += 0xff61 - 0xa1;
        else if (c >= 0x80)
        {
            unsigned row = sjis_row[c - 0x80], b = i + 1 < n ? p[i+1] : 0;
            c = '?';
            if (row && b >= 0x40 && b <= 0xfc && b != 0x7f)
            {
                i++;
                c = sjis_table[row - 1][b - 0x40 - (b > 0x7f)];
                if (!c) c = '?';
            }
        }
        if (c < 0x80) out[used++] = c;
        else if (c < 0x800)
        {
            out[used++] = 0xc0 | c >> 6;
            out[used++] = 0x80 | (c & 63);
        }
        else
        {
            out[used++] = 0xe0 | c >> 12;
            out[used++] = 0x80 | (c >> 6 & 63);
            out[used++] = 0x80 | (c & 63);
        }
    }
    return used;
}

static void decoder_parse_tag(track_info_t *, const char *, const uint8_t *, uint32_t);

void format_tag(track_info_t *info, const char *key, int encoding, const void *text, uint32_t n)
{
    uint8_t scratch[TEXT + 4];
    const uint8_t *p = text;
    if (encoding != TEXT_UTF16 && encoding != TEXT_UTF16BE)
    {
        const uint8_t *end = memchr(p, 0, n);
        if (end) n = end - p;
        while (n && p[n-1] == ' ') n--;
    }
    if (!n) return;
    if (encoding == TEXT_SJIS && !is_utf8(p, n))
    {
        n = from_sjis(scratch + 1, TEXT, p, n);
        encoding = TEXT_UTF8;
    }
    else
    {
        if (n > TEXT) n = TEXT;
        memmove(scratch + 1, p, n);
        if (encoding == TEXT_SJIS) encoding = TEXT_UTF8;
    }
    scratch[0] = encoding;
    decoder_parse_tag(info, key, scratch, n + 1);
}

static void decoder_parse_tag(track_info_t *info, const char *key, const uint8_t *p, uint32_t n)
{
    char *out = !strcasecmp(key, "TITLE") ? info->tags.title :
                !strcasecmp(key, "ARTIST") ? info->tags.artist :
                !strcasecmp(key, "ALBUM") ? info->tags.album :
                !strcasecmp(key, "GENRE") ? info->tags.genre : NULL;
    if (!out || *out || n < 2) return;
    int enc = *p++;
    n--;
    if (enc != TEXT_UTF16 && enc != TEXT_UTF16BE) {
        memcpy(out, p, n < TAG_LEN ? n : TAG_LEN - 1);
        return;
    }
    unsigned i = 0;
    for (; n >= 2 && i + 3 < TAG_LEN; n -= 2, p += 2) {
        unsigned w = enc == TEXT_UTF16 ? le16(p) : be16(p);
        if (!w) break;
        if (w == 0xfeff) continue;
        if (w == 0xfffe) { enc = enc == TEXT_UTF16 ? TEXT_UTF16BE : TEXT_UTF16; continue; }
        if (w >= 0xd800 && w <= 0xdfff) w = 0xfffd;
        if (w >= 2048) out[i++] = 224 | (w >> 12);
        if (w >= 128) out[i++] = (w >= 2048 ? 128 : 192) | ((w >> 6) & 63);
        out[i++] = w >= 128 ? 128 | (w & 63) : w;
    }
}
