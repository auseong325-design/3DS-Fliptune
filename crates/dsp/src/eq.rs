// SPDX-License-Identifier: MIT
//! Ten bands, an octave apart: 31 Hz to 16 kHz. Bands above the reach of the output do nothing.
//!
//! What is set is what is heard: every filter also moves its neighbours, so their gains are worked out such that the curve
//! goes through the values at the centres. The first and the last band are shelves, the others peaks.
use crate::{
    chain::{gain, Slide},
    kernel, Frame,
};
use core::f64::consts::{FRAC_1_SQRT_2, LN_10, PI, SQRT_2, TAU};
use core::slice::{from_mut, from_ref};

pub const BANDS: usize = 10;
pub const CENTRES: [f32; BANDS] = [31.25, 62.5, 125., 250., 500., 1000., 2000., 4000., 8000., 16000.];

pub const PRESETS: &[(&str, [f32; BANDS])] = &[
    ("끔", [0.0; BANDS]),
    ("저음", [4., 5., 4., 2., 0., 0., 0., 0., 0., 0.]),
    ("고음", [0., 0., 0., 0., 0., 0., 1., 3., 4., 4.]),
    ("목소리", [-6., -4., -2., 0., 1., 2., 3., 2., 0., -1.]),
    // The ear loses the low end first when it gets quiet.
    ("밤에 작게", [6., 5., 4., 2., 0., 0., 0., 0., 2., 2.]),
    // Small earphones: a little thin below, sharp around 4 kHz
    ("이어폰", [4., 3., 2., 0., -1., 0., 0., -2., 0., 2.]),
    // The speakers of the console give nothing below 500 Hz, they only rattle.
    ("스피커", [-12., -12., -8., -3., 2., 1., 0., 0., 0., 0.]),
];

pub struct Eq {
    rate: f32,
    db: [f32; BANDS],
    bands: [Band; BANDS],
    /// How many of them the output can play
    reach: usize,
    pre: Slide,
    /// Frames until the filters are what was asked for
    left: usize,
}
impl Eq {
    pub fn new(rate: f32) -> Self {
        let reach = CENTRES.iter().filter(|&&c| c < 0.45 * rate).count().max(2);
        let bands = core::array::from_fn(|i| {
            let c = design(i, reach, 0.0, rate);
            Band { gain: 0.0, now: c, to: c, step: [0.0; 5], inside: [[0.0; 2]; 2], on: false }
        });
        Eq { rate, db: [0.0; BANDS], bands, reach, pre: Slide::at(1.0), left: 0 }
    }
    /// Decibels, -12 to 12. The change is spread over 20 ms so that nothing clicks. All zero costs nothing.
    pub fn set(&mut self, db: &[f32; BANDS]) {
        let db = db.map(|v| if v.is_nan() { 0.0 } else { v.clamp(-12.0, 12.0) });
        if db == self.db {
            return;
        }
        self.db = db;
        self.left = (self.rate * 0.02) as usize;
        self.pre.go(headroom(&db[..self.reach]), self.left as u32);
        let gains = untangle(&db[..self.reach]);
        for (i, b) in self.bands[..self.reach].iter_mut().enumerate() {
            if b.gain != gains[i] {
                b.gain = gains[i];
                b.to = design(i, self.reach, b.gain, self.rate);
            }
            b.step = core::array::from_fn(|k| (b.to[k] - b.now[k]) / self.left as f32);
            b.on |= b.gain != 0.0;
        }
    }
    /// Nothing set, nothing sliding, nothing ringing: `run` leaves the sound alone.
    pub fn is_flat(&self) -> bool {
        self.pre.now == 1.0 && self.pre.still() && self.bands.iter().all(|b| !b.on)
    }
    /// 24 cycles for a filter and a frame on ARM11, 3 % of an old 3DS for all of them at 32.7 kHz; twice that while the
    /// values slide (estimated).
    pub fn run(&mut self, x: &mut [Frame]) {
        if self.is_flat() {
            return;
        }
        self.pre.run(x);
        let (sliding, steady) = x.split_at_mut(x.len().min(self.left));
        self.left -= sliding.len();
        for b in self.bands.iter_mut().filter(|b| b.on) {
            b.slide(sliding);
            if self.left == 0 {
                b.now = b.to;
                kernel::biquads(from_mut(&mut b.inside), from_ref(&b.now), steady);
                b.settle();
                b.on = b.gain != 0.0 || b.inside != [[0.0; 2]; 2];
            }
        }
    }
    /// Forgets the sound inside (after a jump).
    pub fn reset(&mut self) {
        self.left = 0;
        self.pre = Slide::at(self.pre.to);
        for b in &mut self.bands {
            (b.now, b.inside) = (b.to, [[0.0; 2]; 2]);
            b.on = b.gain != 0.0;
        }
    }
}

