// SPDX-License-Identifier: GPL-3.0-only
//! What one hears of books
use crate::art::reader_snd as snd;
use alloc::vec::Vec;
use ft_view::{scene::Moment, toy::voices::Voices, Input, Intent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A page goes over.
    Turn,
    /// A back moves between its neighbours.
    Pull,
    Open,
    Shut,
}
pub struct Noise {
    voices: Voices,
}
impl Default for Noise {
    fn default() -> Noise {
        Noise { voices: Voices::lasting(220) }
    }
}
impl Noise {
    /// `pan`: from the left (-1) to the right (1)
    pub fn make(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, s: Sound, loud: f32, pan: f32) {
        let takes: &[u16] = match s {
            Sound::Turn => &snd::TURN,
            Sound::Pull => &snd::PULL,
            Sound::Open => &snd::OPEN,
            Sound::Shut => &snd::SHUT,
        };
        let Some(take) = self.voices.pick(takes) else { return };
        let (loud, speed) = (loud * self.voices.rng.range(0.8, 1.0), self.voices.rng.range(0.96, 1.04));
        self.voices.say(m, i, out, take, loud, pan, speed);
    }
}
