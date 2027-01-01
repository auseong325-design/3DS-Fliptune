// SPDX-License-Identifier: GPL-3.0-only
// Adapted from Highly Theoretical 2998a4b for FlipTune. See ../README.md.

// satsound - Saturn sound system emulation

#ifndef __SEGA_SATSOUND_H__
#define __SEGA_SATSOUND_H__

#include "emuconfig.h"

#ifdef __cplusplus
extern "C" {
#endif

// Init / state

uint32 EMU_CALL satsound_get_state_size(void);
void   EMU_CALL satsound_clear_state(void *state);

// Obtain substates

void*  EMU_CALL satsound_get_scpu_state(void *state);
void*  EMU_CALL satsound_get_yam_state(void *state);

void ft_sega_saturn_reset(void *state);

// Executes the given number of cycles or the given number of samples
// (whichever is less)

// Sets *sound_samples to the number of samples actually generated,
// which may be ZERO or LESS than the number requested, but never more.

// Return value:
// >= 0   The number of cycles actually executed, which may be ZERO, MORE,
//        or LESS than the number requested
// <= -1  Unrecoverable error

sint32 EMU_CALL satsound_execute(
  void   *state,
  sint32  cycles,
  sint16 *sound_buf,
  uint32 *sound_samples
);

// Get the current program counter

uint32 EMU_CALL satsound_get_pc(void *state);

#ifdef __cplusplus
}
#endif

#endif
