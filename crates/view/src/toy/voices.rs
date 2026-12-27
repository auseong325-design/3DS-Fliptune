// SPDX-License-Identifier: MIT
//! Sounds of a toy, quiet beside the music.
use crate::{model::Setting, scene::Moment, Input, Intent};
use alloc::vec::Vec;
use ft_base::Rng;

/// Keeps the sounds of a toy apart: three at once, none again within 25 ms from the same part, none when buttons make no sound.
pub struct Voices {
    pub rng: Rng,
    /// Which sound of which part, from when and until when it keeps its place
    last: [((u16, u8), u64, u64); 3],
    /// How long the next sound keeps its place, in ms. 0: it needs none and is always heard, as each tone of a chord
    pub long: u64,
    /// Which part of the thing sounds next: two of them may sound at once from one recording
    pub part: u8,
    /// The take that each kind of sound had last, the latest kind first. Kinds are known by their first take.
    heard: [(u16, u16); 16],
}
impl Voices {
    /// For sounds of at most an eighth of a second
    pub fn new() -> Voices {
        Voices::lasting(125)
    }
    pub fn lasting(long: u64) -> Voices {
        Voices { rng: Rng::new(0xCA55), last: [((0, 0), 0, 0); 3], long, part: 0, heard: [(u16::MAX, u16::MAX); 16] }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn say(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: u16, loud: f32, pan: f32, speed: f32) {
        let who = (id, self.part);
        let again = self.last.iter().any(|s| s.0 == who && s.1 > 0 && i.now < s.1 + 25);
        let place = self.last.iter_mut().find(|s| i.now >= s.2);
        if again || place.is_none() && self.long > 0 || m.model.setting(Setting::Clicks) == 0 {
            return;
        }
        if let Some(p) = place {
            *p = (who, i.now.max(1), i.now + self.long);
        }
        out.push(Intent::Sound(id, loud, pan.clamp(-1.0, 1.0), speed));
    }
    /// As `say`, for what has only one take: it never sounds twice the same
    pub fn once(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: u16, loud: f32, pan: f32) {
        let (loud, speed) = (loud * self.rng.range(0.82, 1.0), self.rng.range(0.96, 1.05));
        self.say(m, i, out, id, loud, pan, speed);
    }
    /// One of several takes, not the one that was heard last, also when other sounds came in between
    pub fn pick(&mut self, takes: &[u16]) -> Option<u16> {
        let n = takes.len();
        let k = self.rng.below(n.max(1) as u32) as usize;
        let mut id = *takes.get(k)?;
        let known = self.heard.iter().position(|h| h.0 == takes[0]);
        let at = known.unwrap_or(self.heard.len() - 1);
        if known.is_some_and(|i| self.heard[i].1 == id) {
            id = takes[(k + 1) % n];
        }
        self.heard[..=at].rotate_right(1);
        self.heard[0] = (takes[0], id);
        Some(id)
    }
}
impl Default for Voices {
    fn default() -> Self {
        Self::new()
    }
}
