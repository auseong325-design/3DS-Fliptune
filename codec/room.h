/* SPDX-License-Identifier: LGPL-2.1-or-later
 * Comes after the includes of the sound decoders that compute large tables when they open (more.sh). The program has them
 * only while such a song is open: 617 KB for ATRAC3plus alone. */
#include <stddef.h>
void *ft_sound_room(size_t bytes); /* zeros, until the last song of this kind is closed */
int ft_sound_once(char *done, void (*make)(void)); /* and then `done` is forgotten, too */
#undef ff_thread_once
#define ff_thread_once ft_sound_once
