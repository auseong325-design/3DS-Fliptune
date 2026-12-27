// SPDX-License-Identifier: GPL-3.0-only
//! Where a book lies open, its folded corners and how it is set, on their way to the card and from it. What the card has not taken
//! yet lies here, of each book only the newest, and stays here when the page is gone: its job goes on until the card has it, and a
//! book that is opened meanwhile begins with it. Only the worker looks into it, so the page never finds it taken.
use super::{find::Book, open::with};
use crate::work::{self, Bench, Go, Job, Work};
use alloc::{format, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ft_base::{sync::Try, Error, Files, Res};
use ft_books::State;
use ft_view::{
    work::{Asked, Reply},
    Intent,
};

struct Late {
    key: u64,
    put: u32,
    state: State,
}
#[cfg(not(test))]
static LATE: Try<Vec<Late>> = Try::new(Vec::new());
// each test is an app of its own
#[cfg(test)]
std::thread_local!(static LATE: Try<Vec<Late>> = const { Try::new(Vec::new()) });
fn late<R>(f: impl FnOnce(&mut Vec<Late>) -> R) -> R {
    #[cfg(not(test))]
    return with(&LATE, f);
    #[cfg(test)]
    LATE.with(|l| with(l, f))
}
/// How often something was to be saved: the job of an older time goes home.
static PUTS: AtomicU32 = AtomicU32::new(0);

/// The last saving, whatever book it was
#[derive(Default)]
pub struct Saving {
    answer: Option<Arc<Try<Option<bool>>>>,
    /// The card has not said anything about it yet.
    pub waits: bool,
    /// The card did not take it. It is tried again and again.
    pub failed: bool,
}
impl Saving {
    pub fn save(&mut self, key: u64, state: &State, out: &mut Vec<Intent>) {
        let answer = Arc::new(Try::new(None));
        let put = PUTS.fetch_add(1, Relaxed);
        out.push(Intent::Work(Work::new(Save { key, put, state: Some(state.clone()), answer: answer.clone() })));
        (self.answer, self.waits) = (Some(answer), true);
    }
    /// True when it has begun to fail, or to work again.
    pub fn listen(&mut self) -> bool {
        let Some(good) = self.answer.as_ref().and_then(|a| {
            let mut slot = a.get()?;
            slot.take().or_else(|| (self.waits && Arc::strong_count(a) == 1).then_some(false))
        }) else {
            return false;
        };
        self.waits = false;
        core::mem::replace(&mut self.failed, !good) == good
    }
}
struct Save {
    key: u64,
    put: u32,
    /// Until it lies with the others
    state: Option<State>,
    answer: Arc<Try<Option<bool>>>,
}
impl Job for Save {
    fn step(&mut self, b: &Bench) -> Go {
        let (key, put) = (self.key, self.put);
        if let Some(state) = self.state.take() {
            late(|l| {
                l.retain(|o| o.key != key);
                l.push(Late { key, put, state });
            });
        }
        // what came later has a job of its own
        let mine = |l: &mut Vec<Late>| l.iter().position(|o| (o.key, o.put) == (key, put));
        let Some(state) = late(|l| mine(l).map(|i| l[i].state.clone())) else { return Go::Over };
        let save = |card: &dyn Files| {
            // the folder is there when anything was ever kept; the first book makes it
            for d in ["/3ds", "/3ds/Fliptune"] {
                let _ = card.make_dir(d);
            }
            state.save(card, key)
        };
        let Some(done) = b.guarded(save) else {
            return if b.hurry { Go::Over } else { Go::Wait(work::BUSY) };
        };
        with(&self.answer, |a| *a = Some(done.is_ok()));
        if done.is_ok() {
            late(|l| mine(l).map(|i| l.swap_remove(i)));
            return Go::Over;
        }
        if b.hurry {
            Go::Over
        } else {
            Go::Wait(work::AGAIN)
        }
    }
}

/// What the card knows of a book
#[derive(Debug, PartialEq, Eq)]
pub struct Known {
    /// How large the file is, which its key needs
    pub size: u32,
    pub state: Option<State>,
    /// Not if one of the two files gives no answer, though the book itself does: enough to read with, but the newer state may lie
    /// there, so nothing is written yet.
    pub sure: bool,
}
/// Asks for that until there is a sure answer: a card that is away has not forgotten anything, and nothing may be written over what
/// it could not say.
pub struct Asking {
    asked: Asked<Known>,
    size: u32,
}
#[test]
fn a_lost_bookmark_request_never_gives_permission_to_overwrite() {
    let mut out = Vec::new();
    let book = Book { path: "/a.txt".into(), size: 18 };
    let asked = Asking::new(&book, &mut out);
    out.clear();
    assert_eq!(asked.take(), Some(Known { size: 18, state: None, sure: false }));
    assert_eq!(asked.take(), None);
    let mut s = Saving::default();
    s.save(book.key(), &State::default(), &mut out);
    out.clear();
    assert!(s.listen() && !s.waits && s.failed);
    assert!(!s.listen());
}
impl Asking {
    pub fn new(book: &Book, out: &mut Vec<Intent>) -> Asking {
        let answer = Arc::new(Try::new(Reply::Waiting));
        let work = Work::new(Load { book: book.clone(), answer: answer.clone(), tries: 0, told: false });
        Asking { asked: Asked::send(work, out, answer), size: book.size }
    }
    pub fn take(&self) -> Option<Known> {
        self.asked.take_or(|| Known { size: self.size, state: None, sure: false })
    }
}
impl Drop for Asking {
    fn drop(&mut self) {
        self.asked.stop();
    }
}
struct Load {
    book: Book,
    answer: Arc<Try<Reply<Known>>>,
    tries: u8,
    /// The unsure answer was given.
    told: bool,
}
/// So often, and so many milliseconds apart, a file that gives no answer keeps the book shut.
const TRIES: u8 = 3;
const SOON: u32 = 300;
impl Load {
    // A directory lookup can fail even though the reader can open the book.
    fn length(&self, card: &dyn Files) -> Res<u64> {
        card.size(&self.book.path).or_else(|_| card.open(&self.book.path).map(|f| f.len()))
    }
    fn look(&mut self, card: &dyn Files) -> Res<Known> {
        if self.book.size == 0 {
            // sent by another page, with nothing but its name
            self.book.size = u32::try_from(self.length(card)?).unwrap_or(u32::MAX);
        }
        let (size, key, path) = (self.book.size, self.book.key(), &self.book.path);
        if let Some(s) = late(|l| l.iter().find(|o| o.key == key).map(|o| o.state.clone())) {
            return Ok(Known { size, state: Some(s), sure: true });
        }
        match State::load(card, key) {
            Ok(s) => return Ok(Known { size, state: Some(s), sure: true }),
            Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
            Err(_) => {}
        }
        // read on the DSi before
        let dsi = || {
            let mut src = card.open(path).ok()?;
            ["sd:", "fat:"].iter().find_map(|r| State::import_dsi(card, &format!("{r}{path}"), &mut *src).ok())
        };
        Ok(Known { size, state: dsi(), sure: true })
    }
}
impl Job for Load {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(work::BUSY) };
        if let Ok(k) = self.look(card) {
            with(&self.answer, |a| *a = Reply::Here(k));
            return Go::Over;
        }
        self.tries = self.tries.saturating_add(1);
        if self.tries < TRIES {
            return Go::Wait(SOON);
        }
        // a card that is away keeps the book back too
        if !self.told && self.book.size != 0 && self.length(card).is_ok() {
            self.told = true;
            let state = State::glimpse(card, self.book.key());
            with(&self.answer, |a| *a = Reply::Here(Known { size: self.book.size, state, sure: false }));
        }
        Go::Wait(work::AGAIN)
    }
}

