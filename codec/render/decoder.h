#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include "render.h"
#define TAG_LEN 96
#define RG_OFF 0u
#define RG_TRACK 1u
#define RG_ALBUM 2u

typedef struct {
    uint32_t flags;
    int32_t track_db100, album_db100; // hundredths of a dB
    uint32_t track_peak, album_peak;  // millionths of full scale, zero if unknown
} replaygain_t;

typedef struct {
    char title[TAG_LEN], artist[TAG_LEN], album[TAG_LEN], genre[TAG_LEN];
    uint16_t track, disc;
    replaygain_t rg;
} music_tags_t;
_Static_assert(sizeof(music_tags_t) == 408 && offsetof(music_tags_t, rg) == 388, "Rust Tags");

enum { ART_PLAIN, ART_OGG, ART_OGG_BASE64 };

typedef struct {
    char codec[8];          // "FLAC" / "MP3"
    int rate;
    int channels;           // 1 or 2
    int bits;               // Source bit depth (16 for MP3)
    int kbps;               // Average bitrate (approximate for VBR)
    bool vbr;
    bool gapless;           // Encoder delay/padding known and trimmed
    uint64_t total_frames;  // 0 if unknown
    music_tags_t tags;
    // Embedded cover art (ID3 APIC / FLAC PICTURE): file offset and size of
    // the image data, 0 if none. Front covers are preferred.
    uint32_t art_offset, art_size;
    uint32_t art_page;      // ART_OGG*: the page that contains art_offset
    uint8_t art_coding;     // The offset points at a FLAC picture block then
    bool loops; uint16_t songs;         // Songs in a container (formats.h F_SONGS), else 0
} track_info_t;

typedef struct decoder decoder_t;
enum { DECODER_LEVELS = 64 };

typedef struct {
    bool (*open)(decoder_t *d, track_info_t *info);
    // Returns frames decoded, 0 at end of stream, < 0 on a fatal error.
    int (*read)(decoder_t *d, int32_t *out, int max_frames);
    // Seeks to a frame index; returns the frame actually reached.
    uint64_t (*seek)(decoder_t *d, uint64_t frame);
    void (*close)(decoder_t *d);
    // Sources of 16 bits or less: interleaved s16 frames (no Q31 widening).
    // NULL if unsupported. A decoder with read16 alone leaves read NULL.
    int (*read16)(decoder_t *d, int16_t *out, int max_frames);
    // Metadata only, with a small file buffer. NULL: open, then close.
    bool (*probe)(decoder_t *d, track_info_t *info);
    // Synthesizers: what each channel plays now, for the screen. 127 is full
    // scale, one step 0.38 dB. Returns the number of channels in use. Optional.
    unsigned (*levels)(const decoder_t *d, uint8_t level[DECODER_LEVELS]);
} decoder_ops_t;

// v / 2^bits as such a level. 16 steps per octave, straight in between.
static inline uint8_t decoder_level(uint32_t v, int bits)
{
    if (!v) return 0;
    int e = 31 - __builtin_clz(v);
    int n = 127 + 16 * (e - bits) + (int)(((uint64_t)v << 4 >> e) & 15);
    return n < 0 ? 0 : n > 127 ? 127 : n;
}

struct decoder {
    const decoder_ops_t *ops;
    const uint8_t *data;    // NULL: read from file through iobuf
    int file;
    uint8_t *iobuf;         // 32-byte aligned
    uint32_t capacity;      // whole sectors, smaller for metadata-only reads
    bool io_failed;
    bool reposition;        // The FAT lookup table may have moved the descriptor
    bool lookup_tried;
    uint8_t primed;         // Channel count for one validated start frame
    int32_t first[2];
    bool exact_seek;        // CUE and loop boundaries must use known MP3 frame positions
    bool approximate;       // Distant unindexed MP3 seek used a TOC estimate
    long io_base;           // File offset of iobuf[0] (sector aligned)
    long io_len;            // Valid bytes in iobuf
    long io_pos;            // Read position
    long file_size;
    void *priv;             // close() is only called when this is set
    char error[64];
    const char *path;       // Valid during open and probe: files next to this one
    uint16_t song;          // Requested song of a container, 1.. or 0
    uint8_t channels;
    bool probing;
    struct halve *halve;    // Rates above 96 kHz are halved before the resampler
};

bool rnd_fetch(int file, uint32_t at, void *to, uint32_t n);
size_t dio_read(decoder_t *d, void *dst, size_t n);
int dio_seek(decoder_t *d, long offset, int whence);
long dio_tell(decoder_t *d);
// n bytes at the read position, which advances. Points into the file buffer
// when they are contiguous there, else copies them into scratch.
const uint8_t *dio_view(decoder_t *d, size_t n, void *scratch);
// The whole file, or its contents if it is gzip. Freed by the caller. A few
// zero bytes follow the data. NULL with d->error set above max.
uint8_t *dio_load(decoder_t *d, uint32_t max, uint32_t *size);

// Asked between short pieces of long work. No: stop here, a seek goes on from the place it returns.
bool decoder_continue(void);
// Unlike decoder_continue(), this never consumes a unit of the seek budget.
bool rnd_cancelled(void);

// A file beside the song, or NULL. Given back with rnd_free.
decoder_t *rnd_side(const char *name);
#define RND_BANK "*bank"
#define RND_SELF "*self"
#define RND_ANY "*0"         // With an ending behind it: the first such file in the folder of the song. "*1": the second
void rnd_blame(enum rnd_why why);   // Why the song cannot be opened, when it is not damaged. The first reason counts
size_t rnd_fread(void *dst, size_t size, size_t count, decoder_t *side);
