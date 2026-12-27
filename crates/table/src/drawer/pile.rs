// SPDX-License-Identifier: GPL-3.0-only
//! The newest of what was made, loose in the middle compartment: each one a small thing with its real contents, laid down where
//! there was room when it came, and left there.
use super::{Id, Lying};
use crate::{
    made,
    work::{self, Asked},
};
use alloc::{string::String, vec::Vec};
use ft_base::Res;
use ft_drawer::store::{self, Note, Place};
use ft_view::Intent;

/// So many lie there. The older ones are in the box.
pub const LOOSE: usize = 12;
/// Where they are laid down, roughly, from the upper left corner of the first floor
const ROOM: [(f32, f32); LOOSE] = [
    (648.0, 82.0),
    (596.0, 118.0),
    (694.0, 122.0),
    (612.0, 52.0),
    (668.0, 34.0),
    (644.0, 126.0),
    (706.0, 74.0),
    (572.0, 84.0),
    (624.0, 28.0),
    (688.0, 96.0),
    (612.0, 88.0),
    (664.0, 58.0),
];

#[derive(Default)]
pub struct Pile {
    /// The newest first
    pub notes: Vec<Note>,
    /// What lay there last time (`store::known`): seen until the card has answered, which takes a second or two
    was: Option<Asked<Res<Vec<Note>>>>,
    going: Option<Asked<Res<store::Months>>>,
    /// The names of all months
    months: Vec<String>,
    /// The card has said once what there is.
    known: bool,
    /// On their way into the tin, which can take seconds: the card still names them.
    thrown: Vec<(u32, Asked<Res<Note>>)>,
}
impl Pile {
    pub fn note(&self, id: u32) -> Option<&Note> {
        self.notes.iter().find(|n| made::id(n) == id)
    }
    /// The drawer opens for the first time.
    pub fn begin(&mut self, things: &[Lying], out: &mut Vec<Intent>) {
        let lie: Vec<u32> =
            things.iter().filter_map(|t| if let Id::Made(id) = t.id { Some(id) } else { None }).collect();
        if !lie.is_empty() {
            self.was = Some(work::read(out, move |card, _| {
                let notes = store::known(card).into_iter().flat_map(|m| m.1);
                Ok(notes.filter(|n| lie.contains(&made::id(n))).collect())
            }));
        }
    }
    /// The newest things of these months, the newest month first
    pub fn look(&mut self, months: Vec<String>, out: &mut Vec<Intent>) {
        self.going.take().iter().for_each(|a| a.stop());
        self.months = months.clone();
        let (mut months, mut read, mut n) = (months.into_iter(), Vec::new(), 0);
        self.going = Some(work::steps(out, move |card| {
            if let Some(m) = months.next().filter(|_| n < LOOSE) {
                let notes = made::list(card, &m)?;
                n += notes.len();
                read.push((m, notes));
                return Ok(None);
            }
            Ok(Some(core::mem::take(&mut read)))
        }));
    }
    /// Something is in the tin now, or it could not be thrown away: what lies here has to be looked for again.
    pub fn thrown(&mut self) -> bool {
        let had = self.thrown.len();
        self.thrown.retain(|t| t.1.take().is_none());
        let done = self.thrown.len() < had;
        if done {
            // what is being read now may be older than that
            self.going.take().iter().for_each(|a| a.stop());
        }
        done
    }
    /// The card has answered: do other things lie there than before?
    pub fn step(&mut self, out: &mut Vec<Intent>) -> Option<Res<bool>> {
        if let Some(notes) = self.was.as_ref().and_then(|a| a.take()) {
            self.was = None;
            if let Some(notes) = notes.ok().filter(|_| !self.known) {
                self.notes = notes;
            }
        }
        let answer = self.going.as_ref().and_then(|a| a.take())?;
        self.going = None;
        // when the card is out, what was seen stays
        Some(answer.map(|read| {
            let mut notes: Vec<Note> = read.iter().flat_map(|m| &m.1).take(LOOSE).cloned().collect();
            notes.retain(|n| !self.thrown.iter().any(|t| t.0 == made::id(n)));
            let others = core::mem::replace(&mut self.notes, notes) != self.notes || !self.known;
            if others {
                let names = core::mem::take(&mut self.months);
                // it is only quicker with it: nobody has to know when it did not work
                _ = work::write(out, move |card, _| store::learn(card, &names, &read));
            }
            others
        }))
    }
    /// Things that are gone go, new ones get a place where there is most room, the older ones below.
    pub fn arrange(&mut self, things: &mut Vec<Lying>) {
        things.retain(|t| match t.id {
            Id::Made(id) => self.note(id).is_some(),
            Id::Thing(_) => true,
        });
        self.known = true;
        for id in self.notes.iter().rev().map(made::id) {
            if things.iter().any(|t| t.id == Id::Made(id)) {
                continue;
            }
            let (at, turn) = place(id, things);
            things.push(Lying { lost: true, ..Lying::new(Id::Made(id), at, turn) });
        }
    }
    /// It goes into the tin. What the DSi has written stays where it is.
    pub fn throw(&mut self, id: u32, out: &mut Vec<Intent>) -> Option<Note> {
        let i = self.notes.iter().position(|n| made::id(n) == id && n.place == Place::Ctr)?;
        let n = self.notes.remove(i);
        let gone = n.clone();
        self.thrown.push((id, work::write(out, move |card, b| store::trash(card, &gone, b.date))));
        Some(n)
    }
}
/// The place that is furthest from everything made that lies there, a little beside it, a little askew
fn place(id: u32, things: &[Lying]) -> ((f32, f32), f32) {
    let made = || things.iter().filter(|t| matches!(t.id, Id::Made(_)));
    let free =
        |p: &(f32, f32)| made().map(|t| (t.at.0 - p.0).abs().max((t.at.1 - p.1).abs() * 1.2)).fold(f32::MAX, f32::min);
    let best = ROOM.iter().copied().max_by(|a, b| free(a).total_cmp(&free(b)).then(b.0.total_cmp(&a.0)));
    let (x, y) = best.unwrap_or(ROOM[0]);
    let part = |shift: u32| (id >> shift & 0xFF) as f32 / 255.0 - 0.5;
    ((x + part(0) * 10.0, y + part(8) * 8.0), part(16) * 0.4)
}
