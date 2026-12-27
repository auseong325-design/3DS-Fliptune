// SPDX-License-Identifier: MIT
//! The player in a pocket: START held for a second locks it, and held once more lets it out. In between nothing that is touched
//! does anything but show, for two seconds, the time and that it is locked. The volume, the headphones and the lid are not of
//! this world and do what they always do.
use crate::{
    input::{Input, Keys},
    kit::Print,
    model::{Intent, Model},
    skin::Touch,
    words, Fresh, View,
};
use alloc::vec::Vec;
use ft_draw::{Align, Font, Rect, Rgba};

/// So long START is held, in milliseconds
const HOLD: u32 = 1000;
const GLIMPSE: u32 = 2000;
/// Readable in the dark and not from the next seat
const INK: Rgba = Rgba([122, 122, 122, 255]);
const KEY: [&str; 7] = [
    " ####          ",
    "##  ##         ",
    "#    ##########",
    "#    ##########",
    "#    #   ## ## ",
    "##  ##   ## ## ",
    " ####          ",
];
#[derive(Default)]
pub struct Pocket {
    /// Locked; milliseconds for which the upper screen says so
    lock: Option<u32>,
    /// How long START is down already
    held: Option<u32>,
    /// A button held against the inside of a pocket only wakes the clock once.
    last: u32,
}
impl Pocket {
    /// The time is seen.
    pub fn shows(&self) -> bool {
        self.lock.is_some_and(|ms| ms > 0)
    }
    pub fn locked(&self) -> bool {
        self.lock.is_some()
    }
    pub fn interrupt(&mut self) {
        // START already down must come up before another hold.
        self.held = self.held.map(|_| HOLD);
    }
    /// Somebody is there: HOME, the lid.
    pub fn glimpse(&mut self) {
        self.lock = self.lock.map(|_| GLIMPSE);
    }
    /// How long until something happens by itself
    pub fn rest(&self) -> u32 {
        let hold = self.held.map_or(u32::MAX, |ms| if ms < HOLD { HOLD - ms } else { u32::MAX });
        hold.min(self.lock.filter(|&ms| ms > 0).unwrap_or(u32::MAX))
    }
    /// True in the moment in which the second is full
    fn hold(&mut self, i: &Input) -> bool {
        let before = self.held;
        self.held = i.keys.has(Keys::START).then(|| before.map_or(0, |ms| ms.saturating_add(i.dt)));
        self.held.is_some_and(|ms| ms >= HOLD) && before.is_some_and(|ms| ms < HOLD)
    }
}
impl View {
    /// `None`: the player is not locked, or something rings: that is said on the pages.
    pub(crate) fn in_pocket(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) -> Option<Fresh> {
        if self.pocket.hold(i) {
            let locks = !self.pocket.locked();
            self.pocket.lock = None;
            self.again();
            if locks {
                (self.pocket.lock, self.dark) = (Some(0), true);
            }
            // START is still down
            self.screens.hand.ignore(i.now);
            self.screens.sound(if locks { Touch::Key } else { Touch::On });
            self.screens.speak(m, out);
        }
        let left = self.pocket.lock?;
        if m.ringing().is_some() {
            if self.dark {
                self.dark = false;
                self.redraw();
            }
            self.idle = 0;
            return None;
        }
        self.dark = true;
        let down = i.touched();
        let touched = down & !self.pocket.last != 0 && !self.screens.hand.is_deaf();
        self.pocket.last = down;
        let left = if touched { GLIMPSE } else { left.saturating_sub(i.dt) };
        self.pocket.lock = Some(left);
        self.rest = self.pocket.rest();
        if left == 0 {
            return Some(Fresh::default());
        }
        let time = words::clock(&m.status().date);
        let mut p = Print::default();
        p.s(&time);
        if self.glass[0].shown == Some(p) {
            return Some(Fresh::default());
        }
        self.redraw();
        self.glass[0].shown = Some(p);
        self.letters.begin();
        [&mut self.top, &mut self.bottom].into_iter().for_each(|l| {
            l.clear(Rgba::BLACK);
        });
        let l = &mut self.top;
        self.letters.draw_in(l, Font::Title, Rect::new(0.0, 98.0, 400.0, 28.0), Align::Middle, INK, &time);
        let left = 200.0 - KEY[0].len() as f32;
        for (y, line) in (0..).zip(KEY) {
            for (x, _) in line.bytes().enumerate().filter(|c| c.1 == b'#') {
                l.rect(Rect::new(left + 2.0 * x as f32, 134.0 + 2.0 * y as f32, 2.0, 2.0), INK, 0.0);
            }
        }
        Some(Fresh { top: true, bottom: true })
    }
}
