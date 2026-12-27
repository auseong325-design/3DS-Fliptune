// SPDX-License-Identifier: MIT
//! Block arithmetic. The Rust versions specify the order of operations.
//! QEMU checks finite audio to 2^-20 of full scale and i16 exactly.
//! RunFast may drop subnormals. AAPCS requires scalar LEN/STRIDE at boundaries.
use crate::Frame;

#[derive(Clone, Copy)]
pub(crate) struct Fir<'a> {
    pub left: &'a [f32],
    pub right: &'a [f32],
    pub bank: &'a [f32],
    pub taps: usize,
    pub up: usize,
    pub down: usize,
    pub phase: usize,
}

#[cfg(target_arch = "arm")]
pub(crate) use arm::fir;
#[cfg(target_arch = "arm")]
pub use arm::{biquads, from_i32, short_vectors, to_i16};
#[cfg(not(target_arch = "arm"))]
pub(crate) use reference::fir;
#[cfg(not(target_arch = "arm"))]
pub use reference::{biquads, from_i32, to_i16};
/// See `arm`: only there they are used.
#[cfg(not(target_arch = "arm"))]
pub fn short_vectors() -> bool {
    true
}

pub(crate) mod reference {
    use super::*;
    pub(crate) fn fir(f: Fir<'_>, out: &mut [Frame]) {
        let (mut start, mut phase) = (0, f.phase);
        for y in out {
            let mut sums = [[0f32; 8]; 2];
            let mirror = phase > f.up / 2;
            let p = if mirror { f.up - phase } else { phase };
            let offset = if mirror { f.left.len() - start - f.taps } else { start };
            let row = &f.bank[p * f.taps..][..f.taps];
            for (i, &k) in row.iter().enumerate() {
                sums[0][i % 8] += f.left[offset + i] * k;
                sums[1][i % 8] += f.right[offset + i] * k;
            }
            *y = sums.map(|[a, b, c, d, e, f, g, h]| ((a + e) + (c + g)) + ((b + f) + (d + h)));
            phase += f.down;
            start += phase / f.up;
            phase %= f.up;
        }
    }

    /// The filters of the equalizer: `eq.rs` says what the two memories and the coefficients [c, p, q, k, w] of a section are.
    #[cfg(any(not(target_arch = "arm"), dsp_proof))]
    pub fn biquads(state: &mut [[Frame; 2]], coefs: &[[f32; 5]], frames: &mut [Frame]) {
        for ([s, t], &[c, p, q, k, w]) in state.iter_mut().zip(coefs) {
            for x in frames.iter_mut() {
                for i in 0..2 {
                    let d = s[i] + x[i] * c;
                    s[i] = ((s[i] + t[i]) + x[i] * p) - d * q;
                    t[i] = (t[i] + x[i] * k) - d * w;
                    x[i] += d;
                }
            }
        }
    }

    /// Gain includes the PCM scale, e.g. 2^-31 for left-justified samples.
    #[cfg(any(not(target_arch = "arm"), dsp_proof))]
    pub fn from_i32(input: &[[i32; 2]], out: &mut [Frame], gain: f32) {
        for (x, y) in input.iter().zip(out) {
            *y = x.map(|s| s as f32 * gain);
        }
    }

    /// L,R order. Round to nearest, ties to even, saturate, NaN to silence.
    #[cfg(any(not(target_arch = "arm"), dsp_proof))]
    pub fn to_i16(input: &[Frame], out: &mut [[i16; 2]]) {
        for (x, y) in input.iter().zip(out) {
            *y = x.map(|s| libm::rintf(s * 32768.) as i16);
        }
    }
}

#[cfg(target_arch = "arm")]
mod arm {
    use super::*;
    use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

