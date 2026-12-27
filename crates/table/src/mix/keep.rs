// SPDX-License-Identifier: GPL-3.0-only
//! Keeps a tape on the card: three seconds after the last change, and when it is put away. It is called like its title.
//!
//! What is to be written lies between the page and its job, and always only the newest: a change made while the card still has
//! the one before in hand is not lost, and the job knows what the file is called by then. What the card does not take is tried
//! again as long as the app runs, also when nobody looks at the tape any more.
use super::shelf::Case;
use crate::work::{self, Bench, Go, Job, Work};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::{sync::Try, Error};
use ft_drawer::{
    store::{self, Place},
    tape::Tape,
};
use ft_view::Intent;

/// Milliseconds without a touch until something is saved, and the longest time that it waits altogether
const CALM: u32 = 3000;
const LONGEST: u32 = 10_000;
/// So long the page waits for the card when it is put away
const FAREWELL: u32 = 1500;
/// Without an answer for so long it is not on the card: when the card is gone, no job is asked to do anything.
const SILENT: u32 = 5000;

#[derive(Default)]
struct Slot {
    /// How often something was put here, and the job that has to do with it: an older one goes home
    puts: u32,
    job: u32,
    tape: Option<Tape>,
    /// The file it lies in. `None`: it was never written into this drawer.
    name: Option<String>,
    /// When it is written it goes to the tin, under this title.
    bin: Option<String>,
    /// Up to which put everything is done, or why it is not
    done: Option<(u32, Option<Error>)>,
}
struct Saving {
    slot: Arc<Try<Slot>>,
    job: u32,
}
impl Saving {
    /// The page holds it for no longer than it takes to look.
    fn slot<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> R {
        loop {
            if let Some(mut s) = self.slot.get() {
                return f(&mut s);
            }
            core::hint::spin_loop();
        }
    }
}
impl Job for Saving {
    fn step(&mut self, b: &Bench) -> Go {
        if self.slot(|s| s.job != self.job) {
            return Go::Over;
        }
        if b.writing().is_none() {
            return Go::Wait(work::BUSY);
        }
        let (n, tape, name, bin) = self.slot(|s| (s.puts, s.tape.take(), s.name.clone(), s.bin.clone()));
        let done = match (&tape, &name, &bin) {
            (Some(t), ..) => {
                let kept = b.guarded(|card| t.keep(card, name.as_deref(), b.date));
                kept.map(|r| r.map(|name| self.slot(|s| s.name = Some(name))))
            }
            (None, Some(name), Some(title)) => {
                let gone = b.guarded(|card| store::trash_tape(card, name, title, b.date));
                gone.map(|r| r.map(|_| self.slot(|s| (s.bin, s.name) = (None, None))))
            }
            _ => {
                self.slot(|s| s.bin = None);
                Some(Ok(()))
            }
        };
        self.slot(|s| match done {
            Some(Ok(())) if s.tape.is_some() || s.bin.is_some() => Go::On,
            Some(Ok(())) => {
                s.done = Some((n, None));
                Go::Over
            }
            _ => {
                if s.tape.is_none() {
                    s.tape = tape;
                }
                let Some(Err(e)) = done else { return Go::Wait(work::BUSY) };
                s.done = Some((n, Some(e)));
                if b.hurry {
                    Go::Over
                } else {
                    Go::Wait(work::AGAIN)
                }
            }
        })
    }
}

