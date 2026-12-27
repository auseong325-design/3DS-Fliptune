// SPDX-License-Identifier: MIT
//! Pictures of sound: how loud, and how loud in each region. Runs beside the player on what was already played.
use crate::Frame;
use alloc::{boxed::Box, vec::Vec};
use core::f64::consts::TAU;
use core::mem::swap;

/// Loudness of both sides the way a needle shows it, 0 to 1 (0 dB full scale = 1, -48 dB = 0).
#[derive(Clone, Copy, Debug, Default)]
pub struct Needle {
    pub now: [f32; 2],
    pub peak: [f32; 2],
    /// Change of `now` in a millisecond
    speed: [f32; 2],
    /// Age of the peaks in milliseconds
    age: [u32; 2],
}
impl Needle {
    /// `x`: the newest sound; `ms`: time since the last call. Up fast, down slowly, peaks stay a while.
    ///
    /// The needle has a mass and a spring: it arrives after 0.3 s and swings over by 1 %, like a VU meter. It falls at half the
    /// speed. The peak stays 0.8 s, then sinks through the whole scale in a second.
    pub fn run(&mut self, x: &[Frame], ms: u32) {
        const SPRING: f32 = 0.0153;
        const DAMPING: f32 = 1.62;
        let power = x.iter().fold([0.0; 2], |s, f| [s[0] + f[0] * f[0], s[1] + f[1] * f[1]]);
        for side in 0..2 {
            // A sine at full scale is 0 dB: twice the mean square is 1
            let goal = (1.0 + log2(2.0 * power[side] / x.len().max(1) as f32) * (DB / 48.0)).clamp(0.0, 1.0);
            let (now, speed) = (&mut self.now[side], &mut self.speed[side]);
            // Whatever it was, it is over after a second.
            for _ in 0..ms.min(1000) {
                let k = if goal > *now { SPRING } else { SPRING * 0.5 };
                *speed += k * (k * (goal - *now) - DAMPING * *speed);
                *now += *speed;
            }
            if *now > 1.0 {
                (*now, *speed) = (1.0, 0.0);
            } else if *now < 0.0 || (goal == 0.0 && *now < 1e-3) {
                (*now, *speed) = (0.0, 0.0);
            }
            let (peak, age) = (&mut self.peak[side], &mut self.age[side]);
            *age = age.saturating_add(ms);
            *peak -= age.saturating_sub(800).min(ms) as f32 * 0.001;
            if *now >= *peak {
                (*peak, *age) = (*now, 0);
            }
        }
    }
}

pub const REGIONS: usize = 24;
const SIZE: usize = 512;
const HALF: usize = SIZE / 2;

/// 24 regions from 50 Hz to 16 kHz, 0 to 1 each, weighted so that ordinary music fills the whole picture.
///
/// A real FFT of 512 points: the sound goes in as 256 complex numbers and is taken apart afterwards.
pub struct Bands {
    /// Hann, with everything in it that would have to be multiplied later
    window: Box<[f32; SIZE]>,
    /// e^(-2πi k / 512)
    turn: Box<[Frame; SIZE * 3 / 4]>,
    z: Box<[Frame; HALF]>,
    spare: Box<[Frame; HALF]>,
    power: Box<[f32; HALF + 1]>,
    /// Where a region begins: line of the spectrum and the way to the next one
    edges: [(usize, f32); REGIONS + 1],
    /// Height of the regions at a mean square of 1
    lift: [f32; REGIONS],
    now: [f32; REGIONS],
}
impl Bands {
    /// Decibels from the bottom of the picture to the top
    const RANGE: f32 = 42.0;

