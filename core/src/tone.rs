// SPDX-License-Identifier: MIT
//! Test tones without a sine call per sample.
/// A pure tone from a turning pair of numbers; `amp` may be changed between blocks.
pub struct Tone {
    c: f64,
    s: f64,
    dc: f64,
    ds: f64,
    n: u32,
}
impl Tone {
    pub fn new(freq: f64, rate: f64) -> Tone {
        let w = crate::TAU * freq / rate;
        Tone { c: 1.0, s: 0.0, dc: libm::cos(w), ds: libm::sin(w), n: 0 }
    }
    pub fn next(&mut self) -> f32 {
        let y = self.s as f32;
        let c = self.c * self.dc - self.s * self.ds;
        self.s = self.s * self.dc + self.c * self.ds;
        self.c = c;
        self.n += 1;
        if self.n & 1023 == 0 {
            let g = 1.5 - 0.5 * (self.c * self.c + self.s * self.s);
            self.c *= g;
            self.s *= g
        }
        y
    }
}
/// Two bell notes, falling: the sound a shop door makes. One channel, about 1.4 s.
pub fn chime(rate: f64, i: u32) -> f32 {
    let t = i as f32 / rate as f32;
    let mut y = 0.0;
    for (at, f) in [(0.0f32, 1318.5f32), (0.42, 1046.5)] {
        let d = t - at;
        if d < 0.0 {
            continue;
        }
        let rise = (d * 400.0).min(1.0);
        for (k, a, fall) in [(1.0f32, 0.55f32, 4.0f32), (2.76, 0.18, 9.0), (5.4, 0.06, 16.0)] {
            y += rise * a * libm::expf(-fall * d) * libm::sinf(core::f32::consts::TAU * libm::fmodf(f * k * d, 1.0))
        }
    }
    y
}
/// Nearest rate at which a whole number of turns fits the loop, so that the seam is silent.
pub fn seamless(freq: f64, rate: f64, frames: u32) -> f64 {
    libm::round(freq * frames as f64 / rate) * rate / frames as f64
}
