// SPDX-License-Identifier: MIT
//! How loud a song is, as ITU-R BS.1770 measures it: what the ear does with high and low tones (two filters), the energy of
//! pieces of 400 ms, and the mean of those that are no pauses. Most files do not carry this number.
//! About 25 multiplications for a frame. No decisions here: the player turns the number into a volume.
use crate::{Frame, Rate};

/// So many hundred milliseconds are one piece; the next one begins a hundred later.
const OVERLAP: usize = 4;
/// Pieces are counted by their loudness, in steps of half a decibel from -70 on. Everything below is a pause.
const FLOOR: f32 = -70.0;
const STEPS: usize = 160;

/// One filter for both sides: `b0 b1 b2 a1 a2`, and what it remembers
#[derive(Clone, Copy)]
struct Filter {
    k: [f32; 5],
    z: [[f32; 2]; 2],
}
impl Filter {
    fn run(&mut self, side: usize, x: f32) -> f32 {
        let ([b0, b1, b2, a1, a2], z) = (self.k, &mut self.z[side]);
        let y = b0 * x + z[0];
        z[0] = b1 * x - a1 * y + z[1];
        z[1] = b2 * x - a2 * y;
        y
    }
}
/// The filters of the standard, which gives numbers for 48 kHz only, for any rate.
fn filters(rate: f64) -> [Filter; 2] {
    let make = |f: f64, q: f64, up: Option<(f64, f64)>| {
        let k = libm::tan(core::f64::consts::PI * f / rate);
        let (kk, kq) = (k * k, k / q);
        let a0 = 1.0 + kq + kk;
        let b = match up {
            Some((v, b)) => [v + b * kq + kk, 2.0 * (kk - v), v - b * kq + kk].map(|b| b / a0),
            None => [1.0, -2.0, 1.0],
        };
        let k = [b[0], b[1], b[2], 2.0 * (kk - 1.0) / a0, (1.0 - kq + kk) / a0].map(|v| v as f32);
        Filter { k, z: [[0.0; 2]; 2] }
    };
    [
        // the head: high tones are louder by 4 dB
        make(1_681.974_450_955_533, 0.707_175_236_955_419_6, Some((1.584_864_701_130_855, 1.258_720_930_232_561_7))),
        // the ear hardly notices the lowest ones
        make(38.135_470_876_024_44, 0.500_327_037_323_877_3, None),
    ]
}

