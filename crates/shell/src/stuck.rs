// SPDX-License-Identifier: GPL-3.0-only
//! The sticky notes on the song that plays: read one after the other, when nothing else needs the card.
use crate::drawn::Drawn;
use alloc::{string::String, vec::Vec};
use ft_base::{Date, Res};
use ft_drawer::{
    sticky::{self, Slip, Slips, MOST, SHOWN},
    store::{Note, Song},
};
use ft_library::mark;
use ft_table::work::{self, Asked};
use ft_view::Intent;

/// Seconds for which a note is a new one: what was written on another console was not stuck on just now.
const NEW: i64 = 600;

#[derive(Default)]
pub struct Stuck {
    /// The song, and the notes that were on it when it was looked at last
    song: u64,
    known: Vec<String>,
    asked: Option<Asked<Res<Vec<Slip>>>>,
    stamp: u32,
    /// The notes were known the last time.
    looked: bool,
}
#[test]
fn losing_the_refresh_keeps_the_notes_on_the_same_song() {
    let mut shown = Some(Slips { stamp: 4, ..Slips::default() });
    let asked = Some(work::steps(&mut Vec::new(), |_| Ok(Some(Vec::new()))));
    let mut stuck = Stuck { asked, ..Stuck::default() };
    assert!(!stuck.read(&mut shown));
    assert!(stuck.asked.is_none());
    assert_eq!(shown.unwrap().stamp, 4);
}
impl Stuck {
    /// Another song is the present one, or something was written. True if the notes that are shown are gone.
    pub fn look(
        &mut self,
        all: &Drawn,
        (song, now): (&Song, Date),
        shown: &mut Option<Slips>,
        out: &mut Vec<Intent>,
    ) -> bool {
        // the same song has the same number, also when the library was read once more; songs in one file differ in their name
        let key = mark(&song.path) ^ mark(&song.title).rotate_left(21) ^ mark(&song.artist).rotate_left(42);
        let other = self.song != key || !self.looked;
        self.looked = all.known;
        if let Some(a) = self.asked.take() {
            a.stop();
        }
        let was = shown.is_some();
        let mut notes: Vec<Note> =
            sticky::stuck_on(&all.notes, song).into_iter().take(MOST).map(|n| (**n).clone()).collect();
        let paths = notes.iter().map(|n| n.path()).collect();
        let before = core::mem::replace(&mut self.known, paths);
        if other || notes.is_empty() {
            *shown = None;
        }
        self.song = key;
        if notes.is_empty() {
            return was;
        }
        notes.reverse();
        let mut slips = Vec::with_capacity(notes.len());
        self.asked = Some(work::steps(out, move |card| {
            let Some(n) = notes.pop() else { return Ok(Some(core::mem::take(&mut slips))) };
            let path = n.path();
            // A bad note can be skipped. A failed card does not mean the song has no notes.
            match sticky::look(card, &n, SHOWN) {
                Err(e @ (ft_base::Error::Io(_) | ft_base::Error::NoMemory | ft_base::Error::Stopped)) => return Err(e),
                Err(_) => (),
                Ok(look) => {
                    let age = now.seconds() - n.date.seconds();
                    let fresh = !other && !before.contains(&path) && (0..NEW).contains(&age);
                    slips.push(Slip { path, at: n.at, color: n.color, look, fresh });
                }
            }
            Ok(None)
        }));
        was && shown.is_none()
    }
    /// Nothing plays.
    pub fn forget(&mut self) {
        *self = Stuck { stamp: self.stamp, ..Stuck::default() };
    }
    /// True when they are there.
    pub fn read(&mut self, shown: &mut Option<Slips>) -> bool {
        let Some(answer) = self.asked.as_ref().and_then(|a| a.take()) else { return false };
        self.asked = None;
        let Ok(list) = answer else { return false };
        let same = |s: &Slips| {
            s.list.len() == list.len()
                && s.list
                    .iter()
                    .zip(&list)
                    .all(|(a, b)| (&a.path, a.at, a.color, &a.look) == (&b.path, b.at, b.color, &b.look))
        };
        if list.is_empty() {
            return shown.take().is_some();
        }
        if shown.as_ref().is_some_and(same) {
            return false;
        }
        self.stamp += 1;
        *shown = Some(Slips { list, song: self.song, stamp: self.stamp });
        true
    }
}
