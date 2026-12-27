// SPDX-License-Identifier: MIT
//! Tape on its way from one reel to the other (ECMA-34). How large the packs are and how far the hubs have turned follows from
//! the place on the tape alone, so nothing can drift: the same second of a song always looks the same.
use core::f64::consts::{PI, TAU};

/// Radius of a hub in cm, and the speed of the tape in cm/s
pub const HUB: f64 = 1.085;
pub const SPEED: f64 = 4.7625;
/// What one side of a cassette covers when it is wound up, in cm²: 30 minutes of 17 µm tape. Longer tapes are thinner.
const WOUND: f64 = 14.6;

/// One side of a cassette and where on it the song lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tape {
    /// 60, 90, 120 or 180, as printed on the label
    pub minutes: u16,
    /// Milliseconds: the side, what comes before the song, the song
    side: f64,
    before: f64,
    song: f64,
    /// What is missing on the left reel: a tape is as long as what is on it
    empty: f64,
}
impl Tape {
    /// The shortest cassette that holds the song. A song always lies at the same place of its tape.
    pub fn new(id: u32, len_ms: u32) -> Tape {
        let song = len_ms as f64;
        let minutes = [60, 90, 120].into_iter().find(|&m| song <= m as f64 * 30_000.0).unwrap_or(180);
        let side = song.max(minutes as f64 * 30_000.0);
        // golden ratio: neighbours lie far apart
        let share = id.wrapping_mul(0x9E37_79B9) as f64 / 4_294_967_296.0;
        Tape { minutes, side, before: (side - song) * (0.15 + 0.6 * share), song, empty: 0.0 }
    }
    /// One side of a mixtape with so much on it: the left reel holds just that. `minutes`: of both sides
    pub fn side(minutes: u16, ms: u32) -> Tape {
        let (side, song) = (minutes as f64 * 30_000.0, ms as f64);
        Tape { minutes, side, before: 0.0, song, empty: side - song }
    }
    /// cm² of tape edge for each millisecond, over pi
    fn grow(&self) -> f64 {
        WOUND / PI / self.side
    }
    /// How thick the tape is, in cm
    fn thick(&self) -> f64 {
        WOUND / (self.side * (SPEED / 1000.0))
    }
    /// Milliseconds of tape on a reel: 0 left (gives), 1 right (takes)
    fn on(&self, reel: usize, ms: f64) -> f64 {
        let right = self.before + ms;
        if reel == 0 {
            self.side - self.empty - right
        } else {
            right
        }
    }
    /// Radius of the pack in cm
    pub fn radius(&self, reel: usize, ms: f64) -> f64 {
        libm::sqrt(HUB * HUB + self.on(reel, ms).max(0.0) * self.grow())
    }
    /// Layers of tape on a reel: how often its hub has turned since it was empty
    pub fn turns(&self, reel: usize, ms: f64) -> f64 {
        (self.radius(reel, ms) - HUB) / self.thick()
    }
    /// How far the hub is turned, 0 to 2 pi, counter-clockwise
    pub fn angle(&self, reel: usize, ms: f64) -> f32 {
        self.radius_angle(reel, ms).1
    }
    /// The hub, pack and pencil share one square root per reel. Keep the
    /// fractional turn in double precision even near the end of a long tape.
    pub(super) fn radius_angle(&self, reel: usize, ms: f64) -> (f32, f32) {
        let radius = self.radius(reel, ms);
        let layers = (radius - HUB) / self.thick();
        let part = layers - (layers as i64) as f64;
        (radius as f32, (if reel == 0 { 1.0 - part } else { part } * TAU) as f32)
    }
    /// The place after a hub was turned by `angle` from `ms` on. Both reels hang on the same tape. Stops at the ends of the song.
    pub fn wind(&self, reel: usize, ms: f64, angle: f32) -> f64 {
        let out = if reel == 0 { -angle } else { angle } as f64;
        let r = (self.radius(reel, ms) + out * self.thick() / TAU).max(HUB);
        let on = (r * r - HUB * HUB) / self.grow();
        let right = if reel == 0 { self.side - self.empty - on } else { on };
        (right - self.before).clamp(0.0, self.song)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pack_and_the_pencil_agree_to_the_last_turn() {
        for length in [180_000, 3_600_000, 5_400_000, 86_400_000] {
            let tape = Tape::new(8, length);
            for ms in [0.0, 1.0, length as f64 * 0.57, length as f64 - 1.0, length as f64] {
                for reel in 0..2 {
                    let layers = tape.turns(reel, ms);
                    let part = layers - libm::floor(layers);
                    let angle = (if reel == 0 { 1.0 - part } else { part } * TAU) as f32;
                    assert_eq!(tape.radius_angle(reel, ms), (tape.radius(reel, ms) as f32, angle));
                }
            }
        }
    }
    #[test]
    fn a_c60() {
        let t = Tape::new(1, 200_000);
        assert_eq!(t.minutes, 60);
        // 30 minutes of 17 µm tape: 85.7 m, a full pack of 48 mm
        assert!((t.thick() * 1e4 - 17.0).abs() < 0.1);
        let full = libm::sqrt(HUB * HUB + WOUND / PI);
        assert!((full - 2.41).abs() < 0.01);
        for ms in [0.0, 100_000.0, 200_000.0] {
            let (l, r) = (t.radius(0, ms), t.radius(1, ms));
            assert!(l > HUB && r > HUB && l < full && r < full);
            // both together are always the same tape
            assert!((l * l + r * r - full * full - HUB * HUB).abs() < 1e-9);
        }
    }
    #[test]
    fn hubs_turn_as_fast_as_the_tape_runs() {
        let t = Tape::new(7, 240_000);
        for reel in 0..2 {
            for s in [5.0, 60.0, 200.0] {
                let (a, b) = (t.angle(reel, s * 1000.0), t.angle(reel, s * 1000.0 + 100.0));
                let turned = (b - a).rem_euclid(TAU as f32) as f64;
                let want = SPEED * 0.1 / t.radius(reel, s * 1000.0);
                assert!((turned - want).abs() < 2e-3, "{turned} {want}");
            }
        }
    }
    #[test]
    fn one_turn_moves_one_layer() {
        let t = Tape::new(3, 200_000);
        for reel in 0..2 {
            let (at, sign) = (60_000.0, if reel == 0 { -1.0 } else { 1.0 });
            let to = t.wind(reel, at, TAU as f32);
            let cm = (to - at) / 1000.0 * SPEED;
            assert!((cm - TAU * t.radius(reel, at)).abs() < 0.05, "{cm}");
            assert!((t.angle(reel, to) - t.angle(reel, at)).abs() < 1e-3);
            assert!(((t.radius(reel, to) - t.radius(reel, at)) - sign * t.thick()).abs() < 1e-6);
            assert!((t.wind(reel, to, -TAU as f32) - at).abs() < 0.1);
        }
        assert_eq!(t.wind(1, 100.0, -50.0), 0.0);
        assert_eq!(t.wind(1, 199_900.0, 50.0), 200_000.0);
    }
    #[test]
    fn any_length() {
        for len in [0, 1, 3_000, 1_800_001, 5_000_000, 40_000_000, u32::MAX] {
            let t = Tape::new(len, len);
            for ms in [0.0, len as f64 / 2.0, len as f64, len as f64 + 1e6] {
                for reel in 0..2 {
                    assert!(t.radius(reel, ms) >= HUB && t.radius(reel, ms) < 2.8);
                    assert!((0.0..=core::f32::consts::TAU).contains(&t.angle(reel, ms)));
                    let w = t.wind(reel, ms, 1.0);
                    assert!((0.0..=len as f64).contains(&w));
                }
            }
        }
        assert_eq!(Tape::new(0, 1_800_001).minutes, 90);
        assert_eq!(Tape::new(0, 40_000_000).minutes, 180);
    }
}
