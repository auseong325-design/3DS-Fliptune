#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include "container.h"
#include "synth.h"
#include "tags.h"

enum { MAX_TEXT = 50000, MAX_DEPTH = 6, MAX_FILES = 24 };

typedef struct {
    decoder_t *top;         // The song, for messages
    unsigned version, files;
    psfc_tags_t *tags;
    psfc_sink_t *sink;
    psfc_section_fn section;
    void *user;
    track_info_t *info;
    const char *folder;       // During a recursive PSF2 load only
} load_t;

typedef struct {
    uint32_t program, packed, crc;
    char *text;             // Tags with a terminator, or NULL
    uint32_t text_size;
} header_t;

static bool fail(decoder_t *d, const char *text)
{
    if (!d->error[0]) snprintf(d->error, sizeof(d->error), "%s", text);
    return false;
}

// Reads the header and the tag text. Leaves the program for later.
static bool checked_program(unsigned version)
{
    return version == 0x41 || version == 0x11 || version == 0x12;
}

static bool read_header(decoder_t *d, decoder_t *top, unsigned version, header_t *h)
{
    uint8_t b[16];
    memset(h, 0, sizeof(*h));
    if (dio_seek(d, 0, SEEK_SET) || dio_read(d, b, 16) != 16 || memcmp(b, "PSF", 3)) return fail(top, "Not a PSF file");
    if (b[3] != version)
    {
        rnd_blame(RND_UNSUPPORTED);
        return fail(top, "Wrong kind of PSF file");
    }
    uint32_t size = d->file_size, reserved = le32(b + 4);
    if (checked_program(version) && reserved) {
        rnd_blame(RND_UNSUPPORTED);
        return fail(top, "Unexpected reserved data");
    }
    h->packed = le32(b + 8);
    h->crc = le32(b + 12);
    if (reserved > size - 16 || h->packed > size - 16 - reserved) return fail(top, "The file is incomplete");
    h->program = 16 + reserved;
    uint32_t at = h->program + h->packed, n = size - at;
    if (n <= 5) return true;
    if (dio_seek(d, at, SEEK_SET) || dio_read(d, b, 5) != 5) return fail(top, "Cannot read tags");
    if (memcmp(b, "[TAG]", 5)) return true;
    n = n - 5 > MAX_TEXT ? MAX_TEXT : n - 5;
    h->text = malloc(n + 1);
    if (!h->text) return fail(top, "Out of memory");
    h->text_size = dio_read(d, h->text, n);
    if (h->text_size != n)
    {
        free(h->text);
        h->text = NULL;
        return fail(top, "Cannot read tags");
    }
    h->text[h->text_size] = 0;
    return true;
}

// Calls back for "name=value" lines. The callback may not change the text.
typedef void (*tag_fn)(void *to, const char *name, size_t name_len, const char *value, size_t len);

static void each_tag(const header_t *h, tag_fn fn, void *to, bool allow_empty)
{
    if (!h->text_size) return;
    const char *p = h->text, *end = p + h->text_size;
    while (p < end)
    {
        const char *line = p, *stop = memchr(p, '\n', end - p);
        if (!stop) stop = end;
        p = stop + 1;
        const char *eq = memchr(line, '=', stop - line);
        if (!eq) continue;
        const char *a = line, *b = eq, *v = eq + 1;
        while (a < b && (uint8_t)*a <= 32) a++;
        while (b > a && (uint8_t)b[-1] <= 32) b--;
        while (v < stop && (uint8_t)*v <= 32) v++;
        while (stop > v && (uint8_t)stop[-1] <= 32) stop--;
        if (b > a && (stop > v || allow_empty)) fn(to, a, b - a, v, stop - v);
    }
}

static bool named(const char *a, size_t n, const char *b) { return strlen(b) == n && !strncasecmp(a, b, n); }

// "h:m:s.d" in milliseconds
static uint32_t time_ms(const char *p, size_t n)
{
    uint64_t whole = 0, part = 0;
    unsigned scale = 0;
    bool point = false;
    for (size_t i = 0; i < n; i++)
    {
        char c = p[i];
        if (c >= '0' && c <= '9')
        {
            if (!point) part = part * 10 + (c - '0');
            else
            {
                whole += (c - '0') * scale;
                scale /= 10;
                if (!scale) break;
            }
            if (part > 1000000) return ~0u;
        }
        else if (c == ':' && !point)
        {
            whole = (whole + part) * 60;
            part = 0;
        }
        else if ((c == '.' || c == ',') && !point)
        {
            whole = (whole + part) * 1000;
            part = 0;
            scale = 100;
            point = true;
        }
        else break;
        if (whole > 0xffffffffu) return ~0u;
    }
    if (!point) whole = (whole + part) * 1000;
    return whole > 24 * 3600 * 1000u ? ~0u : (uint32_t)whole;
}

