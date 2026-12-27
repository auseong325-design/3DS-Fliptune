// SPDX-License-Identifier: MIT
//! Polyphase, centred, zero outside the sound. The clock is in units of 1/up input frame.
//!
//! tools/design.py model, NOT measurements. Each cell is up/down, taps,
//! estimated cycles per stereo output (30 cycles per cold 32-byte line).
//! Input       NDSP                 CSND
//!  8000      45/11  104  377      119/20  104  556
//! 11025      95/32  104  514       95/22  104  504
//! 12000      30/11  104  374      119/30  104  559
//! 16000      45/22  104  387      119/40  104  566
//! 22050      95/64  104  548       95/44  104  531
//! 24000      15/11  104  381      119/60  104  578
//! 32000      45/44  104  402       61/41  104  423
//! 44100      95/128  64  318       68/63   88  373
//! 48000      15/22   72  309      119/120  56  303
//! 88200      59/159 128  683       34/63   96  388
//! 96000      15/44  144  545       60/121 104  490
//! 176400      41/221 256 1599       17/63  184  690
//! 192000      15/88  280 1138       30/121 200  979
//!
//! NDSP from 44.1 kHz up uses minimax cosine series with 15/17.7 kHz edges.
//! Other paths use Kaiser (beta 10.1). For low-rate sources preserve the
//! bottom 93.75% of Nyquist. Above L1 capacity stream whole rows with PLD.
//! Direct high-rate rows save an intermediate clock, buffer and second tail.
//! At 176.4 kHz the cache model predicts a substantial cost for this choice.
//! SMLAD loses stopband precision. SMMLA with Q28 headroom still needs
//! 2 multiplies and 3 loads per tap, plus float conversions and clipping.
//! The separate VFP load pipe and four-lane issue avoid that integer bottleneck.
use crate::{
    kernel::{self, Fir},
    Frame, Rate,
};
use alloc::{vec, vec::Vec};

include!(concat!(env!("OUT_DIR"), "/fir.rs"));

const MAX_TAPS: usize = 288;
const BANK: usize = 6400;
const LOOKAHEAD: usize = 160;
// The second half mirrors the first, so phases p and up-p share a row.
// Space the planes by 1.5 cache ways to reduce set conflicts.
const HISTORY: usize = 1536;
const _: () = assert!(HISTORY / 2 >= MAX_TAPS + LOOKAHEAD + MAX_TAPS / 2);

// Use the shortest period within 0.2 cent. For uncommon rates without a short
// period, keep the clock precise and evaluate individual rows as needed.
fn fraction(ratio: f64, taps: usize) -> (usize, usize) {
    for up in 1..=2 * (BANK / taps) - 1 {
        let down = (up as f64 / ratio + 0.5) as usize;
        if down != 0 && (up as f64 - down as f64 * ratio).abs() < up as f64 * 0.000115 {
            return (up, down);
        }
    }
    (65536, (65536. / ratio + 0.5) as usize)
}

#[derive(Clone, Copy)]
struct Filter {
    table: &'static [[f32; 4]],
    scale: f64,
    taps: usize,
    up: usize,
    down: usize,
}

impl Filter {
    fn new(from: Rate, to: Rate) -> Self {
        let ratio = if from.num == 0 || from.den == 0 || to.num == 0 || to.den == 0 {
            1.
        } else {
            (to.f64() / from.f64()).clamp(1. / 24., 64.)
        };
        let (scale, table) = if from.f64() > 192000. {
            // The right filter would be longer than there is room for. This one ends too high, so a little of what nobody
            // hears comes back into the sound.
            (ratio.clamp(1. / 6., 1.), FIR24)
        } else if to == Rate::NDSP && from.f64() == 48000. {
            (1., FIR36)
        } else if to == Rate::NDSP && (44100. ..=192000.).contains(&from.f64()) {
            (44100. / from.f64(), FIR32)
        } else if ratio > 1. && from.f64() < 44100. {
            (1., FIR52)
        } else {
            (ratio.min(1.), if from.f64().min(to.f64()) >= 47000. { FIR24 } else { FIR44 })
        };
        let taps = (libm::ceil(table.len() as f64 / (128. * scale)) as usize * 8).min(MAX_TAPS);
        let (up, down) = fraction(ratio, taps);
        Self { table, scale, taps, up, down }
    }

