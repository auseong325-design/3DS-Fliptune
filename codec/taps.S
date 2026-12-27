/* SPDX-License-Identifier: LGPL-2.1-or-later
 * The long filters of APE and WMA Lossless for ARMv6: sum of v1[i] * v2[i], and v1[i] += mul * v3[i] behind it.
 *   int32_t f(int16_t *v1, const int16_t *v2 (int32_t *), const int16_t *v3, int order, int mul)
 * v1 lies at a multiple of four, v2 and v3 where they like. order is a multiple of eight, mul is -1, 0 or 1. */
.syntax unified
.arm
.text
.align 2

.macro kernel name, each
.global \name
.type \name,%function
\name:
    ldr r12, [sp]
    push {r4-r11}
    cmp r12, #0
    mov r12, #0
    beq 2f
    blt 3f
1:  \each sadd16
    bne 1b
    b 4f
2:  \each
    bne 2b
    b 4f
3:  \each ssub16
    bne 3b
4:  mov r0, r12
    pop {r4-r11}
    bx lr
.size \name, .-\name
.endm

@ Four taps: loads first, a value can be used two cycles later.
.macro four a, b, change
    ldr r8, [r1], #4
    .ifnb \change
    ldr r10, [r2], #4
    .endif
    ldr r9, [r1], #4
    .ifnb \change
    ldr r11, [r2], #4
    .endif
    smlad r12, \a, r8, r12
    .ifnb \change
    \change \a, \a, r10
    .endif
    smlad r12, \b, r9, r12
    .ifnb \change
    \change \b, \b, r11
    .endif
.endm
.macro short change
    ldm r0, {r4-r7}
    subs r3, r3, #8
    four r4, r5, \change
    four r6, r7, \change
    .ifnb \change
    stm r0!, {r4-r7}
    .else
    add r0, r0, #16
    .endif
.endm

@ v2 is of 32 bits and at a multiple of four. Only the low half of each product counts.
.macro two a, x, y, change
    sxth r10, \a
    .ifnb \change
    ldr r11, [r2], #4
    .endif
    mla r12, r10, \x, r12
    asr r10, \a, #16
    .ifnb \change
    \change \a, \a, r11
    .endif
    mla r12, r10, \y, r12
.endm
.macro long change
    ldm r0, {r4, r5}
    subs r3, r3, #4
    ldm r1!, {r6-r9}
    two r4, r6, r7, \change
    two r5, r8, r9, \change
    .ifnb \change
    stm r0!, {r4, r5}
    .else
    add r0, r0, #8
    .endif
.endm

kernel ft_taps16, short
kernel ft_taps32, long
