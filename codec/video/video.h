// SPDX-License-Identifier: MIT
#ifndef FT_VIDEO_H
#define FT_VIDEO_H
#include <stdint.h>
typedef struct FTVideo FTVideo;
typedef struct {
    const uint8_t *plane[3];
    int stride[3], width, height, full_range, bt709;
    int64_t pts;
} FTPicture;
/* Codec numbers match ft_video::Video; the second byte is the number of bits of a point, where a file tells it (of MPEG-4 the
 * maker of the encoder), and the third
 * by how many halves the picture is made smaller. Timestamps are microseconds. */
FTVideo *ftv_open(unsigned codec, int w, int h, const uint8_t *extra, int len);
/* 1 accepted, 0 drain first and retry, negative on error. NULL/0 at EOF. */
int ftv_send(FTVideo *, const uint8_t *data, int len, int64_t pts);
/* 1 for planar 4:2:0 valid until next receive/flush/close, 0 for empty. */
int ftv_receive(FTVideo *, FTPicture *);
void ftv_skip(FTVideo *, int frames, int filter); /* 0 normal, 1 non-reference, 2 aggressive */
void ftv_flush(FTVideo *);
void ftv_close(FTVideo *);
#endif
