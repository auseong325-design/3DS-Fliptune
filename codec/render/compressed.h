// SPDX-License-Identifier: GPL-3.0-only
#pragma once
#include <stdint.h>
#include <stdbool.h>
unsigned compressed_length(const uint8_t *src, unsigned size);
bool compressed_read(const uint8_t *src, unsigned size, int16_t *out, unsigned frames,
                     unsigned channels, bool mpeg, unsigned skip);
