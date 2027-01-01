// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <stdint.h>
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct rnd rnd_t;
enum rnd_kind { RND_XMP = 1, RND_MIDI, RND_GME, RND_VGM, RND_SID, RND_STREAM, RND_SDAT, RND_GSF, RND_PSF, RND_USF, RND_ATARI, RND_QSF, RND_SSF, RND_DREAMCAST, RND_PSF2 };
typedef struct {
    uint64_t frames;
    uint32_t songs, loops;
    char title[96], artist[96], game[96];
} rnd_info_t;
// Calls are serialized by Cook. All input bytes stay borrowed until close.
typedef struct {
    void *user;
    const char *name;           // of the file, without folders
    // Files beside the song, only asked for while it is opened. Returns a number from 0 on, or -1 on a miss.
    // The names of libraries are given as the song spells them: in any encoding, with folders behind / or \.
    // RND_BANK is the bank of instruments for MIDI, RND_SELF the song itself, when it is opened without its bytes.
    int (*open)(void *user, const char *name, uint32_t *size);
    int (*read)(void *user, int file, uint32_t at, void *to, uint32_t n);   // 0: all n bytes are there
    void *(*resize)(void *user, void *p, size_t old, size_t n);             // like realloc; n = 0 frees
    size_t budget;
    int *why;                   // rnd_why, when the song cannot be opened
    // Optional, valid through close. USF can run a program for a while before the first audio block.
    int (*cancelled)(void *user);
    void *cancel_user;          // defaults to user, can outlive the temporary file handles
} rnd_options;
enum rnd_why { RND_DAMAGED, RND_MEMORY, RND_MISSING, RND_UNSUPPORTED };
rnd_t *rnd_open(int kind, const uint8_t *bytes, size_t length, unsigned song, unsigned rate);
rnd_t *rnd_open_with(int kind, const uint8_t *bytes, size_t length, unsigned song, unsigned rate,
                     const rnd_options *options);
const rnd_info_t *rnd_info(const rnd_t *);
int rnd_read(rnd_t *, int32_t *stereo, int frames);
int rnd_seek(rnd_t *, uint64_t frame);
// The same in steps: 1 it is there, 0 to be called again, -1 it cannot. A larger work makes longer steps.
int rnd_approach(rnd_t *, uint64_t frame, int work);
uint64_t rnd_place(const rnd_t *);      // the frame it has got to
void rnd_close(rnd_t *);
#ifdef __cplusplus
}
#endif
