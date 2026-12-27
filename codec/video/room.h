/* SPDX-License-Identifier: LGPL-2.1-or-later
 * Comes after the includes of the film decoders that make large tables before their first picture (small.sh). The program
 * has them only while a film is open: 400 KB for the largest kind of film, which a book or a photograph can use otherwise. */
#include <stddef.h>
void *ft_room(size_t bytes); /* zeros, until the last film is closed */
int ft_once(char *done, void (*make)(void)); /* and then `done` is forgotten, too */
#define ff_thread_once ft_once
#undef VLC_INIT_RL
#define VLC_INIT_RL(rl, size) do {                         \
    RL_VLC_ELEM *room = ft_room(32 * (size) * sizeof *room); \
    for (int q = 0; q < 32; q++) rl.rl_vlc[q] = room + q * (size); \
    ff_rl_init_vlc(&rl, size);                             \
} while (0)
#undef INIT_FIRST_VLC_RL
#define INIT_FIRST_VLC_RL(rl, size) do {                   \
    rl.rl_vlc[0] = ft_room((size) * sizeof *rl.rl_vlc[0]); \
    ff_rl_init_vlc(&rl, size);                             \
} while (0)
