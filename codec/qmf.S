/* SPDX-License-Identifier: LGPL-2.1-or-later
 * ARM11 VFPv2, little endian, hard-float ABI. One output row of SBR synthesis.
 * r0 output, r1 history, r2 window, r3 samples (32 or 64). */
.syntax unified
.arm
.fpu vfp
.text
.align 2
.global ft_sbr_window
.type ft_sbr_window,%function
ft_sbr_window:
    push {r4-r7}
    vpush {d8-d15}
    vmrs r7, fpscr
    bic ip, r7, #0x370000
    orr ip, ip, #0x70000
    vmsr fpscr, ip
    lsl r3, r3, #2
    add r4, r3, r3, lsl #1
    mov r5, r3
1:
    mov r6, r1
    mov ip, r2
    vldmia r6, {s16-s23}
    vldmia ip, {s24-s31}
    vmul.f32 s8, s16, s24
    /* History taps 0,3,4,7,8,11,12,15,16,19. Keep the exact sum order. */
    .irp offset,r4,r3,r4,r3,r4,r3,r4,r3,r4
        add r6, r6, \offset
        add ip, ip, r3
        vldmia r6, {s16-s23}
        vldmia ip, {s24-s31}
        vmla.f32 s8, s16, s24
    .endr
    add r1, r1, #32
    add r2, r2, #32
    subs r5, r5, #32
    vstmia r0!, {s8-s15}
    bne 1b
    bic r7, r7, #0x370000
    vmsr fpscr, r7
    vpop {d8-d15}
    pop {r4-r7}
    bx lr
.size ft_sbr_window, .-ft_sbr_window
.section .note.GNU-stack,"",%progbits

.text
.align 2
.global ft_sbr_sum
.type ft_sbr_sum,%function
ft_sbr_sum:
    vmrs r1, fpscr
    bic ip, r1, #0x370000
    orr ip, ip, #0x70000
    vmsr fpscr, ip
    mov r2, #8
1:
    mov ip, r0
    vldmia ip, {s8-s15}
    .rept 4
        add ip, ip, #256
        vldmia ip, {s0-s7}
        /* The second source of a VFP vector operation must be a vector bank. */
        vadd.f32 s8, s0, s8
    .endr
    subs r2, r2, #1
    vstmia r0!, {s8-s15}
    bne 1b
    bic r1, r1, #0x370000
    vmsr fpscr, r1
    bx lr
.size ft_sbr_sum, .-ft_sbr_sum
