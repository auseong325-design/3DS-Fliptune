/* SPDX-License-Identifier: MIT
 * ARM DDI 0360F §1.4.2, DDI 0274H ch.2 ex.2-2/2-4 and §§4.6,4.8,4.10-11:
 * s0..7 as Fn advances, as Fm broadcasts, as Fd forces scalar. Four
 * SP iterations avoid the RunFast source locks of longer vectors (§4.8).
 * MAC latency eight, two roundings. Alternate two banks of partial sums.
 * Cached FLDM transfers two words/cycle on a separate pipe. Do not assume
 * caller FPSCR: libctru initThreadVars sets DN|FZ, other runtimes can differ.
 * Always use RunFast, nearest-even, and restore flags and mode on exit.
 */
.syntax unified
.arm
.fpu vfp
.eabi_attribute 28, 1

.macro function name
    .section .text.\name,"ax",%progbits
    .balign 32
    .global \name
    .type \name,%function
\name:
.endm

function ft_fir
    push {r4-r11,ip,lr}
    vpush {d8-d15}
    vmrs ip,fpscr
    str ip,[sp,#96]            @ saved ip slot
    ldr ip,=0x03030000
    vmsr fpscr,ip
    add ip,sp,#104
    ldm ip,{r4-r8,r11}        @ count, taps, up, down, phase, mirror byte offset

    @ Four lanes each for L and R. While computing one group, fetch
    @ the next samples and the coefficients two groups ahead.
.macro pair op
    \op\().f32 s16,s0,s8
    vldmia r0!,{s0-s3}
    \op\().f32 s24,s4,s8
    vldmia r1!,{s4-s7}
    vldmia r9!,{s8-s11}
    \op\().f32 s20,s0,s12
    vldmia r0!,{s0-s3}
    \op\().f32 s28,s4,s12
    vldmia r1!,{s4-s7}
    vldmia r9!,{s12-s15}
.endm

.Lframe:
    cmp r8,r6,lsr #1
    rsbhi ip,r8,r6
    movls ip,r8
    addhi r0,r0,r11
    addhi r1,r1,r11
    mul lr,ip,r5
    add r9,r2,lr,lsl #2
    vldmia r9!,{s8-s15}
    vldmia r0!,{s0-s3}
    vldmia r1!,{s4-s7}
    subs r10,r5,#16
    pair vmul
    beq .Llast
.Ltap:
    pld [r9,#64]
    subs r10,r10,#8
    pair vmla
    bne .Ltap
.Llast:
    vmla.f32 s16,s0,s8
    vldmia r0!,{s0-s3}
    vmla.f32 s24,s4,s8
    vldmia r1!,{s4-s7}
    cmp r8,r6,lsr #1
    vmla.f32 s20,s0,s12
    subhi r0,r0,r11
    subhi r1,r1,r11
    vmla.f32 s28,s4,s12
    sub r0,r0,r5,lsl #2
    sub r1,r1,r5,lsl #2
    add r8,r8,r7
    vadd.f32 s0,s16,s20
    vadd.f32 s2,s17,s21
    vadd.f32 s4,s18,s22
    vadd.f32 s6,s19,s23
    vadd.f32 s1,s24,s28
    vadd.f32 s3,s25,s29
    vadd.f32 s5,s26,s30
    vadd.f32 s7,s27,s31
    vadd.f32 s0,s0,s4
    vadd.f32 s2,s2,s6
    cmp r8,r6
    vadd.f32 s1,s1,s5
    vadd.f32 s3,s3,s7
.Lstep:
    subhs r8,r8,r6
    addhs r0,r0,#4
    addhs r1,r1,#4
    subhs r11,r11,#8
    cmp r8,r6
    bhs .Lstep
    vadd.f32 s0,s0,s2
    vadd.f32 s1,s1,s3
    subs r4,r4,#1
    vstmia r3!,{s0-s1}
    bne .Lframe
    ldr ip,[sp,#96]
    vmsr fpscr,ip
    vpop {d8-d15}
    pop {r4-r11,ip,pc}
    .size ft_fir,.-ft_fir
    .ltorg

/* One frame of one section: x in \a,\b, first memory in \c,\d, its next value to \e,\f, second memory in s8,s9.
 * The longest chain is \c -> \e in three steps of eight cycles, so a frame takes 24 (estimated); 17 of them are used. */
.macro section a b c d e f
    vldmia ip,{s\a-s\b}
    vadd.f32 s\e,s\c,s8
    vadd.f32 s\f,s\d,s9
    vmla.f32 s\c,s\a,s0        @ now d
    vmla.f32 s\d,s\b,s0
    vmla.f32 s8,s\a,s3
    vmla.f32 s9,s\b,s3
    vmla.f32 s\e,s\a,s1
    vmla.f32 s\f,s\b,s1
    vadd.f32 s\a,s\a,s\c
    vadd.f32 s\b,s\b,s\d
    vmls.f32 s8,s\c,s4
    vmls.f32 s9,s\d,s4
    vmls.f32 s\e,s\c,s2
    vmls.f32 s\f,s\d,s2
    vstmia ip!,{s\a-s\b}
.endm

function ft_biquads
    push {r4-r6,lr}
    ldr r4,[sp,#16]
    vmrs r5,fpscr
    mov ip,#0x03000000
    vmsr fpscr,ip
.Lsection:
    vldmia r1!,{s0-s4}
    vldmia r0,{s6-s9}
    mov ip,r2
    mov r6,r3,lsr #1
    tst r3,#1
    beq .Lpairs
    section 10 11 6 7 12 13
    vmov.f32 s6,s12
    vmov.f32 s7,s13
    cmp r6,#0
    beq .Lsection_done
.Lpairs:
    section 10 11 6 7 12 13
    section 14 15 12 13 6 7
    subs r6,r6,#1
    bne .Lpairs
.Lsection_done:
    vstmia r0!,{s6-s9}
    subs r4,r4,#1
    bne .Lsection
    vmsr fpscr,r5
    pop {r4-r6,pc}
    .size ft_biquads,.-ft_biquads

function ft_from_i32
    vmrs ip,fpscr
    mov r3,#0x03000000
    vmsr fpscr,r3
    cmp r2,#4
    blo .Ltail
.Lfour:
    vldmia r0!,{s8-s15}
    .irp n,8,9,10,11,12,13,14,15
        vcvt.f32.s32 s\n,s\n
    .endr
    .irp n,8,9,10,11,12,13,14,15
        vmul.f32 s\n,s\n,s0
    .endr
    sub r2,r2,#4
    cmp r2,#4
    vstmia r1!,{s8-s15}
    bhs .Lfour
    cmp r2,#0
    beq .Ldone
.Ltail:
    vldmia r0!,{s2-s3}
    vcvt.f32.s32 s2,s2
    vcvt.f32.s32 s3,s3
    vmul.f32 s2,s2,s0
    vmul.f32 s3,s3,s0
    subs r2,r2,#1
    vstmia r1!,{s2-s3}
    bne .Ltail
.Ldone:
    vmsr fpscr,ip
    bx lr
    .size ft_from_i32,.-ft_from_i32

function ft_to_i16
    push {r4,lr}
    vmrs r4,fpscr
    mov ip,#0x03000000
    vmsr fpscr,ip
    mov ip,#0x47000000         @ 32768
    vmov s0,ip
.Lpack:
    vldmia r0!,{s2-s3}
    vmul.f32 s2,s2,s0
    vmul.f32 s3,s3,s0
    vcvtr.s32.f32 s2,s2
    vcvtr.s32.f32 s3,s3
    vmov r3,ip,d1
    ssat r3,#16,r3
    ssat ip,#16,ip
    subs r2,r2,#1
    strh r3,[r1],#2
    strh ip,[r1],#2
    bne .Lpack
    vmsr fpscr,r4
    pop {r4,pc}
    .size ft_to_i16,.-ft_to_i16
.section .note.GNU-stack,"",%progbits