/// A filter of second order as `y = x + d`: only what it adds is computed, so a small gain adds little noise and none at all
/// is exact. It is the transposed direct form II with the sum of its two memories in place of the second one. That keeps the
/// low bands precise in single precision, where the plain form subtracts numbers that are nearly the same: its noise at 31 Hz
/// is 60 dB higher.
///
/// The coefficients [c, p, q, k, w] belong to this step, for each side:
///   d = s + c x,  y = x + d,  s' = s + t + p x - q d,  t' = t + k x - w d
/// With them the change from one filter to another goes in a straight line, over filters that are all stable.
struct Band {
    /// Decibels
    gain: f32,
    now: [f32; 5],
    to: [f32; 5],
    step: [f32; 5],
    /// s and t
    inside: [Frame; 2],
    on: bool,
}
impl Band {
    /// The same sum as in `kernel::biquads`, with coefficients that move from frame to frame
    fn slide(&mut self, x: &mut [Frame]) {
        // In pieces: within 40 frames the fastest filter falls from nearly nothing to numbers the console cannot do.
        for x in x.chunks_mut(32) {
            let ([mut s, mut t], [mut c, mut p, mut q, mut k, mut w]) = (self.inside, self.now);
            for x in x {
                for i in 0..2 {
                    let d = s[i] + x[i] * c;
                    s[i] = ((s[i] + t[i]) + x[i] * p) - d * q;
                    t[i] = (t[i] + x[i] * k) - d * w;
                    x[i] += d;
                }
                let [dc, dp, dq, dk, dw] = self.step;
                (c, p, q, k, w) = (c + dc, p + dp, q + dq, k + dk, w + dw);
            }
            (self.inside, self.now) = ([s, t], [c, p, q, k, w]);
            self.settle();
        }
    }
    /// Far below hearing is nothing: the console is slow with the tiniest numbers or cannot do them at all. What is no number
    /// ends here too. (By the exponent: 2^-33 to 2^33 stay.)
    fn settle(&mut self) {
        for v in self.inside.iter_mut().flatten() {
            if !(94..=160).contains(&(v.to_bits() << 1 >> 24)) {
                *v = 0.0;
            }
        }
    }
}

/// Louder bands would push loud music over full scale, so everything is turned down first. How much depends on what loud music
/// is made of: the share of each octave in its peaks, fitted to noise and beats with the spectrum of popular records, limited
/// to -8 dB. (By power alone the bass would count for more and the treble for next to nothing.) All bands alike count in full;
/// the highest one, a shelf, also stands for those out of reach. 1 dB is left to the soft ceiling at the end.
fn headroom(db: &[f32]) -> f32 {
    const SHARE: [f32; BANDS] = [0.05, 0.11, 0.14, 0.17, 0.18, 0.13, 0.08, 0.05, 0.06, 0.03];
    let more = |(i, share): (usize, f32)| share * (gain(2.0 * db[i.min(db.len() - 1)]) - 1.0);
    let power = 1.0 + SHARE.into_iter().enumerate().map(more).sum::<f32>();
    (gain(1.0) / libm::sqrtf(power)).min(1.0)
}

