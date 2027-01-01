/* SPDX-License-Identifier: MIT
 * ProTracker 3.6. File layout reference: OpenMPT Load_pt36.cpp (LICENSE.openmpt).
 * The embedded module borrows a bounded view of its parent, including for seeks.
 */
#include "loader.h"

static int pt36_test(HIO_HANDLE *f, char *title, const int start)
{
    uint8 h[12];
    if (hio_read(h, 1, 12, f) != 12 || memcmp(h, "FORM", 4) || memcmp(h + 8, "MODL", 4))
        return -1;
    return 0;
}

/* A final PTDT can omit 64 KiB per large sample from its declared size.
 * Accept this variant only if the actual MOD framing accounts for every byte. */
static long mod_bytes(HIO_HANDLE *f, long pos, long bytes)
{
    long room = hio_size(f) - pos;
    uint8 h[1084];
    if (room < (long)sizeof(h) || hio_seek(f, pos, SEEK_SET) || hio_read(h, 1, sizeof(h), f) != sizeof(h))
        return -1;
    if (memcmp(h + 1080, "M.K.", 4) && memcmp(h + 1080, "M!K!", 4)) return -1;
    if (!h[950] || h[950] > 128) return -1;
    long need = 1084;
    int patterns = 0, large = 0;
    for (int i = 0; i < h[950]; ++i) {
        if (h[952 + i] > 127) return -1;
        patterns = MAX(patterns, h[952 + i] + 1);
    }
    for (int i = 0; i < 31; ++i) {
        int n = 2 * readmem16b(h + 42 + 30 * i);
        large += n >= 65536;
        need += n;
    }
    need += 1024L * patterns;
    if (need <= bytes) return bytes;
    return need == room && bytes + 65536L * large == room ? room : -1;
}

static int pt36_load(struct module_data *m, HIO_HANDLE *f, const int start)
{
    long at = start + 12, length = hio_size(f), pos = 0, size = 0;
    uint8 info[64] = {0};
    int have_info = 0;
    if (pt36_test(f, NULL, start) < 0) return -1;
    for (int i = 0; at < length; ++i) {
        if (i >= 256 || at > length - 8 || hio_seek(f, at, SEEK_SET)) return -1;
        unsigned id = hio_read32b(f), full = hio_read32b(f);
        unsigned prefix = i ? 8 : 12; /* first size also counts MODL */
        at += 8;
        if (full < prefix || full - prefix > (unsigned)(length - at)) return -1;
        long n = full - prefix;
        if (id == 0x494e464f) { /* INFO */
            if (n < 64 || have_info || hio_read(info, 1, 64, f) != 64) return -1;
            have_info = 1;
        } else if (id == 0x50544454) { /* PTDT */
            if (pos || (n = mod_bytes(f, at, n)) < 0) return -1;
            pos = at;
            size = n;
        }
        at += n;
    }
    if (!pos) return -1;
    HIO_HANDLE view = {.file = f->file, .base = f->base + pos, .size = size};
    if (!f->file) view.mem = f->mem + pos;
    m->size = size;
    if (hio_seek(&view, 0, SEEK_SET) != 0) return -1;
    int rc = libxmp_loader_mod.loader(m, &view, 0);
    hio_free_scratch(&view);
    if (rc < 0) return -1;
    if (have_info) {
        unsigned tempo = readmem16b(info + 40), volume = readmem16b(info + 38);
        if (info[0]) libxmp_copy_adjust(m->mod.name, info, 32);
        if (volume) m->gvol = MIN(64, volume);
        m->compare_vblank = 0;
        if (readmem16b(info + 42) & 0x100) {
            m->quirk &= ~QUIRK_NOBPM;
            if (tempo >= 32 && tempo <= 255) m->mod.bpm = tempo;
        } else {
            m->quirk |= QUIRK_NOBPM;
        }
    }
    return 0;
}

const struct format_loader libxmp_loader_pt36 = {"ProTracker 3.6", pt36_test, pt36_load};
