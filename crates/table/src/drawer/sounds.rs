// SPDX-License-Identifier: GPL-3.0-only
//! What one hears of the drawer: paper and small things on a wooden floor, the tin
use super::Id;
use crate::{art::things_snd as snd, page};
use alloc::vec::Vec;
use ft_view::{scene::Moment, toy::voices::Voices, Input, Intent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A thing comes up into the hand, or is lifted.
    Take,
    /// It is laid down.
    Lay,
    /// The cross has touched the next one.
    Stir,
    /// Something falls into the tin.
    Tin,
}
pub struct Noise {
    voices: Voices,
}
impl Default for Noise {
    fn default() -> Noise {
        Noise { voices: Voices::lasting(200) }
    }
}
impl Noise {
    /// `pan`: from the left (-1) to the right (1)
    #[allow(clippy::too_many_arguments)]
    pub fn make(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, s: Sound, of: Id, loud: f32, pan: f32) {
        let takes: &[u16] = match (s, paper(of)) {
            (Sound::Take, true) => &snd::TAKE,
            (Sound::Take, false) => &snd::GRIP,
            (Sound::Lay, true) => &snd::LAY,
            (Sound::Lay, false) => &snd::SET,
            (Sound::Stir, _) => &snd::STIR,
            (Sound::Tin, _) => &snd::TIN,
        };
        let Some(take) = self.voices.pick(takes) else { return };
        let (loud, speed) = (loud * self.voices.rng.range(0.8, 1.0), self.voices.rng.range(0.96, 1.04));
        self.voices.say(m, i, out, take, loud, pan, speed);
    }
}
/// Paper, or something harder?
fn paper(id: Id) -> bool {
    match id {
        Id::Made(_) => true,
        Id::Thing(n) => matches!(
            n,
            page::NOTE
                | page::STICKY
                | page::WORDS
                | page::DIARY
                | page::FLIP
                | page::CALENDAR
                | page::BOOTH
                | page::PHOTOS
                | page::BOOK
                | page::CHART
        ),
    }
}
