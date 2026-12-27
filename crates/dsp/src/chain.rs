// SPDX-License-Identifier: MIT
//! The last steps before the ear: loudness, fades, a soft ceiling, 16 bits.
use crate::Frame;

/// Decibels to a factor
pub fn gain(db: f32) -> f32 {
    libm::expf(db * (core::f32::consts::LN_10 / 20.0))
}

/// A volume that slides instead of jumping. 0 is silence, 1 as it is.
#[derive(Clone, Copy, Debug)]
pub struct Slide {
    pub now: f32,
    pub to: f32,
    /// Change for every frame
    pub step: f32,
    /// The part of the change that grows with `now`: equal steps in decibels
    grow: f32,
    /// `now` in full: a step of a fade over minutes is smaller than the last digit of `now`.
    exact: f64,
    /// Frames to go
    left: u32,
}
impl Slide {
    /// Up to about 50 ms a fade is a straight line, longer ones go down in decibels.
    const SHORT: u32 = 2048;
    /// Decibels never reach silence, so long fades run towards 60 dB below zero loudness and meet 0 without a jump.
    const FLOOR: f32 = 0.001;

    pub const fn at(v: f32) -> Self {
        Slide { now: v, to: v, step: 0.0, grow: 0.0, exact: v as f64, left: 0 }
    }
    /// Reach `to` after `frames` frames.
    pub fn go(&mut self, to: f32, frames: u32) {
        let from = self.now;
        *self = Slide::at(to.max(0.0));
        if frames == 0 || from == self.to {
            return;
        }
        (self.now, self.exact, self.left) = (from, from as f64, frames);
        if frames <= Self::SHORT {
            self.step = (self.to - from) / frames as f32;
        } else {
            let ratio = (self.to + Self::FLOOR) / (from + Self::FLOOR);
            self.grow = libm::expm1f(libm::logf(ratio) / frames as f32);
            self.step = self.grow * Self::FLOOR;
        }
    }
    pub fn still(&self) -> bool {
        self.now == self.to
    }
    pub fn run(&mut self, x: &mut [Frame]) {
        let (sliding, rest) = x.split_at_mut(x.len().min(self.left as usize));
        let (step, grow) = (self.step as f64, self.grow as f64);
        for f in sliding.iter_mut() {
            let now = self.exact as f32;
            *f = [f[0] * now, f[1] * now];
            self.exact += step + self.exact * grow;
        }
        self.left -= sliding.len() as u32;
        self.now = if self.left == 0 { self.to } else { self.exact as f32 };
        if self.now == 0.0 {
            rest.fill([0.0; 2]);
        } else if self.now != 1.0 {
            rest.iter_mut().for_each(|f| *f = [f[0] * self.now, f[1] * self.now]);
        }
    }
}

/// Volume of the player, 0 to 30 steps, on a curve where every step sounds alike. 30 is 1.0.
pub fn volume(step: u8) -> f32 {
    match step {
        0 => 0.0,
        1..=29 => gain((step as f32 - 30.0) * (48.0 / 29.0)),
        _ => 1.0,
    }
}

/// To 16 bits, once and at the very end. Triangular noise of one step keeps quiet passages clean; sound that already is
/// 16 bits at full volume passes untouched. What is louder than full scale is bent over from -1 dB on instead of being cut.
pub struct Finish {
    /// The last random word: the noise is the difference of two, which puts it where the ear is least sensitive
    random: u32,
    /// Frames until the noise is gone, counted while the sound is silent
    noise: u32,
}
/// -1 dB
const KNEE: f32 = 0.891_250_9;
/// Sound as whole numbers with 16 bits before and 16 behind the point
const ONE: f32 = 2_147_483_648.0;
impl Finish {
    /// The noise stays for a moment after the last sound, then fades: 0.37 s in all at 32.7 kHz
    const HOLD: u32 = 4096;
    const FADE: u32 = 8192;

