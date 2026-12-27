// SPDX-License-Identifier: MIT
//! Work that a page gives away: reading, writing, decoding, everything that takes longer than a moment. It runs in short steps
//! on the worker thread of the shell, behind all that the music needs. The page never waits: it shares an `Arc<Try<…>>` with its
//! job and looks into it when the next picture is made.
//!
//! ```text
//! let small = Arc::new(Try::new(None));
//! let work = Work::new(Read { path, into: small.clone() });   // struct Read: Job
//! let watch = work.send(out);                               // and `watch.stop()` when nobody wants it any more
//! ```
use alloc::{
    boxed::Box,
    sync::{Arc, Weak},
    vec::Vec,
};
use core::sync::atomic::{
    AtomicBool,
    Ordering::{Acquire, Relaxed, Release},
};
use ft_base::{sync::Try, Date, Files, Res};

/// What comes after a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// Another one, as soon as it is this job's turn again
    On,
    /// The card belongs to the music at the moment, or there is nothing to do for so many milliseconds
    Wait(u32),
    /// It is finished (or has failed and told its page so)
    Over,
}
/// A decoder for the pictures of films, lent to a job that wants a still. There is one in the whole player: a film that is
/// opened waits until this one is gone.
pub trait Lens: Send {
    /// The kind and the size as `ft_video::Info::code` tells them, and what the file says about the pictures
    fn open(&mut self, kind: u32, w: u16, h: u16, extra: &[u8]) -> Res<()>;
    /// A packet; an empty one is the end, after which only `flush` begins anew.
    fn send(&mut self, data: &[u8]) -> Res<()>;
    /// The next finished picture. It stays until `send` or `flush`.
    fn next(&mut self) -> Res<Option<Shot>>;
    /// A row of that picture: 0 the light of every point, 1 and 2 the colours, for two by two points each
    fn row(&self, plane: usize, y: usize) -> &[u8];
    fn flush(&mut self);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub w: u16,
    pub h: u16,
    /// Light goes from 0 to 255 instead of 16 to 235.
    pub full: bool,
    /// The colours of high definition
    pub bt709: bool,
}
type Lends<'a> = &'a (dyn Fn() -> Option<Box<dyn Lens>> + Sync);
/// What a job finds on its workbench.
pub struct Bench<'a> {
    card: &'a dyn Files,
    may: (bool, bool),
    still: &'a (dyn Fn() -> bool + Sync),
    lens: Lends<'a>,
    pub date: Date,
    /// Milliseconds, only ever grows
    pub now: u32,
    /// The app ends: write what must not be lost, in as few steps as possible, and leave everything else.
    pub hurry: bool,
}
impl<'a> Bench<'a> {
    /// `may`: read, write
    pub fn new(card: &'a dyn Files, may: (bool, bool), date: Date, now: u32, hurry: bool) -> Bench<'a> {
        Bench { card, may, still: &|| true, lens: &|| None, date, now, hurry }
    }
    /// `still`: may the card be written to at this very moment?
    pub fn watched(self, still: &'a (dyn Fn() -> bool + Sync)) -> Bench<'a> {
        Bench { still, ..self }
    }
    pub fn lending(self, lens: Lends<'a>) -> Bench<'a> {
        Bench { lens, ..self }
    }
    /// The decoder of pictures. `None`: a film has it, or there is none here.
    pub fn lens(&self) -> Option<Box<dyn Lens>> {
        (self.lens)()
    }
    /// Asked in the middle of several writes: may there be another one? The listener may have gone to another song.
    pub fn still(&self) -> bool {
        self.hurry || (self.still)()
    }
    /// Repeat a refused batch only while it is still being staged.
    pub fn guarded<T>(&self, ask: impl FnOnce(&dyn Files) -> Res<T>) -> Option<Res<T>> {
        ft_base::files::guarded(self.writing()?, &|| self.still(), ask)
    }
    /// The card for one reading of at most 64 KB. `None`: not now, go on with `Go::Wait(100)`.
    pub fn reading(&self) -> Option<&'a dyn Files> {
        self.may.0.then_some(self.card)
    }
    /// The card for one writing of at most 32 KB, for making a folder, renaming, deleting. It can stand still for five seconds,
    /// so there has to be much more music in hand than for reading.
    pub fn writing(&self) -> Option<&'a dyn Files> {
        self.may.1.then_some(self.card)
    }
}
pub trait Job: Send {
    /// One step: at most one access to the card, or as much work as an old console does in 2 ms.
    fn step(&mut self, b: &Bench) -> Go;
}

/// A job held by the queue. Pages can observe it with a Watch.
#[derive(Clone)]
pub struct Work(Arc<Inner>);
struct Inner {
    job: Try<Option<Box<dyn Job>>>,
    stop: AtomicBool,
    over: AtomicBool,
    read: bool,
}
impl Work {
    pub fn new(job: impl Job + 'static) -> Work {
        Self::make(Box::new(job), false)
    }
    /// A pending read can be refused when the card is known to be gone.
    pub fn read(job: impl Job + 'static) -> Work {
        Self::make(Box::new(job), true)
    }
    // Share the allocation and dispatch code across all page-specific job types.
    #[inline(never)]
    fn make(job: Box<dyn Job>, read: bool) -> Work {
        Work(Arc::new(Inner {
            read,
            job: Try::new(Some(job)),
            stop: AtomicBool::new(false),
            over: AtomicBool::new(false),
        }))
    }
    /// Move the only strong reference to the queue.
    #[inline(never)]
    pub fn send(self, out: &mut Vec<crate::Intent>) -> Watch {
        let watch = self.watch();
        out.push(crate::Intent::Work(self));
        watch
    }
    pub fn watch(&self) -> Watch {
        Watch(Arc::downgrade(&self.0))
    }
    /// Nobody wants the result any more: there will be no further step. Never for a job that is writing.
    pub fn stop(&self) {
        self.0.stop.store(true, Relaxed);
    }
    pub fn is_over(&self) -> bool {
        self.0.over.load(Acquire)
    }
    /// Only the queue calls this. A writer keeps its place for reinsertion.
    pub fn refuse_read(&self) -> bool {
        if !self.0.read && !self.0.stop.load(Relaxed) {
            return false;
        }
        let Some(mut job) = self.0.job.get() else { return false };
        *job = None;
        self.0.over.store(true, Release);
        true
    }
    /// For the worker. The job is thrown away as soon as it is over.
    pub fn step(&self, b: &Bench) -> Go {
        let Some(mut job) = self.0.job.get() else { return Go::Wait(1) };
        let go = match &mut *job {
            Some(j) if !self.0.stop.load(Relaxed) => j.step(b),
            _ => Go::Over,
        };
        if go == Go::Over {
            *job = None;
            self.0.over.store(true, Release);
        }
        go
    }
}
/// Only the queue owns the job. A question cannot keep its own producer alive.
pub struct Watch(Weak<Inner>);
impl Watch {
    pub fn stop(&self) {
        if let Some(w) = self.0.upgrade() {
            Work(w).stop();
        }
    }
    pub fn is_over(&self) -> bool {
        self.0.upgrade().is_none_or(|w| Work(w).is_over())
    }
}
pub struct Asked<T> {
    work: Watch,
    answer: Arc<Try<Reply<T>>>,
}
#[derive(Default)]
pub enum Reply<T> {
    #[default]
    Waiting,
    Here(T),
    Taken,
}
impl<T> Asked<T> {
    pub fn send(work: Work, out: &mut Vec<crate::Intent>, answer: Arc<Try<Reply<T>>>) -> Self {
        Self { work: work.send(out), answer }
    }
    /// Check for the last producer while holding the answer. A real answer always wins,
    /// even if the worker finished between two pictures. Consume a cancellation only once.
    pub fn take_or(&self, stopped: impl FnOnce() -> T) -> Option<T> {
        let mut answer = self.answer.get()?;
        match &*answer {
            Reply::Taken => return None,
            Reply::Waiting if Arc::strong_count(&self.answer) > 1 => return None,
            _ => {}
        }
        match core::mem::replace(&mut *answer, Reply::Taken) {
            Reply::Here(value) => Some(value),
            _ => Some(stopped()),
        }
    }
    pub fn stop(&self) {
        self.work.stop();
    }
    pub fn is_over(&self) -> bool {
        self.work.is_over()
    }
}
impl<T> Asked<Res<T>> {
    pub fn take(&self) -> Option<Res<T>> {
        self.take_or(|| Err(ft_base::Error::Stopped))
    }
}
impl PartialEq for Work {
    fn eq(&self, o: &Work) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}
impl core::fmt::Debug for Work {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "Work({})", if self.is_over() { "over" } else { "going" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::files::Mem;

