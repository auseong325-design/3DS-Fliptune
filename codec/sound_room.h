/* SPDX-License-Identifier: GPL-3.0-only
 * The memory behind room.h, for dec.c: one piece for each kind of file, taken before the decoder is opened, so that a lack
 * of it is an ordinary answer. All of this runs on one thread (codec/rs). */
static struct Big {
    int codec, open;
    size_t size, used;
    char *at, *made[2];
} bigs[] = {
    {.codec = DEC_IMC, .size = 9512 * 4},
    {.codec = DEC_DTS, .size = 30218 * 4},
    {.codec = DEC_TRUEHD, .size = 3 * 512 * 4},
    {.codec = DEC_ATRAC3P, .size = 154276 * 4},
    {.codec = DEC_ATRAC9, .size = 24812 * 4},
    {.codec = DEC_QDMC, .size = 13698 * 4},
}, *big;

void *ft_sound_room(size_t bytes);
void *ft_sound_room(size_t bytes) {
    if (!big || big->size - big->used < bytes) abort();
    big->used += bytes;
    return big->at + big->used - bytes;
}
int ft_sound_once(char *done, void (*make)(void));
int ft_sound_once(char *done, void (*make)(void)) {
    if (*done) return 0;
    if (!big) abort();
    if (big->made[0]) big->made[1] = done; else big->made[0] = done;
    make();
    *done = 1;
    return 0;
}
static struct Big *kind(int codec) {
    if (codec == DEC_IAC) codec = DEC_IMC;
    if (codec == DEC_MLP) codec = DEC_TRUEHD; // one decoder, one set of tables
    for (size_t i = 0; i < sizeof bigs / sizeof bigs[0]; i++) if (bigs[i].codec == codec) return bigs + i;
    return NULL;
}
static int enter(int codec) {
    big = kind(codec);
    if (big && !big->open && !(big->at = calloc(1, big->size))) return 0;
    if (big) big->open++;
    return 1;
}
static void leave(int codec) {
    struct Big *b = kind(codec);
    if (!b || --b->open) return;
    for (int i = 0; i < 2; i++) {
        if (b->made[i]) *b->made[i] = 0;
        b->made[i] = NULL;
    }
    free(b->at);
    b->used = 0;
}
