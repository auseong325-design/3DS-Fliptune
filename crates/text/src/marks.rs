// SPDX-License-Identifier: MIT
//! Which words of the screens lose their end, for the test of the room (`tools/fits.sh`). The words of its language end with a
//! sign that has no width and is in no font; whoever cuts a text looks whether it goes with the rest. Only with the feature
//! `marks`: the program for people has nothing of this.
use alloc::{string::String, vec::Vec};

/// The sign at the end of each word
pub const MARK: char = '\u{E000}';
pub const ON: bool = cfg!(feature = "marks");

/// A text, how many points it lacks and what became of it
pub type Lost = (String, i32, &'static str);

#[cfg(feature = "marks")]
mod kept {
    extern crate std;
    use super::*;
    use core::cell::RefCell;
    std::thread_local!(pub static LOST: RefCell<Vec<Lost>> = const { RefCell::new(Vec::new()) });
}
/// `text` does not have the room it needs. Nothing happens for a text that is not of the screens, or that has its end.
#[allow(unused_variables)]
pub fn lost(text: &str, shown: usize, points: i32, how: &'static str) {
    #[cfg(feature = "marks")]
    if text.get(shown..).is_some_and(|rest| rest.contains(MARK)) {
        kept::LOST.with_borrow_mut(|all| {
            if !all.iter().any(|l| l.0 == text && l.2 == how) {
                all.push((text.into(), points, how));
            }
        });
    }
}
/// Everything since the last time, in this thread
pub fn take() -> Vec<Lost> {
    #[cfg(feature = "marks")]
    return kept::LOST.take();
    #[cfg(not(feature = "marks"))]
    Vec::new()
}
