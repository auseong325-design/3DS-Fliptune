// SPDX-License-Identifier: GPL-3.0-only
//! The bells of the timer and the alarm, struck anew every time so that no two of them are quite the same: a metal cup
//! sounds with a few tones of its own, and every stroke adds to what is still ringing.
use alloc::vec::Vec;
use ft_base::Rng;
use ft_view::model::{Clock, Voice};

const RATE: u32 = 24_000;
/// Tones of a small cup: pitch, loudness, and seconds until a thousandth is left. The second of each pair lies a little beside
/// the first, because no cup is quite round: that is what makes a bell shimmer.
const TONES: [(f32, f32, f32); 7] = [
    (1.0, 0.5, 2.2),
    (1.004, 0.35, 2.0),
    (2.71, 0.4, 1.2),
    (2.723, 0.2, 1.1),
    (5.15, 0.16, 0.5),
    (8.3, 0.06, 0.2),
    (0.5, 0.05, 0.3),
];
/// Something that swings by itself and dies away: y = a * y1 - b * y2
#[derive(Clone, Copy, Default)]
struct Swing {
    a: f32,
    b: f32,
    y: [f32; 2],
}
/// Strokes: milliseconds, which cup, how hard. The last value of the sound is 0.
fn ring(ms: u32, cups: &[f32], strokes: &[(u32, usize, f32)]) -> Voice {
    let mut samples = Vec::new();
    let n = (ms * (RATE / 1000)) as usize;
    if samples.try_reserve_exact(n).is_err() {
        return Voice::default();
    }
    let mut swings: Vec<Swing> = Vec::new();
    for &hz in cups {
        swings.extend(TONES.iter().map(|t| {
            let r = libm::expf(-6.9 / (t.2 * RATE as f32));
            let w = core::f32::consts::TAU * hz * t.0 / RATE as f32;
            // tones above the end of what can be heard here stay silent
            if hz * t.0 > 0.45 * RATE as f32 {
                Swing::default()
            } else {
                Swing { a: 2.0 * r * libm::cosf(w), b: r * r, y: [0.0; 2] }
            }
        }));
    }
    let mut strokes = strokes.iter().peekable();
    let tail = (RATE / 5) as f32;
    for i in 0..n {
        while let Some((_, cup, hard)) = strokes.next_if(|s| (s.0 * (RATE / 1000)) as usize <= i) {
            for (s, t) in swings[cup * TONES.len()..].iter_mut().zip(&TONES) {
                // a push that makes it swing as high as it is loud: sin(w) of it is gained with every step
                let sin = libm::sqrtf((1.0 - s.a * s.a / (4.0 * s.b.max(1e-9))).max(0.0));
                s.y[1] -= hard * t.1 * sin;
            }
        }
        let mut y = 0.0;
        for s in &mut swings {
            let v = s.a * s.y[0] - s.b * s.y[1];
            s.y = [v, s.y[0]];
            y += v;
        }
        let end = ((n - 1 - i) as f32 / tail).min(1.0);
        samples.push((y * end * 11_000.0).clamp(-32_767.0, 32_767.0) as i16);
    }
    Voice { rate: RATE, samples }
}
/// The timer: one stroke, which rings out. The alarm: a hammer between two cups, with a pause.
pub fn bell(which: Clock, seed: u32) -> Voice {
    let mut r = Rng::new(seed);
    let mut a_little = |by: f32| r.range(1.0 - by, 1.0 + by);
    match which {
        Clock::Timer => ring(2_600, &[1_880.0 * a_little(0.004)], &[(0, 0, a_little(0.12))]),
        Clock::Alarm => {
            let mut at = 0.0;
            let strokes: Vec<_> = (0..22)
                .map(|i| {
                    let s = (at as u32, i % 2, 0.42 * a_little(0.25));
                    at += 62.0 * a_little(0.08);
                    s
                })
                .collect();
            ring(2_600, &[1_640.0, 2_015.0], &strokes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bells_ring_out() {
        for which in [Clock::Timer, Clock::Alarm] {
            let (a, b) = (bell(which, 1), bell(which, 2));
            assert_ne!(a, b);
            let loud = |v: &[i16]| v.iter().map(|v| v.unsigned_abs()).max().unwrap();
            let n = a.samples.len();
            let first = loud(&a.samples[..n / 2]);
            assert!((9_000..30_000).contains(&first), "{which:?} {first}");
            assert!(loud(&a.samples[n - 2_400..]) < first / 6 && a.samples[n - 1] == 0);
            assert!(a.samples.iter().all(|v| v.unsigned_abs() < 32_767), "never too loud");
        }
    }
}
