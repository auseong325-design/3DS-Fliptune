// SPDX-License-Identifier: GPL-3.0-only
//! The way back into the drawer: in the bar of the toys, or at the left end of the tool tray of pages that draw.
use super::{Clock, Did, Hand, Pen, Press, SHADE};
use crate::art::table as art;
use alloc::vec::Vec;
use ft_draw::{Rect, Rgba};
use ft_view::{
    kit::Run,
    scene::Moment,
    toy::bar::{self, Button},
    Intent,
};

/// The part of the lower screen for work, over the bar and over the tray
pub const WORK: Rect = Rect::new(0.0, 0.0, 320.0, 204.0);
/// The tray, and what of it is free for tools
pub const TRAY: Rect = Rect::new(0.0, 200.0, 320.0, 40.0);
pub const TOOLS: Rect = Rect::new(34.0, 200.0, 286.0, 40.0);

/// Back, the song, its time, pause
#[derive(Default)]
pub struct Bar {
    press: Press<Which>,
    clock: Clock,
    /// A title that is too long moves through the bar once.
    song: u32,
    name: Run,
    /// The hand has touched the way back.
    pub back: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Back,
    Pause,
}
impl Bar {
    /// True when it has to be drawn again.
    pub fn step(&mut self, m: &Moment, hand: &Hand, out: &mut Vec<Intent>) -> bool {
        let song = m.model.now().id;
        if song != self.song {
            self.song = song;
            self.name.begin();
        }
        let name = self.name.step(m.dt);
        let at = |p| {
            Button::at(p, m.model).map(|b| match b {
                Button::Back => Which::Back,
                Button::Pause => Which::Pause,
            })
        };
        match self.press.step(&hand.finger, at) {
            Did::Tap(Which::Back) => self.back = true,
            Did::Tap(Which::Pause) => bar::pause(m.model, out),
            _ => {}
        }
        let ticks = self.clock.step(m);
        self.press.moves(m.dt) || ticks || name
    }
    /// Milliseconds until the title has to be drawn again, for `Toy::rest`
    pub fn rest(&self) -> u32 {
        self.name.rest()
    }
    /// Instead of `step` while a note lies over the desk: the clock goes on, and nothing in the bar can be touched.
    pub fn waits(&mut self, m: &Moment) -> bool {
        self.press.forget();
        self.step(m, &Hand::default(), &mut Vec::new())
    }
    /// Only the way back, for a page that has made the song wait: step and picture
    pub fn step_back(&mut self, m: &Moment, hand: &Hand) -> bool {
        let at = |p| Button::at(p, m.model).filter(|b| *b == Button::Back).map(|_| Which::Back);
        self.back |= self.press.step(&hand.finger, at) == Did::Tap(Which::Back);
        self.press.moves(m.dt)
    }
    pub fn draw_back(&mut self, p: &mut Pen, word: &str) {
        self.name.hidden();
        bar::draw_back(p.l, p.t, self.press.held() == Some(Which::Back), word);
    }
    pub fn draw(&mut self, p: &mut Pen) {
        let pressed = self.press.held().map(|w| match w {
            Which::Back => Button::Back,
            Which::Pause => Button::Pause,
        });
        self.name.drawn(bar::draw(p.l, p.t, p.m.model, pressed, self.name.since, 0.0));
    }
}
/// The shallow tray for tools at the foot of the lower screen, with the way back at its left end. The tools in `TOOLS` belong to
/// the page.
#[derive(Default)]
pub struct Tray {
    press: Press<()>,
    pub back: bool,
}
impl Tray {
    pub fn step(&mut self, m: &Moment, hand: &Hand) -> bool {
        if let Did::Tap(()) = self.press.step(&hand.finger, |(x, y)| (x < TOOLS.x && y >= TRAY.y).then_some(())) {
            self.back = true;
        }
        self.press.moves(m.dt)
    }
    pub fn draw(&self, p: &mut Pen) {
        p.l.sprite(&art::TRAY, 0.0, TRAY.y, Rgba::WHITE, 0.0);
        let down = self.press.feel(()).down;
        if down {
            // the finger lies in the hollow
            p.l.nine(&art::SHADOW, Rect::new(0.0, TRAY.y - 2.0, 38.0, 44.0), SHADE.fade(0.8), 0.0);
        }
        p.l.sprite(&ft_view::art::cassette::ARROW, 13.0, TRAY.y + 15.0 + down as u8 as f32, super::INK, 0.0);
    }
}
