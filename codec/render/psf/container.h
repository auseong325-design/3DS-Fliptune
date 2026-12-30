// The "PSF" container: a compressed program, tags, and libraries next to the
// song. Shared by the PlayStation, Game Boy Advance and Nintendo 64 decoders.
#ifndef PSF_CONTAINER_H__
#define PSF_CONTAINER_H__

#include "decoder.h"

typedef struct {
    uint32_t length_ms, fade_ms;    // 0xffffffff if absent
    int32_t gain;                   // "volume" in Q12
    uint16_t refresh;               // "_refresh": 50, 60 or 0
    uint16_t trial;                 // "_trial": switches for the tests
    bool enable_compare, enable_fifo; // USF switches may be in a library
} psfc_tags_t;

// Receives a program in order. depth 0 is the song itself.
typedef struct psfc_sink {
    // A new program starts. Libraries come before the file that names them,
    // the numbered ones after it.
    bool (*begin)(struct psfc_sink *s, unsigned depth);
    bool (*data)(struct psfc_sink *s, uint32_t at, const uint8_t *p, uint32_t n);
    bool (*end)(struct psfc_sink *s, uint32_t size);
} psfc_sink_t;

// Tags only. Leaves a message in d->error on failure.
bool psfc_tags(decoder_t *d, track_info_t *info, unsigned version, psfc_tags_t *tags);
// Loads the program and its libraries into the sink.
bool psfc_load(decoder_t *d, unsigned version, psfc_tags_t *tags, psfc_sink_t *sink);

// Containers with data in the reserved area instead of a compressed program.
// The callback starts at byte 16 of each file, in the same order as psfc_load.
typedef bool (*psfc_section_fn)(void *user, decoder_t *file, uint32_t bytes);
bool psfc_sections(decoder_t *d, track_info_t *info, unsigned version, psfc_tags_t *tags,
                   psfc_section_fn section, void *user);

// Song and fade in frames from the tags, or the common defaults.
void psfc_length(const psfc_tags_t *tags, uint32_t rate, uint64_t *body, uint32_t *fade);

// Streaming inflate (unpack.c). packed bytes of zlib data at the read position.
// Returns false for damaged data, or when the sink refuses.
bool psfc_unpack(decoder_t *d, uint32_t packed, uint32_t crc, psfc_sink_t *sink);

#endif