/// What the neighbours get of a filter's decibels, by their distance in octaves
const PEAK: [f32; BANDS] = [1.0, 0.249, 0.053, 0.013, 0.003, 0.0, 0.0, 0.0, 0.0, 0.0];
const SHELF: [f32; BANDS] = [0.787, 0.213, 0.018, 0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

/// The gains that make the sum of all filters go through `db`: a few rounds of giving every filter what is still missing.
fn untangle(db: &[f32]) -> [f32; BANDS] {
    let n = db.len();
    let part = |from: usize, to: usize| (if from == 0 || from == n - 1 { SHELF } else { PEAK })[from.abs_diff(to)];
    let mut g = [0.0; BANDS];
    for _ in 0..4 {
        for i in 0..n {
            let all: f32 = (0..n).map(|k| part(k, i) * g[k]).sum();
            g[i] += (db[i] - all) / part(i, i);
        }
    }
    // Not worth a filter
    g.map(|g| if g.abs() < 0.05 { 0.0 } else { g })
}

/// The filter of band `i` out of `n`, as `Band` wants it.
///
/// The poles are those of the analogue filter; the zeros are set so that the loudness is exactly the analogue one at 0 Hz, at
/// the centre and at the end of the range. The usual bilinear design squeezes the upper bands instead.
fn design(i: usize, n: usize, db: f32, rate: f32) -> [f32; 5] {
    const Q: f64 = 1.2;
    // Boosted peaks and lowered shelves have the tamer poles. The opposite is the same filter upside down.
    let peak = 0 < i && i < n - 1;
    let flip = (db > 0.0) != peak;
    let a = libm::exp((if peak { 1.0 } else { -1.0 }) * libm::fabs(db as f64) * (LN_10 / 40.0));
    let r = libm::sqrt(2.0 * a);
    // The middle of the filter, half an octave inside for the shelves; numerator and denominator over s², s, 1
    let (middle, num, den) = if peak {
        (1.0, [1.0, a / Q, 1.0], [1.0, 1.0 / (a * Q), 1.0])
    } else if i == 0 {
        (SQRT_2, [a, a * r, a * a], [a, r, 1.0])
    } else {
        (FRAC_1_SQRT_2, [a * a, a * r, a], [1.0, r, a])
    };
    let w = TAU * CENTRES[i] as f64 * middle / rate as f64;
    let power = |x: f64| {
        let of = |c: [f64; 3]| (c[2] - c[0] * x * x) * (c[2] - c[0] * x * x) + c[1] * c[1] * x * x;
        of(num) / of(den)
    };
    let fall = den[1] / (2.0 * den[0]);
    let e = libm::exp(-fall * w);
    let (a1, a2) = (-2.0 * e * libm::cos(libm::sqrt(den[2] / den[0] - fall * fall) * w), e * e);
    // Denominator and numerator at 0 Hz and at half the rate
    let (d0, d1) = (1.0 + a1 + a2, 1.0 - a1 + a2);
    let (n0, n1) = (d0 * libm::sqrt(power(0.0)), d1 * libm::sqrt(power(PI / w)));
    // Between them, with s = sin²(w/2) and c = 1 - s:  |b0 + b1/z + b2/z²|² = n0² c + n1² s - 16 b0 b2 s c
    let s = libm::sin(w / 2.0) * libm::sin(w / 2.0);
    let c = 1.0 - s;
    let centre = (d0 * d0 * c + d1 * d1 * s - 16.0 * a2 * s * c) * power(1.0);
    let product = (n0 * n0 * c + n1 * n1 * s - centre) / (16.0 * s * c);
    let half = (n0 + n1) / 4.0;
    let b0 = half + libm::sqrt((half * half - product).max(0.0));
    let (q, p) = (2.0 + a1, 2.0 * b0 + (n0 - n1) / 2.0);
    let c = if db == 0.0 {
        [0.0, 0.0, q, 0.0, d0]
    } else if flip {
        [1.0 - b0, q - p, p, d0 - n0, n0].map(|v| v / b0)
    } else {
        [b0 - 1.0, p - q, q, n0 - d0, d0]
    };
    c.map(|v| v as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_noise::*;

    const RATES: [f32; 2] = [32_728.5, 47_605.0];

    /// Small helpers for sound made up in tests
    mod ft_noise {
        pub struct Rng(pub u32);
        impl Rng {
            /// -1 to 1
            pub fn next(&mut self) -> f32 {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 17;
                self.0 ^= self.0 << 5;
                self.0 as i32 as f32 / 2_147_483_648.0
            }
        }
        pub fn sine(hz: f32, rate: f32, n: usize) -> Vec<[f32; 2]> {
            let w = std::f64::consts::TAU * hz as f64 / rate as f64;
            (0..n).map(|i| [(w * i as f64).sin() as f32, (w * i as f64).cos() as f32]).collect()
        }
        pub fn db(v: f64) -> f64 {
            20.0 * v.log10()
        }
    }

    /// What a filter does to a sine, by its coefficients
    fn at(c: &[f32; 5], hz: f32, rate: f32) -> f64 {
        let [c0, p, q, k, w] = c.map(|v| v as f64);
        // back to the usual form: a1 = q - 2, a2 = w - 1 - a1, and the same for the difference
        let (a1, c1) = (q - 2.0, p - 2.0 * c0);
        let (a2, c2) = (w - 1.0 - a1, k - c0 - c1);
        let z = -std::f64::consts::TAU * hz as f64 / rate as f64;
        let sum = |c: [f64; 3]| {
            let (re, im) = (c[0] + c[1] * z.cos() + c[2] * (2.0 * z).cos(), c[1] * z.sin() + c[2] * (2.0 * z).sin());
            (re * re + im * im).sqrt()
        };
        sum([1.0 + c0, a1 + c1, a2 + c2]) / sum([1.0, a1, a2])
    }
    fn curve(eq: &Eq, hz: f32) -> f64 {
        let pre = db(eq.pre.to as f64);
        eq.bands[..eq.reach].iter().map(|b| db(at(&b.to, hz, eq.rate))).sum::<f64>() + pre
    }
    /// What it really does to a sine
    fn measured(eq: &mut Eq, hz: f32) -> f64 {
        eq.reset();
        let mut x = sine(hz, eq.rate, eq.rate as usize);
        for x in x.chunks_mut(200) {
            eq.run(x);
        }
        // sine and cosine: their squares add up to the same number at every moment
        let tail = &x[x.len() - 4000..];
        db((tail.iter().flatten().map(|&v| v as f64 * v as f64).sum::<f64>() / tail.len() as f64).sqrt())
    }
    fn wild(r: &mut Rng) -> [f32; BANDS] {
        core::array::from_fn(|_| r.next() * 12.0)
    }

    #[test]
    fn goes_through_what_was_set() {
        for rate in RATES {
            let mut eq = Eq::new(rate);
            assert_eq!(eq.reach, if rate < 40_000.0 { 9 } else { 10 });
            for (name, db) in &PRESETS[1..] {
                eq.set(db);
                let pre = 20.0 * (eq.pre.to as f64).log10();
                for i in 0..eq.reach {
                    let got = measured(&mut eq, CENTRES[i]) - pre;
                    assert!((got - db[i] as f64).abs() < 0.3, "{name} {rate} {}: {got:.2}, not {}", CENTRES[i], db[i]);
                }
            }
            // all alike: no hills and valleys between the centres
            eq.set(&[6.0; BANDS]);
            let pre = db(eq.pre.to as f64);
            for i in 0..200 {
                let hz = 20.0 * 1.034_f32.powi(i);
                assert!((curve(&eq, hz) - pre - 6.0).abs() < 0.9, "{rate} {hz}: {}", curve(&eq, hz) - pre);
            }
            // anything: the worst case is a zigzag between the ends
            let (mut r, mut sum) = (Rng(7), 0.0);
            for _ in 0..200 {
                let want = wild(&mut r);
                eq.set(&want);
                let pre = db(eq.pre.to as f64);
                for i in 0..eq.reach {
                    let off = (curve(&eq, CENTRES[i]) - pre - want[i] as f64).abs();
                    assert!(off < 3.5, "{want:?} {i}: {off}");
                    sum += off;
                }
            }
            assert!(sum / 200.0 / (eq.reach as f64) < 0.35, "{}", sum / 200.0 / eq.reach as f64);
        }
    }
    #[test]
    fn sweep_is_the_design() {
        for rate in RATES {
            let mut eq = Eq::new(rate);
            eq.set(&[3., -6., 5., 0., -4., 6., -2., 5., -5., 4.]);
            for i in 0..40 {
                let hz = 25.0 * 1.175_f32.powi(i);
                let (got, want) = (measured(&mut eq, hz), curve(&eq, hz));
                assert!((got - want).abs() < 0.02, "{rate} {hz}: {got} {want}");
            }
        }
    }
    /// The single filters against the analogue ones they stand for
    #[test]
    fn shaped_like_analogue() {
        for rate in RATES {
            let n = Eq::new(rate).reach;
            for (i, g) in (0..n).flat_map(|i| [-12.0, -6.0, 6.0, 12.0].map(|g| (i, g))) {
                let c = design(i, n, g, rate);
                let a = 10f64.powf(g as f64 / 40.0);
                for k in 0..300 {
                    let hz = 20.0 * 1.0226_f32.powi(k);
                    let x = |centre: f32| (hz / centre) as f64;
                    let of = |c: [f64; 3], x: f64| ((c[2] - c[0] * x * x).powi(2) + (c[1] * x).powi(2)).sqrt();
                    let r = (2.0 * a).sqrt();
                    let want = if i == 0 {
                        let x = x(CENTRES[0] * 2f32.sqrt());
                        a * of([1.0, r, a], x) / of([a, r, 1.0], x)
                    } else if i == n - 1 {
                        let x = x(CENTRES[i] / 2f32.sqrt());
                        a * of([a, r, 1.0], x) / of([1.0, r, a], x)
                    } else {
                        let x = x(CENTRES[i]);
                        of([1.0, a / 1.2, 1.0], x) / of([1.0, 1.0 / a / 1.2, 1.0], x)
                    };
                    let off = db(at(&c, hz, rate)) - db(want);
                    assert!(hz > 0.46 * rate || off.abs() < 0.7, "{rate} {i} {g} {hz}: {off}");
                }
            }
        }
    }
    #[test]
    fn neighbours_as_in_the_tables() {
        let a = 10f64.powf(8.0 / 40.0);
        let of = |c: [f64; 3], x: f64| (c[2] - c[0] * x * x).powi(2) + (c[1] * x).powi(2);
        for k in 0..BANDS {
            let x = 0.5f64.powi(k as i32);
            let peak = of([1.0, a / 1.2, 1.0], x) / of([1.0, 1.0 / a / 1.2, 1.0], x);
            let (x, r) = (x * 2f64.sqrt(), (2.0 * a).sqrt());
            let shelf = a * a * of([a, r, 1.0], x) / of([1.0, r, a], x);
            assert!((10.0 * peak.log10() / 8.0 - PEAK[k] as f64).abs() < 0.002, "{k} {}", 10.0 * peak.log10() / 8.0);
            assert!((10.0 * shelf.log10() / 8.0 - SHELF[k] as f64).abs() < 0.002, "{k} {}", 10.0 * shelf.log10() / 8.0);
        }
    }
    #[test]
    fn flat_is_untouched() {
        let mut eq = Eq::new(RATES[0]);
        let mut r = Rng(1);
        let x: Vec<Frame> = (0..3000).map(|_| [r.next(), r.next()]).collect();
        let mut y = x.clone();
        eq.run(&mut y);
        eq.set(&[0.0; BANDS]);
        eq.run(&mut y);
        assert!(eq.is_flat() && x == y);
        // on and off again: soon it costs nothing any more
        eq.set(&PRESETS[1].1);
        assert!(!eq.is_flat());
        eq.run(&mut y);
        assert!(x != y);
        eq.set(&PRESETS[0].1);
        eq.run(&mut [[0.0; 2]; 500]);
        assert!(!eq.is_flat());
        y = vec![[0.0; 2]; RATES[0] as usize];
        eq.run(&mut y);
        assert!(eq.is_flat() && eq.bands.iter().all(|b| b.now == b.to && b.now[0] == 0.0));
        y = x.clone();
        eq.run(&mut y);
        assert_eq!(x, y);
    }
    /// The size of the pieces makes no difference.
    #[test]
    fn any_piece_size() {
        let whole = {
            let (mut eq, mut x) = (Eq::new(RATES[1]), sine(300.0, RATES[1], 6000));
            eq.set(&PRESETS[3].1);
            eq.run(&mut x);
            x
        };
        let (mut eq, mut x) = (Eq::new(RATES[1]), sine(300.0, RATES[1], 6000));
        eq.set(&PRESETS[3].1);
        let (mut r, mut rest) = (Rng(3), &mut x[..]);
        while !rest.is_empty() {
            let n = rest.len().min((r.next().abs() * 300.0) as usize);
            let (now, then) = rest.split_at_mut(n);
            eq.run(now);
            rest = then;
        }
        assert!(x == whole);
    }
    /// Changes in the middle of a sine. No jump between neighbours, and no corner sharper than the ends of a straight fade.
    #[test]
    fn no_clicks() {
        for (rate, hz) in RATES.into_iter().flat_map(|r| [40.0, 200.0, 1000.0].map(|h| (r, h))) {
            let most =
                |x: &[Frame], of: fn(&[Frame]) -> f32| x.windows(3).map(of).fold(0.0, |a: f32, v| a.max(v.abs()));
            let jump = |w: &[Frame]| w[0][0] - w[1][0];
            let corner = |w: &[Frame]| w[0][0] - 2.0 * w[1][0] + w[2][0];
            let mut x = sine(hz, rate, rate as usize);
            let own = (most(&x, jump), most(&x, corner));
            let mut eq = Eq::new(rate);
            let part = x.len() / 12 + 1;
            for (x, p) in x.chunks_mut(part).zip([1, 0, 6, 2, 5, 0, 3, 4, 1, 6, 0, 1]) {
                eq.set(&PRESETS[p].1);
                x.chunks_mut(160).for_each(|x| eq.run(x));
            }
            let (got, fade) = ((most(&x, jump), most(&x, corner)), 1.0 / (0.02 * rate));
            println!("{rate} {hz}: {got:?}, the sine itself {own:?}, a fade {fade}");
            assert!(got.0 < 1.6 * own.0 + fade && got.1 < 1.6 * own.1 + fade);
        }
    }
    /// Somebody plays with the sliders as fast as possible.
    #[test]
    fn stays_calm_when_shaken() {
        for rate in RATES {
            let (mut eq, mut r) = (Eq::new(rate), Rng(99));
            let song = sine(55.0, rate, 400_000);
            for (n, x) in song.chunks(137).enumerate() {
                let mut x: Vec<Frame> = x.iter().map(|f| f.map(|v| 0.5 * v + 0.5 * r.next())).collect();
                eq.set(&match n % 3 {
                    0 => core::array::from_fn(|_| if r.next() > 0.0 { 12.0 } else { -12.0 }),
                    1 => wild(&mut r),
                    _ => PRESETS[n % PRESETS.len()].1,
                });
                eq.run(&mut x);
                assert!(x.iter().flatten().all(|v| v.abs() < 6.0), "{n} {x:?}");
            }
            // and is as good as new afterwards
            eq.set(&PRESETS[1].1);
            let mut x = sine(125.0, rate, rate as usize * 2);
            eq.run(&mut x);
            let mut fresh = Eq::new(rate);
            fresh.set(&PRESETS[1].1);
            fresh.reset();
            let mut y = sine(125.0, rate, rate as usize * 2);
            fresh.run(&mut y);
            let off = x.iter().zip(&y).rev().take(1000).map(|(a, b)| (a[0] - b[0]).abs()).fold(0.0, f32::max);
            assert!(off < 1e-5, "{off}");
        }
    }
    #[test]
    fn never_tiny_never_broken() {
        for (rate, slides) in RATES.into_iter().flat_map(|r| [(r, false), (r, true)]) {
            let zigzag = core::array::from_fn(|i| if i % 2 == 0 { 12.0 } else { -12.0 });
            for gains in [[12.0; BANDS], [-12.0; BANDS], zigzag] {
                let mut eq = Eq::new(rate);
                eq.set(&gains);
                let mut x = vec![[0.0; 2]; 3 * rate as usize];
                x[1000] = [1.0, -0.3];
                for (n, x) in x.chunks_mut(32).enumerate() {
                    if slides {
                        eq.set(&gains.map(|g| g * (0.9 + (n % 7) as f32 / 70.0)));
                    }
                    eq.run(x);
                    let inside = eq.bands.iter().flat_map(|b| b.inside).flatten();
                    assert!(inside.chain(x.iter().flatten().copied()).all(|v| !v.is_subnormal()));
                }
                assert_eq!(x.last(), Some(&[0.0; 2]));
                x[..3].copy_from_slice(&[[f32::NAN, 1.0], [f32::INFINITY, 1.0], [1e38, -1e38]]);
                eq.run(&mut x);
                x = sine(100.0, rate, 2000);
                eq.run(&mut x);
                assert!(x[1000..].iter().flatten().all(|v| v.abs() < 20.0));
            }
        }
        for rate in [0.0, 1.0, 8000.0, 192_000.0, f32::NAN] {
            let mut eq = Eq::new(rate);
            eq.set(&[f32::NAN, f32::INFINITY, -99.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
            eq.run(&mut [[0.5; 2]; 100]);
        }
    }
    /// Noise with the spectrum of popular records, even or in beats, then clipped until it is as loud as they are, -8 dB.
    /// The clipping adds treble, so the shares begin with less of it.
    fn record(rate: f32, beats: bool) -> Vec<f32> {
        const SHARE: [f32; BANDS] = [0.02, 0.25, 0.29, 0.17, 0.11, 0.06, 0.04, 0.02, 0.003, 0.0];
        let loudness = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let (mut r, mut song) = (Rng(5), vec![0.0; 200_000]);
        for (i, (&hz, share)) in CENTRES.iter().zip(SHARE).enumerate().take(Eq::new(rate).reach) {
            let [low, high] = [0.7, 1.4].map(|k| 1.0 - (-std::f32::consts::TAU * hz * k / rate).exp());
            // Bass and treble come in short beats, what is between them swells
            let (every, fall, rest) = [(0.5, 0.12, 0.0), (1.0, 0.5, 0.4), (0.25, 0.03, 0.0)][(i + 1) / 4];
            let mut inside = [[0.0; 2]; 2];
            let octave: Vec<f32> = (0..song.len())
                .map(|n| {
                    let mut v = r.next();
                    for [a, b] in &mut inside {
                        (*a, *b) = (*a + (v - *a) * low, *b + (v - *b) * high);
                        v = *b - *a;
                    }
                    v * if beats { rest + (-(n as f32 / rate % every) / fall).exp() } else { 1.0 }
                })
                .collect();
            let k = share.sqrt() / loudness(&octave);
            song.iter_mut().zip(octave).for_each(|(s, v)| *s += k * v);
        }
        for _ in 0..30 {
            let k = 0.4 / loudness(&song);
            song.iter_mut().for_each(|v| *v = (*v * k).clamp(-1.0, 1.0));
        }
        song
    }
    /// The peaks of loud records may not go over full scale by more than 1 dB on average, neither with a preset nor with sliders at
    /// the top.
    #[test]
    fn leaves_room_for_boosts() {
        for rate in RATES {
            let songs = [record(rate, false), record(rate, true)];
            let one = (0..BANDS).map(|i| core::array::from_fn(|k| if i == k { 12.0 } else { 0.0 }));
            let many = [(0, 3), (0, 10), (4, 6), (5, 10), (7, 10), (8, 10)];
            let many = many.map(|(a, b)| core::array::from_fn(|k| if (a..b).contains(&k) { 12.0 } else { 0.0 }));
            for curve in PRESETS.iter().map(|p| p.1).chain(one).chain(many) {
                let mut eq = Eq::new(rate);
                eq.set(&curve);
                let over = songs.each_ref().map(|song| {
                    eq.reset();
                    let mut x: Vec<Frame> = song.iter().map(|&v| [v, v]).collect();
                    eq.run(&mut x);
                    let peaks =
                        x.chunks((0.05 * rate) as usize).map(|x| x.iter().map(|f| f[0].abs()).fold(0.0, f32::max));
                    peaks.clone().map(|p| db(p as f64)).sum::<f64>() / peaks.count() as f64
                });
                println!("{curve:?}: turned down {:.1} dB, peaks {over:.2?} dB over", db(eq.pre.to as f64));
                assert!((over[0] + over[1]) / 2.0 < 1.0, "{curve:?} {over:?}");
            }
        }
    }
    #[test]
    #[ignore = "prints a table to look at"]
    fn table() {
        for rate in RATES {
            println!("\n{rate} Hz");
            print!("{:>12}", "Hz");
            let hz: Vec<f32> = (0..20).map(|i| 22.1 * 2f32.powf(i as f32 / 2.0)).filter(|h| *h < rate / 2.0).collect();
            hz.iter().for_each(|h| print!("{h:6.0}"));
            for (name, set) in PRESETS {
                let mut eq = Eq::new(rate);
                eq.set(set);
                print!("\n{name:>9} {:5.1}", db(eq.pre.to as f64));
                hz.iter().for_each(|&h| print!("{:6.1}", measured(&mut eq, h) - db(eq.pre.to as f64)));
            }
            println!();
        }
    }
}
