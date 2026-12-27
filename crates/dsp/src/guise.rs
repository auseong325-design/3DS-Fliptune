// SPDX-License-Identifier: MIT
//! The song as another thing would play it: a small radio, a cassette, a game console of eight bits, a room where people sing.
//! Behind the equalizer, before the volume. Off costs nothing.
use crate::{chain::Slide, kernel, Frame};
use core::f32::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Off,
    /// One small speaker in a box of plastic
    Radio,
    /// The tape does not run quite evenly, and it hisses
    Cassette,
    /// Few steps in height and in time
    Bits,
    /// Without what both sides have in common, which mostly is the voice
    Karaoke,
}
impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Off, Kind::Radio, Kind::Cassette, Kind::Bits, Kind::Karaoke];
}

/// Points of the tape between its two heads: 5 ms at 47.6 kHz. A power of two.
const LOOP: usize = 256;
/// The tape is late by so much, and by up to so much more or less
const LATE_MS: f32 = 2.0;
const SWAY_MS: f32 = 0.45;
const SHAKE_MS: f32 = 0.02;
const SWAYS: f32 = 0.7;
const SHAKES: f32 = 7.3;
/// Steps of a game console, and how high they are: 7 bits, for in quiet songs 8 of them would hardly be heard as such
const STEPS_HZ: f32 = 11_025.0;
const HEIGHT: f32 = 1.0 / 64.0;

