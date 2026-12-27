// SPDX-License-Identifier: MIT
#include "room.h"
#include <stdint.h>
#include <string.h>

// One guarded C call. Failure unwinds only C frames. No allocations escape.
typedef struct Block { struct Block *prev, *next; size_t n; } Block;
_Static_assert(sizeof(Block) <= 32, "block header");
static Block *head;
static size_t left;
jmp_buf ft_stop;
static const void *stop_flag;
extern int ft_cancelled(const void *flag);
void ft_watch(const void *flag) { stop_flag = flag; }
void ft_poll(void) {
    if (stop_flag && ft_cancelled(stop_flag)) longjmp(ft_stop,3);
}
extern void *ft_image_alloc(size_t);
extern void ft_image_free(void *, size_t);

void ft_room(size_t limit) { left = limit; }
void *ft_malloc(size_t n) {
    if (left < 32 || n > left - 32) longjmp(ft_stop, 1);
    Block *b = ft_image_alloc(n + 32);
    if (!b) longjmp(ft_stop, 1);
    left -= n + 32;
    *b = (Block){ NULL, head, n };
    if (head) head->prev = b;
    head = b;
    return (uint8_t *)b + 32;
}
void ft_free(void *p) {
    if (!p) return;
    Block *b = (Block *)((uint8_t *)p - 32);
    if (b->prev) b->prev->next = b->next;
    else head = b->next;
    if (b->next) b->next->prev = b->prev;
    left += b->n + 32;
    ft_image_free(b, b->n + 32);
}
void *ft_calloc(size_t n, size_t size) {
    if (size && n > SIZE_MAX / size) longjmp(ft_stop, 1);
    return memset(ft_malloc(n * size), 0, n * size);
}
void *ft_realloc(void *p, size_t n) {
    if (!p) return ft_malloc(n);
    size_t old = ((Block *)((uint8_t *)p - 32))->n;
    if (n <= old) return p;
    void *q = ft_malloc(n);
    memcpy(q,p,old);
    ft_free(p);
    return q;
}
int ft_leave(int status) {
    while (head) ft_free((uint8_t *)head + 32);
    return status;
}
