// SPDX-License-Identifier: GPL-3.0-only
//! What the calendar and the slips have in common: things to do, days to wait for, and what was made on each day. The two lists
//! are `Todo.txt` and `Days.txt` of the drawer; those of the DSi edition are taken over when there are none here yet.
//!
//! What is to be written lies between the desk and its job, always only the newest, and it stays there when the desk is gone: the
//! job goes on until the card has taken it, and a desk that is opened meanwhile begins with it instead of what is on the card.
use crate::{
    made,
    work::{self, Asked, Bench, Go, Job, Work},
};
use alloc::{
    format,
    string::String,
    sync::{Arc, Weak},
    vec::Vec,
};
use ft_base::{sync::Try, Date, Error, Files, Res};
use ft_drawer::{
    days::{Item, List},
    store::{Note, Place},
};
use ft_view::Intent;

/// Milliseconds after the last change until it goes to the card
const REST: u32 = 3_000;
/// and until the card is asked again when it did not take it
const AGAIN: u32 = 15_000;
/// So long the desk waits for the card when it is left
const FAREWELL: u32 = 1500;
/// Entries that a list can have, and bytes when it has no room for one more
const MOST: usize = 200;
const FULL: usize = 64_600;
/// Months whose notes stay in memory
const MONTHS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Todo = 0,
    Days = 1,
}
#[derive(Default)]
struct Slot {
    /// What is not on the card yet
    text: Option<Arc<String>>,
    /// The card has answered since, and why it did not take it
    tried: bool,
    failed: Option<Error>,
}
impl Slot {
    const EMPTY: Slot = Slot { text: None, tried: false, failed: None };
}
static SLOTS: [Try<Slot>; 2] = [Try::new(Slot::EMPTY), Try::new(Slot::EMPTY)];
/// The app begins anew.
#[cfg(test)]
pub fn forget() {
    SLOTS.iter().for_each(|s| *s.get().unwrap() = Slot::EMPTY);
}
struct Saving {
    which: Which,
    // Only the current job has a weak reference to the current text.
    text: Weak<String>,
}
impl Saving {
    /// The desk holds it for no longer than it takes to look.
    fn slot<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> R {
        loop {
            if let Some(mut s) = SLOTS[self.which as usize].get() {
                return f(&mut s);
            }
            core::hint::spin_loop();
        }
    }
}
impl Job for Saving {
    fn step(&mut self, b: &Bench) -> Go {
        let Some(text) = self.text.upgrade() else { return Go::Over };
        let list = |card: &dyn Files| {
            List::read(String::clone(&text), b.date, self.which == Which::Todo)?.save(card)?;
            // Readers use the fixed path as soon as this slot is released.
            ft_drawer::store::settle(card)
        };
        let Some(saved) = b.guarded(list) else { return if b.hurry { Go::Over } else { Go::Wait(work::BUSY) } };
        let failed = saved.err();
        let again = self.slot(|s| {
            // while it was written something newer may have come, and that has a job of its own
            if !s.text.as_ref().is_some_and(|current| Arc::ptr_eq(current, &text)) {
                return false;
            }
            (s.tried, s.failed) = (true, failed);
            if failed.is_none() {
                s.text = None;
            }
            failed.is_some()
        });
        if again && !b.hurry {
            Go::Wait(work::AGAIN)
        } else {
            Go::Over
        }
    }
}
struct Side {
    which: Which,
    list: Option<List>,
    /// The same, read
    items: Vec<Item>,
    going: Option<Asked<Res<String>>>,
    /// Something of it lies in the slot, and whether the card has said no to it
    waits: bool,
    tried: bool,
    /// Milliseconds until it is written; `None`: there is nothing new.
    due: Option<u32>,
    failed: Option<Error>,
}
/// One change: from `at` on stood `old` instead of `new` letters
struct Step {
    which: Which,
    at: usize,
    new: usize,
    old: String,
}
pub struct Lists {
    today: Date,
    sides: [Side; 2],
    done: Vec<Step>,
    /// Counts up with every change, also of the notes.
    pub stamp: u32,
    months: Vec<(String, Res<Vec<Note>>)>,
    month: Option<(String, Asked<Res<Vec<Note>>>)>,
    /// The desk wants to go, since so many milliseconds.
    leaving: Option<u32>,
}
fn load(card: &dyn Files, which: Which) -> Res<String> {
    let name = ["Todo.txt", "Days.txt"][which as usize];
    let today = Date { year: 2026, month: 1, day: 1, ..Date::default() };
    let read = |p: Place| {
        let list = match which {
            Which::Todo => ft_drawer::todo::open(card, p, today),
            Which::Days => ft_drawer::days::open(card, p, today),
        };
        list.map(|l| String::from(l.text()))
    };
    let ours = read(Place::Ctr)?;
    if ours.is_empty() {
        match card.size(&format!("{}/{name}", Place::Ctr.root())) {
            Err(Error::Missing) => return read(Place::Dsi),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Ok(ours)
}
impl Lists {
    pub fn new() -> Lists {
        let side = |which| Side {
            which,
            list: None,
            items: Vec::new(),
            going: None,
            waits: false,
            tried: false,
            due: None,
            failed: None,
        };
        Lists {
            today: Date::default(),
            sides: [side(Which::Todo), side(Which::Days)],
            done: Vec::new(),
            stamp: 0,
            months: Vec::new(),
            month: None,
            leaving: None,
        }
    }
    pub fn items(&self, w: Which) -> &[Item] {
        &self.sides[w as usize].items
    }
    /// The list has been read.
    pub fn is_there(&self, w: Which) -> bool {
        self.sides[w as usize].list.is_some()
    }
    /// One more can be written on it.
    pub fn has_room(&self, w: Which) -> bool {
        let s = &self.sides[w as usize];
        s.items.len() < MOST && s.list.as_ref().is_some_and(|l| l.text().len() < FULL)
    }
    /// It cannot be read, or not be written.
    pub fn failed(&self, w: Which) -> Option<Error> {
        self.sides[w as usize].failed
    }
    /// What was made in a month, `None` as long as it is not known. The next `step` asks for it.
    pub fn notes(&self, year: u16, month: u8) -> Option<Res<&[Note]>> {
        let name = format!("{year:04}-{month:02}");
        self.months.iter().find(|m| m.0 == name).map(|m| m.1.as_ref().map(|v| &v[..]).map_err(|e| *e))
    }
    /// True when something is different now. `looked`: the month that is seen
    pub fn step(&mut self, ms: u32, today: Date, looked: (u16, u8), out: &mut Vec<Intent>) -> bool {
        let before = self.stamp;
        if self.today != today {
            self.today = today;
            // a day without a year means another one now
            for i in 0..2 {
                let text = self.sides[i].list.as_ref().map(|l| String::from(l.text()));
                text.into_iter().for_each(|t| _ = self.take(i, t));
            }
        }
        self.leaving = self.leaving.map(|l| l.saturating_add(ms));
        for i in 0..2 {
            self.side(i, ms, out);
        }
        self.look(looked, out);
        self.stamp != before
    }
    fn side(&mut self, i: usize, ms: u32, out: &mut Vec<Intent>) {
        let s = &mut self.sides[i];
        let which = s.which;
        if s.list.is_none() && s.going.is_none() {
            let left = SLOTS[i].get().and_then(|slot| slot.text.clone().map(|t| (t, slot.failed)));
            if let Some((text, failed)) = left {
                // what the desk before this one has left is newer than what lies on the card
                if self.take(i, String::clone(&text)).is_ok() {
                    self.sides[i].failed = failed;
                    self.send(i, out);
                }
                return;
            }
            if s.failed.is_some() {
                // the card may be back by now
                let due = s.due.get_or_insert(AGAIN);
                *due = due.saturating_sub(ms);
                if *due > 0 {
                    return;
                }
                s.due = None;
            }
            s.going = Some(work::read(out, move |card, _| load(card, which)));
        }
        if let Some(answer) = s.going.as_ref().and_then(|g| g.take()) {
            s.going = None;
            let failed = answer.and_then(|t| self.take(i, t)).err();
            self.stamp += (failed.is_none() || self.sides[i].failed != failed) as u32;
            self.sides[i].failed = failed;
        }
        let s = &mut self.sides[i];
        if let Some(slot) = SLOTS[i].get().filter(|_| s.waits) {
            (s.waits, s.tried) = (slot.text.is_some(), slot.tried);
            if slot.text.as_ref().is_some_and(|t| Arc::weak_count(t) == 0) {
                s.due = Some(0);
            }
            if s.failed != slot.failed {
                // the first time that the card does not take it the desk stays, so that one sees it
                self.leaving = self.leaving.filter(|_| s.failed.is_some());
                s.failed = slot.failed;
                self.stamp += 1;
            }
        }
        if let (Some(due), true) = (&mut s.due, s.list.is_some()) {
            *due = due.saturating_sub(ms);
            if *due == 0 {
                self.send(i, out);
            }
        }
    }
    fn send(&mut self, i: usize, out: &mut Vec<Intent>) {
        let s = &mut self.sides[i];
        let Some(text) = s.list.as_ref().map(|l| Arc::new(String::from(l.text()))) else { return };
        // the worker holds it for a few instructions at most; if not now, then with the next step
        let Some(mut slot) = (0..200).find_map(|_| SLOTS[i].get()) else { return s.due = Some(0) };
        let job = Saving { which: s.which, text: Arc::downgrade(&text) };
        (slot.text, slot.tried) = (Some(text), false);
        out.push(Intent::Work(Work::new(job)));
        (s.waits, s.tried, s.due) = (true, false, None);
    }
    fn take(&mut self, i: usize, text: String) -> Res<()> {
        let s = &mut self.sides[i];
        let list = List::read(text, self.today, s.which == Which::Todo)?;
        s.items = list.entries().collect();
        s.list = Some(list);
        self.stamp += 1;
        Ok(())
    }
    /// Notes of the month that is looked at
    fn look(&mut self, (y, m): (u16, u8), out: &mut Vec<Intent>) {
        if let Some((_, asked)) = &self.month {
            let Some(answer) = asked.take() else { return };
            let name = self.month.take().map_or(String::new(), |m| m.0);
            if self.months.len() == MONTHS {
                drop(self.months.remove(0));
            }
            self.months.push((name, answer));
            self.stamp += 1;
        }
        let name = format!("{y:04}-{m:02}");
        if !self.months.iter().any(|m| m.0 == name) {
            let month = name.clone();
            self.month = Some((name, work::read(out, move |card, _| made::list(card, &month))));
        }
    }
    /// Another page was open: what lies there may have changed.
    pub fn look_again(&mut self) {
        self.months.clear();
    }
    fn change(&mut self, w: Which, f: impl FnOnce(&mut List) -> Res<()>) -> Res<()> {
        let s = &mut self.sides[w as usize];
        let list = s.list.as_mut().ok_or(Error::Missing)?;
        let old = String::from(list.text());
        f(list)?;
        let new = list.text();
        let same = |a: &mut dyn Iterator<Item = (char, char)>| -> usize {
            a.take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum()
        };
        let head = same(&mut old.chars().zip(new.chars()));
        let tail = same(&mut old[head..].chars().rev().zip(new[head..].chars().rev()));
        let step = Step { which: w, at: head, new: new.len() - tail - head, old: old[head..old.len() - tail].into() };
        if step.new == 0 && step.old.is_empty() {
            return Ok(());
        }
        self.done.push(step);
        s.items = s.list.iter().flat_map(|l| l.entries()).collect();
        s.due = Some(REST);
        self.stamp += 1;
        Ok(())
    }
    /// `None` appends it.
    pub fn set(&mut self, w: Which, i: Option<usize>, item: &Item) -> Res<()> {
        self.change(w, |l| l.set(i, item))
    }
    /// Things to do that came from somewhere else, a line for each: as many as there is room for, in one step
    pub fn add(&mut self, text: &str) -> Res<()> {
        let new = List::read(text.into(), self.today, true)?;
        let room = MOST.saturating_sub(self.items(Which::Todo).len());
        self.change(Which::Todo, |l| {
            new.entries().filter(|i| !i.text.trim().is_empty()).take(room).for_each(|i| _ = l.set(None, &i));
            Ok(())
        })
    }
    pub fn remove(&mut self, w: Which, i: usize) -> Res<()> {
        self.change(w, |l| l.remove(i))
    }
    /// All that is done goes, in one step.
    pub fn sweep(&mut self) -> Res<()> {
        let done: Vec<usize> = self.items(Which::Todo).iter().enumerate().filter(|i| i.1.done).map(|i| i.0).collect();
        self.change(Which::Todo, |l| done.iter().rev().try_for_each(|&i| l.remove(i)))
    }
    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }
    pub fn undo(&mut self) -> Option<Which> {
        let step = self.done.pop()?;
        let i = step.which as usize;
        let mut text = String::from(self.sides[i].list.as_ref()?.text());
        text.replace_range(step.at..step.at + step.new, &step.old);
        self.take(i, text).ok()?;
        self.sides[i].due = Some(REST);
        Some(step.which)
    }
    /// The console is closed: what is new goes to the card now.
    pub fn hand_in(&mut self, out: &mut Vec<Intent>) {
        for i in 0..2 {
            if self.sides[i].due.is_some() {
                self.send(i, out);
            }
        }
    }
    /// The desk wants to go. It may when `is_gone` says so; what the card did not take is tried again at once.
    pub fn leave(&mut self, out: &mut Vec<Intent>) {
        if self.leaving.is_none() {
            self.leaving = Some(0);
            for i in 0..2 {
                let s = &self.sides[i];
                if s.due.is_some() || s.waits && s.failed.is_some() {
                    self.send(i, out);
                }
            }
        }
    }
    /// The hand is on the desk again.
    pub fn stay(&mut self) {
        self.leaving = None;
    }
    pub fn leaves(&self) -> bool {
        self.leaving.is_some()
    }
    /// Everything is on the card, or it is known that it does not take it: then the job goes on alone.
    pub fn is_gone(&self) -> bool {
        let known = |s: &Side| s.list.is_none() || s.due.is_none() && (!s.waits || s.tried && s.failed.is_some());
        self.leaving.is_some_and(|ms| ms >= FAREWELL || self.sides.iter().all(known))
    }
    /// Milliseconds until something is written, or the card has answered
    pub fn rest(&self) -> u32 {
        let rest = |s: &Side| if s.waits { Some(work::BUSY) } else { s.due };
        self.sides.iter().filter_map(rest).min().unwrap_or(u32::MAX)
    }
    pub fn unsaved(&self) -> bool {
        self.sides.iter().any(|s| s.list.is_some() && s.due.is_some() || s.waits)
    }
    /// What somebody has written, with the date that stands in front of it (`12/28 치과`), or only that
    pub fn read(&self, w: Which, text: &str) -> Option<Item> {
        let line = text.split('\n').map(str::trim).find(|l| !l.is_empty())?;
        let list = List::read(line.into(), self.today, w == Which::Todo).ok()?;
        let item = list.entries().next();
        item.filter(|i| !i.text.trim().is_empty() || i.date.is_some())
    }
}

#[test]
fn silence_does_not_hide_a_list_from_the_other_edition() {
    let card = ft_base::Mem::new();
    for (which, name) in [(Which::Todo, "Todo.txt"), (Which::Days, "Days.txt")] {
        let path = format!("{}/{name}", Place::Ctr.root());
        card.put(&format!("{}/{name}", Place::Dsi.root()), b"remember");
        let fail = ft_base::Moody { card: &card, fails: |c: &str, p: &str| c == "size" && p == path };
        assert_eq!(load(&fail, which), Err(Error::Io(-2)));
        assert_eq!(load(&card, which).unwrap(), "remember");
        card.put(&path, b"");
        assert!(load(&card, which).unwrap().is_empty());
    }
}