    /// `ft_fir` lets one instruction calculate four numbers. No program is known that does it in this form on a console, and nearly
    /// every song goes through it. So it is asked first, and if it is wrong the plain way is taken: slower, but music.
    static PLAIN: AtomicBool = AtomicBool::new(false);
    /// To be called once, before the first sound. False: the plain way from now on.
    pub fn short_vectors() -> bool {
        // no two numbers alike, and the second half is the first one backwards, as in the ring of the resampler
        let ring = |a: f32| core::array::from_fn::<f32, 48, _>(|i| a - (i.min(47 - i) * i.min(47 - i)) as f32 / 1024.);
        let (left, right) = (ring(0.7), ring(-0.1));
        let bank: [f32; 32] = core::array::from_fn(|i| 0.01 + (i * 5 % 32) as f32 / 512.);
        let f = Fir { left: &left, right: &right, bank: &bank, taps: 16, up: 3, down: 2, phase: 0 };
        let (mut fast, mut sure) = ([[9.; 2]; 7], [[0.; 2]; 7]);
        vectors(f, &mut fast);
        reference::fir(f, &mut sure);
        let good = fast.iter().zip(&sure).all(|(a, b)| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-5));
        PLAIN.store(!good, Relaxed);
        good
    }
    pub(crate) fn fir(f: Fir<'_>, out: &mut [Frame]) {
        if PLAIN.load(Relaxed) {
            reference::fir(f, out)
        } else {
            vectors(f, out)
        }
    }
    unsafe extern "C" {
        fn ft_fir(
            left: *const f32,
            right: *const f32,
            bank: *const f32,
            out: *mut Frame,
            n: usize,
            taps: usize,
            up: usize,
            down: usize,
            phase: usize,
            reverse: usize,
        );
        fn ft_biquads(state: *mut [Frame; 2], coefs: *const [f32; 5], frames: *mut Frame, n: usize, sections: usize);
        fn ft_from_i32(input: *const [i32; 2], out: *mut Frame, n: usize, gain: f32);
        fn ft_to_i16(input: *const Frame, out: *mut [i16; 2], n: usize);
    }

    fn vectors(f: Fir<'_>, out: &mut [Frame]) {
        if out.is_empty() {
            return;
        }
        // Prove the last window and all reachable rows fit. An uncached filter
        // gives us just one output and one row, always at phase zero.
        assert!(f.taps >= 16 && f.taps % 8 == 0 && f.phase < f.up);
        let end = (f.phase + (out.len() - 1) * f.down) / f.up + f.taps;
        assert!(f.left.len() == f.right.len() && end <= f.left.len() / 2);
        assert!(f.bank.len() / f.taps > f.up / 2 || (out.len() == 1 && f.phase == 0 && f.bank.len() >= f.taps));
        // SAFETY: bounds above, disjoint slices, and positive count.
        unsafe {
            ft_fir(
                f.left.as_ptr(),
                f.right.as_ptr(),
                f.bank.as_ptr(),
                out.as_mut_ptr(),
                out.len(),
                f.taps,
                f.up,
                f.down,
                f.phase,
                (f.left.len() - f.taps) * 4,
            )
        }
    }

    /// See the reference.
    pub fn biquads(state: &mut [[Frame; 2]], coefs: &[[f32; 5]], frames: &mut [Frame]) {
        let k = state.len().min(coefs.len());
        if k > 0 && !frames.is_empty() {
            // SAFETY: each section has four delays and five coefficients.
            unsafe { ft_biquads(state.as_mut_ptr(), coefs.as_ptr(), frames.as_mut_ptr(), frames.len(), k) }
        }
    }
    /// Gain includes the PCM scale.
    pub fn from_i32(input: &[[i32; 2]], out: &mut [Frame], gain: f32) {
        let n = input.len().min(out.len());
        if n > 0 {
            // SAFETY: disjoint buffers of at least n stereo pairs.
            unsafe { ft_from_i32(input.as_ptr(), out.as_mut_ptr(), n, gain) }
        }
    }
    /// L,R order. Round to nearest, ties to even, saturate, NaN to silence.
    pub fn to_i16(input: &[Frame], out: &mut [[i16; 2]]) {
        let n = input.len().min(out.len());
        if n > 0 {
            // SAFETY: bounded by both slices, halfword stores allow 2-byte alignment.
            unsafe { ft_to_i16(input.as_ptr(), out.as_mut_ptr(), n) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_rounding_saturation_order_and_length() {
        let mut f = [[1., -1.]; 3];
        from_i32(&[[i32::MIN, i32::MAX], [32768, -65536]], &mut f, 1. / 2147483648.);
        assert_eq!(f, [[-1., 1.], [0.5 / 32768., -1. / 32768.], [1., -1.]]);
        let mut pcm = [[19, -20]; 4];
        to_i16(&f, &mut pcm);
        assert_eq!(pcm, [[-32768, 32767], [0, -1], [32767, -32768], [19, -20]]);
        to_i16(&[[1.5 / 32768., -2.5 / 32768.], [f32::NAN, f32::INFINITY]], &mut pcm);
        assert_eq!(&pcm[..2], &[[2, -2], [0, 32767]]);
    }

    #[test]
    fn two_sections_keep_their_own_stereo_delays() {
        let mut state = [[[0.; 2]; 2]; 2];
        // 1 / (1 - 0.5/z), then 1/z²
        let coeff = [[0., 0.5, 1.5, 0.5, 0.5], [-1., -2., 2., 0., 1.]];
        let mut y = [[0.; 2]; 5];
        y[0] = [1., -0.5];
        biquads(&mut state, &coeff, &mut y[..2]);
        biquads(&mut state, &coeff, &mut y[2..]);
        assert_eq!(y, [[0.; 2], [0.; 2], [1., -0.5], [0.5, -0.25], [0.25, -0.125]]);
    }
}
