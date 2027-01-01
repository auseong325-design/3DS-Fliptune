// SPDX-License-Identifier: GPL-3.0-only
// Load and verify the PSF2 overlay up front. File reads by the emulated IOP
// cannot leave this namespace, ask the host for a file or trigger inflation.
#include "state.h"
#include <strings.h>
#include <zlib.h>

typedef struct {
    p2_disk *disk;
    decoder_t *d;
    uint32_t bytes;
    unsigned ranges;
    struct { uint32_t a, b; } range[P2_FILES + 1];
    uint8_t in[8192];
    char path[256];
} volume;

p2_file *p2_find(p2_t *s, const char *name)
{
    char path[256];
    const char *colon = strchr(name, ':');
    if (colon) name = colon + 1;
    while (*name == '/' || *name == '\\') name++;
    size_t n = strlen(name);
    if (n >= sizeof(path)) return NULL;
    for (size_t i = 0; i <= n; i++) path[i] = name[i] == '\\' ? '/' : name[i];
    for (unsigned i = 0; i < s->disk.count; i++) {
        p2_file *file = &s->disk.files[i];
        if (!file->dir && !strcasecmp(file->name, path)) return file;
    }
    return NULL;
}

static bool reserve(volume *v, uint32_t a, uint32_t b)
{
    if (a >= b || b > v->bytes || v->ranges > P2_FILES) return false;
    for (unsigned i = 0; i < v->ranges; i++)
        if (a < v->range[i].b && b > v->range[i].a) return false;
    v->range[v->ranges].a = a;
    v->range[v->ranges++].b = b;
    return true;
}

static bool get(volume *v, uint32_t at, void *p, uint32_t n)
{
    return p2_range(at, n, v->bytes) && !dio_seek(v->d, 16L + at, SEEK_SET) && dio_read(v->d, p, n) == n;
}

static voidpf alloc_z(voidpf u, uInt n, uInt size)
{
    (void)u;
    return calloc(n, size);
}

static void free_z(voidpf u, voidpf p)
{
    (void)u;
    free(p);
}

static bool expand(volume *v, uint32_t at, uint32_t bytes, uint8_t *dst, uint32_t n)
{
    z_stream z = {.zalloc = alloc_z, .zfree = free_z, .next_out = dst, .avail_out = n};
    if (inflateInit(&z) != Z_OK) return false;
    int status = Z_OK;
    while (status == Z_OK && bytes) {
        uint32_t part = bytes < sizeof(v->in) ? bytes : sizeof(v->in);
        if (rnd_cancelled() || !get(v, at, v->in, part)) break;
        z.next_in = v->in;
        z.avail_in = part;
        status = inflate(&z, Z_NO_FLUSH);
        if (!z.avail_out && status != Z_STREAM_END) {
            // The zlib checksum may be in the following input chunk.
            z.next_out = dst + n;
            z.avail_out = 1;
        }
        if (z.avail_in || z.total_out > n) break;
        bytes -= part;
        at += part;
    }
    bool ok = status == Z_STREAM_END && !bytes && z.total_out == n;
    inflateEnd(&z);
    return ok;
}

static bool extract(volume *v, p2_file *f, uint32_t off, uint32_t block)
{
    if (!block || !f->len || f->len > P2_MAX_DISK - v->disk->bytes) return false;
    v->disk->bytes += f->len;
    uint32_t count = 1 + (f->len - 1) / block;
    if (count > 32768 - v->disk->blocks || !p2_range(off, count * 4, v->bytes)) return false;
    v->disk->blocks += count;
    uint32_t at = off + count * 4, made = 0;
    f->data = malloc(f->len + 1);
    if (!f->data) { rnd_blame(RND_MEMORY); return false; }
    f->data[f->len] = 0;
    for (uint32_t i = 0; i < count; i++) {
        uint8_t b[4];
        if (!get(v, off + 4 * i, b, 4)) return false;
        uint32_t bytes = p2_w(b), left = f->len - made;
        uint32_t n = left < block ? left : block;
        if (!bytes || !p2_range(at, bytes, v->bytes) || !expand(v, at, bytes, f->data + made, n)) return false;
        at += bytes;
        made += n;
    }
    return reserve(v, off, at);
}

static bool dir(volume *v, uint32_t at, unsigned prefix, unsigned depth)
{
    uint8_t b[48];
    if (depth > 15 || !get(v, at, b, 4)) return false;
    uint32_t n = p2_w(b);
    p2_disk *disk = v->disk;
    if (n > P2_FILES - disk->nodes || !reserve(v, at, at + 4 + n * 48)) return false;
    disk->nodes += n;
    uint32_t end = at + 4 + n * 48;
    for (unsigned i = 0; i < n; i++) {
        if (rnd_cancelled() || !get(v, at + 4 + i * 48, b, 48)) return false;
        unsigned len = 0;
        while (len < 36 && b[len]) {
            if (b[len] < 32 || b[len] > 126 || b[len] == '/' || b[len] == '\\' || b[len] == ':') return false;
            len++;
        }
        if (!len || prefix + len > 255) return false;
        for (unsigned k = len; k < 36; k++) if (b[k]) return false;
        char *name = v->path + prefix;
        memcpy(name, b, len);
        name[len] = 0;
        if (!strcmp(name, ".") || !strcmp(name, "..")) return false;
        uint32_t off = p2_w(b + 36), size = p2_w(b + 40), block = p2_w(b + 44);
        bool sub = off && !size && !block;
        if ((off || size || block) && off < end) return false;
        unsigned id = 0;
        while (id < disk->count && strcasecmp(disk->files[id].name, v->path)) id++;
        p2_file *f = &disk->files[id];
        if (id == disk->count) disk->count++;
        else if (f->layer == disk->layer || f->dir != sub) return false;
        free(f->data);
        *f = (p2_file){.len = size, .layer = disk->layer, .dir = sub};
        memcpy(f->name, v->path, prefix + len + 1);
        if (sub) {
            if (prefix + len >= 255) return false;
            name[len] = '/';
            if (!dir(v, off, prefix + len + 1, depth + 1)) return false;
        } else if ((off || size || block) && !extract(v, f, off, block)) return false;
    }
    return true;
}

bool p2_section(void *user, decoder_t *d, uint32_t bytes)
{
    p2_disk *disk = user;
    disk->layer++;
    if (!bytes) return true;
    if (bytes > (16u << 20)) return false;
    volume *v = calloc(1, sizeof(*v));
    if (!v) { rnd_blame(RND_MEMORY); return false; }
    v->disk = disk;
    v->d = d;
    v->bytes = bytes;
    bool ok = dir(v, 0, 0, 0);
    free(v);
    return ok;
}