    fn row(&self, phase: usize, row: &mut [f32]) {
        // Fixed point positions keep errors from accumulating through long filters.
        const UNIT: f64 = 1048576.;
        let step = self.scale * 32. * UNIT;
        let first = (self.taps / 2 - 1) as f64 + phase as f64 / self.up as f64;
        let delta = (step + 0.5) as i32;
        let mut pos = -(0.5 + first * delta as f64) as i32;
        for k in row {
            let x = pos.unsigned_abs();
            let t = (x & 0xfffff) as f32 * (1. / UNIT as f32);
            *k = match self.table.get((x >> 20) as usize) {
                Some(&[a, b, c, d]) => (((d * t + c) * t + b) * t + a) * self.scale as f32,
                None => 0.,
            };
            pos += delta;
        }
    }

    fn cached(&self) -> bool {
        self.up / 2 < BANK / self.taps
    }
}

/// Holds the filter and the last frames it still needs. Only `new` allocates.
pub struct Resampler {
    from: Rate,
    to: Rate,
    filter: Filter,
    bank: Vec<f32>,
    left: Vec<f32>,
    right: Vec<f32>,
    fill: usize,
    start: usize,
    phase: usize,
}

impl Resampler {
    /// Equal rates pass through exactly. Designed for 8–192 kHz to NDSP or CSND.
    pub fn new(from: Rate, to: Rate) -> Self {
        let mut r = Self {
            from,
            to,
            filter: Filter::new(from, to),
            bank: vec![0.; BANK],
            left: vec![0.; HISTORY],
            right: vec![0.; HISTORY],
            fill: 0,
            start: 0,
            phase: 0,
        };
        r.prepare();
        r
    }

    /// Becomes the same as `other`, without asking for memory.
    pub fn copy(&mut self, other: &Self) {
        let Self { from, to, filter, bank, left, right, fill, start, phase } = other;
        (self.from, self.to, self.filter) = (*from, *to, *filter);
        (self.fill, self.start, self.phase) = (*fill, *start, *phase);
        self.bank.copy_from_slice(bank);
        self.left.copy_from_slice(left);
        self.right.copy_from_slice(right);
    }

    fn prepare(&mut self) {
        let f = &self.filter;
        if f.up != f.down && f.cached() {
            for (p, row) in self.bank.chunks_exact_mut(f.taps).take(f.up / 2 + 1).enumerate() {
                f.row(p, row);
            }
        }
        self.reset();
    }

    fn compact(&mut self) {
        if self.start == 0 {
            return;
        }
        for channel in [&mut self.left, &mut self.right] {
            channel.copy_within(self.start..self.fill, 0);
            channel.copy_within(HISTORY - self.fill..HISTORY - self.start, HISTORY - self.fill + self.start);
        }
        self.fill -= self.start;
        self.start = 0;
    }

    fn silence(&mut self, begin: usize, end: usize) {
        for channel in [&mut self.left, &mut self.right] {
            channel[begin..end].fill(0.);
            channel[HISTORY - end..HISTORY - begin].fill(0.);
        }
    }

    /// Flush first on a rate change. Equal rates preserve both history and phase.
    pub fn set(&mut self, from: Rate) {
        if self.from.num as u64 * from.den as u64 != from.num as u64 * self.from.den as u64 {
            self.from = from;
            self.filter = Filter::new(from, self.to);
            self.prepare();
        }
    }

    /// Returns (input frames taken, output frames written).
    pub fn run(&mut self, input: &[Frame], out: &mut [Frame]) -> (usize, usize) {
        let f = &self.filter;
        if f.up == f.down {
            let n = input.len().min(out.len());
            out[..n].copy_from_slice(&input[..n]);
            return (n, n);
        }
        let (mut taken, mut put) = (0, 0);
        while put < out.len() {
            if self.fill >= self.start + self.filter.taps {
                let span = (self.fill - self.start - self.filter.taps + 1) * self.filter.up - self.phase;
                let n = span.div_ceil(self.filter.down).min(out.len() - put);
                self.render(&mut out[put..put + n]);
                put += n;
            } else if taken == input.len() {
                break;
            } else {
                let cap = self.filter.taps + LOOKAHEAD;
                if self.fill == cap {
                    self.compact();
                }
                let n = (cap - self.fill).min(input.len() - taken);
                for (i, &[l, r]) in input[taken..taken + n].iter().enumerate() {
                    self.left[self.fill + i] = l;
                    self.right[self.fill + i] = r;
                    self.left[HISTORY - 1 - self.fill - i] = l;
                    self.right[HISTORY - 1 - self.fill - i] = r;
                }
                self.fill += n;
                taken += n;
            }
        }
        (taken, put)
    }

