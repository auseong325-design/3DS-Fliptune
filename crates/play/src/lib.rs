// SPDX-License-Identifier: MIT
//! What should be playing, and when it should not: the queue, repeat and shuffle, the lid, the headphones, the sleep timer.
//! Pure rules: wishes and facts go in, orders come out. No sound, no screen, no files, no clock of its own.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::vec::Vec;

pub mod player;
pub mod queue;
pub mod tags;

pub use player::{Act, Ask, Fact, HeadsetKey, Notice, Player, Sleep};
pub use queue::{Origin, Queue, Repeat, Row};
pub use tags::Tags;

/// Songs are numbers of the present library. Saved files use `Names` to outlive it.
pub type Id = u32;
/// Translates between numbers and marks that stay the same when the library is built anew.
pub trait Names {
    fn mark(&self, id: Id) -> u64;
    fn id(&self, mark: u64) -> Option<Id>;
    /// The songs that would be started from here today, in the same order. With it a queue of thousands of songs is saved in a
    /// few bytes; without it ("nobody knows") only the 2,000 songs around the present one are.
    fn list(&self, _from: Origin) -> Option<Vec<Id>> {
        None
    }
    /// An index can lend its rows instead. Saving compares them in place.
    /// Only restoration needs an owned copy, which may not fit.
    fn rows(&self, from: Origin) -> Option<alloc::borrow::Cow<'_, [Id]>> {
        self.list(from).map(alloc::borrow::Cow::Owned)
    }
}
/// Where the last session stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub data: Vec<u8>,
}
