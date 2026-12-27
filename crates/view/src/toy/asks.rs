// SPDX-License-Identifier: MIT
//! What a toy asks the card for while it goes on moving: one question, one answer.
use crate::{
    work::{Bench, Go, Job, Work},
    Intent,
};
use alloc::{sync::Arc, vec::Vec};
use ft_base::{sync::Try, Files};

/// Milliseconds until a job that found the card busy asks again
const BUSY: u32 = 100;

/// Look into it in every step.
pub struct Asked<T> {
    work: Work,
    answer: Arc<Try<Option<T>>>,
}
impl<T> Asked<T> {
    /// The answer, once
    pub fn take(&self) -> Option<T> {
        self.answer.get()?.take()
    }
    /// Nobody wants to know any more. Not for something that is written.
    pub fn stop(&self) {
        self.work.stop();
    }
}
struct Ask<T, F> {
    f: F,
    writes: bool,
    done: Option<T>,
    answer: Arc<Try<Option<T>>>,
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
        *to = self.done.take();
        Go::Over
    }
}
fn ask<T: Send + 'static>(
    out: &mut Vec<Intent>,
    writes: bool,
    f: impl FnMut(&dyn Files, &Bench) -> Option<T> + Send + 'static,
) -> Asked<T> {
    let answer = Arc::new(Try::new(None));
    let work = Work::new(Ask { f, writes, done: None, answer: answer.clone() });
    out.push(Intent::Work(work.clone()));
    Asked { work, answer }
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
