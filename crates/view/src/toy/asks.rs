// SPDX-License-Identifier: MIT
//! What a toy asks the card for while it goes on moving: one question, one answer.
use crate::{
    work::{Bench, Go, Job, Reply, Work},
    Intent,
};
use alloc::{sync::Arc, vec::Vec};
use ft_base::{sync::Try, Files};

/// Milliseconds until a job that found the card busy asks again
const BUSY: u32 = 100;

/// Look into it in every step.
pub struct Asked<T>(crate::work::Asked<T>);
impl<T: Default> Asked<T> {
    /// Optional pictures and tunes report None on cancellation. A writer reports false.
    pub fn take(&self) -> Option<T> {
        self.0.take_or(T::default)
    }
    pub fn stop(&self) {
        self.0.stop();
    }
}
struct Ask<T, F> {
    f: F,
    writes: bool,
    done: Option<T>,
    answer: Arc<Try<Reply<T>>>,
}
impl<T: Send, F: FnMut(&dyn Files, &Bench) -> Option<T> + Send> Job for Ask<T, F> {
    fn step(&mut self, b: &Bench) -> Go {
        if self.done.is_none() {
            if b.hurry && !self.writes {
                return Go::Over;
            }
            let Some(card) = (if self.writes { b.writing() } else { b.reading() }) else { return Go::Wait(BUSY) };
            self.done = (self.f)(card, b);
            if self.done.is_none() {
                return Go::On;
            }
        }
        let Some(mut to) = self.answer.get() else { return Go::Wait(1) };
        if let Some(t) = self.done.take() {
            *to = Reply::Here(t);
        }
        Go::Over
    }
}
fn ask<T: Send + 'static>(
    out: &mut Vec<Intent>,
    writes: bool,
    f: impl FnMut(&dyn Files, &Bench) -> Option<T> + Send + 'static,
) -> Asked<T> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let job = Ask { f, writes, done: None, answer: answer.clone() };
    let work = if writes { Work::new(job) } else { Work::read(job) };
    Asked(crate::work::Asked::send(work, out, answer))
}
/// Reads at most 64 KB, or one folder, and is asked again as long as it gives `None`.
pub fn read<T: Send + 'static>(
    out: &mut Vec<Intent>,
    f: impl FnMut(&dyn Files, &Bench) -> Option<T> + Send + 'static,
) -> Asked<T> {
    ask(out, false, f)
}
/// Writes at most 32 KB, and is asked again as long as it gives `None`. It is done even if the app ends in between.
pub fn write<T: Send + 'static>(
    out: &mut Vec<Intent>,
    f: impl FnMut(&dyn Files, &Bench) -> Option<T> + Send + 'static,
) -> Asked<T> {
    ask(out, true, f)
}

#[test]
fn a_lost_toy_job_answers_once_and_a_second_step_does_not_repeat_a_write() {
    let mut out = Vec::new();
    let picture = read(&mut out, |_, _| Some(Some(1)));
    let write_lost = write(&mut out, |_, _| Some(true));
    out.clear();
    assert_eq!((picture.take(), picture.take()), (Some(None), None));
    assert_eq!((write_lost.take(), write_lost.take()), (Some(false), None));
    let card = ft_base::Mem::new();
    let b = Bench::new(&card, (true, true), Default::default(), 0, false);
    let wrote = write(&mut out, |c, _| Some(c.append("/one", b"x").is_ok()));
    let Some(Intent::Work(job)) = out.pop() else { panic!() };
    assert_eq!(job.step(&b), Go::Over);
    assert_eq!(job.step(&b), Go::Over);
    assert_eq!(card.size("/one"), Ok(1));
    assert_eq!((wrote.take(), wrote.take()), (Some(true), None));
}