static int32_t gain_q12(const char *p, size_t n)
{
    uint32_t v = 0, part = 0, unit = 0;
    for (size_t i = 0; i < n; i++)
    {
        char c = p[i];
        if (c >= '0' && c <= '9')
        {
            if (!unit) v = v * 10 + (c - '0');
            else if (unit < 100000)
            {
                part = part * 10 + (c - '0');
                unit *= 10;
            }
            if (v >= 16) return 16 << 12;
        }
        else if ((c == '.' || c == ',') && !unit) unit = 1;
        else if (c != '+' && c != '-') break;
    }
    return (v << 12) + (unit ? ((part << 12) + unit / 2) / unit : 0);
}

// Tags without "utf8=1" are in the code page of the ripper: Japanese for the
// most part, sometimes Korean.
static int encoding(const char *p, size_t n)
{
    for (size_t i = 0; i < n; i++)
    {
        uint8_t c = p[i];
        if (c < 0x80) continue;
        if (c < 0xa1) return TEXT_SJIS;
        if (c >= 0xb0 && c <= 0xc8 && i + 1 < n && (uint8_t)p[i+1] >= 0xa1) return TEXT_LEGACY;
        if (c >= 0xe0) return TEXT_SJIS;
    }
    return TEXT_SJIS;
}

typedef struct {
    track_info_t *info;
    psfc_tags_t *tags;
    bool utf8;
} collect_t;

static void find_utf8(void *to, const char *name, size_t n, const char *value, size_t len)
{
    if (named(name, n, "utf8")) ((collect_t *)to)->utf8 = value[0] != '0';
}

static void collect(void *to, const char *name, size_t n, const char *value, size_t len)
{
    collect_t *c = to;
    psfc_tags_t *t = c->tags;
    static const char *const map[][2] = {
        {"title", "TITLE"}, {"artist", "ARTIST"}, {"game", "ALBUM"}, {"genre", "GENRE"}, {"track", "TRACKNUMBER"},
        {"disc", "DISCNUMBER"},
        {"replaygain_track_gain", "REPLAYGAIN_TRACK_GAIN"}, {"replaygain_track_peak", "REPLAYGAIN_TRACK_PEAK"},
        {"replaygain_album_gain", "REPLAYGAIN_ALBUM_GAIN"}, {"replaygain_album_peak", "REPLAYGAIN_ALBUM_PEAK"},
    };
    if (named(name, n, "length")) t->length_ms = time_ms(value, len);
    else if (named(name, n, "fade")) t->fade_ms = time_ms(value, len);
    else if (named(name, n, "volume")) t->gain = gain_q12(value, len);
    else if (named(name, n, "_trial")) t->trial = (uint16_t)(time_ms(value, len) / 1000);
    else if (c->info)
        for (unsigned i = 0; i < sizeof(map) / sizeof(*map); i++)
            if (named(name, n, map[i][0]))
                format_tag(c->info, map[i][1], c->utf8 ? TEXT_UTF8 : encoding(value, len), value, len);
}

static void find_options(void *to, const char *name, size_t n, const char *value, size_t len)
{
    psfc_tags_t *t = to;
    if (len && !t->refresh && named(name, n, "_refresh")) t->refresh = value[0] == '5' ? 50 : 60;
    // USF 1.2 specifies presence, even when the value is "false".
    if (named(name, n, "_enablecompare")) t->enable_compare = true;
    if (named(name, n, "_enablefifofull")) t->enable_fifo = true;
}

static void song_tags(const header_t *h, track_info_t *info, psfc_tags_t *tags)
{
    *tags = (psfc_tags_t){.length_ms = ~0u, .fade_ms = ~0u, .gain = 4096};
    collect_t c = {info, tags, false};
    each_tag(h, find_utf8, &c, false);
    each_tag(h, collect, &c, false);
}

bool psfc_tags(decoder_t *d, track_info_t *info, unsigned version, psfc_tags_t *tags)
{
    header_t h;
    if (!read_header(d, d, version, &h)) return false;
    song_tags(&h, info, tags);
    free(h.text);
    return true;
}

void psfc_length(const psfc_tags_t *t, uint32_t rate, uint64_t *body, uint32_t *fade)
{
    bool known = t->length_ms != ~0u && t->length_ms;
    *body = known ? (uint64_t)t->length_ms * rate / 1000 : (uint64_t)SYNTH_SECONDS * rate;
    uint32_t ms = t->fade_ms != ~0u ? t->fade_ms : known ? 0 : SYNTH_FADE * 1000;
    if (ms > 120000) ms = 120000;
    *fade = (uint32_t)((uint64_t)ms * rate / 1000);
}

typedef struct {
    char key[8];             // "_lib", "_lib2" ... "_lib99"
    const char *value;
    size_t len;
} find_lib_t;

static void find_lib(void *to, const char *name, size_t n, const char *value, size_t len)
{
    find_lib_t *f = to;
    if (f->value || !named(name, n, f->key)) return;
    f->value = value;
    f->len = len;
}

