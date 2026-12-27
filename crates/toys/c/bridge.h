// SPDX-License-Identifier: MIT
#ifndef FT_BRIDGE_H
#define FT_BRIDGE_H
#include <stddef.h>
#include "phone.h"
#include "pocket/core/pocket.h"
#include "pocket/skin/small.h"
typedef struct {
    phone_t phone;
    phone_keep_t phone_keep;
    int under, press_t, long_done, tone_end, song_step, song_time, buzz_t, last_second;
    int until, cues, note, second, ask;
    int title_t;                            // since then its titles run: they begin at their beginning
    uint32_t id;
    bool dirty, own_song, language_en, valid;
} fold_t;
enum { FOLD_SAVE = 63, STORAGE = 1024 };
_Static_assert(sizeof(fold_t)<=STORAGE && sizeof(pocket_t)<=STORAGE, "phone storage");
_Static_assert(sizeof(phone_keep_t)==FOLD_SAVE-4, "fold save");
typedef struct {
    int32_t key, open, lying, english, command;
    int32_t year, month, day, week, hour, minute, second, playing, valid;
    uint32_t id, ms, len;
    int32_t beat, battery, antenna;
    char title[256], artist[256];
} input_t;
typedef struct {
    int32_t screen, pose, cues, ask, lamp, idle, mode, money, top, score, paused, owned, off;
    int32_t charm, tone, manner, note, changed;
    int32_t dirty, buzz, locked, selection, caret, plane, best, kb, packets, session, escape, message;
    char number[24], memo[160];
} view_t;
_Static_assert(sizeof(input_t)==592 && sizeof(view_t)==304, "Rust ABI");
int ft_phone_load(void *, int, const uint8_t *, int, int);
int ft_phone_save(const void *, int, uint8_t *);
typedef int (*paint_t)(void *, const char *, size_t, int, int, int, int, uint16_t, uint16_t *);
void ft_phone_lcd(const void *, int, const input_t *, uint16_t *, const uint8_t *, const uint16_t *, paint_t, void *, int);
int ft_phone_flight(const void *, int, small_piece_t *);
void ft_phone_frame(void *, int, const input_t *, view_t *);
void ft_fold_tick(fold_t *, const input_t *, view_t *);
void ft_fold_init(fold_t *, bool);
#endif
