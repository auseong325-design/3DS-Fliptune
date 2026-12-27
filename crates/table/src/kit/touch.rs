// SPDX-License-Identifier: GPL-3.0-only
//! One touch, one action: the thing under the pen goes down, and it is let go when the pen leaves the glass above it.
use super::{toward, Feel, Finger, LONG};
use ft_view::input::Phase;

/// The pen may leave a thing by so much without letting it go.
const NEAR: f32 = 8.0;

/// The present one of several things. It gets a pencil circle, and that is drawn in a fifth of a second.
#[derive(Clone, Copy, Debug)]
pub struct Chosen<T> {
    pub one: Option<T>,
    t: f32,
}
impl<T> Default for Chosen<T> {
    fn default() -> Self {
        Chosen { one: None, t: 0.0 }
    }
}
impl<T: Copy + PartialEq> Chosen<T> {
    /// It was chosen before the page came up: its circle is there.
    pub fn new(one: Option<T>) -> Chosen<T> {
        Chosen { one, t: 1.0 }
    }
    /// True when it was another one.
    pub fn set(&mut self, one: Option<T>) -> bool {
        let other = self.one != one;
        if other {
            *self = Chosen { one, t: 0.0 };
        }
        other
    }
    /// True while the circle is being drawn
    pub fn moves(&mut self, dt: f32) -> bool {
        toward(&mut self.t, 1.0, dt, ROUND)
    }
    /// How much of the circle round this thing is drawn: 0 when it is not the chosen one
    pub fn round(&self, t: T) -> f32 {
        if self.one == Some(t) {
            self.t
        } else {
            0.0
        }
    }
}
/// Seconds for a circle or a stroke of the pencil
pub const ROUND: f32 = 0.18;

/// Things of one kind (`T`: usually an enum) under the pen
#[derive(Clone, Copy, Debug)]
pub struct Press<T> {
    held: Option<T>,
    inside: bool,
    /// The one that is down and the one before it, on their way down and up
    seen: [(Option<T>, f32); 2],
    long: bool,
}
/// What the pen has done in this step
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did<T> {
    Nothing,
    /// It came down on this one.
    Down(T),
    /// It has rested on it for half a second. Nothing happens any more when it is let go.
    Long(T),
    /// It was let go on it: this is the time to act.
    Tap(T),
}
impl<T> Default for Press<T> {
    fn default() -> Self {
        Press { held: None, inside: false, seen: [(None, 0.0), (None, 0.0)], long: false }
    }
}
impl<T: Copy + PartialEq> Press<T> {
    /// `hit`: what lies at a place. Things smaller than 32x28 should answer a little beside themselves, too.
    pub fn step(&mut self, f: &Finger, hit: impl Fn((f32, f32)) -> Option<T>) -> Did<T> {
        match f.phase {
            Phase::Down => {
                (self.held, self.inside, self.long) = (hit(f.at), true, false);
                if let Some(t) = self.held {
                    if self.seen[0].0 != Some(t) {
                        self.seen[1] = self.seen[0];
                    }
                    self.seen[0] = (Some(t), 0.0);
                    return Did::Down(t);
                }
            }
            Phase::Held | Phase::Up => {
                let Some(t) = self.held else { return Did::Nothing };
                let ways = [(0.0, 0.0), (NEAR, 0.0), (-NEAR, 0.0), (0.0, NEAR), (0.0, -NEAR)];
                self.inside = ways.iter().any(|w| hit((f.at.0 + w.0, f.at.1 + w.1)) == Some(t));
                if f.phase == Phase::Up {
                    self.held = None;
                    if self.inside && !self.long {
                        return Did::Tap(t);
                    }
                } else if self.inside && !self.long && f.ms >= LONG {
                    self.long = true;
                    return Did::Long(t);
                }
            }
            Phase::None => self.held = None,
        }
        Did::Nothing
    }
    /// The movement of what is pressed. True while something moves.
    pub fn moves(&mut self, dt: f32) -> bool {
        let down = self.held.is_some() && self.inside;
        let a = toward(&mut self.seen[0].1, down as u8 as f32, dt, if down { 0.05 } else { 0.1 });
        let b = toward(&mut self.seen[1].1, 0.0, dt, 0.1);
        a || b
    }
    /// The one under the pen
    pub fn held(&self) -> Option<T> {
        self.held.filter(|_| self.inside)
    }
    /// The pen does something else now (it draws, it pushes): nothing is let go any more.
    pub fn forget(&mut self) {
        self.held = None;
    }
    /// A button of the console stands for this thing: it goes down on the glass as well.
    pub fn push(&mut self, t: T) {
        self.seen[1] = self.seen[0];
        self.seen[0] = (Some(t), 1.0);
    }
    pub fn feel(&self, t: T) -> Feel {
        let far = self.seen.iter().find(|s| s.0 == Some(t)).map_or(0.0, |s| s.1);
        Feel { down: self.held() == Some(t) || far > 0.5, t: far, ..Feel::default() }
    }
}