#[derive(Default)]
pub struct Store {
    slot: Arc<Try<Slot>>,
    /// The file in this drawer; `None`: it was never written here
    pub name: Option<String>,
    dirty: bool,
    calm: u32,
    long: u32,
    /// What could not be put into the slot yet, because the worker looked into it at this moment
    ready: Option<Tape>,
    bin: Option<String>,
    /// There is something for a job: what is ready, or what the last one could not do
    call: bool,
    /// How often something was put there, whether all of it is done, and whether the card has answered since the last time
    puts: u32,
    waits: bool,
    answered: bool,
    silent: u32,
    pub failed: Option<Error>,
    leaving: Option<u32>,
}
#[test]
fn a_lost_job_keeps_the_tape_and_resubmits_it_once() {
    let mut store = Store::default();
    let mut out = Vec::new();
    store.touched();
    store.step(CALM, &mut out, || Tape { title: "kept".into(), ..Tape::default() });
    assert_eq!(out.len(), 1);
    out.clear();
    store.step(1, &mut out, || panic!());
    store.step(1, &mut out, || panic!());
    assert_eq!(out.len(), 1);
    assert_eq!(store.slot.get().unwrap().tape.as_ref().unwrap().title, "kept");
}
impl Store {
    /// The file of a tape that was taken out of the drawer. One of the DSi stays where it is, and what is changed is a new one.
    pub fn of(c: &Case) -> Store {
        let name = (c.place == Place::Ctr).then(|| c.name.clone());
        let slot = Slot { name: name.clone(), ..Slot::default() };
        Store { name, slot: Arc::new(Try::new(slot)), ..Store::default() }
    }
    pub fn touched(&mut self) {
        (self.dirty, self.calm) = (true, 0);
    }
    pub fn now(&mut self) {
        self.calm = CALM;
    }
    /// Not everything is on the card, or in the tin.
    pub fn unsaved(&self) -> bool {
        self.dirty || self.waits
    }
    /// The card has not taken it, or has said nothing for a long time. It is still being tried.
    pub fn off(&self) -> bool {
        self.failed.is_some() || self.silent >= SILENT
    }
    /// Milliseconds until there is something to do for `step`
    pub fn rest(&self) -> u32 {
        let due = CALM.saturating_sub(self.calm).min(LONGEST.saturating_sub(self.long));
        match () {
            _ if self.leaving.is_some() || self.waits && self.failed.is_none() => work::BUSY,
            _ if self.dirty => due,
            // the job tries it again by itself, and what it says is news
            _ if self.waits => work::AGAIN,
            _ => u32::MAX,
        }
    }
    /// It goes to the tin, as it is now. False: it was never written and nothing is on it, so there is nothing to throw away.
    pub fn throw(&mut self, title: &str) -> bool {
        let is = self.name.is_some() || self.unsaved();
        if is {
            (self.bin, self.call, self.waits) = (Some(title.into()), true, true);
        }
        is
    }
    /// It wants to be put away; `is_gone` says when it may. What the card did not take is tried again at once.
    pub fn leave(&mut self) {
        self.leaving.get_or_insert(0);
        self.call |= self.failed.is_some() && self.waits;
    }
    pub fn stay(&mut self) {
        self.leaving = None;
    }
    /// It has not changed its mind: the first time that something cannot be saved it stays, so that one sees it.
    pub fn leaves(&self) -> bool {
        self.leaving.is_some()
    }
    pub fn is_gone(&self) -> bool {
        let tried = self.failed.is_some() && self.answered && !self.dirty && !self.call;
        self.leaving.is_some_and(|ms| !self.unsaved() || tried || ms >= FAREWELL)
    }
    /// Every frame. True when something of what is seen has changed.
    pub fn step(&mut self, ms: u32, out: &mut Vec<Intent>, make: impl FnOnce() -> Tape) -> bool {
        let before = (self.failed, self.off());
        self.calm = self.calm.saturating_add(ms);
        self.long = if self.dirty { self.long.saturating_add(ms) } else { 0 };
        self.silent = if self.waits && !self.answered { self.silent.saturating_add(ms) } else { 0 };
        if let Some(l) = &mut self.leaving {
            *l += ms;
        }
        let due = self.calm >= CALM || self.long >= LONGEST || self.leaving.is_some() || self.bin.is_some();
        if self.dirty && due {
            self.ready = Some(make());
            (self.dirty, self.call, self.waits) = (false, true, true);
        }
        // the worker holds it for a few instructions at most
        if let Some(mut s) = self.waits.then(|| (0..200).find_map(|_| self.slot.get())).flatten() {
            if let Some((n, failed)) = s.done.take() {
                self.name.clone_from(&s.name);
                self.waits = failed.is_some() || n != self.puts || self.call;
                if failed.is_some() && self.failed.is_none() {
                    self.leaving = None;
                }
                (self.failed, self.answered, self.silent) = (failed, true, 0);
            }
            let lost = (s.tape.is_some() || s.bin.is_some()) && Arc::strong_count(&self.slot) == 1;
            if core::mem::take(&mut self.call) || lost {
                (self.puts, self.answered) = (self.puts.wrapping_add(1), false);
                (s.puts, s.job) = (self.puts, self.puts);
                s.tape = self.ready.take().or(s.tape.take());
                s.bin = self.bin.take().or(s.bin.take());
                out.push(Intent::Work(Work::new(Saving { slot: self.slot.clone(), job: self.puts })));
            }
        }
        before != (self.failed, self.off())
    }
}