    pub fn new(rate: f32) -> Self {
        // A mean square of 1 becomes a sum of 1 over all lines. Three halves: of the window, for two sides, for taking apart
        let scale = libm::sqrt(2.0 / 0.375) / SIZE as f64 / 8.0;
        let hz = |i: usize| 50.0 * libm::powf(320.0, i as f32 / REGIONS as f32);
        let line = |hz: f32| (hz * SIZE as f32 / rate).clamp(0.0, HALF as f32);
        Bands {
            window: table(|n| (scale * (1.0 - libm::cos(TAU * n as f64 / SIZE as f64))) as f32),
            turn: table(|k| {
                let (sin, cos) = libm::sincos(TAU * k as f64 / SIZE as f64);
                [cos as f32, -sin as f32]
            }),
            z: table(|_| [0.0; 2]),
            spare: table(|_| [0.0; 2]),
            power: table(|_| 0.0),
            edges: core::array::from_fn(|i| {
                let at = line(hz(i));
                let k = (at as usize).min(HALF - 1);
                (k, at - k as f32)
            }),
            lift: core::array::from_fn(|i| {
                let octaves = |from: f32| libm::log2f(hz(i) / from).max(0.0);
                // Music gets weaker towards the top. The lowest regions share a line and all show what is in it.
                let tilt = 2.0 * octaves(100.0) + 3.0 * octaves(4000.0);
                let narrow = DB * libm::log2f(0.6 / (line(hz(i + 1)) - line(hz(i))).clamp(0.05, 0.6));
                1.0 + (6.0 + tilt + narrow) / Self::RANGE
            }),
            now: [0.0; REGIONS],
        }
    }
    /// `x`: the newest 512 frames. 59,000 cycles on ARM11 and 14 KB of memory to fetch: 0.3 ms on an old 3DS (estimated)
    pub fn run(&mut self, x: &[Frame], ms: u32, out: &mut [f32; REGIONS]) {
        self.spectrum(&x[x.len().saturating_sub(SIZE)..]);
        // 95 % of the way up in 30 ms, down in 300 ms
        let [up, down] = [10.0, 100.0].map(|t| 1.0 - libm::expf(ms as f32 / -t));
        for (i, now) in self.now.iter_mut().enumerate() {
            let goal = (self.lift[i] + log2(area(&self.power, self.edges[i], self.edges[i + 1])) * (DB / Self::RANGE))
                .clamp(0.0, 1.0);
            *now += (goal - *now) * if goal > *now { up } else { down };
            if goal == 0.0 && *now < 0.005 {
                *now = 0.0;
            }
        }
        *out = self.now;
    }
    /// The mean square in every line of the spectrum of both sides together. Where they cancel each other the second one is
    /// turned over: loud music with an empty picture is wrong.
    fn spectrum(&mut self, x: &[Frame]) {
        let (mut sum, mut like, mut all) = ([0.0; 2], 0.0, 0.0);
        for [l, r] in x {
            sum = [sum[0] + l, sum[1] + r];
            (like, all) = (like + l * r, all + l * l + r * r);
        }
        let side = if like < all * -0.25 { -1.0 } else { 1.0 };
        let mean = (sum[0] + sum[1] * side) / x.len().max(1) as f32;
        self.z.fill([0.0; 2]);
        for ((z, [a, b]), [u, v]) in self.z.iter_mut().zip(x.as_chunks().0).zip(self.window.as_chunks().0) {
            *z = [(a[0] + a[1] * side - mean) * u, (b[0] + b[1] * side - mean) * v];
        }
        // Four rounds of radix 4, from one buffer to the other and back (Stockham: the order comes out right)
        for run in [1, 4, 16, 64] {
            let (ab, cd) = self.z.split_at(HALF / 2);
            let ((a, b), (c, d)) = (ab.split_at(HALF / 4), cd.split_at(HALF / 4));
            for (n, to) in self.spare.chunks_exact_mut(4 * run).enumerate() {
                let from = n * run..(n + 1) * run;
                let turn = [1, 2, 3].map(|m| self.turn[m * 2 * n * run]);
                let (a, b, c, d) = (&a[from.clone()], &b[from.clone()], &c[from.clone()], &d[from]);
                let (to0, to) = to.split_at_mut(run);
                let (to1, to) = to.split_at_mut(run);
                let (to2, to3) = to.split_at_mut(run);
                for i in 0..run {
                    let (a, b, c, d) = (a[i], b[i], c[i], d[i]);
                    let (sum, dif) = ([a[0] + c[0], a[1] + c[1]], [a[0] - c[0], a[1] - c[1]]);
                    let (also, turned) = ([b[0] + d[0], b[1] + d[1]], [b[1] - d[1], d[0] - b[0]]);
                    to0[i] = [sum[0] + also[0], sum[1] + also[1]];
                    to1[i] = times([dif[0] + turned[0], dif[1] + turned[1]], turn[0]);
                    to2[i] = times([sum[0] - also[0], sum[1] - also[1]], turn[1]);
                    to3[i] = times([dif[0] - turned[0], dif[1] - turned[1]], turn[2]);
                }
            }
            swap(&mut self.z, &mut self.spare);
        }
        // The even and the odd frames went in as one complex number: take them apart and join them
        let [re, im] = self.z[0];
        self.power[0] = 2.0 * (re + im) * (re + im);
        self.power[HALF] = 2.0 * (re - im) * (re - im);
        for k in 1..=HALF / 2 {
            let (a, b) = (self.z[k], self.z[HALF - k]);
            let even = [a[0] + b[0], a[1] - b[1]];
            let odd = times([a[1] + b[1], b[0] - a[0]], self.turn[k]);
            let both = even[0] * even[0] + even[1] * even[1] + odd[0] * odd[0] + odd[1] * odd[1];
            let cross = 2.0 * (even[0] * odd[0] + even[1] * odd[1]);
            self.power[k] = both + cross;
            self.power[HALF - k] = both - cross;
        }
    }
}
fn times(a: Frame, b: Frame) -> Frame {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}
/// A table on the heap that is never on the stack
fn table<T, const N: usize>(f: impl FnMut(usize) -> T) -> Box<[T; N]> {
    let v: Vec<T> = (0..N).map(f).collect();
    v.try_into().ok().expect("N of them")
}
/// The power between two places of the spectrum, with straight lines from line to line
fn area(p: &[f32; HALF + 1], from: (usize, f32), to: (usize, f32)) -> f32 {
    let part = |(k, u): (usize, f32)| u * (p[k] + (p[k + 1] - p[k]) * u * 0.5);
    let whole: f32 = p[from.0 + 1..=to.0].iter().sum();
    whole + (p[from.0] - p[to.0]) * 0.5 + part(to) - part(from)
}
/// Decibels in a doubling of the power
const DB: f32 = 3.010_3;
/// To 0.01, without a call. 0 gives -99.
fn log2(v: f32) -> f32 {
    let bits = v.max(1e-30).to_bits();
    let m = f32::from_bits(bits & 0x7F_FFFF | 0x3F80_0000);
    (bits >> 23) as f32 - 127.0 + (2.0 - m / 3.0) * m - 5.0 / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine(hz: f32, level: f32, rate: f32, from: usize) -> Vec<Frame> {
        (from..from + SIZE).map(|i| [level * (TAU * (hz / rate * i as f32).fract()).sin(); 2]).collect()
    }
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as i32 as f32 / 2_147_483_648.0
    }

    #[test]
    fn like_the_slow_way() {
        let mut b = Bands::new(32_728.5);
        let mut seed = 1;
        for n in [SIZE, 300, 2] {
            let x: Vec<Frame> = (0..n).map(|_| [noise(&mut seed), noise(&mut seed)]).collect();
            b.spectrum(&x);
            let mono: Vec<f64> = x.iter().map(|f| (f[0] + f[1]) as f64 / 2.0).collect();
            let mean = mono.iter().sum::<f64>() / n as f64;
            let mut sum = 0.0;
            for k in 0..=HALF {
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in mono.iter().enumerate() {
                    let v = (v - mean) * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / SIZE as f64).cos());
                    let (s, c) = (std::f64::consts::TAU * (k * i % SIZE) as f64 / SIZE as f64).sin_cos();
                    (re, im) = (re + v * c, im - v * s);
                }
                let sides = if k == 0 || k == HALF { 1.0 } else { 2.0 };
                let want = (re * re + im * im) * sides / 0.375 / (SIZE * SIZE) as f64;
                assert!((b.power[k] as f64 - want).abs() < 1e-7, "{n} {k}: {} {want}", b.power[k]);
                sum += want;
            }
            assert!(n != SIZE || (sum - 1.0 / 6.0).abs() < 0.03, "{sum}");
        }
    }
    #[test]
    fn logarithm() {
        for i in 0..2000 {
            let v = 1e-9 * 1.02f32.powi(i);
            assert!((log2(v) - v.log2()).abs() < 0.011, "{v}");
        }
        assert!(log2(0.0) < -99.0 && log2(-1.0) < -99.0 && log2(f32::NAN) < -99.0);
    }
    #[test]
    fn a_tone_stands_where_it_belongs() {
        for rate in [32_728.5, 47_605.0] {
            for i in 0..REGIONS {
                let hz = 50.0 * 320f32.powf((i as f32 + 0.5) / REGIONS as f32);
                let (mut b, mut out) = (Bands::new(rate), [0.0; REGIONS]);
                (0..40).for_each(|n| b.run(&sine(hz, 0.05, rate, n * 531), 16, &mut out));
                let top = (0..REGIONS).max_by(|&a, &b| out[a].total_cmp(&out[b])).unwrap();
                // below 300 Hz the lines are wider than the regions
                assert!(top.abs_diff(i) <= if hz > 300.0 { 0 } else { 4 }, "{rate} {hz}: {top} {out:?}");
                assert!((0..REGIONS).all(|k| hz < 700.0 || k.abs_diff(i) < 4 || out[k] < 0.02), "{hz} {out:?}");
            }
        }
    }
    /// Noise that is distributed like popular records and as loud: about the same height everywhere
    #[test]
    fn music_fills_the_picture() {
        for rate in [32_728.5, 47_605.0] {
            let song = song(rate, 60 * 540);
            let (mut b, mut out) = (Bands::new(rate), [0.0; REGIONS]);
            let (mut mean, mut most) = ([0.0; REGIONS], [0f32; REGIONS]);
            for i in 1..=60 {
                b.run(&song[..i * 540], 16, &mut out);
                if i > 10 {
                    (0..REGIONS).for_each(|k| (mean[k], most[k]) = (mean[k] + out[k] / 50.0, most[k].max(out[k])));
                }
            }
            println!("{rate}\nmean {mean:.2?}\nmost {most:.2?}");
            assert!(mean.iter().all(|m| (0.5..0.85).contains(m)) && most.iter().all(|m| *m < 1.0));
        }
    }
    /// Octaves from 31 Hz on weaker by 12, 1, 0, 2, 4, 6, 8, 10, 15, 24 dB, -10 dB in all
    fn song(rate: f32, n: usize) -> Vec<Frame> {
        const OCTAVES: [f32; 10] = [-12.0, -1.0, 0.0, -2.0, -4.0, -6.0, -8.0, -10.0, -15.0, -24.0];
        let mut seed = 7;
        let mut x = vec![[0.0; 2]; n];
        for (i, db) in OCTAVES.iter().enumerate() {
            // Forty tones to the octave with phases by chance
            for _ in 0..40 {
                let hz = 31.25 * 2f32.powf(i as f32 + noise(&mut seed) * 0.5);
                let (phase, level) = (noise(&mut seed), 0.0388 * 10f32.powf(db / 20.0));
                x.iter_mut().enumerate().for_each(|(i, f)| {
                    let v = level * (TAU * (hz as f64 / rate as f64 * i as f64 + phase as f64).fract() as f32).sin();
                    *f = [f[0] + v, f[1] + v];
                });
            }
        }
        x
    }
    /// Records with one side upside down: both sides together are silence, the picture is not.
    #[test]
    fn sides_that_cancel_are_seen() {
        let rate = 32_728.5;
        let seen = |x: Vec<Frame>| {
            let mut out = [0.0; REGIONS];
            Bands::new(rate).run(&x, 9999, &mut out);
            out
        };
        let (middle, wide) = (sine(200.0, 0.2, rate, 0), sine(3000.0, 0.2, rate, 0));
        assert_eq!(seen(wide.iter().map(|f| [f[0], -f[1]]).collect()), seen(wide.clone()));
        // but not at the price of what is in the middle
        let both = seen(middle.iter().zip(&wide).map(|(m, w)| [m[0] + w[0], m[1] - w[1]]).collect());
        assert!(seen(middle).iter().zip(both).all(|(m, b)| (m - b).abs() < 0.02));
    }
    #[test]
    fn calm() {
        let rate = 32_728.5;
        let (mut b, mut out) = (Bands::new(rate), [0.5; REGIONS]);
        Bands::new(8000.0).run(&[], 16, &mut out);
        assert_eq!(out, [0.0; REGIONS]);
        // nothing, a constant, the last bit: no movement at all
        for x in [vec![], vec![[0.0; 2]; SIZE], vec![[0.7; 2]; SIZE], sine(1000.0, 1.0 / 32768.0, rate, 0)] {
            b.run(&x, 16, &mut out);
            assert_eq!(out, [0.0; REGIONS]);
        }
        // a steady tone stands still, a deep one nearly
        for (hz, range) in [(60.0, 0.06), (100.0, 0.04), (1000.0, 0.01), (9000.0, 0.01)] {
            let (mut low, mut high) = ([1f32; REGIONS], [0f32; REGIONS]);
            for n in 0..100 {
                b.run(&sine(hz, 0.3, rate, n * 541), 16, &mut out);
                if n > 40 {
                    (0..REGIONS).for_each(|k| (low[k], high[k]) = (low[k].min(out[k]), high[k].max(out[k])));
                }
            }
            for k in 0..REGIONS {
                assert!(high[k] < 0.3 || high[k] - low[k] < range, "{hz} {k}: {} to {}", low[k], high[k]);
            }
        }
    }
    #[test]
    fn up_fast_down_slowly_at_any_pace() {
        for ms in [4, 8, 16, 33] {
            let mut b = Bands::new(32_728.5);
            let (mut out, mut steady) = ([0.0; REGIONS], [0.0; REGIONS]);
            Bands::new(32_728.5).run(&sine(1000.0, 0.1, 32_728.5, 0), 9999, &mut steady);
            let top = steady.iter().copied().fold(0.0, f32::max);
            let at = steady.iter().position(|v| *v == top).unwrap();
            (0..(32 / ms).max(1)).for_each(|_| b.run(&sine(1000.0, 0.1, 32_728.5, 0), ms, &mut out));
            assert!((0.94..=1.0).contains(&(out[at] / top)), "{ms} {}", out[at] / top);
            (0..100 / ms).for_each(|_| b.run(&[], ms, &mut out));
            assert!((0.35..0.42).contains(&(out[at] / top)), "{ms} {}", out[at] / top);
            (0..500 / ms).for_each(|_| b.run(&[], ms, &mut out));
            assert_eq!(out, [0.0; REGIONS]);
        }
    }

    #[test]
    fn needle_swings_like_a_vu_meter() {
        let loud = vec![[0.25f32, 0.0]; 512].iter().map(|f| [f[0] / 2f32.sqrt(), 0.0]).collect::<Vec<Frame>>();
        let goal = 1.0 - 12.04 / 48.0;
        for ms in [1, 5, 16] {
            let mut n = Needle::default();
            let mut way = vec![];
            while way.len() < 1000 / ms {
                n.run(&loud, ms as u32);
                way.push(n.now[0]);
                assert_eq!((n.now[1], n.peak[1]), (0.0, 0.0));
            }
            let arrived = way.iter().position(|v| *v > 0.99 * goal).unwrap() * ms;
            let most = way.iter().copied().fold(0.0, f32::max) / goal;
            assert!((250..330).contains(&arrived), "{arrived} ms");
            assert!((1.005..1.025).contains(&most), "{most}");
            assert!((way[999 / ms - 1] - goal).abs() < 0.002);
            (0..1000 / ms).for_each(|_| n.run(&loud, ms as u32));
            // the peak stays, then sinks; the needle comes to rest at 0
            let peak = n.peak[0];
            assert!((peak - goal).abs() < 0.002);
            (0..750 / ms).for_each(|_| n.run(&[[0.0; 2]; 64], ms as u32));
            assert!(n.peak[0] == peak && n.now[0] < 0.05, "{n:?}");
            (0..400 / ms).for_each(|_| n.run(&[], ms as u32));
            assert!((0.25..0.4).contains(&(peak - n.peak[0])), "{n:?}");
            (0..1000 / ms).for_each(|_| n.run(&[], ms as u32));
            assert_eq!((n.now, n.peak), ([0.0; 2], [0.0; 2]));
        }
        let mut n = Needle::default();
        n.run(&[[9.0, f32::NAN]; 9], u32::MAX);
        n.run(&[[9.0, f32::NAN]; 9], u32::MAX);
        assert!(n.now[0] == 1.0 && (0.0..=1.0).contains(&n.now[1]));
    }
}
