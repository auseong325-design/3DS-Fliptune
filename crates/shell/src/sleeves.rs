// SPDX-License-Identifier: GPL-3.0-only
//! The small covers that are in memory, and the 64 of them that the picture chip has.
use crate::trade::{Look, Tiles};
use alloc::vec::Vec;
use ft_draw::{Fill, Tex, Upload};
use ft_view::model::Cover;

const SLOTS: usize = Tex::SLEEVES as usize;
/// No album in this place
const NONE: u32 = u32::MAX;
/// Covers handed to the picture chip in one frame: 32 KB each
const AT_ONCE: usize = 4;

/// The cover of one album
#[derive(Clone, Default)]
pub struct Sleeve {
    look: Look,
    slot: Option<u8>,
    tiles: Option<Tiles>,
    /// When it was wanted last
    seen: u32,
    /// Another cover was drawn for it: this one stays until that is there.
    old: bool,
    /// `tiles` is not what the picture chip has
    fresh: bool,
}
impl From<Look> for Sleeve {
    fn from(look: Look) -> Sleeve {
        Sleeve { look, ..Sleeve::default() }
    }
}
pub struct Sleeves {
    all: Vec<Sleeve>,
    /// Which album is where on the picture chip
    slots: [u32; SLOTS],
    /// Covers in memory now, and at most
    kept: usize,
    most: usize,
    clock: u32,
}
impl Sleeves {
    pub fn new(most: usize) -> Sleeves {
        Sleeves { all: Vec::new(), slots: [NONE; SLOTS], kept: 0, most, clock: 0 }
    }
    pub fn cover(&self, album: u32, mark: u64) -> Cover {
        match self.all.get(album as usize) {
            Some(Sleeve { slot: Some(slot), .. }) => Cover::Here(Tex::sleeve(*slot as u16)),
            Some(Sleeve { look: Look::Known(two), .. }) => Cover::Coming(Some(*two)),
            Some(Sleeve { look: Look::Nothing, .. }) => Cover::None { seed: (mark ^ mark >> 32) as u32 },
            _ => Cover::Coming(None),
        }
    }
    /// A cover came in, or what is known about it.
    pub fn put(&mut self, album: u32, look: Look, tiles: Option<Tiles>) {
        let Some(s) = self.all.get_mut(album as usize) else { return };
        let old = core::mem::take(&mut s.old);
        s.look = look;
        if tiles.is_none() && old {
            self.kept -= s.tiles.take().is_some() as usize;
            if let Some(slot) = s.slot.take() {
                self.slots[slot as usize] = NONE;
            }
        }
        if tiles.is_some() {
            s.fresh = s.slot.is_some();
            self.kept += s.tiles.is_none() as usize;
            s.tiles = tiles;
            s.seen = self.clock;
            self.shrink(self.most);
        }
    }
    /// Another cover was drawn for this album, or taken away.
    pub fn renew(&mut self, album: u32) {
        if let Some(s) = self.all.get_mut(album as usize) {
            s.old = true;
        }
    }
    /// Lets go of the covers that were not wanted for the longest time.
    fn shrink(&mut self, most: usize) {
        while self.kept > most {
            let old = self.all.iter_mut().filter(|s| s.tiles.is_some()).min_by_key(|s| s.seen);
            if let Some(s) = old {
                s.tiles = None;
            }
            self.kept -= 1;
        }
    }
    /// Memory is short: keeps only half of them from now on.
    pub fn halve(&mut self) {
        self.most = (self.kept / 2).max(SLOTS / 2);
        self.shrink(self.most);
    }
    /// Finds places on the picture chip for wanted albums, the most urgent first. What has no picture in memory yet goes to
    /// `missing`. True if some got a place.
    pub fn place(&mut self, wanted: &[u32], uploads: &mut Vec<Upload>, missing: &mut Vec<u32>) -> bool {
        self.clock += 1;
        for &album in wanted.iter().take(SLOTS) {
            if let Some(s) = self.all.get_mut(album as usize) {
                s.seen = self.clock;
            }
        }
        let mut n = 0;
        for &album in wanted.iter().take(SLOTS) {
            let Some(s) = self.all.get(album as usize) else { continue };
            let lacks = s.slot.is_none() && s.tiles.is_none() && s.look != Look::Nothing;
            if (s.old || lacks) && !missing.contains(&album) {
                missing.push(album);
            }
            let Some(tiles) = s.tiles.as_ref().filter(|_| s.slot.is_none() || s.fresh) else { continue };
            if n == AT_ONCE {
                break;
            }
            // empty places first, then the one that nobody wanted for the longest time
            let age = |a: u32| self.all.get(a as usize).map_or(0, |s| s.seen);
            let other = (0..SLOTS).min_by_key(|&i| age(self.slots[i])).filter(|&i| age(self.slots[i]) < self.clock);
            let Some(slot) = s.slot.map(usize::from).or(other) else { break };
            uploads.push(Upload { tex: Tex::sleeve(slot as u16), what: Fill::Tiles(tiles.clone()) });
            if let Some(old) = self.all.get_mut(self.slots[slot] as usize) {
                old.slot = None;
            }
            self.slots[slot] = album;
            (self.all[album as usize].slot, self.all[album as usize].fresh) = (Some(slot as u8), false);
            n += 1;
        }
        n > 0
    }
    /// A new library: `all` is what is known about its albums, `to` says what became of the old numbers.
    pub fn renumber(&mut self, mut all: Vec<Sleeve>, to: &dyn Fn(u32) -> Option<u32>) {
        self.kept = 0;
        for slot in &mut self.slots {
            *slot = to(*slot).unwrap_or(NONE);
        }
        for (i, old) in self.all.drain(..).enumerate() {
            let Some(new) = to(i as u32).and_then(|i| all.get_mut(i as usize)) else { continue };
            if new.look == Look::Unknown || new.look == old.look {
                self.kept += old.tiles.is_some() as usize;
                *new = old;
            } else if let Some(slot) = old.slot {
                self.slots[slot as usize] = NONE;
            }
        }
        self.all = all;
    }
}