pub struct Guise {
    rate: f32,
    now: Kind,
    to: Kind,
    /// How much of it is in the sound: from one kind to another over none at all
    share: Slide,
    filters: [[Frame; 2]; 2],
    coefs: [[f32; 5]; 2],
    tape: [Frame; LOOP],
    at: usize,
    /// Slow and quick unevenness of the motor, in turns
    turns: [f32; 2],
    noise: u32,
    /// The point that is held, and how far away the next one is
    held: Frame,
    due: f32,
    /// How loud the two sides are together and apart
    sides: [f32; 2],
}
impl Guise {
    pub fn new(rate: f32) -> Self {
        Guise {
            rate,
            now: Kind::Off,
            to: Kind::Off,
            share: Slide::at(0.0),
            filters: Default::default(),
            coefs: Default::default(),
            tape: [[0.0; 2]; LOOP],
            at: 0,
            turns: [0.0; 2],
            noise: 0x9E37_79B9,
            held: [0.0; 2],
            due: 0.0,
            sides: [0.0; 2],
        }
    }
    pub fn set(&mut self, to: Kind) {
        if to != self.to {
            self.to = to;
            self.share.go(0.0, self.ms(20.0));
        }
    }
    fn ms(&self, ms: f32) -> u32 {
        (self.rate * ms / 1000.0) as u32
    }
    /// Forgets the sound inside (after a jump).
    pub fn reset(&mut self) {
        (self.filters, self.held, self.due, self.sides) = Default::default();
        self.tape = [[0.0; 2]; LOOP];
    }
    fn begin(&mut self) {
        self.now = self.to;
        self.reset();
        if self.now == Kind::Off {
            return;
        }
        self.share.go(1.0, self.ms(20.0));
        self.coefs = match self.now {
            Kind::Radio => [high(300.0 / self.rate, 0.8), low(3_300.0 / self.rate, 1.1)],
            Kind::Cassette => [high(45.0 / self.rate, 0.7), low(9_500.0 / self.rate, 0.6)],
            // the deep notes and the cymbals of the middle stay, the voice is between them
            _ => [low(170.0 / self.rate, FRAC_1_SQRT_2), high(9_000.0 / self.rate, FRAC_1_SQRT_2)],
        };
    }
    /// Radio and cassette take about 90 cycles for a frame on ARM11, 1.1 % of an old 3DS at 32.7 kHz; the others less
    /// (estimated).
    pub fn run(&mut self, x: &mut [Frame]) {
        if self.now != self.to && self.share.now == 0.0 {
            self.begin();
        }
        if self.now == Kind::Off {
            return;
        }
        for x in x.chunks_mut(64) {
            let mut wet = [[0.0; 2]; 64];
            let wet = &mut wet[..x.len()];
            wet.copy_from_slice(x);
            match self.now {
                Kind::Radio => self.radio(wet),
                Kind::Cassette => self.cassette(wet),
                Kind::Bits => self.bits(wet),
                _ => self.karaoke(wet),
            }
            if self.share.now == 1.0 && self.share.still() {
                x.copy_from_slice(wet);
                continue;
            }
            // both together are the sound itself at first and only the other at the end
            let mut part = [[1.0; 2]; 64];
            self.share.run(&mut part[..x.len()]);
            for ((x, w), p) in x.iter_mut().zip(wet.iter()).zip(&part) {
                *x = [x[0] + (w[0] - x[0]) * p[0], x[1] + (w[1] - x[1]) * p[0]];
            }
        }
    }
    fn radio(&mut self, x: &mut [Frame]) {
        for f in x.iter_mut() {
            let v = (f[0] + f[1]) * 0.5;
            *f = [v, v];
        }
        kernel::biquads(&mut self.filters, &self.coefs, x);
        // a speaker of the size of a coin gives in early
        for f in x.iter_mut() {
            let v = f[0] * 2.2;
            let v = v / (1.0 + v.abs()) * 1.05;
            *f = [v, v];
        }
    }
    fn cassette(&mut self, x: &mut [Frame]) {
        kernel::biquads(&mut self.filters, &self.coefs, x);
        let ms = self.rate / 1000.0;
        // so slow that 64 points in one line are no step
        let [slow, quick] = self.turns.map(|t| libm::sinf(t * TAU));
        let n = x.len() as f32 / self.rate;
        self.turns = [(self.turns[0] + n * SWAYS) % 1.0, (self.turns[1] + n * SHAKES) % 1.0];
        let [slow2, quick2] = self.turns.map(|t| libm::sinf(t * TAU));
        let late = |a: f32, b: f32| (LATE_MS + a * SWAY_MS + b * SHAKE_MS) * ms;
        let (mut back, end) = (late(slow, quick), late(slow2, quick2));
        let step = (end - back) / x.len() as f32;
        for f in x.iter_mut() {
            // loud passages are pressed together on the tape
            self.tape[self.at] = f.map(|v| v * 1.1 / (1.0 + 0.18 * v.abs()));
            let whole = back as usize;
            let part = back - whole as f32;
            let a = self.tape[(self.at + LOOP - whole) % LOOP];
            let b = self.tape[(self.at + LOOP - whole - 1) % LOOP];
            let hiss: [f32; 2] = core::array::from_fn(|_| {
                self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                self.noise as i32 as f32 * (0.0011 / 2_147_483_648.0)
            });
            *f = [a[0] + (b[0] - a[0]) * part + hiss[0], a[1] + (b[1] - a[1]) * part + hiss[1]];
            self.at = (self.at + 1) % LOOP;
            back += step;
        }
    }
    fn bits(&mut self, x: &mut [Frame]) {
        let step = (STEPS_HZ / self.rate).min(1.0);
        for f in x.iter_mut() {
            self.due -= step;
            if self.due < 0.0 {
                self.due += 1.0;
                self.held = f.map(|v| libm::roundf(v / HEIGHT) * HEIGHT);
            }
            *f = self.held;
        }
    }
    fn karaoke(&mut self, x: &mut [Frame]) {
        // what is left of the middle: below the voice and above it, each through a filter of its own
        let mut middle = [[0.0; 2]; 64];
        let middle = &mut middle[..x.len()];
        let (mut both, mut apart) = (0.0, 0.0);
        for (m, f) in middle.iter_mut().zip(x.iter()) {
            let (v, s) = ((f[0] + f[1]) * 0.5, (f[0] - f[1]) * 0.5);
            (both, apart) = (both + v * v, apart + s * s);
            *m = [v, v];
        }
        let mut above = [[0.0; 2]; 64];
        let above = &mut above[..x.len()];
        above.copy_from_slice(middle);
        let [a, b] = &mut self.filters;
        kernel::biquads(core::slice::from_mut(a), &self.coefs[..1], middle);
        kernel::biquads(core::slice::from_mut(b), &self.coefs[1..], above);
        // A song that is the same on both sides would be gone altogether: it stays as it is, and so little by little does one
        // that nearly is.
        let slow = x.len() as f32 / self.rate * 2.0;
        self.sides[0] += (both - self.sides[0]) * slow;
        self.sides[1] += (apart - self.sides[1]) * slow;
        let much = (self.sides[1] / (self.sides[0] + 1e-9) * 250.0 - 0.25).clamp(0.0, 1.0);
        for ((f, m), a) in x.iter_mut().zip(middle.iter()).zip(above.iter()) {
            let v = (f[0] - f[1]) * 0.8 + m[0] + a[0];
            *f = [f[0] + (v - f[0]) * much, f[1] + (v - f[1]) * much];
        }
    }
}