    struct Count(u32, Arc<Try<u32>>);
    impl Job for Count {
        fn step(&mut self, b: &Bench) -> Go {
            if b.reading().is_none() {
                return Go::Wait(100);
            }
            self.0 -= 1;
            *self.1.get().unwrap() += 1;
            if self.0 == 0 {
                Go::Over
            } else {
                Go::On
            }
        }
    }
    #[test]
    fn a_job_goes_on_until_it_is_over_or_stopped() {
        let (card, seen) = (Mem::default(), Arc::new(Try::new(0)));
        let bench = |read| Bench::new(&card, (read, false), Date::default(), 0, false);
        let (mine, theirs) = {
            let w = Work::new(Count(3, seen.clone()));
            (w.clone(), w)
        };
        assert_eq!(theirs.step(&bench(false)), Go::Wait(100), "the card belongs to the music");
        assert_eq!([(); 3].map(|_| theirs.step(&bench(true))), [Go::On, Go::On, Go::Over]);
        assert!(mine.is_over() && mine == theirs && *seen.get().unwrap() == 3);
        assert_eq!(theirs.step(&bench(true)), Go::Over);

        let w = Work::new(Count(3, seen.clone()));
        assert_eq!(w.step(&bench(true)), Go::On);
        w.stop();
        assert_eq!(w.step(&bench(true)), Go::Over);
        assert!(w.is_over() && w != mine);
        assert_eq!((*seen.get().unwrap(), Arc::strong_count(&seen)), (4, 1), "the jobs are gone");
    }
}
