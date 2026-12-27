/* SPDX-License-Identifier: LGPL-2.1-or-later
 * The filters of RKA and Bonk for ARMv6. What they do stands in rare.h. */
.syntax unified
.arm
.text
.align 2

.global ft_rka_taps
.type ft_rka_taps,%function
ft_rka_taps:
    push {r4-r11, lr}
    mov r3, #0
    subs r2, r2, #4
    blt 2f
1:  ldmia r0!, {r4-r7}
    ldmia r1!, {r8-r11}
    mla r3, r4, r8, r3
    mla r3, r5, r9, r3
    subs r2, r2, #4
    mla r3, r6, r10, r3
    mla r3, r7, r11, r3
    bge 1b
2:  adds r2, r2, #4
    beq 4f
3:  ldr r4, [r0], #4
    ldr r8, [r1], #4
    subs r2, r2, #1
    mla r3, r4, r8, r3
    bne 3b
4:  mov r0, r3
    pop {r4-r11, pc}
.size ft_rka_taps, .-ft_rka_taps

.macro tap k, state
    mul lr, \k, \state
    sub r3, r3, lr, asr #10
    add r3, r3, lr, asr #31
    mul lr, \k, r3
    add \state, \state, lr, asr #10
    sub \state, \state, lr, asr #31
.endm
.global ft_bonk_taps
.type ft_bonk_taps,%function
ft_bonk_taps:
    push {r4-r11, lr}
    subs r2, r2, #4
    blt 2f
1:  ldmdb r0!, {r4-r7}
    ldmdb r1!, {r8-r11}
    tap r7, r11
    tap r6, r10
    tap r5, r9
    tap r4, r8
    subs r2, r2, #4
    stmib r1, {r8-r11}
    bge 1b
2:  adds r2, r2, #4
    beq 4f
3:  ldr r7, [r0, #-4]!
    ldr r11, [r1, #-4]!
    tap r7, r11
    subs r2, r2, #1
    str r11, [r1, #4]
    bne 3b
4:  mov r0, r3
    pop {r4-r11, pc}
.size ft_bonk_taps, .-ft_bonk_taps
.section .note.GNU-stack,"",%progbits
