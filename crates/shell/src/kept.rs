// SPDX-License-Identifier: GPL-3.0-only
//! What toys and pages want to find again (`Intent::Keep`, `Model::kept`): a few bytes under the number of each, all of them
//! in one small file (`kept.a` and `kept.b`, see `ft_base::slots`).
//!
//! Contents: pieces of the form u8 number, u16 length, bytes. What cannot be read costs the toys their memory and nothing else.
use crate::trade::News;
use crate::worker::{Did, Job, Patience, Turn};
use crate::Os;
use alloc::{collections::BTreeMap, format, vec::Vec};
use ft_base::slots::{Saving, Slots};
use ft_base::{Error, Files, Rd, Res, Wr};
use ft_library::HOME;

const KIND: u32 = u32::from_le_bytes(*b"KEP1");
/// The most that one of them may keep
pub const MOST: usize = 1_024;
/// The pages wait for what they have kept through so many tries, about three seconds.
const TRIES: u32 = 3;
const LIMIT: usize = 256 * (MOST + 3);

pub type Notes = BTreeMap<u8, Vec<u8>>;

fn read(data: &[u8]) -> Notes {
    let mut notes = Notes::new();
    let mut r = Rd::new(data);
    while let (Ok(n), Ok(len)) = (r.u8(), r.u16le()) {
        let Ok(bytes) = r.take(len as usize) else { break };
        notes.insert(n, bytes.to_vec());
    }
    notes
}
fn write(notes: &Notes) -> Vec<u8> {
    let mut w = Wr::new();
    for (n, bytes) in notes {
        w.u8(*n).u16(bytes.len() as u16).bytes(bytes);
    }
    w.data
}
#[derive(Default)]
pub struct Kept {
    /// `None` until the card has been read
    slots: Option<Slots>,
    notes: Notes,
    /// Something in `notes` is not on the card and not on its way there.
    new: bool,
    saving: Option<Saving>,
    /// How many of the folders were made
    made: usize,
    patience: Patience,
}
impl Kept {
    pub fn keep(&mut self, n: u8, bytes: Vec<u8>) {
        if bytes.len() <= MOST {
            self.notes.insert(n, bytes);
            self.new = true;
        }
    }
    /// Another card has other notes.
    pub fn moved(&mut self) {
        *self = Kept::default();
    }
    fn load(&mut self, card: &dyn Files) -> Res<()> {
        let mut slots = Slots::new(&format!("{HOME}/kept"), KIND, LIMIT);
        match slots.load_for_update(card) {
            Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
            old => {
                // what was kept since the start is newer
                for (n, bytes) in old.map(|d| read(&d)).unwrap_or_default() {
                    self.notes.entry(n).or_insert(bytes);
                }
            }
        }
        self.slots = Some(slots);
        Ok(())
    }
    /// One write, if there is something to write. False: nothing to do.
    fn write(&mut self, card: &dyn Files) -> Res<bool> {
        let Some(slots) = &mut self.slots else { return Ok(false) };
        if let Some(s) = &mut self.saving {
            let done = slots.step(card, s);
            if done == Ok(true) || done.is_err() && self.new {
                self.saving = None;
            }
            done?;
        } else if self.new {
            // each is a write of its own, after which the music is asked again
            if let Some(dir) = ["/3ds", HOME].get(self.made) {
                card.make_dir(dir)?;
                self.made += 1;
                return Ok(true);
            }
            self.saving = Some(slots.start(&write(&self.notes))?);
            self.new = false;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
    /// The player is left.
    pub fn finish(&mut self, os: &dyn Os) {
        if self.slots.is_none() && self.new {
            _ = self.load(os.card());
        }
        while let Ok(true) = self.write(os.card()) {}
    }
}
impl Job for Kept {
    fn step(&mut self, t: &mut Turn) -> Did {
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        let did = if self.slots.is_none() {
            if !t.may_read() {
                return Did::HELD;
            }
            self.load(t.os.card()).map(|()| {
                t.out.tell(News::Kept(self.notes.clone()));
                true
            })
        } else if (self.new || self.saving.is_some()) && !t.may_write() {
            return Did::Later(500);
        } else {
            self.write(t.os.card())
        };
        match did {
            Ok(did) => {
                self.patience = Patience::default();
                if did {
                    Did::Something
                } else {
                    Did::Nothing
                }
            }
            Err(e) => {
                t.trouble("keeping", e);
                self.patience.failed(t.now);
                if self.slots.is_none() && self.patience.fails == TRIES {
                    // the drawer does not stay shut for ever
                    t.out.tell(News::Kept(self.notes.clone()));
                }
                Did::Something
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_silent_generation_never_costs_a_toy() {
        for (n, last) in [(2, "kept.b"), (3, "kept.a")] {
            let m = ft_base::Mem::new();
            let mut old = Kept::default();
            old.load(&m).unwrap();
            for i in 1..=n {
                old.keep(i, vec![i]);
                while old.write(&m).unwrap() {}
            }
            let silent = ft_base::Moody { card: &m, fails: |c: &str, p: &str| c == "open" && p.ends_with(last) };
            let mut next = Kept::default();
            next.keep(8, vec![8]);
            for _ in 0..6 {
                assert!(next.load(&silent).is_err());
            }
            next.load(&m).unwrap();
            while next.write(&m).unwrap() {}
            let mut back = Kept::default();
            back.load(&m).unwrap();
            old.keep(8, vec![8]);
            assert_eq!(back.notes, old.notes);
        }
    }
    #[test]
    fn broken_notes_end_where_they_break() {
        let notes = Notes::from([(3, vec![1, 2]), (200, vec![]), (255, vec![9; MOST])]);
        let data = write(&notes);
        assert_eq!(read(&data), notes);
        for n in 0..data.len() {
            assert!(read(&data[..n]).iter().all(|(n, b)| notes[n] == *b));
        }
    }
}
