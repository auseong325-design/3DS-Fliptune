// SPDX-License-Identifier: GPL-3.0-only
//! What is remembered of the films that were begun: the place, and how they were set. 11 bytes for each, the last one first.
use alloc::vec::Vec;

/// With the first byte this stays below the kilobyte that a page may keep.
const MOST: usize = 90;
const FORM: u8 = 1;

/// Tells films apart: their path and size
pub fn mark(path: &str, size: u32) -> u32 {
    let step = |h: u32, b: u8| (h ^ b as u32).wrapping_mul(0x0100_0193);
    path.bytes().chain(size.to_le_bytes()).fold(0x811C_9DC5, step)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub mark: u32,
    /// Seconds; `at` is `long` when it was seen to its end.
    pub at: u16,
    pub long: u16,
    pub sound: u8,
    /// 0: nobody has chosen; 1: no words; from 2 on `Voice` of the page
    pub words: u8,
    /// The words come later by so many half seconds.
    pub late: i8,
    /// It fills the screen.
    pub full: bool,
    /// Pictures for two eyes: 0 as the file says, 1 there are none, then the other kinds of `Pair`
    pub deep: u8,
}
impl Place {
    /// Watched, and not to its end: the tape has to go on from here.
    pub fn begun(&self) -> bool {
        self.at > 0 && self.at < self.long
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memo(pub Vec<Place>);
impl Memo {
    pub fn read(data: &[u8]) -> Memo {
        let Some((&FORM, rest)) = data.split_first() else { return Memo::default() };
        let one = |b: &[u8; 11]| Place {
            mark: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            at: u16::from_le_bytes([b[4], b[5]]).min(u16::from_le_bytes([b[6], b[7]])),
            long: u16::from_le_bytes([b[6], b[7]]),
            sound: b[8] & 15,
            words: b[9],
            late: (b[10] as i8).clamp(-120, 120),
            full: b[8] & 128 != 0,
            deep: Some(b[8] >> 4 & 7).filter(|&d| d < 6).unwrap_or(0),
        };
        Memo(rest.as_chunks::<11>().0.iter().take(MOST).map(one).collect())
    }
    pub fn bytes(&self) -> Vec<u8> {
        let mut v = Vec::from([FORM]);
        for p in &self.0 {
            v.extend(p.mark.to_le_bytes());
            v.extend(p.at.to_le_bytes());
            v.extend(p.long.to_le_bytes());
            v.extend([p.sound.min(15) | p.deep << 4 | (p.full as u8) << 7, p.words, p.late as u8]);
        }
        v
    }
    pub fn of(&self, mark: u32) -> Option<&Place> {
        self.0.iter().find(|p| p.mark == mark)
    }
    pub fn set(&mut self, p: Place) {
        self.0.retain(|q| q.mark != p.mark);
        self.0.insert(0, p);
        self.0.truncate(MOST);
    }
}
