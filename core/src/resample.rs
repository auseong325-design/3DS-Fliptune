// SPDX-License-Identifier: MIT
//! Rate conversion that keeps everything a listener can hear and folds nothing back into it.
//! The ratio is a small fraction (error below 0.011 %, a fifth of a cent), so each phase has its own exact filter.
use alloc::{vec, vec::Vec};

pub struct Resampler {
    up: usize,
    down: usize,
    taps: usize,
    coef: Vec<f32>,
    hist: Vec<[f32; 2]>,
    fill: usize,
    phase: usize,
    skip: usize,
    rnd: u32,
    pub pass: f64,
    pub stop: f64,
}

/// Best p/q near x with p no larger than `max`.
pub fn fraction(x: f64, max: u32) -> (u32, u32) {
    let (mut best, mut err) = ((1, 1), f64::MAX);
    for p in 1..=max {
        let q = libm::round(p as f64 / x).max(1.0);
        let e = (p as f64 / q / x - 1.0).abs();
        if e < err * 0.999 {
            err = e;
            best = (p, q as u32);
            if e < 1.1e-4 {
                break;
            }
        }
    }
    best
}
fn bessel(x: f64) -> f64 {
    let (mut s, mut t, mut k) = (1.0, 1.0, 1.0);
    while t > 1e-12 * s {
        t *= (x / (2.0 * k)) * (x / (2.0 * k));
        s += t;
        k += 1.0
    }
    s
}

