// SPDX-License-Identifier: GPL-3.0-only
//! The upper screen of the drawer: the newest sticky note on its lid, and without one something from an earlier day. Of the same day a year ago, or else a month ago, or else of any
//! day, the same thing for a whole day.
use crate::{
    art::things as art,
    kit::{self, Pen, Side},
    made::{self, Shown},
    work::{self, Asked},
};
use alloc::{format, string::String, vec::Vec};
use ft_base::{Date, Files, Res, Rng};
use ft_draw::{Rgba, Tex};
use ft_drawer::store::{Kind, Note, Pin};
use ft_view::{scene::Moment, Intent};

pub struct Today {
    pub shown: Shown,
    day: i32,
    going: Option<Asked<Res<Found>>>,
    /// Milliseconds until it is looked for (again)
    wait: Option<u32>,
    /// The same once more: the page that was open, and milliseconds until then
    late: Option<(u8, u32)>,
    changed: bool,
    /// There is nothing.
    none: bool,
    /// The months that there are, for the pile
    pub months: Option<Vec<String>>,
}
impl Today {
    pub fn on(tex: Tex) -> Today {
        Today {
            shown: Shown::on(tex),
            day: 0,
            going: None,
            wait: Some(0),
            late: None,
            changed: false,
            none: false,
            months: None,
        }
    }
    /// The page with this number was open: the thing may have changed or be gone, and there may be new ones.
    pub fn again(&mut self, ms: u32, number: u8) {
        self.wait = Some(self.wait.map_or(ms, |w| w.min(ms)));
        self.changed |= self.shown.note.as_ref().is_some_and(|n| made::page_of(n) == number);
    }
    /// And later again: a card can need seconds to write.
    pub fn once_more(&mut self, number: u8) {
        self.late = Some((number, 4000));
    }
    /// It is on its way from the card.
    pub fn waits(&self) -> bool {
        self.going.is_some() || self.shown.waits()
    }
    /// True while something moves.
    pub fn step(&mut self, m: &Moment, now: Date, out: &mut Vec<Intent>) -> bool {
        if self.day != now.days() {
            (self.day, self.wait) = (now.days(), Some(0));
        }
        let ms = (m.dt * 1000.0) as u32;
        if let Some((number, wait)) = &mut self.late {
            *wait = wait.saturating_sub(ms);
            if *wait == 0 {
                let number = *number;
                self.late = None;
                self.again(0, number);
            }
        }
        if let Some(wait) = self.wait {
            self.wait = (wait > 0).then(|| wait.saturating_sub(ms));
            if self.wait.is_none() {
                self.going.take().iter().for_each(|a| a.stop());
                let mut search = Search::new(now);
                self.going = Some(work::steps(out, move |card| search.step(card)));
            }
        }
        let mut moves = false;
        if let Some(answer) = self.going.as_ref().and_then(|a| a.take()) {
            self.going = None;
            match answer {
                Ok(f) => {
                    (self.none, moves) = (f.note.is_none(), true);
                    if core::mem::take(&mut self.changed) && self.shown.note == f.note {
                        self.shown.again(out);
                    }
                    self.shown.show(f.note.as_ref(), out);
                    self.months = Some(f.months);
                }
                // the card is out or busy: what was seen stays
                Err(_) => self.wait = Some(3000),
            }
        }
        moves | self.shown.step(m)
    }
    pub fn draw(&self, p: &mut Pen) {
        kit::mat(p, Side::Top);
        if self.none {
            made::picture(p.l, made::Way::lying((206.0, 126.0), 0.0), &art::PENCIL, &art::PENCIL_SHADE, Rgba::WHITE);
        }
        self.shown.draw(p);
    }
}
struct Found {
    note: Option<Note>,
    months: Vec<String>,
}
/// So many months at most are looked into without an anniversary.
const TRIES: u8 = 4;
/// And so many of the newest ones for a note on the lid
const LID: usize = 12;
struct Search {
    now: Date,
    months: Option<Vec<String>>,
    /// Months in which no note for the lid was found
    lid: usize,
    /// 0: a year ago, 1: a month ago, then any
    way: u8,
}
impl Search {
    fn new(now: Date) -> Search {
        Search { now, months: None, lid: 0, way: 0 }
    }
    fn step(&mut self, card: &dyn Files) -> Res<Option<Found>> {
        let Some(months) = &self.months else {
            self.months = Some(made::months(card)?);
            return Ok(None);
        };
        if let Some(month) = months.get(self.lid).filter(|_| self.lid < LID) {
            self.lid += 1;
            let on_it = |n: &Note| n.kind == Kind::Sticky && n.pin == Pin::Home;
            let time = |n: &Note| (n.date.days(), n.date.hour, n.date.min, n.date.sec);
            let note = made::list(card, month)?.into_iter().filter(on_it).max_by_key(time);
            return Ok(note.map(|n| self.end(Some(n))));
        }
        while self.way < 2 + TRIES {
            let month = self.month(months);
            self.way += 1;
            let Some(month) = month else { continue };
            let note = self.choose(made::list(card, month)?);
            return Ok(note.map(|n| self.end(Some(n))));
        }
        // there are only things of today, or none at all: the first of them
        let last = months.first().map(|m| made::list(card, m)).transpose()?.and_then(|mut n| n.pop());
        Ok(Some(self.end(last)))
    }
    fn end(&mut self, note: Option<Note>) -> Found {
        Found { note, months: self.months.take().unwrap_or_default() }
    }
    /// The month to look into
    fn month<'a>(&self, months: &'a [String]) -> Option<&'a String> {
        let (year, month) = (self.now.year, self.now.month);
        let name = match self.way {
            0 => format!("{:04}-{month:02}", year.saturating_sub(1)),
            1 if month <= 1 => format!("{:04}-12", year.saturating_sub(1)),
            1 => format!("{year:04}-{:02}", month - 1),
            n => {
                let seed = self.now.days() as u32 ^ (n as u32) << 24;
                return months.get(Rng::new(seed).below(months.len().max(1) as u32) as usize);
            }
        };
        months.iter().find(|m| **m == name)
    }
    /// `way` is already the next one.
    fn choose(&self, mut notes: Vec<Note>) -> Option<Note> {
        let today = self.now.days();
        let same = self.way <= 2;
        notes.retain(|n| if same { n.date.day == self.now.day } else { n.date.year > 0 && n.date.days() < today });
        let i = if same { 0 } else { Rng::new(today as u32).below(notes.len().max(1) as u32) as usize };
        (i < notes.len()).then(|| notes.swap_remove(i))
    }
}