pub struct Meter {
    filters: [Filter; 2],
    /// Frames in 100 ms, and how many are still missing in the present ones
    tenth: u32,
    left: u32,
    /// Energy of the present 100 ms and of those before
    sum: f32,
    past: [f32; OVERLAP],
    seen: usize,
    count: [u32; STEPS],
    peak: f32,
}
/// Of a whole song, in decibels below full scale (LUFS), and the largest value in it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    pub lufs: f32,
    pub peak: f32,
}
impl Meter {
    pub fn new(rate: Rate) -> Meter {
        let tenth = (rate.frames(100) as u32).max(1);
        Meter {
            filters: filters(rate.f64()),
            tenth,
            left: tenth,
            sum: 0.0,
            past: [0.0; OVERLAP],
            seen: 0,
            count: [0; STEPS],
            peak: 0.0,
        }
    }
    /// Another song begins.
    pub fn reset(&mut self) {
        self.filters.iter_mut().for_each(|f| f.z = [[0.0; 2]; 2]);
        (self.left, self.sum, self.seen, self.peak) = (self.tenth, 0.0, 0, 0.0);
        self.count = [0; STEPS];
    }
    pub fn run(&mut self, mut x: &[Frame]) {
        while !x.is_empty() {
            let (now, rest) = x.split_at(x.len().min(self.left as usize));
            let [mut head, mut ear] = self.filters;
            let (mut sum, mut peak) = (self.sum, self.peak);
            for f in now {
                for side in 0..2 {
                    peak = peak.max(f[side].abs());
                    let y = ear.run(side, head.run(side, f[side]));
                    sum += y * y;
                }
            }
            (self.filters, self.sum, self.peak) = ([head, ear], sum, peak);
            self.left -= now.len() as u32;
            if self.left == 0 {
                self.piece();
            }
            x = rest;
        }
    }
    fn piece(&mut self) {
        self.past[self.seen % OVERLAP] = self.sum;
        self.seen += 1;
        (self.sum, self.left) = (0.0, self.tenth);
        if self.seen >= OVERLAP {
            let energy = self.past.iter().sum::<f32>() / (OVERLAP as f32 * self.tenth as f32);
            let step = (lufs(energy) - FLOOR) * 2.0;
            if step >= 0.0 {
                self.count[(step as usize).min(STEPS - 1)] += 1;
            }
        }
    }
    /// Silence is -70 LUFS.
    pub fn result(&self) -> Loudness {
        let mean = |from: usize| {
            let (mut sum, mut n) = (0.0f64, 0u32);
            for (i, &c) in self.count.iter().enumerate().skip(from).filter(|c| *c.1 > 0) {
                sum += c as f64 * energy(FLOOR + 0.25 + i as f32 * 0.5) as f64;
                n += c;
            }
            (n > 0).then(|| lufs((sum / n as f64) as f32))
        };
        // what is 10 dB below the rest does not count
        let gated = mean(0).and_then(|all| mean(((all - 10.0 - FLOOR) * 2.0).max(0.0) as usize));
        let lufs = gated.unwrap_or_else(|| {
            // shorter than one piece: all there is
            let tenths = self.seen.min(OVERLAP - 1);
            let frames = tenths as u32 * self.tenth + self.tenth - self.left;
            let sum = self.sum + self.past[..tenths].iter().sum::<f32>();
            if self.seen < OVERLAP && frames > 0 {
                lufs(sum / frames as f32)
            } else {
                FLOOR
            }
        });
        Loudness { lufs: lufs.max(FLOOR), peak: self.peak }
    }
}
impl Loudness {
    /// Of the song as it was before somebody made it louder or softer by this.
    pub fn without(self, gain: f32) -> Loudness {
        Loudness { lufs: self.lufs - 20.0 * libm::log10f(gain), peak: self.peak / gain }
    }
}
fn lufs(energy: f32) -> f32 {
    if energy > 0.0 {
        10.0 * libm::log10f(energy) - 0.691
    } else {
        f32::MIN
    }
}
fn energy(lufs: f32) -> f32 {
    libm::powf(10.0, (lufs + 0.691) / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(m: &mut Meter, rate: Rate, hz: f64, level: f32, ms: u64) {
        let x: Vec<Frame> = (0..rate.frames(ms))
            .map(|i| [libm::sin(i as f64 * hz / rate.f64() * core::f64::consts::TAU) as f32 * level; 2])
            .collect();
        x.chunks(700).for_each(|x| m.run(x));
    }
    /// EBU Tech 3341: a tone of 1 kHz with peaks at -23 dB on both sides is -23 LUFS.
    #[test]
    fn a_tone() {
        for rate in [Rate::NDSP, Rate::hz(44_100), Rate::hz(48_000), Rate::CSND] {
            for db in [-23.0f32, -33.0, -6.0] {
                let mut m = Meter::new(rate);
                let level = libm::powf(10.0, db / 20.0);
                sine(&mut m, rate, 1_000.0, level, 20_000);
                let l = m.result();
                assert!((l.lufs - db).abs() < 0.3 && (l.peak / level - 1.0).abs() < 0.01, "{rate:?} {db}: {l:?}");
            }
        }
    }
    /// The same document, cases 3 and 4: quiet parts do not make a song softer.
    #[test]
    fn pauses_do_not_count() {
        let (rate, tone) = (Rate::NDSP, |db: f32| libm::powf(10.0, db / 20.0));
        let mut m = Meter::new(rate);
        for (db, ms) in [(-72.0, 10_000), (-36.0, 10_000), (-23.0, 60_000), (-36.0, 10_000), (-72.0, 10_000)] {
            sine(&mut m, rate, 1_000.0, tone(db), ms);
        }
        assert!((m.result().lufs + 23.0).abs() < 0.3, "{:?}", m.result());
        m.reset();
        let silence = Loudness { lufs: -70.0, peak: 0.0 };
        assert_eq!(m.result(), silence);
        sine(&mut m, rate, 1_000.0, 0.0, 5_000);
        assert_eq!(m.result(), silence);
        m.reset();
        sine(&mut m, rate, 1_000.0, 0.5, 350);
        assert!((m.result().lufs + 6.0).abs() < 0.3, "shorter than one piece: {:?}", m.result());
    }
    #[test]
    fn low_and_high_tones() {
        let at = |hz: f64| {
            let mut m = Meter::new(Rate::hz(48_000));
            sine(&mut m, Rate::hz(48_000), hz, 0.1, 5_000);
            m.result().lufs + 20.0
        };
        assert!(at(30.0) < -5.0 && (3.0..4.0).contains(&at(6_000.0)), "{} {}", at(30.0), at(6_000.0));
    }
}
