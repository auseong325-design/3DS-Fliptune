// SPDX-License-Identifier: MIT
#ifndef FT_PLAIN_H
#define FT_PLAIN_H
#include "video.h"
#include <libavcodec/avcodec.h>
/* Pictures of old kinds have a palette, or red, green and blue, or colour for every fourth point. The screen takes planes of
 * 4:2:0 only (y2r.c), and what is behind an odd edge is not shown. */
typedef struct {
    uint8_t *room;
    int size, ready;
    uint32_t palette[256], mixed[256];
} FTPlain;
/* Fills in the planes; those of the frame if it has the right shape. Negative for a shape that nobody knows. */
int ftv_plain(FTPlain *, AVFrame *, FTPicture *);
#endif