    pub fn new() -> Self {
        Finish { random: 0x9E37_79B9, noise: 0 }
    }
    /// `out` is as long as `x`.
    pub fn run(&mut self, x: &[Frame], out: &mut [[i16; 2]]) {
        let whole = x.iter().flatten().all(|&v| is_16_bit(v));
        if whole && (self.noise == 0 || x.iter().flatten().any(|&v| v != 0.0)) {
            self.noise = 0;
            for (o, f) in out.iter_mut().zip(x) {
                *o = f.map(|v| (v * 32768.0) as i16);
            }
            return;
        }
        let level = (self.noise * 256 / Self::FADE).min(256) as i32;
        let (mut last, mut seen) = (self.random, 0);
        for (o, f) in out.iter_mut().zip(x) {
            // xorshift32: one word is good for both sides
            let mut r = last;
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            let noise = [(r & 0xFFFF) as i32 - (last & 0xFFFF) as i32, (r >> 16) as i32 - (last >> 16) as i32];
            last = r;
            let mut v = f.map(|v| (v * ONE) as i32);
            if v.iter().any(|v| v.unsigned_abs() > (KNEE * ONE) as u32) {
                v = f.map(|v| (bend(v) * ONE) as i32);
            }
            for i in 0..2 {
                seen |= v[i] ^ (v[i] >> 31);
                o[i] = (v[i].saturating_add(((noise[i] * level) >> 8) + 0x8000) >> 16) as i16;
            }
        }
        self.random = last;
        // Less than a sixteenth of a step is silence.
        self.noise = if seen >= 0x1000 { Self::HOLD + Self::FADE } else { self.noise.saturating_sub(x.len() as u32) };
    }
}
impl Default for Finish {
    fn default() -> Self {
        Self::new()
    }
}
fn is_16_bit(v: f32) -> bool {
    let s = v * 32768.0;
    (-32768.0..=32767.0).contains(&s) && s as i32 as f32 == s
}
/// The usual fraction for tanh: starts at the knee with slope 1 and arrives at full scale with slope 0, at +1.7 dB.
fn bend(v: f32) -> f32 {
    if v.abs() > KNEE {
        let u = ((v.abs() - KNEE) / (1.0 - KNEE)).min(3.0);
        (KNEE + (1.0 - KNEE) * u * (27.0 + u * u) / (27.0 + 9.0 * u * u)).copysign(v)
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slid(from: f32, to: f32, frames: u32) -> Vec<f32> {
        let mut s = Slide::at(from);
        s.go(to, frames);
        let mut x = vec![[1.0, -1.0]; frames as usize + 300];
        for x in x.chunks_mut(77) {
            s.run(x);
        }
        assert!(s.still() && x.iter().all(|f| f[0] == -f[1]));
        x.iter().map(|f| f[0]).collect()
    }
    fn finish(f: &mut Finish, x: &[Frame]) -> Vec<[i16; 2]> {
        let mut out = vec![[99; 2]; x.len()];
        x.chunks(160).zip(out.chunks_mut(160)).for_each(|(x, out)| f.run(x, out));
        out
    }

    #[test]
    fn slides_arrive() {
        for (a, b) in [(0.0, 1.0), (1.0, 0.0), (0.2, 0.9), (1.0, 0.03), (0.5, 0.5)] {
            for n in [0, 1, 2, 393, 2048, 2049, 30_000, 330_000] {
                let x = slid(a, b, n);
                assert!(x[n as usize..].iter().all(|v| *v == b), "{a} {b} {n}");
                assert!(n == 0 || x[0] == a);
                let fair = if n <= 2048 { 1.0 / n.max(1) as f32 + 1e-4 } else { 0.004 };
                assert!(x.windows(2).all(|w| (w[1] - w[0]).abs() <= fair), "{a} {b} {n}");
            }
        }
    }
    #[test]
    fn long_slides_are_even_in_decibels() {
        let x = slid(1.0, 0.0, 100_000);
        // 60 dB to go: half of them in half of the time, and silence without a jump at the end
        assert!((x[25_000] / gain(-15.0) - 1.0).abs() < 0.01 && (x[50_000] / gain(-30.0) - 1.0).abs() < 0.04);
        assert!(x[99_999] < 1e-6);
        let x = slid(0.25, 1.0, 100_000);
        assert!((x[50_000] - 0.5).abs() < 0.001);
    }
    /// An alarm that gets louder over ten minutes, and small changes over a long time: on the way all the time, no jump at the end
    #[test]
    fn minutes_long() {
        for (from, to, frames) in [(0.5f32, 1.0f32, 20_000_000), (1.0, 0.95, 2_900_000), (1.0, 0.0, 6_000_000)] {
            let (mut s, mut last) = (Slide::at(from), from);
            s.go(to, frames);
            let way = ((to + 0.001) as f64 / (from + 0.001) as f64).ln() / frames as f64;
            for n in (0..frames).step_by(500) {
                let mut x = [[1.0; 2]; 500];
                s.run(&mut x);
                let want = ((from + 0.001) as f64 * (way * n as f64).exp()) as f32 - 0.001;
                assert!((x[0][0] - want).abs() < 1e-5, "{from} {to} {n}: {} {want}", x[0][0]);
                assert!((x[0][0] - last).abs() < 1e-6 && (x[499][0] - x[0][0]).abs() < 0.001);
                last = s.now;
            }
            assert!(s.still() && (last - to).abs() < 1e-6);
        }
    }
    #[test]
    fn a_slide_can_turn_round() {
        let mut s = Slide::at(1.0);
        let mut last = 1.0;
        for (to, n) in [(0.0, 5000), (1.0, 393), (0.3, 9000), (0.0, 400), (-1.0, 400), (f32::NAN, 400), (1.0, 50_000)] {
            s.go(to, n);
            let mut x = [[1.0; 2]; 200];
            s.run(&mut x);
            for f in x {
                assert!((f[0] - last).abs() < 0.0035 && f[0] >= 0.0);
                last = f[0];
            }
        }
    }
    #[test]
    fn silence_is_plus_zero() {
        let mut x = [[-0.5, f32::NAN]; 4];
        Slide::at(0.0).run(&mut x);
        assert!(x.iter().flatten().all(|v| v.to_bits() == 0));
    }
    #[test]
    fn volume_steps_are_alike() {
        assert_eq!((volume(0), volume(30), volume(255)), (0.0, 1.0, 1.0));
        let db = |s: u8| 20.0 * volume(s).log10();
        assert!((db(1) + 48.0).abs() < 0.001);
        (1..30).for_each(|s| assert!((db(s + 1) - db(s) - 48.0 / 29.0).abs() < 0.001));
    }

    #[test]
    fn sixteen_bits_pass() {
        let x: Vec<Frame> = (-32768..=32767).map(|v| [v as f32 / 32768.0, -(v / 2) as f32 / 32768.0]).collect();
        let out = finish(&mut Finish::new(), &x);
        assert!(out.iter().zip(-32768..).all(|(o, v)| *o == [v as i16, -(v / 2) as i16]));
    }
    #[test]
    fn silence_stays_silent() {
        let mut f = Finish::new();
        let quiet = vec![[0.0, -0.0]; 40_000];
        assert!(finish(&mut f, &quiet).iter().flatten().all(|v| *v == 0));
        finish(&mut f, &[[0.1234567; 2]; 1000]);
        for rest in [0.0, 1e-9] {
            finish(&mut f, &[[0.1234567; 2]; 1000]);
            let out = finish(&mut f, &vec![[rest; 2]; 40_000]);
            let last = out.iter().rposition(|o| *o != [0; 2]).unwrap();
            assert!((4096..16_364).contains(&last), "{last}");
        }
    }
    /// The noise makes the mean right between two steps, and the error the same at every place between them.
    #[test]
    fn noise_is_what_it_should_be() {
        for part in 0..16 {
            let v = 100.0 + part as f64 / 16.0 + 0.01;
            let x = vec![[(v / 32768.0) as f32; 2]; 200_000];
            let mut f = Finish::new();
            finish(&mut f, &x[..160]);
            let out = finish(&mut f, &x);
            for side in 0..2 {
                let e: Vec<f64> = out.iter().map(|o| o[side] as f64 - v).collect();
                let mean = e.iter().sum::<f64>() / e.len() as f64;
                let power = e.iter().map(|e| e * e).sum::<f64>() / e.len() as f64;
                assert!(mean.abs() < 0.004 && (power - 0.25).abs() < 0.006, "{part} {side} {mean} {power}");
                assert!(e.iter().all(|e| e.abs() < 1.51));
                // less of it where the ear is keen, no pattern that comes back
                let like = |d: usize| e.iter().zip(&e[d..]).map(|(a, b)| a * b).sum::<f64>() / e.len() as f64 / 0.25;
                assert!((like(1) + 1.0 / 3.0).abs() < 0.03, "{}", like(1));
                assert!((2..50).all(|d| like(d).abs() < 0.015));
            }
            let both = out.iter().map(|o| (o[0] as f64 - v) * (o[1] as f64 - v)).sum::<f64>() / out.len() as f64;
            assert!(both.abs() < 0.004, "{both}");
        }
    }
    #[test]
    fn ceiling() {
        // untouched below -1 dB, then never falling, never a corner, never over the top
        let step = 1.0 / 65536.0;
        let v: Vec<f32> = (0..200_000).map(|i| 0.8 + i as f32 * step).collect();
        let y: Vec<f32> = v.iter().map(|&v| bend(v)).collect();
        let slope: Vec<f32> = y.windows(2).map(|w| (w[1] - w[0]) / step).collect();
        assert!(slope.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01));
        assert!(slope.iter().all(|s| (-0.005..1.005).contains(s)));
        assert!(y.iter().all(|y| *y <= 1.0) && bend(9.0) == 1.0 && bend(-9.0) == -1.0 && bend(-0.95) == -bend(0.95));
        assert!(20.0 * bend(1.0).log10() > -0.25);
        let mut f = Finish::new();
        for v in [3.0, 1.0, 1e30, f32::INFINITY] {
            let out = finish(&mut f, &[[v, -v]; 5000]);
            let top = if v == 1.0 { 31_900 } else { 32_766 };
            assert!(out.iter().all(|o| o[0] >= top && o[1] <= -top), "{v}");
        }
        assert!(finish(&mut f, &[[f32::NAN, 1.5]; 50]).iter().all(|o| o[0].abs() <= 1));
        // -1.1 dB: nothing but rounding and noise
        let v = gain(-1.1);
        assert!(finish(&mut f, &[[v; 2]; 5000]).iter().flatten().all(|o| (*o as f32 - v * 32768.0).abs() < 1.51));
    }
    /// A quiet sine keeps its shape below the last bit: no overtones above the noise.
    #[test]
    fn quiet_sine_is_clean() {
        let n = 1 << 16;
        let w = std::f64::consts::TAU * 1000.0 / n as f64;
        let x: Vec<Frame> = (0..n).map(|i| [((w * i as f64).sin() * 0.7 / 32768.0) as f32; 2]).collect();
        let mut f = Finish::new();
        finish(&mut f, &x[..160]);
        let out = finish(&mut f, &x);
        let level = |k: f64| {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, o) in out.iter().enumerate() {
                let p = w * k * i as f64;
                a += p.sin() * o[0] as f64;
                b += p.cos() * o[0] as f64;
            }
            (a * a + b * b).sqrt() * 2.0 / n as f64
        };
        assert!((level(1.0) - 0.7).abs() < 0.01, "{}", level(1.0));
        assert!((2..20).all(|k| level(k as f64) < 0.012));
    }
}
