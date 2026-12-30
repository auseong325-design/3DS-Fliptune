// SPDX-License-Identifier: GPL-3.0-only
// Fliptune's bounded subset of lazyusf2. Only usf_render returns a string.
#ifndef FLIPTUNE_LAZYUSF_H
#define FLIPTUNE_LAZYUSF_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

size_t usf_get_state_size(void);
// The caller owns the state. limit includes the state and all allocations.
// Return 0 on success, -1 on invalid input, -2 if memory is insufficient.
// A nonzero cancellation callback terminates the current render operation.
int ftusf_init(void *state, size_t limit, int (*cancel)(void *), void *user);
int ftusf_upload_fragment(void *state, int is_rom, uint32_t offset, const void *data, uint32_t length);
size_t ftusf_available(void *state);
size_t ftusf_peak(void *state);
void usf_set_compare(void *state, int enable);
void usf_set_fifo_full(void *state, int enable);
void usf_set_hle_audio(void *state, int enable);
const char *usf_render(void *state, int16_t *buffer, size_t count, int32_t *rate);
void usf_restart(void *state);
void usf_shutdown(void *state);

#ifdef __cplusplus
}
#endif
#endif