    fn render(&mut self, mut out: &mut [Frame]) {
        let f = &self.filter;
        while !out.is_empty() {
            let (n, phase) = if f.cached() {
                (out.len(), self.phase)
            } else {
                f.row(self.phase, &mut self.bank[..f.taps]);
                (1, 0)
            };
            kernel::fir(
                Fir {
                    left: &self.left[self.start..HISTORY - self.start],
                    right: &self.right[self.start..HISTORY - self.start],
                    bank: &self.bank,
                    taps: f.taps,
                    up: f.up,
                    down: f.down,
                    phase,
                },
                &mut out[..n],
            );
            self.phase += n * f.down;
            self.start += self.phase / f.up;
            self.phase %= f.up;
            out = &mut out[n..];
        }
    }

    // Distance from the next output centre to EOF, including fractional overshoot.
    fn pending(&self) -> isize {
        let f = &self.filter;
        (self.fill as isize - self.start as isize - (f.taps / 2 - 1) as isize) * f.up as isize - self.phase as isize
    }

    /// Call until zero. The total count is round(input length * ratio()), ties up.
    pub fn flush(&mut self, out: &mut [Frame]) -> usize {
        let f = &self.filter;
        let total = ((self.pending() + (f.down / 2) as isize).max(0) as usize) / f.down;
        let n = total.min(out.len());
        if n != 0 {
            // A full input block may still be pending. Compact once to make room for padding.
            self.compact();
            let f = &self.filter;
            let needed = (self.phase + (n - 1) * f.down) / f.up + f.taps;
            if needed > self.fill {
                self.silence(self.fill, needed);
            }
            self.render(&mut out[..n]);
        }
        if n == total {
            self.reset();
        }
        n
    }

    /// Forget the history after seeking.
    pub fn reset(&mut self) {
        self.fill = self.filter.taps / 2 - 1;
        self.start = 0;
        self.phase = 0;
        self.silence(0, self.fill);
    }

    /// Input frames accepted but not yet represented in the output.
    pub fn inside(&self) -> f32 {
        self.pending().max(0) as f32 / self.filter.up as f32
    }

    /// Output frames per input frame, including the small clock approximation.
    pub fn ratio(&self) -> f64 {
        self.filter.up as f64 / self.filter.down as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ: [u32; 16] = [
        8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 88200, 96000, 176400, 192000, 41111, 32750, 47500,
    ];

    fn convert(rate: u32, to: Rate, x: &[Frame], pieces: bool) -> Vec<Frame> {
        let mut r = Resampler::new(Rate::hz(rate), to);
        assert!((r.ratio() * rate as f64 / to.f64() - 1.).abs() < 0.000116);
        let n = (x.len() * r.filter.up + r.filter.down / 2) / r.filter.down;
        let mut y = vec![[0.; 2]; n + 1];
        let (mut a, mut b, mut seed) = (0, 0, 47u32);
        let mut cut = |n: usize| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            if pieces {
                n.min(1 + (seed >> 24) as usize % 53)
            } else {
                n
            }
        };
        while a < x.len() {
            if pieces {
                r.set(Rate::hz(rate));
            }
            let (i, o) = r.run(&x[a..a + cut(x.len() - a)], &mut y[b..b + cut(n + 1 - b)]);
            assert!(i + o > 0);
            a += i;
            b += o;
        }
        loop {
            let k = r.flush(&mut y[b..b + cut(n + 1 - b)]);
            if k == 0 {
                break;
            }
            b += k;
        }
        assert_eq!(n, b);
        assert_eq!(r.inside(), 0.);
        y.truncate(n);
        y
    }