static bool load_file(load_t *l, decoder_t *d, unsigned depth);

// Before handing a raw byte string to the host, reject parent references,
// absolute paths and the special names used by rnd_side. Legacy encodings
// are resolved by the host, which checks path components again after decoding.
static bool relative_name(const char *name, size_t len)
{
    if (!len || name[0] == '/' || name[0] == '\\') return false;
    size_t part = 0;
    for (size_t i = 0; i <= len; i++)
    {
        if (i == len || name[i] == '/' || name[i] == '\\')
        {
            if (i - part == 2 && name[part] == '.' && name[part + 1] == '.') return false;
            part = i + 1;
        }
        else if ((uint8_t)name[i] < 32 || name[i] == ':' || name[i] == '*') return false;
    }
    return true;
}

// All files of a song lie in one folder or its subfolders.
static __attribute__((noinline)) bool load_library(load_t *l, const find_lib_t *f, unsigned depth)
{
    decoder_t *top = l->top;
    char name[256];
    if (depth > MAX_DEPTH || ++l->files > MAX_FILES) return fail(top, "Too many library files");
    if (f->len >= sizeof(name)) return fail(top, "Library name too long");
    if ((l->section || checked_program(l->version)) && !relative_name(f->value, f->len)) return fail(top, "Invalid library name");
    // PSF2 _lib names are relative to the file declaring the dependency.
    // A nested library in a subfolder keeps its own path for its children.
    const char *parent = l->folder;
    size_t prefix = 0;
    if (parent) {
        for (size_t i = 0; parent[i]; i++)
            if (parent[i] == '/' || parent[i] == '\\') prefix = i + 1;
        if (f->len >= sizeof(name) - prefix) return fail(top, "Library path too long");
        memcpy(name, parent, prefix);
    }
    memcpy(name + prefix, f->value, f->len);
    name[prefix + f->len] = 0;
    decoder_t *d = rnd_side(name);
    if (!d)
    {
        rnd_blame(RND_MISSING);
        snprintf(top->error, sizeof(top->error), "Missing library %.40s", name);
        return false;
    }
    if (l->section && l->version == 2) l->folder = name;
    bool ok = load_file(l, d, depth) || fail(top, d->error[0] ? d->error : "Damaged library file");
    l->folder = parent;
    free(d);
    return ok;
}

static bool load_file(load_t *l, decoder_t *d, unsigned depth)
{
    if ((l->section || checked_program(l->version)) && rnd_cancelled()) return fail(l->top, "Loading stopped");
    header_t h;
    if (!read_header(d, l->top, l->version, &h))
    {
        free(h.text);
        return false;
    }
    if (l->section && (h.packed || h.crc))
    {
        free(h.text);
        return fail(l->top, "Unexpected compressed program");
    }
    if (l->section && !depth) song_tags(&h, l->info, l->tags);
    each_tag(&h, find_options, l->tags, true);
    find_lib_t f = {.key = "_lib"};
    each_tag(&h, find_lib, &f, false);
    bool ok = !f.value || load_library(l, &f, depth + 1);
    // PSF2 overlays *all* libraries first. The song replaces duplicate files.
    if (ok && l->section && l->version != 2)
        ok = !dio_seek(d, 16, SEEK_SET) && l->section(l->user, d, h.program - 16);
    else if (ok && h.packed)
        ok = l->sink->begin(l->sink, depth) && !dio_seek(d, h.program, SEEK_SET) &&
             psfc_unpack(d, h.packed, h.crc, l->sink);
    if (!ok && d != l->top && d->error[0]) fail(l->top, d->error);
    for (unsigned i = 2; ok && i < 100; i++)
    {
        f = (find_lib_t){0};
        snprintf(f.key, sizeof(f.key), "_lib%u", i);
        each_tag(&h, find_lib, &f, false);
        if (!f.value) break;
        ok = load_library(l, &f, depth + 1);
    }
    if (ok && l->section && l->version == 2)
    {
        ok = !dio_seek(d, 16, SEEK_SET) && l->section(l->user, d, h.program - 16);
        if (!ok && d != l->top && d->error[0]) fail(l->top, d->error);
    }
    free(h.text);
    return ok;
}

bool psfc_load(decoder_t *d, unsigned version, psfc_tags_t *tags, psfc_sink_t *sink)
{
    load_t *l = calloc(1, sizeof(*l));
    if (!l) return fail(d, "Out of memory");
    l->top = d;
    l->version = version;
    l->tags = tags;
    l->sink = sink;
    bool ok = load_file(l, d, 0) || fail(d, "Cannot load program");
    free(l);
    return ok;
}

bool psfc_sections(decoder_t *d, track_info_t *info, unsigned version, psfc_tags_t *tags,
                   psfc_section_fn section, void *user)
{
    load_t l = {.top = d, .version = version, .tags = tags, .section = section, .user = user, .info = info};
    return section && (load_file(&l, d, 0) || fail(d, "Cannot load reserved data"));
}