/// Filters of second order in the shape that `eq::Band` describes. `f`: the corner as a part of the rate
fn low(f: f32, q: f32) -> [f32; 5] {
    let (c, a) = corner(f, q);
    shape([(1.0 - c) * 0.5, 1.0 - c, (1.0 - c) * 0.5], c, a)
}
fn high(f: f32, q: f32) -> [f32; 5] {
    let (c, a) = corner(f, q);
    shape([(1.0 + c) * 0.5, -(1.0 + c), (1.0 + c) * 0.5], c, a)
}
fn corner(f: f32, q: f32) -> (f32, f32) {
    let w = TAU * f.min(0.45);
    (libm::cosf(w), libm::sinf(w) / (2.0 * q))
}
fn shape(b: [f32; 3], c: f32, a: f32) -> [f32; 5] {
    let b = b.map(|v| v / (1.0 + a));
    let (a1, a2) = (-2.0 * c / (1.0 + a), (1.0 - a) / (1.0 + a));
    let d = b[0] - 1.0;
    [d, b[1] - a1 + 2.0 * d, 2.0 + a1, b[1] - a1 + b[2] - a2 + d, 1.0 + a1 + a2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;
    const RATE: f32 = 32_728.0;

    fn tone(hz: f32, left: f32, right: f32) -> Vec<Frame> {
        (0..RATE as usize * 2)
            .map(|i| {
                let v = libm::sin(core::f64::consts::TAU * hz as f64 * i as f64 / RATE as f64) as f32;
                [v * left, v * right]
            })
            .collect()
    }
    /// The last second, in decibels, of the left side
    fn loud(x: &[Frame]) -> f32 {
        let x = &x[RATE as usize..];
        10.0 * libm::log10f(x.iter().map(|f| f[0] * f[0]).sum::<f32>() / x.len() as f32 * 2.0 + 1e-12)
    }
    fn heard(kind: Kind, hz: f32, left: f32, right: f32) -> f32 {
        let mut x = tone(hz, left, right);
        let mut m = Guise::new(RATE);
        m.set(kind);
        x.chunks_mut(160).for_each(|x| m.run(x));
        loud(&x)
    }
    #[test]
    fn off_leaves_every_point_as_it_is() {
        let mut m = Guise::new(RATE);
        let was = tone(440.0, 0.5, 0.3);
        let mut x = was.clone();
        m.run(&mut x);
        assert!(x == was);
        // and so does what was on and is off again
        m.set(Kind::Cassette);
        x.chunks_mut(160).for_each(|x| m.run(x));
        m.set(Kind::Off);
        let mut x = was.clone();
        x.chunks_mut(160).for_each(|x| m.run(x));
        assert!(x[RATE as usize..] == was[RATE as usize..]);
    }
    #[test]
    fn a_radio_is_one_small_speaker() {
        let middle = heard(Kind::Radio, 1_000.0, 0.1, 0.1);
        assert!((-20.0..-10.0).contains(&middle), "{middle}");
        assert!(heard(Kind::Radio, 80.0, 0.1, 0.1) < middle - 18.0);
        assert!(heard(Kind::Radio, 9_000.0, 0.1, 0.1) < middle - 15.0);
        // both sides in one: what is opposite is gone
        assert!(heard(Kind::Radio, 1_000.0, 0.1, -0.1) < -80.0);
    }
    #[test]
    fn a_cassette_keeps_the_song_and_hisses() {
        let v = heard(Kind::Cassette, 1_000.0, 0.5, 0.5);
        assert!((v + 6.0).abs() < 1.0, "{v}");
        assert!(heard(Kind::Cassette, 14_000.0, 0.5, 0.5) < v - 6.0);
        let hiss = heard(Kind::Cassette, 1_000.0, 0.0, 0.0);
        assert!((-70.0..-55.0).contains(&hiss), "{hiss}");
    }
    #[test]
    fn bits_are_steps() {
        let mut x = tone(440.0, 0.5, 0.5);
        let mut m = Guise::new(RATE);
        m.set(Kind::Bits);
        x.chunks_mut(160).for_each(|x| m.run(x));
        let x = &x[RATE as usize..];
        assert!(x.iter().all(|f| (f[0] / HEIGHT).fract() == 0.0));
        let changes = x.windows(2).filter(|w| w[0] != w[1]).count();
        assert!((6_000..=11_100).contains(&changes), "{changes}");
    }
    #[test]
    fn karaoke_takes_the_voice_and_leaves_a_song_of_one_side() {
        // a voice in the middle and a guitar at the left
        let voice = tone(700.0, 0.4, 0.4);
        let guitar = tone(1_900.0, 0.3, 0.0);
        let mut m = Guise::new(RATE);
        m.set(Kind::Karaoke);
        let run = |m: &mut Guise, mut x: Vec<Frame>| {
            x.chunks_mut(160).for_each(|x| m.run(x));
            x
        };
        let mixed: Vec<Frame> = voice.iter().zip(&guitar).map(|(a, b)| [a[0] + b[0], a[1] + b[1]]).collect();
        let x = run(&mut m, mixed);
        let part = |x: &[Frame], hz: f64| {
            let x = &x[RATE as usize..];
            let (mut s, mut c) = (0.0, 0.0);
            for (i, f) in x.iter().enumerate() {
                let t = core::f64::consts::TAU * hz * i as f64 / RATE as f64;
                (s, c) = (s + f[0] as f64 * libm::sin(t), c + f[0] as f64 * libm::cos(t));
            }
            20.0 * libm::log10(2.0 * libm::sqrt(s * s + c * c) / x.len() as f64)
        };
        assert!(part(&x, 700.0) < -26.0, "{}", part(&x, 700.0));
        assert!(part(&x, 1_900.0) > -15.0, "{}", part(&x, 1_900.0));
        // the same on both sides: untouched
        let mut m = Guise::new(RATE);
        m.set(Kind::Karaoke);
        assert!(run(&mut m, voice.clone())[RATE as usize..] == voice[RATE as usize..]);
    }
    #[test]
    fn nothing_clicks_and_nothing_grows() {
        // from kind to kind in the middle of a tone: no step larger than the tone and the kinds make themselves
        let mut x = tone(200.0, 0.5, 0.5);
        let mut m = Guise::new(RATE);
        for (i, x) in x.chunks_mut(160).enumerate() {
            m.set([Kind::Radio, Kind::Cassette, Kind::Karaoke, Kind::Off][i / 40 % 4]);
            m.run(x);
        }
        let most = x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
        assert!(most < 0.08, "{most}");
        // full scale and what is worse
        for kind in Kind::ALL {
            let mut m = Guise::new(RATE);
            m.set(kind);
            let mut x = [[1.0f32, -1.0]; 160];
            for i in 0..400 {
                x.fill(if i % 2 == 0 { [1.0, -1.0] } else { [-1.0, 1.0] });
                m.run(&mut x);
                assert!(x.iter().flatten().all(|v| v.abs() < 4.0), "{kind:?}");
            }
        }
    }
    #[test]
    fn a_change_is_heard_within_fifty_milliseconds() {
        for kind in &Kind::ALL[1..] {
            let mut m = Guise::new(RATE);
            m.set(Kind::Radio);
            let mut x = tone(6_000.0, 0.5, 0.2);
            x.chunks_mut(160).take(20).for_each(|x| m.run(x));
            m.set(*kind);
            x.chunks_mut(160).take(11).for_each(|x| m.run(x));
            assert_eq!((m.now, m.share.now), (*kind, 1.0));
        }
    }
}