#[test]
fn a_silent_generation_never_costs_a_bookmark() {
    for (n, last) in [(2, ".b"), (3, ".a")] {
        let card = ft_base::Mem::new();
        let book = Book { path: "/story.txt".into(), size: 34 };
        let (mut state, mut before) = (State::default(), State::default());
        card.put(&book.path, [7; 34]);
        card.make_dir("/3ds").unwrap();
        card.make_dir("/3ds/Fliptune").unwrap();
        for chapter in 1..=n {
            before = state.clone();
            state.marks.push(ft_books::Place { chapter, offset: 42 });
            state.save(&card, book.key()).unwrap();
        }
        let silent = ft_base::Moody { card: &card, fails: |c: &str, p: &str| c == "open" && p.ends_with(last) };
        let mut load = Load { book, answer: Arc::new(Try::new(Reply::Waiting)), tries: 0, told: false };
        let take = |a: &mut Reply<Known>| match core::mem::take(a) {
            Reply::Here(k) => Some(k),
            _ => None,
        };
        let b = Bench::new(&silent, (true, true), ft_base::Date::default(), 0, false);
        for i in 1..=6 {
            assert!(matches!(load.step(&b), Go::Wait(_)));
            // the book opens with the other file, once, and the asking goes on
            let told = with(&load.answer, take);
            assert_eq!(told, (i == TRIES).then(|| Known { size: 34, state: Some(before.clone()), sure: false }));
        }
        assert!(matches!(load.step(&Bench::new(&card, (true, true), ft_base::Date::default(), 0, false)), Go::Over));
        assert_eq!(with(&load.answer, take), Some(Known { size: 34, state: Some(state), sure: true }));
    }
}

#[test]
fn a_readable_book_needs_no_separate_size_reply() {
    let card = ft_base::Mem::new();
    let mut book = Book { path: "/story.txt".into(), size: 34 };
    card.put(&book.path, [7; 34]);
    card.make_dir("/3ds").unwrap();
    card.make_dir("/3ds/Fliptune").unwrap();
    let key = book.key();
    let state = State { marks: alloc::vec![ft_books::Place { chapter: 0, offset: 7 }], ..State::default() };
    state.save(&card, key).unwrap();
    book.size = 0;
    for broken in [false, true] {
        let silent = ft_base::Moody {
            card: &card,
            fails: |c: &str, p: &str| c == "size" && p == "/story.txt" || broken && c == "open" && p.contains("/book-"),
        };
        let mut out = Vec::new();
        let asked = Asking::new(&book, &mut out);
        let Some(Intent::Work(job)) = out.pop() else { panic!() };
        let bench = |fs| Bench::new(fs, (true, false), Default::default(), 0, false);
        for _ in 0..TRIES {
            if job.step(&bench(&silent)) == Go::Over {
                break;
            }
        }
        let known = asked.take().expect("a directory error must not hold the book shut");
        assert_eq!((known.size, known.sure), (34, !broken));
        if broken {
            assert_eq!(job.step(&bench(&card)), Go::Over);
            assert_eq!(asked.take().unwrap().state.as_ref(), Some(&state));
        } else {
            assert_eq!(known.state.as_ref(), Some(&state));
        }
    }
}
