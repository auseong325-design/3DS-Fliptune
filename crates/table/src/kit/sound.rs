// SPDX-License-Identifier: GPL-3.0-only
//! The sounds of the stationery
use crate::art::table_snd as snd;
use alloc::vec::Vec;
use ft_view::{scene::Moment, toy::voices::Voices, Input, Intent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// An eraser is pressed.
    Rubber,
    /// A key of the organiser
    Key,
    /// A sheet of paper is laid down, turned, taken away.
    Paper,
    /// One stroke of a pencil
    Pencil,
    Stamp,
    Tape,
    /// The clip of the note with choices
    Clip,
}
/// Every page has one. No sound of the same kind is like the one before it.
#[derive(Default)]
pub struct Noise {
    voices: Voices,
}
impl Noise {
    pub fn make(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, sound: Sound) {
        self.make_at(m, i, out, sound, 160.0, 1.0);
    }
    /// `x`: where on the lower screen; `loud`: 0 to 1
    pub fn make_at(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, sound: Sound, x: f32, loud: f32) {
        let Some(take) = self.voices.pick(takes(sound)) else { return };
        let (loud, speed) = (loud * self.voices.rng.range(0.8, 1.0), self.voices.rng.range(0.97, 1.03));
        self.voices.say(m, i, out, take, loud, (x / 160.0 - 1.0) * 0.4, speed);
    }
}
fn takes(s: Sound) -> &'static [u16] {
    match s {
        Sound::Rubber => &snd::RUBBER,
        Sound::Key => &snd::KEY,
        Sound::Paper => &snd::PAPER,
        Sound::Pencil => &snd::PENCIL,
        Sound::Stamp => &snd::STAMP,
        Sound::Tape => &snd::TAPE,
        Sound::Clip => &snd::CLIP,
    }
}
