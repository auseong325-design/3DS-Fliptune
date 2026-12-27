/* SPDX-License-Identifier: GPL-3.0-only */
/* What libctru's headers want of newlib */
#pragma once
#include <stdint.h>
typedef int32_t _LOCK_T;
typedef struct { _LOCK_T lock; uint32_t thread, count; } _LOCK_RECURSIVE_T;
typedef int32_t _COND_T;
