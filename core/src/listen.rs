// SPDX-License-Identifier: MIT
//! What the microphone heard of a test tone: was it there, at the right pitch, without a break, and when.
use alloc::{vec, vec::Vec};
use core::f32::consts::{PI, TAU};

const HOP: usize = 128;
const WIN: usize = 512;
/// Mistakes a wrong clock would make: 32.7 and 47.6 kHz mixed up either way, or an octave.
const SLIPS: [f32; 5] = [1.0, 0.6875, 1.454_545_5, 0.5, 2.0];

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Heard {
    pub found: bool,
    /// 1.0 when the pitch is right, otherwise the slip that fits
    pub ratio: f32,
    /// distance from the expected pitch
    pub ppm: f32,
    pub snr: f32,
    /// loudness in the recording, dB below full scale
    pub level: f32,
    /// None: too faint to say
    pub breaks: Option<u32>,
    pub on_ms: f32,
    pub off_ms: f32,
}

impl Heard {
    /// Did it last from `on` to `off` (ms in the recording), give or take what an output may need to start and stop?
    /// A tone that ends early, never ends, or was there before it was asked for is not a working output.
    /// The right pitch and no hole that could be seen.
    pub fn clear(&self) -> bool {
        self.found && self.ratio == 1.0 && self.ppm.abs() < 5000.0 && self.breaks.unwrap_or(0) == 0
    }
    pub fn lasted(&self, on: f32, off: f32) -> bool {
        self.found && (-40.0..=300.0).contains(&(self.on_ms - on)) && (-40.0..=200.0).contains(&(self.off_ms - off))
    }
}

fn hann() -> Vec<f32> {
    (0..WIN).map(|i| 0.5 - 0.5 * libm::cosf(TAU * (i as f32 + 0.5) / WIN as f32)).collect()
}
/// One window: how much of frequency `w` (radians a sample) is there, and its phase seen from sample 0.
fn probe(x: &[i16], at: usize, w: f64, win: &[f32]) -> (f32, f32) {
    let (dc, ds) = (libm::cos(w) as f32, libm::sin(w) as f32);
    let p0 = libm::fmod(w * at as f64, crate::TAU);
    let (mut c, mut s) = (libm::cos(p0) as f32, libm::sin(p0) as f32);
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (v, h) in x[at..at + WIN].iter().zip(win) {
        let y = *v as f32 * h;
        re += y * c;
        im -= y * s;
        let t = c * dc - s * ds;
        s = s * dc + c * ds;
        c = t
    }
    let k = 4.0 / WIN as f32;
    (re * k, im * k)
}
fn mag(p: (f32, f32)) -> f32 {
    libm::sqrtf(p.0 * p.0 + p.1 * p.1)
}
fn wrap(a: f32) -> f32 {
    a - TAU * libm::roundf(a / TAU)
}
fn rank(mut v: Vec<f32>, p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_unstable_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f32 * p) as usize]
}
fn db(v: f32) -> f32 {
    20.0 * libm::log10f(v.max(1e-3))
}

