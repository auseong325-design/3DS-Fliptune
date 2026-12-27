// SPDX-License-Identifier: GPL-3.0-only
//! What drawing sounds like: a short grain for every bit of way, softer for a slow hand.
use super::tools::Tool;
use crate::art::paint_snd as snd;
use alloc::vec::Vec;
use ft_view::{scene::Moment, toy::voices::Voices, Input, Intent};

/// Points of the screen from one grain to the next, and milliseconds at least
const APART: f32 = 13.0;
const LEAST: u64 = 72;

pub struct Rustle {
    voices: Voices,
    way: f32,
    last: u64,
}
impl Default for Rustle {
    fn default() -> Rustle {
        Rustle { voices: Voices::lasting(150), way: APART, last: 0 }
    }
}
fn takes(t: Tool) -> &'static [u16] {
    match t {
        Tool::Crayon | Tool::Pastel | Tool::Chalk => &snd::WAX,
        Tool::Brush | Tool::Marker | Tool::Light => &snd::WET,
        Tool::Eraser => &snd::RUB,
        Tool::Spray => &snd::HISS,
        _ => &snd::LEAD,
    }
}
impl Rustle {
    /// The pen has come down: the first grain comes with the first movement.
    pub fn begin(&mut self) {
        self.way = APART * 0.6;
    }
    /// The pen has gone `far` points further with this tool and is at `x` on the lower screen.
    pub fn go(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, t: Tool, x: f32, far: f32) {
        self.way += far;
        if self.way >= APART && i.now >= self.last + LEAST {
            let since = i.now.saturating_sub(self.last).clamp(LEAST, 400) as f32;
            let loud = (0.35 + self.way / since * 1.3).min(1.0);
            (self.way, self.last) = (0.0, i.now);
            self.one(m, i, out, takes(t), x, loud);
        }
    }
    /// Another tool was taken out of the tray.
    pub fn takes(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, t: Tool, x: f32) {
        self.one(m, i, out, if t == Tool::Scissors { &snd::SNIP } else { &snd::TOOL }, x, 0.8);
    }
    pub fn cuts(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, x: f32) {
        self.one(m, i, out, &snd::SNIP, x, 1.0);
    }
    pub fn pours(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, x: f32) {
        self.one(m, i, out, &snd::POUR, x, 1.0);
    }
    fn one(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, takes: &[u16], x: f32, loud: f32) {
        let Some(id) = self.voices.pick(takes) else { return };
        let (loud, speed) = (loud * self.voices.rng.range(0.85, 1.0), self.voices.rng.range(0.95, 1.06));
        self.voices.say(m, i, out, id, loud, (x / 160.0 - 1.0) * 0.45, speed);
    }
}
