/* SPDX-License-Identifier: MIT */
#ifndef FLIPTUNE_PACK_H
#define FLIPTUNE_PACK_H
#include "../common.h"
#include "../hio.h"

const char *ft_pack_name(const uint8 *p, unsigned size);
uint8 *ft_unpack_module(const uint8 *p, unsigned bytes, unsigned limit, uint32 *size);
int ft_sqsh(const uint8 *p, unsigned bytes, uint8 *out, unsigned size);
int ft_mmcmp(const uint8 *p, unsigned bytes, uint8 *out, unsigned size);
#endif