/// Both test tones of one recording. They come out of the same clock, so they can only slip together: the louder one decides.
/// `skip_ms`: the head of a recording often holds the click of the microphone itself.
pub fn hear_two(x: &[i16], rate: f64, freq: [f64; 2], skip_ms: f32) -> (Heard, Heard) {
    let (a, b) = (hear(x, rate, freq[0], freq[1], skip_ms, &SLIPS), hear(x, rate, freq[1], freq[0], skip_ms, &SLIPS));
    if !a.found || !b.found || a.ratio == b.ratio {
        return (a, b);
    }
    if a.level >= b.level {
        (a, hear(x, rate, freq[1], freq[0], skip_ms, &[a.ratio]))
    } else {
        (hear(x, rate, freq[0], freq[1], skip_ms, &[b.ratio]), b)
    }
}
/// One tone, with `other` sounding beside it.
fn hear(x: &[i16], rate: f64, freq: f64, other: f64, skip_ms: f32, slips: &[f32]) -> Heard {
    let skip = (skip_ms as f64 * rate / 1000.0) as usize;
    if x.len() < skip + WIN * 8 {
        return Heard::default();
    }
    let x = &x[skip..];
    let win = hann();
    let rad = |f: f64| crate::TAU * f / rate;
    let place = |i: usize| i * (x.len() - WIN - HOP) / 23;
    // how much of a pitch is there? look through 24 windows spread over the recording
    let look = |f: f64| -> f32 { rank((0..24).map(|i| mag(probe(x, place(i), rad(f), &win))).collect(), 0.6) };
    // A window this short cannot tell 1,000 Hz from 1,031 (1,500 played too slowly) by loudness: each looks 0.86 as loud at the other's place.
    // What was really heard there shows in how fast its phase turns.
    let own = |f: f64, l: f32| -> bool {
        let v: Vec<f32> = (0..24)
            .filter_map(|i| {
                let (p, q) = (probe(x, place(i), rad(f), &win), probe(x, place(i) + HOP, rad(f), &win));
                (mag(p) > l * 0.7 && mag(q) > l * 0.7).then(|| wrap(libm::atan2f(q.1, q.0) - libm::atan2f(p.1, p.0)))
            })
            .collect();
        !v.is_empty() && (rank(v, 0.5) as f64 / HOP as f64 / rad(f)).abs() < 0.012
    };
    // the noise is measured beside the tone, and well away from the other one, which may be much louder
    let beside = |f: f64, other: f64| -> f32 {
        [-375.0, -250.0, 250.0, 375.0]
            .iter()
            .map(|d| f + d)
            .filter(|p| *p > 200.0 && (p - other).abs() > 230.0)
            .map(look)
            .fold(0.0, f32::max)
            .max(0.5)
    };
    // A small speaker driven hard adds 3,000 Hz to 1,000, sometimes as loud as the tone itself. That is no clock running twice too fast: then the tone would be gone.
    let there = {
        let l = look(freq);
        l > 4.0 * beside(freq, other) && own(freq, l)
    };
    let (mut ratio, mut best) = (slips[0], 0.0);
    for &m in slips {
        if m == 2.0 && there {
            continue;
        }
        let f = freq * m as f64;
        let l = look(f);
        if l > best * 1.6 && own(f, l) {
            best = l;
            ratio = m
        }
    }
    let f = freq * ratio as f64;
    let w = rad(f);
    let n = (x.len() - WIN) / HOP + 1;
    let seen: Vec<(f32, f32)> = (0..n).map(|i| probe(x, i * HOP, w, &win)).collect();
    let m: Vec<f32> = seen.iter().map(|&p| mag(p)).collect();
    let full = rank(m.clone(), 0.7);
    let floor = beside(f, other * ratio as f64);
    let snr = db(full) - db(floor);
    let mut h = Heard { ratio, snr, level: db(full) - db(32768.0), ..Heard::default() };
    if snr < 12.0 || !own(f, full) {
        return h;
    }
    h.found = true;
    let on = m.iter().position(|&v| v > full * 0.4).unwrap_or(0);
    let off = m.iter().rposition(|&v| v > full * 0.4).unwrap_or(0);
    let t = |i: usize| ((i * HOP + WIN / 2) as f64 * 1000.0 / rate) as f32 + skip_ms;
    h.on_ms = t(on);
    h.off_ms = t(off);
    if off < on + 24 {
        return h;
    }
    let ph: Vec<f32> = seen[on + 4..off - 3].iter().map(|p| libm::atan2f(p.1, p.0)).collect();
    let inside = &m[on + 4..off - 3];
    let turn = rank(ph.windows(2).map(|p| wrap(p[1] - p[0])).collect(), 0.5);
    h.ppm = turn / HOP as f32 / w as f32 * 1e6;
    if snr >= 22.0 {
        let mut bad = vec![false; ph.len()];
        for i in 0..ph.len() {
            bad[i] =
                inside[i] < full * 0.4 || (i + 4 < ph.len() && wrap(ph[i + 4] - ph[i] - 4.0 * turn).abs() > PI * 0.14)
        }
        // one accident smears over several windows; count it once
        let (mut c, mut last) = (0, None::<usize>);
        for (i, &b) in bad.iter().enumerate() {
            if b {
                if last.map_or(true, |l| i - l > 8) {
                    c += 1
                }
                last = Some(i)
            }
        }
        h.breaks = Some(c);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MIC_RATE, TAU};
    fn hear(x: &[i16], rate: f64, freq: f64, skip: f32) -> Heard {
        let (a, b) = hear_two(x, rate, [1000.0, 1500.0], skip);
        if freq == 1000.0 {
            a
        } else {
            b
        }
    }
    struct Room {
        seed: u32,
    }
    impl Room {
        fn noise(&mut self) -> f64 {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (self.seed >> 8) as f64 / 8388608.0 - 1.0
        }
        /// what the mic gets: a tone between two times, some of it missing, with the other channel and noise on top
        fn record(&mut self, f: f64, amp: f64, noise: f64, on: f64, off: f64, lost: &[(f64, f64)]) -> Vec<i16> {
            let mut shift = 0.0;
            (0..(MIC_RATE * 2.2) as usize)
                .map(|i| {
                    let t = i as f64 / MIC_RATE;
                    let mut y = 0.0;
                    if t >= on && t < off {
                        let mut quiet = false;
                        for &(a, d) in lost {
                            if d > 0.0 {
                                quiet |= t >= a && t < a + d
                            } else if (t - a).abs() < 0.5 / MIC_RATE {
                                shift += 0.3
                            }
                        }
                        if !quiet {
                            y = amp * (TAU * (f * t + shift)).sin() + amp * 0.8 * (TAU * 1500.0 * t).sin()
                        }
                    }
                    (y + noise * self.noise()).clamp(-32768.0, 32767.0) as i16
                })
                .collect()
        }
    }
    #[test]
    fn clean() {
        let x = Room { seed: 1 }.record(1000.0, 900.0, 60.0, 0.15, 2.0, &[]);
        let h = hear(&x, MIC_RATE, 1000.0, 0.0);
        println!("{h:?}");
        assert!(h.found && h.ratio == 1.0 && h.ppm.abs() < 300.0 && h.breaks == Some(0));
        assert!((h.on_ms - 150.0).abs() < 8.0 && (h.off_ms - 2000.0).abs() < 8.0)
    }
    #[test]
    fn second_channel() {
        let x = Room { seed: 1 }.record(1000.0, 900.0, 60.0, 0.15, 2.0, &[]);
        let h = hear(&x, MIC_RATE, 1500.0, 0.0);
        assert!(h.found && h.ratio == 1.0 && h.breaks == Some(0))
    }
    #[test]
    fn silence() {
        let x = Room { seed: 2 }.record(1000.0, 0.0, 80.0, 0.0, 2.0, &[]);
        assert!(!hear(&x, MIC_RATE, 1000.0, 0.0).found)
    }
    #[test]
    fn cut_short_or_endless() {
        // asked for 0.2 to 2.0 s: right, 0.75 s short, there from the start and never stopping
        for (on, off, good) in [(0.23, 2.02, true), (0.23, 1.27, false), (0.0, 2.2, false), (0.23, 2.2, true)] {
            let x = Room { seed: 6 }.record(1000.0, 900.0, 60.0, on, off, &[]);
            let h = hear(&x, MIC_RATE, 1000.0, 0.0);
            assert_eq!(h.lasted(200.0, 2000.0), good, "{on} {off} {h:?}")
        }
        // with the longer tail the app records, one that never stops shows
        let x = Room { seed: 6 }.record(1000.0, 900.0, 60.0, 0.23, 2.2, &[]);
        assert!(!hear(&x, MIC_RATE, 1000.0, 0.0).lasted(200.0, 1800.0));
    }
    #[test]
    fn wrong_clock() {
        let x = Room { seed: 3 }.record(1000.0 * 16.0 / 11.0, 900.0, 60.0, 0.1, 2.0, &[]);
        let h = hear(&x, MIC_RATE, 1000.0, 0.0);
        println!("{h:?}");
        assert!(h.found && (h.ratio - 1.4545).abs() < 0.001)
    }
    /// 1,000 Hz left and 1,500 Hz right through a clock that runs `clock` times too fast, each side as loud as said
    fn two(seed: u32, clock: f64, left: f64, right: f64, noise: f64) -> (Heard, Heard) {
        let mut r = Room { seed };
        let x: Vec<i16> = (0..(MIC_RATE * 2.5) as usize)
            .map(|i| {
                let t = i as f64 / MIC_RATE;
                let y = if (0.21..2.11).contains(&t) {
                    left * (TAU * 1000.0 * clock * t).sin() + right * (TAU * 1500.0 * clock * t).sin()
                } else {
                    0.0
                };
                (y + noise * r.noise()).clamp(-32768.0, 32767.0) as i16
            })
            .collect();
        hear_two(&x, MIC_RATE, [1000.0, 1500.0], 60.0)
    }
    /// What the New 3DS XL did: its right speaker reaches the microphone more softly than the left one.
    #[test]
    fn one_side_softer_is_still_the_right_pitch() {
        for db in [0.0f64, 3.0, 5.0, 6.0, 8.0, 12.0, 16.0, 20.0] {
            for swap in [false, true] {
                for seed in 1..6 {
                    let (loud, soft) = (1000.0, 1000.0 / 10f64.powf(db / 20.0));
                    let (l, r) = if swap { two(seed, 1.0, soft, loud, 20.0) } else { two(seed, 1.0, loud, soft, 20.0) };
                    assert!(
                        l.clear() && r.clear() && l.lasted(210.0, 2110.0) && r.lasted(210.0, 2110.0),
                        "{db} dB {swap}: {l:?} {r:?}"
                    )
                }
            }
        }
    }
    /// The volume at its highest: the microphone cannot take it and the tops are cut off, which adds tones at 500 and 2,000 Hz.
    #[test]
    fn too_loud_is_still_the_right_pitch() {
        for (a, b) in
            [(30000.0, 30000.0), (40000.0, 15000.0), (15000.0, 40000.0), (60000.0, 45000.0), (60000.0, 12000.0)]
        {
            let (l, r) = two(9, 1.0, a, b, 40.0);
            assert!(
                l.clear() && r.clear() && l.lasted(210.0, 2110.0) && r.lasted(210.0, 2110.0),
                "{a} {b}: {l:?} {r:?}"
            )
        }
    }
    /// Overtones of a small speaker, as loud as the tones themselves and louder, in the short listen after sleep and after HOME
    #[test]
    fn overtones_are_not_a_wrong_clock() {
        for third in [0.1f64, 0.3, 1.0, 1.5] {
            for second in [0.0, 0.3, 1.0] {
                for seed in 1..5 {
                    let mut r = Room { seed };
                    let (a, b) = (3900.0, 1400.0);
                    let x: Vec<i16> = (0..(MIC_RATE * 1.82) as usize)
                        .map(|i| {
                            let t = i as f64 / MIC_RATE;
                            let y = if (0.217..1.42).contains(&t) {
                                let (p, q) = (TAU * 1000.0 * t + seed as f64, TAU * 1500.0 * t);
                                a * (p.sin() + second * (2.0 * p).sin() + third * (3.0 * p).sin())
                                    + b * (q.sin() + second * (2.0 * q).sin())
                            } else {
                                0.0
                            };
                            (y + 26.0 * r.noise()) as i16
                        })
                        .collect();
                    let (l, r) = hear_two(&x, MIC_RATE, [1000.0, 1500.0], 60.0);
                    assert!(
                        l.clear() && r.clear() && l.lasted(200.0, 1400.0) && r.lasted(200.0, 1400.0),
                        "{third} {second}: {l:?} {r:?}"
                    )
                }
            }
        }
    }
    #[test]
    fn a_wrong_clock_shows_whichever_side_is_louder() {
        for clock in [0.6875, 1.454_545_5, 0.5, 2.0] {
            for (a, b) in [(900.0, 900.0), (900.0, 300.0), (300.0, 900.0), (900.0, 150.0), (150.0, 900.0)] {
                let (l, r) = two(7, clock, a, b, 20.0);
                assert!(
                    l.found
                        && r.found
                        && !l.clear()
                        && !r.clear()
                        && (l.ratio as f64 - clock).abs() < 1e-3
                        && (r.ratio as f64 - clock).abs() < 1e-3,
                    "{clock} {a} {b}: {l:?} {r:?}"
                )
            }
        }
    }
    #[test]
    fn a_dead_side_is_not_a_wrong_clock() {
        for (a, b) in [(1000.0, 0.0), (0.0, 1000.0)] {
            let (l, r) = two(8, 1.0, a, b, 20.0);
            let (on, off) = if a > 0.0 { (l, r) } else { (r, l) };
            assert!(on.clear() && !off.found && off.ratio == 1.0, "{on:?} {off:?}")
        }
    }
    #[test]
    fn gaps_and_jumps() {
        let x = Room { seed: 4 }.record(1000.0, 900.0, 60.0, 0.1, 2.1, &[(0.5, 0.012), (1.1, 0.03), (1.6, 0.0)]);
        let h = hear(&x, MIC_RATE, 1000.0, 0.0);
        println!("{h:?}");
        assert_eq!(h.breaks, Some(3));
    }
    #[test]
    fn noisy_room_is_not_a_break() {
        for s in 0..40 {
            let x = Room { seed: 90 + s }.record(1000.0, 700.0, 500.0, 0.1, 2.1, &[]);
            let h = hear(&x, MIC_RATE, 1000.0, 0.0);
            assert!(h.found && matches!(h.breaks, None | Some(0)), "{h:?}")
        }
    }
    #[test]
    fn faint() {
        let x = Room { seed: 5 }.record(1000.0, 60.0, 200.0, 0.1, 2.1, &[]);
        let h = hear(&x, MIC_RATE, 1000.0, 0.0);
        println!("{h:?}");
        assert!(h.found && h.breaks.is_none())
    }
}
