// SPDX-License-Identifier: MIT
//! Standalone Linux syscall harness for the actual hard-float Horizon objects.
#![no_std]

use core::arch::asm;
type Frame = [f32; 2];
#[path = "../src/kernel.rs"]
mod kernel;
use kernel::{reference, short_vectors, Fir};

// SAFETY: the linker's FIR wrapper preserves all arguments, copies the
// six stack words to the new frame and checks all callee-saved VFP lanes.
core::arch::global_asm!(
    r#"
    .arm
    .fpu vfp
    .global __wrap_ft_fir
    .type __wrap_ft_fir,%function
__wrap_ft_fir:
    push {r4-r10,lr}
    vpush {d8-d15}
    add ip,sp,#96
    ldm ip,{r4-r9}
    push {r4-r9}
    adr r4,1f
    vldmia r4,{d8-d15}
    bl __real_ft_fir
    add sp,sp,#24
    vpush {d8-d15}
    mov r5,#16
2:
    ldr r6,[r4],#4
    pop {r7}
    cmp r6,r7
    bne 3f
    subs r5,r5,#1
    bne 2b
    vpop {d8-d15}
    pop {r4-r10,pc}
3:
    mov r0,#16
    mov r7,#1
    svc 0
    .balign 8
1:
    .word 1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16
"#,
    options(raw)
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(99)
}

fn exit(code: u32) -> ! {
    // SAFETY: Linux user-mode exit, only under qemu-arm.
    unsafe { asm!("svc 0", in("r7") 1, in("r0") code, options(noreturn)) }
}

fn fpscr(mode: u32) -> u32 {
    let old;
    // SAFETY: all test modes have scalar length and disable exception traps.
    unsafe {
        asm!("vmrs {old}, fpscr","vmsr fpscr, {mode}",old=out(reg) old,mode=in(reg) mode);
    }
    old
}

fn check(mode: u32, op: impl FnOnce()) {
    fpscr(mode);
    op();
    if fpscr(0) != mode {
        exit(10)
    }
}

fn compare(a: &[Frame], b: &[Frame], err: u32) {
    for (x, y) in a.iter().zip(b) {
        for k in 0..2 {
            let delta = (x[k] - y[k]).abs();
            if !delta.is_finite() || delta > 1. / 1048576. {
                exit(err)
            }
        }
    }
}

fn run(mode: u32, kind: u32) {
    const N: usize = 257;
    let mut seed = 0x32456789u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as i32
    };
    let mut pcm = [[0; 2]; N];
    for x in &mut pcm {
        *x = [random(), random()];
    }
    pcm[0] = [i32::MAX, i32::MIN];
    let mut a = [[0.; 2]; N];
    let mut b = a;
    for n in [0, 1, 2, 3, 4, 7, N] {
        let gain = 1. / 2147483648.;
        reference::from_i32(&pcm, &mut a[..n], gain);
        check(mode, || kernel::from_i32(&pcm, &mut b[..n], gain));
        compare(&a, &b, 11);
    }
    let mut x = a;
    match kind {
        0 => (),
        1 => {
            x.fill([0.; 2]);
            x[0] = [1., -1.];
            x[17] = [0., 1.]
        }
        2 => x.fill([f32::from_bits(1), -f32::from_bits(0x007fffff)]),
        _ => x.fill([1., -1.]),
    }
    let mut left = [0.; 2400];
    let mut right = left;
    let mut bank = [0.; 16384];
    for i in 0..left.len() {
        [left[i], right[i]] = x[i % N];
    }
    for k in &mut bank {
        *k = random() as f32 / 34359738368.;
    }
    for (up, down, taps, phase, n) in [
        (95, 128, 64, 0, N),
        (15, 22, 72, 14, N),
        (45, 11, 88, 22, N),
        (1, 1, 16, 0, 1),
        (15, 88, 520, 3, 99),
        (65536, 41771, 88, 0, 1),
    ] {
        let f = Fir { left: &left, right: &right, bank: &bank, taps, phase, up, down };
        reference::fir(f, &mut a[..n]);
        check(mode, || kernel::fir(f, &mut b[..n]));
        compare(&a, &b, 12);
    }
    a = x;
    b = x;
    let mut sa = [[[0.; 2]; 2]; 3];
    let mut sb = sa;
    let c = [[0.1, -0.05, 0.3, 0., 0.01], [-0.4, 0.1, 1.2, 0.2, 0.5], [0.7, 0.2, 0.9, -0.1, 0.4]];
    for r in [0..1, 1..4, 4..177, 177..N] {
        reference::biquads(&mut sa, &c, &mut a[r.clone()]);
        check(mode, || kernel::biquads(&mut sb, &c, &mut b[r]));
        for i in 0..3 {
            compare(&sa[i], &sb[i], 13)
        }
        compare(&a, &b, 14);
    }
    x[0] = [f32::INFINITY, f32::NEG_INFINITY];
    x[1] = [f32::NAN, -0.];
    x[2] = [1.5 / 32768., -2.5 / 32768.];
    x[3] = [-3.1, 3.1];
    let mut pa = [[0; 2]; N];
    let mut pb = pa;
    reference::to_i16(&x, &mut pa);
    check(mode, || kernel::to_i16(&x, &mut pb));
    if pa != pb {
        exit(15)
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    fpscr(0);
    if !short_vectors() {
        exit(16)
    }
    for mode in [0, 0x03c00000, 0x00400010] {
        for kind in 0..4 {
            run(mode, kind)
        }
    }
    exit(0)
}
