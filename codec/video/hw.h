// SPDX-License-Identifier: MIT
#ifndef FT_VIDEO_HW_H
#define FT_VIDEO_HW_H
#include "video.h"
#include <stddef.h>
#include <stdbool.h>
/* All of it belongs to one thread, and every call comes back. After HOME or sleep: close, and open again at a key. */

/* One packet is broken, and lost: -1. The chip or its service has failed, the film needs another way: -2. */
enum { FTV_BROKEN=-1, FTV_FAILED=-2 };
/* to: where the pictures come, in linear memory, at a border of 128 bytes: rows of BGR565, width and height up to the next 16. */
int ftv_mvd_open(int width, int height, const uint8_t *avcc, size_t len, void *to, size_t capacity);
/* After `next` has said 0. Nothing at the end of the film: what the chip still keeps comes then. */
int ftv_mvd_send(const uint8_t *data, size_t len, int64_t pts);
/* 1: a picture, which stays until the next call. 0: another packet is wanted. */
int ftv_mvd_next(int64_t *pts);
/* 0 all pictures, else without those that no other one needs */
void ftv_mvd_skip(int how);
void ftv_mvd_flush(void);
void ftv_mvd_close(void);
/* The chip did not say that it is done with the memory: never give that back, and never ask it again. */
bool ftv_mvd_lost(void);
/* Which step went wrong, and the number that the system gave */
int32_t ftv_mvd_why(const char **step);
/* The first answers of the chip to the film that was opened last, `p4 p3 r2* r0`: p for a packet, r when it was asked for a picture,
 * the last digit of its number or x for an error, * a picture has come. */
const char *ftv_mvd_said(void);

int ftv_y2r_open(int width, int height);
/* to: a texture in linear memory, pitch in points. Copies the picture before it returns. */
int ftv_y2r_send(const FTPicture *pic, void *dst, int pitch, size_t capacity);
int ftv_y2r_poll(void);
int ftv_y2r_close(void);
#endif
