// SPDX-License-Identifier: GPL-3.0-only
//! The drawer pushed sideways by the pen, the pad or the thing that was chosen. It has weight: it follows the hand, runs on when
//! it is let go, runs harder where a board between two compartments comes to the edge of the screen, and gives a little at its
//! ends.
use ft_view::kit;

/// Widths of the three floors, the board between them, everything together
pub const ROOMS: [f32; 3] = [460.0, 330.0, 640.0];
pub const WALL: f32 = 11.0;
pub const WIDE: f32 = ROOMS[0] + ROOMS[1] + ROOMS[2] + 2.0 * WALL;
/// The point of the floor in the middle of the screen, at the left and at the right end
pub const FIRST: f32 = 141.0;
pub const LAST: f32 = WIDE - FIRST;
/// Here a board stands at the edge of the screen and a bit of the next compartment is seen behind it.
const STOPS: [f32; 4] = [333.0, 597.0, 675.0, 939.0];
const NEAR: f32 = 26.0;
/// Where the drawer stands when it is pulled open for the first time, with things at `x` from the left: at the first one in the
/// compartment that has the most of them, and not across a board
pub fn opens_at(x: impl Iterator<Item = f32> + Clone) -> Option<f32> {
    let room = |x: f32| (x > ROOMS[0]) as usize + (x > ROOMS[0] + WALL + ROOMS[1]) as usize;
    let most = (0..ROOMS.len()).max_by_key(|&i| x.clone().filter(|&x| room(x) == i).count())?;
    let first = x.filter(|&x| room(x) == most).min_by(f32::total_cmp)?;
    let (from, to) = [(FIRST, STOPS[0]), (STOPS[1], STOPS[2]), (STOPS[3], LAST)][most];
    Some(libm::roundf((first - 100.0).clamp(from, to)))
}

#[derive(Clone, Debug)]
pub struct Push {
    /// The point of the floor in the middle of the screen
    pub at: f32,
    speed: f32,
    to: Option<f32>,
    /// The point of the floor that the pen holds
    held: Option<f32>,
}
impl Push {
    pub fn new(at: f32) -> Push {
        Push { at, speed: 0.0, to: None, held: None }
    }
    /// The pen lies at `x` and takes the floor along.
    pub fn hold(&mut self, x: f32) {
        let held = *self.held.get_or_insert(self.at + x - 160.0);
        let at = held - x + 160.0;
        self.at = at.clamp(FIRST - 40.0, LAST + 40.0);
        if at < FIRST {
            self.at = FIRST - soft(FIRST - at);
        } else if at > LAST {
            self.at = LAST + soft(at - LAST);
        }
        (self.speed, self.to) = (0.0, None);
    }
    /// `speed`: of the pen, points a second
    pub fn let_go(&mut self, speed: f32) {
        if self.held.take().is_some() {
            self.speed = (-speed).clamp(-1600.0, 1600.0);
        }
    }
    /// Whatever moves it stops at once: a hand lies on it.
    pub fn stop(&mut self) {
        (self.speed, self.to, self.held) = (0.0, None, None);
    }
    /// Brings `x` into sight, `room` points from the edge of the screen.
    pub fn see(&mut self, x: f32, room: f32) {
        let now = self.to.unwrap_or(self.at);
        let to = now.clamp(x - 160.0 + room, x + 160.0 - room).clamp(FIRST, LAST);
        if (to - now).abs() > 0.5 {
            self.to = Some(libm::roundf(to));
        }
    }
    pub fn moving(&self) -> bool {
        self.speed.abs() > 40.0
    }
    /// `pad`: how far it is pushed to the right, -1 to 1. True while it moves.
    pub fn step(&mut self, dt: f32, pad: f32) -> bool {
        if self.held.is_some() {
            return true;
        }
        let over = (pad.abs() - 0.2).max(0.0) / 0.8;
        let pad = over * over * pad.signum();
        let ends = self.at < FIRST || self.at > LAST;
        if pad == 0.0 && self.to.is_none() && self.speed == 0.0 && !ends {
            return false;
        }
        let n = libm::ceilf(dt / 0.008).max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.part(h, pad);
        }
        let end = self.at.clamp(FIRST, LAST);
        if pad == 0.0 && self.speed.abs() < 5.0 {
            let to = self.to.unwrap_or(end);
            if (self.at - to).abs() < 0.6 || self.to.is_none() && end == self.at {
                // a floor that rests lies on whole points
                (self.at, self.speed, self.to) = (libm::roundf(self.at.clamp(FIRST, LAST)), 0.0, None);
            }
        }
        true
    }
    fn part(&mut self, h: f32, pad: f32) {
        let end = self.at.clamp(FIRST, LAST);
        let pull = if pad != 0.0 {
            self.to = None;
            (pad * 640.0 - self.speed) * 8.0
        } else if let Some(to) = self.to {
            170.0 * (to - self.at) - 26.0 * self.speed
        } else {
            let far = STOPS.iter().map(|s| (self.at - s).abs()).fold(NEAR, f32::min);
            -(3.0 + 7.0 * (1.0 - far / NEAR)) * self.speed
        };
        let back = if end == self.at { 0.0 } else { 260.0 * (end - self.at) - 26.0 * self.speed };
        self.speed += (pull + back) * h;
        self.at += self.speed * h;
    }
}
fn soft(d: f32) -> f32 {
    40.0 * kit::ease(d / 260.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest(p: &mut Push) -> u32 {
        (0..600).find(|_| !p.step(1.0 / 60.0, 0.0)).expect("it comes to rest")
    }
    #[test]
    fn runs_on_and_rests_on_whole_points() {
        let mut p = Push::new(300.0);
        p.hold(200.0);
        p.hold(150.0);
        assert_eq!(p.at, 350.0);
        p.let_go(-900.0);
        assert!(rest(&mut p) < 200);
        assert!(p.at > 480.0 && p.at < 700.0 && p.at == libm::roundf(p.at), "{}", p.at);
        // quickly over a board, slowly it stays near it
        let mut p = Push::new(300.0);
        p.held = Some(0.0);
        p.let_go(-160.0);
        rest(&mut p);
        assert!((p.at - STOPS[0]).abs() < NEAR, "{}", p.at);
    }
    #[test]
    fn gives_at_the_ends() {
        let mut p = Push::new(FIRST);
        p.hold(100.0);
        p.hold(300.0);
        assert!(p.at < FIRST - 10.0 && p.at > FIRST - 40.1);
        p.let_go(0.0);
        rest(&mut p);
        assert_eq!(p.at, FIRST);
        for _ in 0..900 {
            p.step(1.0 / 60.0, 1.0);
        }
        rest(&mut p);
        assert_eq!(p.at, LAST);
    }
    #[test]
    fn brings_things_into_sight() {
        let mut p = Push::new(FIRST);
        p.see(700.0, 60.0);
        rest(&mut p);
        assert_eq!(p.at, 600.0);
        p.see(650.0, 60.0);
        assert!(!p.step(0.1, 0.0));
        // one long picture does not throw it anywhere
        p.see(WIDE, 0.0);
        p.step(0.1, 0.0);
        assert!(p.at.is_finite() && p.at <= LAST + 40.0);
    }
}
