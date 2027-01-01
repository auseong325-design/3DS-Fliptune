/* SPDX-License-Identifier: MIT
 * Embedded OggMod samples. Layout references: OpenMPT Load_xm.cpp and
 * libxmp xm_load.c. Vorbis decoding is shared with MO3 and SF3.
 */
#include "loader.h"
#include "decoder.h"
#include "compressed.h"

/* Check each page before handing over individual packets. A truncated last
 * page must not be concealed by an earlier packet that produced extra PCM. */
static int pages(const uint8 *p, unsigned left, unsigned *channels, unsigned *frames)
{
    static const uint32 crc4[16] = {
        0,0x04c11db7,0x09823b6e,0x0d4326d9,0x130476dc,0x17c56b6b,0x1a864db2,0x1e475005,
        0x2608edb8,0x22c9f00f,0x2f8ad6d6,0x2b4bcb61,0x350c9b64,0x31cd86d3,0x3c8ea00a,0x384fbdbd
    };
    unsigned serial = 0, seq = 0, continued = 0;
    while (left >= 27 && !rnd_cancelled()) {
        unsigned segments = p[26], header = 27 + segments, n = header;
        if (memcmp(p, "OggS\0", 5) || n > left || !segments || (p[5] & 1) != continued)
            return -1;
        for (unsigned i = 27; i < header; ++i) n += p[i];
        if (n > left) return -1;
        if (!seq) {
            serial = readmem32l(p + 14);
            if (!(p[5] & 2) || n - header < 30 || memcmp(p + header, "\1vorbis", 7))
                return -1;
            *channels = p[header + 11];
        }
        if (readmem32l(p + 14) != serial || readmem32l(p + 18) != seq++) return -1;
        uint32 crc = 0;
        for (unsigned i = 0; i < n; ++i) {
            if (i < 22 || i >= 26) crc ^= (uint32)p[i] << 24;
            crc = (crc << 4) ^ crc4[crc >> 28];
            crc = (crc << 4) ^ crc4[crc >> 28];
        }
        if (crc != readmem32l(p + 22)) return -1;
        continued = p[header - 1] == 255;
        if (p[5] & 4) {
            if (continued || n != left || readmem32l(p + 10)) return -1;
            *frames = readmem32l(p + 6);
            return 0;
        }
        p += n;
        left -= n;
    }
    return -1;
}

int libxmp_oxm_sample(struct module_data *m, HIO_HANDLE *f, struct xmp_sample *s, unsigned bytes)
{
    if (bytes < 31 || bytes - 4 > 4194304 || bytes > hio_size(f) - hio_tell(f)) return -1;
    unsigned original = hio_read32l(f);
    unsigned channels = (s->flg & XMP_SAMPLE_STEREO) ? 2 : 1;
    unsigned width = (s->flg & XMP_SAMPLE_16BIT) ? 2 : 1;
    if (!original || original > 8388608 || original % (channels * width)) return -1;
    unsigned frames = original / (channels * width);
    unsigned n = bytes - 4, actual = 0, duration = 0;
    uint8 *own = NULL;
    const uint8 *ogg;
    long at = hio_tell(f);
    if (!f->file || f->file->data) {
        ogg = f->file ? f->file->data + f->base + at : f->mem + at;
        if (hio_seek(f, at + n, SEEK_SET)) return -1;
    } else {
        own = malloc(n);
        if (!own || hio_read(own, 1, n, f) != n) { free(own); return -1; }
        ogg = own;
    }
    int rc = -1;
    int16 *pcm = NULL;
    if (pages(ogg, n, &actual, &duration) || duration < frames) goto done;
    /* Old oggmod compressed both stereo planes as mono. The first half
     * holds the left plane. It cannot reconstruct a true right channel. */
    if (channels == 2 && actual == 1) {
        channels = 1;
        s->flg &= ~XMP_SAMPLE_STEREO;
    }
    if (channels != actual) goto done;
    unsigned count = channels * frames;
    unsigned kept = m->smpctl & XMP_SMPCTL_8BIT ? count : count * width;
    if (kept > (unsigned)m->sample_limit) { m->sample_limit = -1; goto done; }
    pcm = malloc(count * sizeof(*pcm));
    if (!pcm || !compressed_read(ogg, n, pcm, frames, channels, false, 0)) goto done;
    if (width == 1)
        for (unsigned i = 0; i < count; ++i) ((uint8 *)pcm)[i] = (uint16)pcm[i] >> 8;
    s->len = frames;
    rc = libxmp_load_sample(m, NULL, SAMPLE_FLAG_NOLOAD, s, pcm);
done:
    free(pcm);
    free(own);
    return rc;
}
