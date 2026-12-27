// SPDX-License-Identifier: MIT
//! When nobody touches the console: a saver comes up on the upper screen, later both go dark. The lower one is dark from the
//! beginning, only a line that says how to get rid of the saver stands there for a moment.
use crate::{
    model::{Model, Setting},
    scene::{
        saver::{veil, Kind, Saver, COMING, DARK},
        Moment,
    },
    skin::Theme,
    words::Words,
    Fresh, Intent, MANY,
};
use alloc::vec::Vec;
use ft_draw::{Align, Font, List, Rect, Rgba, Type};

/// Milliseconds without a touch. `u32::MAX`: never
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    pub saver: u32,
    pub dark: u32,
}
/// The saver comes after this time when the screens never go dark
const ALONE: u32 = 60_000;
/// Then it stays so long
const STAY: u32 = 30 * 60_000;
/// Its pictures may take so long to come from the card; after that the screens go dark without it
pub const WAIT: u32 = 8_000;
/// They are asked for so long before
const AHEAD: u32 = 15_000;

impl Times {
    pub fn of(m: &dyn Model) -> Times {
        let dim = match m.setting(Setting::Dim).max(0) as u32 {
            0 => u32::MAX,
            s => s.saturating_mul(1000),
        };
        match Kind::of(m.setting(Setting::Saver)) {
            None => Times { saver: u32::MAX, dark: dim },
            Some(_) if dim == u32::MAX => Times { saver: ALONE, dark: dim },
            // beside the bed, in its cradle, it is a clock for the whole night
            Some(_) if m.status().charging => Times { saver: dim, dark: u32::MAX },
            Some(_) => Times { saver: dim, dark: dim.saturating_add(STAY) },
        }
    }
    /// The pictures of the saver will be wanted soon
    pub fn near(&self, idle: u32) -> bool {
        self.saver != u32::MAX && idle.saturating_add(AHEAD) >= self.saver
    }
    /// Milliseconds until the next of these moments
    pub fn rest(&self, idle: u32) -> u32 {
        let all = [self.saver.saturating_sub(AHEAD), self.saver, self.dark];
        all.into_iter().filter(|&t| t != u32::MAX && t > idle).min().map_or(u32::MAX, |t| t - idle)
    }
}

/// Seconds for which the line on the lower screen stays, and in which it goes
const HINT: f32 = 5.0;
const GOING: f32 = 0.5;

/// The empty water clock stays so long: its last drop is still heard
const EMPTY: u32 = 5_000;

pub struct Guard {
    saver: Saver,
    /// What both screens showed before
    old: [List; 2],
    /// Another saver has begun, and what it goes over from is still the last picture
    begins: bool,
    /// Milliseconds since this saver has had nothing to tell any more
    empty: u32,
    age: f32,
    /// Nothing more to be seen below: its light can go out
    out: bool,
    /// It counts as moved on
    fresh: Fresh,
    /// Letters or pictures have come: both screens are made again
    again: bool,
}
impl Guard {
    pub fn new(kind: Kind, old: [List; 2]) -> Guard {
        let old = old.map(|l| if l.verts.len() < MANY { l } else { List::default() });
        Guard {
            saver: Saver::new(kind),
            old,
            begins: false,
            empty: 0,
            age: 0.0,
            out: false,
            fresh: Fresh::default(),
            again: false,
        }
    }
    pub fn again(&mut self) {
        self.again = true;
    }
    /// The saver that fits now: the timer of a water clock may have run out.
    pub fn fit(&mut self, kind: Kind, ms: u32) {
        self.empty = if kind == self.saver.kind() { 0 } else { self.empty + ms };
        if self.empty >= EMPTY {
            (self.saver, self.empty, self.begins) = (Saver::new(kind), 0, true);
        }
    }
    #[cfg(test)]
    pub fn kind(&self) -> Kind {
        self.saver.kind()
    }
    pub fn is_below_out(&self) -> bool {
        self.out
    }
    /// `ms`: since the last frame, however long the console has rested
    pub fn step(&mut self, w: &Moment, ms: u32, out: &mut Vec<Intent>) -> Fresh {
        let was = self.age;
        self.age += if was < COMING { w.dt } else { ms as f32 / 1000.0 };
        let bottom = was == 0.0 || was < COMING || self.age > HINT && was < HINT + GOING;
        self.out = !bottom && was >= HINT + GOING;
        let again = core::mem::take(&mut self.again);
        self.fresh = Fresh { top: self.saver.step(w, ms, out) || again, bottom: bottom || again };
        self.fresh
    }
    pub fn rest(&self) -> u32 {
        let hint = if self.age < HINT { ((HINT - self.age) * 1000.0) as u32 } else { u32::MAX };
        if self.fresh.bottom {
            return 0;
        }
        let hint = if self.empty > 0 { hint.min(EMPTY.saturating_sub(self.empty)) } else { hint };
        self.saver.rest().min(hint).min(if self.out || self.age < HINT { u32::MAX } else { 0 })
    }
    pub fn top(&mut self, w: &Moment, theme: &dyn Theme, words: &'static Words, l: &mut List, t: &mut Type) {
        if core::mem::take(&mut self.begins) && l.verts.len() < MANY {
            self.old[0] = core::mem::take(l);
        }
        l.clear(Rgba::BLACK);
        let before = self.saver.before();
        if before > 0.0 {
            l.lay(&self.old[0], 1.0);
            return veil(l, 1.0 - before);
        }
        self.old[0] = List::default();
        self.saver.draw(w, theme.dress(), words, l, t);
    }
    pub fn bottom(&mut self, words: &'static Words, l: &mut List, t: &mut Type) {
        l.clear(Rgba::BLACK);
        if self.age < DARK {
            l.lay(&self.old[1], 1.0);
            return veil(l, self.age / DARK);
        }
        self.old[1] = List::default();
        let come = ((self.age - DARK) / (COMING - DARK)).min(1.0);
        let go = 1.0 - ((self.age - HINT) / GOING).clamp(0.0, 1.0);
        let c = Rgba::hex(0x9A9184).fade(come * go);
        t.label(l, Font::Body, Rect::new(0.0, 206.0, 320.0, 14.0), Align::Middle, c, words.saver_hint);
    }
}
