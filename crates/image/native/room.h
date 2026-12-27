// SPDX-License-Identifier: MIT
#pragma once
#include <stddef.h>
#include <setjmp.h>
extern jmp_buf ft_stop;
void ft_poll(void);
// The video decoder exports ft_room with a different signature.
#define ft_room ft_photo_room
void ft_room(size_t limit);
int ft_leave(int status);
void *ft_malloc(size_t n);
void *ft_calloc(size_t count, size_t size);
void *ft_realloc(void *p, size_t n);
void ft_free(void *p);