    #[test]
    fn length_and_cuts() {
        let x: Vec<_> = (0..1743).map(|i| [(i * 73 % 101) as f32 / 101., -(i as f32) / 1743.]).collect();
        for to in [Rate::NDSP, Rate::CSND] {
            // The last ones are the ends of what the player takes; they keep their speed too.
            for hz in HZ.into_iter().chain([3000, 352_800, 384_000, 768_000]) {
                for n in [0, 1, 2, 7, 37, 785, x.len()] {
                    let a = convert(hz, to, &x[..n], false);
                    let b = convert(hz, to, &x[..n], true);
                    assert!(a.iter().zip(b).all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits)));
                }
            }
        }
        assert_eq!(convert(44100, Rate::hz(44100), &x, true), x);
    }

    #[test]
    fn alignment_reset_and_short_tail() {
        let mut x = [[0.; 2]; 607];
        x[0] = [1., -1.];
        for hz in [8000, 44100, 48000, 96000, 192000, 32750] {
            let mut r = Resampler::new(Rate::hz(44100), Rate::NDSP);
            r.run(&x, &mut [[0.; 2]; 5]);
            r.set(Rate::hz(hz));
            r.reset();
            assert_eq!(r.inside(), 0.);
            let mut one = [[0.; 2]; 1];
            let (n, m) = r.run(&x, &mut one);
            assert_eq!(m, 1);
            let mut y = vec![one[0]];
            assert_eq!(r.flush(&mut []), 0);
            while r.flush(&mut one) > 0 {
                y.push(one[0]);
            }
            assert_eq!(y, convert(hz, Rate::NDSP, &x[..n], false));
            assert!(y[0][0] > 0. && y.iter().all(|s| s[0] == -s[1] && s[0].abs() <= y[0][0]));
            let mut next = [[0.; 2]; 4];
            let mut fresh = next;
            let mut other = Resampler::new(Rate::hz(hz), Rate::NDSP);
            assert_eq!(r.run(&x, &mut next), other.run(&x, &mut fresh));
            assert_eq!(next, fresh);
        }
    }

    #[test]
    fn response() {
        for to in [Rate::NDSP, Rate::CSND] {
            for hz in HZ {
                let r = Resampler::new(Rate::hz(hz), to);
                let f = &r.filter;
                let low = to.f64().min(hz as f64);
                let pass = (if to == Rate::NDSP { 15000f64 } else { 20000f64 }).min(low * 0.46875);
                let stop = if low == Rate::NDSP.f64() { 17700. } else { low - pass };
                let mut ripple = 0f64;
                let mut leak = 0f64;
                for p in (0..f.up).step_by(if f.cached() { 1 } else { 4096 }) {
                    let mut row = vec![0.; f.taps];
                    f.row(p, &mut row);
                    for freq in (0..=1024).map(|j| j as f64 * hz as f64 / 2048.).chain([pass, stop]) {
                        if freq > hz as f64 / 2. {
                            continue;
                        }
                        if freq > pass && freq < stop {
                            continue;
                        }
                        let (s, c) = (core::f64::consts::TAU * freq / hz as f64).sin_cos();
                        let (re, im) =
                            row.iter().fold((0., 0.), |(a, b), k| (a * c - b * s + *k as f64, a * s + b * c));
                        let amp = re.hypot(im);
                        if freq <= pass {
                            ripple = ripple.max((20. * amp.log10()).abs());
                        } else {
                            leak = leak.max(amp);
                        }
                    }
                }
                println!(
                    "{hz} -> {:.1}  {}/{}  {} taps  {ripple:.5} dB  {:.2} dB",
                    to.f64(),
                    f.up,
                    f.down,
                    f.taps,
                    20. * leak.log10()
                );
                assert!(ripple < 0.1 && leak < 0.00003162);
            }
        }
    }

    // A complex tone turns any phase error into modulation. After demodulating,
    // RMS about the mean bounds every image by Parseval over a full phase period.
    #[test]
    fn folding_and_images() {
        use core::f64::consts::TAU;
        for to in [Rate::NDSP, Rate::CSND] {
            for hz in HZ.into_iter().take(13) {
                let r = Resampler::new(Rate::hz(hz), to);
                let f = &r.filter;
                assert!(f.cached());
                let low = to.f64().min(hz as f64);
                let pass = (if to == Rate::NDSP { 15000f64 } else { 20000f64 }).min(low * 0.46875);
                let stop = if to == Rate::NDSP { 17700. } else { low - pass };
                // At 48 kHz to CSND the first stop frequency is beyond input Nyquist.
                let up = (hz as f64) < to.f64() || stop > hz as f64 / 2.;
                let edge = if up { pass } else { stop };
                let far = if up { 0. } else { hz as f64 / 2. };
                for j in 0..=24 {
                    let omega = TAU * (edge + (far - edge) * j as f64 / 24.) / hz as f64;
                    let x: Vec<_> = (0..2 * f.taps + f.down)
                        .map(|i| {
                            let (s, c) = (omega * i as f64).sin_cos();
                            [c as f32, s as f32]
                        })
                        .collect();
                    let y = convert(hz, to, &x, true);
                    let start = (f.taps * f.up).div_ceil(f.down);
                    let mut mean = [0f64, 0.];
                    let mut power = 0.;
                    for (k, &[l, r]) in y[start..start + f.up].iter().enumerate() {
                        let (s, c) = (omega * (k + start) as f64 * f.down as f64 / f.up as f64).sin_cos();
                        let (l, r) = (l as f64, r as f64);
                        mean[0] += l * c + r * s;
                        mean[1] += r * c - l * s;
                        power += l * l + r * r;
                    }
                    let gain = mean[0].hypot(mean[1]) / f.up as f64;
                    if up {
                        assert!((gain - 1.).abs() < 0.011)
                    }
                    let image = (power / f.up as f64 - if up { gain * gain } else { 0. }).max(0.).sqrt();
                    assert!(image < 0.00003162, "{hz} {to:?} {j} image {image}");
                }
            }
        }
    }
}
