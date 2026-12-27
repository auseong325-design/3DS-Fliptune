// SPDX-License-Identifier: MIT
//! Moving pictures for the upper screen.
use crate::model::{Model, Playing, Setting};
use ft_draw::{List, Rect, Type};

pub mod book;
pub mod crates;
pub mod lagoon;
pub mod opening;
pub mod saver;
pub mod shop;

/// What a scene may know of this moment.
pub struct Moment<'a> {
    pub model: &'a dyn Model,
    /// Seconds since the last frame, at most 0.1
    pub dt: f32,
    /// Seconds since the app began
    pub time: f64,
    /// See `Input::tilt`
    pub tilt: (f32, f32),
    /// 0 to 1; at 0 only one picture is drawn
    pub depth: f32,
}
impl Moment<'_> {
    pub fn wide(&self) -> bool {
        self.model.status().wide && self.model.setting(Setting::Wide) == 1
    }
    /// The owner wants nothing to move by itself.
    pub fn still(&self) -> bool {
        self.model.setting(Setting::Motion) == 0
    }
    /// A song is heard, and the scene shows it: something turns, swims or follows the loudness. Else it stands as in a pause.
    pub fn plays(&self) -> bool {
        self.model.now().state == Playing::Yes && !self.still()
    }
    /// `dt` for a title that is too long and runs
    pub fn run(&self) -> f32 {
        if self.still() {
            0.0
        } else {
            self.dt
        }
    }
}
pub trait Scene {
    /// The group of assets it draws from
    fn group(&self) -> u16;
    /// Moves on. False: the picture is the same as before and need not be drawn.
    fn step(&mut self, m: &Moment) -> bool;
    /// `step` said so: milliseconds until it looks different all the same, because of a long title that runs.
    fn rest(&self) -> u32 {
        u32::MAX
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// A note at the glass can hide some of the scene from both eyes.
    fn draw_under(&mut self, m: &Moment, l: &mut List, t: &mut Type, _note: Option<Rect>) {
        self.draw(m, l, t);
    }
}