impl Resampler {
    pub fn new(from: f64, to: f64) -> Resampler {
        let (up, down) = fraction(to / from, 160);
        let (up, down) = (up as usize, down as usize);
        let low = if from < to { from } else { to };
        let pass = if low > 40_000.0 { 20_000.0 } else { low * 0.4583 };
        let stop = low - pass; // what still folds back lands above `pass`
        let att = 84.0;
        let beta = 0.1102 * (att - 8.7);
        let taps = ((libm::ceil((att - 7.95) / (14.36 * (stop - pass) / from)) as usize + 4) & !3).clamp(16, 256);
        let fc = (pass + stop) / 2.0 / from;
        let half = taps as f64 / 2.0;
        let i0 = bessel(beta);
        let mut coef = vec![0.0f32; taps * up];
        for p in 0..up {
            let mut sum = 0.0;
            let mut row = vec![0.0f64; taps];
            for (k, r) in row.iter_mut().enumerate() {
                let t = k as f64 - (half - 1.0) - p as f64 / up as f64;
                let x = t / half;
                let w = if x.abs() < 1.0 { bessel(beta * libm::sqrt(1.0 - x * x)) / i0 } else { 0.0 };
                let a = core::f64::consts::PI * 2.0 * fc * t;
                *r = 2.0 * fc * w * if a.abs() < 1e-9 { 1.0 } else { libm::sin(a) / a };
                sum += *r;
            }
            for (k, r) in row.iter().enumerate() {
                coef[p * taps + k] = (r / sum) as f32
            }
        }
        Resampler {
            up,
            down,
            taps,
            coef,
            hist: vec![[0.0; 2]; taps + 1024],
            fill: taps - 1,
            phase: 0,
            skip: 0,
            rnd: 0x1234_5678,
            pass,
            stop,
        }
    }
    pub fn taps(&self) -> usize {
        self.taps
    }
    /// How many frames of the source make one of ours.
    pub fn ratio(&self) -> f64 {
        self.down as f64 / self.up as f64
    }
    /// Takes left-justified 32-bit pairs, gives 16-bit pairs with triangular dither. Returns (frames used, frames made).
    pub fn run(&mut self, src: &[i32], dst: &mut [i16], gain: f32) -> (usize, usize) {
        let (mut used, mut made) = (0, 0);
        let n = src.len() / 2;
        let cap = dst.len() / 2;
        let g = gain / 65536.0;
        loop {
            while made < cap && self.fill >= self.taps + self.skip {
                let h = &self.hist[self.skip..self.skip + self.taps];
                let c = &self.coef[self.phase * self.taps..(self.phase + 1) * self.taps];
                let (l, r) = fir(h, c);
                dst[made * 2] = self.round(l * g);
                dst[made * 2 + 1] = self.round(r * g);
                made += 1;
                self.phase += self.down;
                self.skip += self.phase / self.up;
                self.phase %= self.up;
            }
            if made == cap || used == n {
                break;
            }
            // move what is still needed to the front, then top up
            let gone = self.skip.min(self.fill);
            self.hist.copy_within(gone..self.fill, 0);
            self.fill -= gone;
            self.skip -= gone;
            let take = (self.hist.len() - self.fill).min(n - used);
            for (h, s) in self.hist[self.fill..self.fill + take].iter_mut().zip(src[used * 2..].chunks_exact(2)) {
                *h = [s[0] as f32, s[1] as f32]
            }
            self.fill += take;
            used += take;
        }
        (used, made)
    }
    fn round(&mut self, v: f32) -> i16 {
        self.rnd = self.rnd.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let d = ((self.rnd >> 16) as i32 - (self.rnd & 0xFFFF) as i32) as f32 / 65536.0;
        let x = v + d;
        (if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i16 // `as` clamps at both ends
    }
}
#[inline]
fn fir(h: &[[f32; 2]], c: &[f32]) -> (f32, f32) {
    let (mut l, mut r) = (0.0f32, 0.0f32);
    for (h, c) in h.chunks_exact(4).zip(c.chunks_exact(4)) {
        l += h[0][0] * c[0] + h[1][0] * c[1] + h[2][0] * c[2] + h[3][0] * c[3];
        r += h[0][1] * c[0] + h[1][1] * c[1] + h[2][1] * c[2] + h[3][1] * c[3];
    }
    (l, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tone::Tone, CSND_RATE, NDSP_RATE, TAU};
    fn pass(from: f64, to: f64, f: f64, chunk: usize) -> (Vec<i16>, f64) {
        let mut r = Resampler::new(from, to);
        let mut t = Tone::new(f, from);
        let n = (from * 0.6) as usize;
        let src: Vec<i32> = (0..n)
            .flat_map(|_| {
                let v = (t.next() * 0.5 * 2147483647.0) as i32;
                [v, v / 2]
            })
            .collect();
        let mut out = vec![];
        let mut at = 0;
        let mut buf = vec![0i16; chunk * 2];
        loop {
            let end = (at + 1152 * 2).min(src.len());
            let (u, m) = r.run(&src[at..end], &mut buf, 1.0);
            at += u * 2;
            out.extend_from_slice(&buf[..m * 2]);
            if at == src.len() && m < chunk {
                break;
            }
        }
        (out, from / r.ratio())
    }
    fn level(x: &[i16], ch: usize, f: f64, rate: f64) -> f64 {
        let v: Vec<f64> = x.chunks_exact(2).skip(2000).map(|p| p[ch] as f64).collect();
        let n = v.len() as f64;
        let (mut a, mut b, mut w) = (0.0, 0.0, 0.0);
        for (i, s) in v.iter().enumerate() {
            let h = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
            let p = TAU * f * i as f64 / rate;
            a += s * h * p.cos();
            b += s * h * p.sin();
            w += h
        }
        20.0 * (2.0 * (a * a + b * b).sqrt() / w / 16383.5).log10()
    }
    #[test]
    fn ratios() {
        for (f, t) in [
            (44100.0, NDSP_RATE),
            (48000.0, NDSP_RATE),
            (96000.0, NDSP_RATE),
            (44100.0, CSND_RATE),
            (48000.0, CSND_RATE),
            (96000.0, CSND_RATE),
            (22050.0, NDSP_RATE),
            (32000.0, NDSP_RATE),
        ] {
            let r = Resampler::new(f, t);
            let e = f / r.ratio() / t - 1.0;
            println!(
                "{f} -> {t:.0}: {}/{} taps {} error {:.1} ppm pass {:.0} stop {:.0}",
                r.up,
                r.down,
                r.taps,
                e * 1e6,
                r.pass,
                r.stop
            );
            assert!(e.abs() < 1.2e-4)
        }
    }
    #[test]
    fn flat_in_band() {
        for (from, to) in [(44100.0, NDSP_RATE), (96000.0, NDSP_RATE), (44100.0, CSND_RATE)] {
            for f in [100.0, 1000.0, 8000.0, 14000.0, 14900.0] {
                let (o, rate) = pass(from, to, f, 512);
                let l = level(&o, 0, f, rate);
                assert!(l.abs() < 0.05, "{from}->{to} {f}: {l} dB");
                let r = level(&o, 1, f, rate);
                assert!((r + 6.02).abs() < 0.06, "right {r}")
            }
        }
    }
    #[test]
    fn nothing_folds_into_hearing() {
        // the design asks for a flat 15 kHz; whatever folds must land above it or be gone
        for (from, f) in
            [(44100.0, 18000.0), (44100.0, 20000.0), (96000.0, 19000.0), (96000.0, 30000.0), (96000.0, 40000.0)]
        {
            let (o, rate) = pass(from, NDSP_RATE, f, 512);
            let folded = (f - rate * (f / rate).round()).abs();
            let l = level(&o, 0, folded, rate);
            assert!(l < -78.0, "{from} {f} -> {folded}: {l} dB")
        }
    }
    #[test]
    fn chunks_do_not_matter() {
        let a = pass(44100.0, NDSP_RATE, 997.0, 512).0;
        let b = pass(44100.0, NDSP_RATE, 997.0, 77).0;
        let n = a.len().min(b.len());
        assert!(n > 30000);
        assert_eq!(a[..n], b[..n])
    }
    #[test]
    fn loud_is_clamped() {
        let mut r = Resampler::new(48000.0, NDSP_RATE);
        let src = vec![i32::MAX; 4000];
        let mut d = vec![0i16; 2000];
        let (_, m) = r.run(&src, &mut d, 1.4);
        assert_eq!(d[m * 2 - 1], i16::MAX)
    }
}
