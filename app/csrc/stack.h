/* SPDX-License-Identifier: GPL-3.0-only */
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* Only the thread itself marks the room below its first frame. Only the main thread measures it and retires it after a join. */
#define NEVER 0x57ACCED5
typedef struct {
    volatile uint32_t *low;
    uint32_t words, least;
    bool seen;
} StackMark;

static void mark_room(StackMark *m, volatile uint32_t *low, volatile uint32_t *end)
{
    uint32_t n = 0;
    while (low + n < end) low[n++] = NEVER;
    m->words = n;
    __atomic_store_n(&m->low, low, __ATOMIC_RELEASE);
}

static uint32_t room_left(StackMark *m)
{
    volatile uint32_t *low = __atomic_load_n(&m->low, __ATOMIC_ACQUIRE);
    if (low) {
        uint32_t n = 0;
        while (n < m->words && low[n] == NEVER) n++;
        if (!m->seen || n < m->least) m->least = n;
        m->seen = true;
    }
    return m->seen ? m->least * 4 : UINT32_MAX;
}

static void retire_stack(StackMark *m)
{
    room_left(m);
    __atomic_store_n(&m->low, NULL, __ATOMIC_RELEASE);
}
