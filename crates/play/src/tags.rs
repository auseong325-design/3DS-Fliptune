// SPDX-License-Identifier: MIT
//! Numbers for the tracks given to the engine. Its events may be about something ordered a while ago, and a new library gives
//! other numbers to the same songs, so every order gets a number of its own.
use crate::Id;
use alloc::vec::Vec;

#[derive(Clone, Debug, Default)]
pub struct Tags {
    last: u32,
    /// The present song and everything named as its follower since, oldest first
    given: Vec<(u32, Id)>,
}
impl Tags {
    /// For `Act::Play`. Events about anything older mean nothing from now on.
    pub fn play(&mut self, id: Id) -> u32 {
        self.given.clear();
        self.follow(id)
    }
    /// For `Act::Follow`. The same song once more keeps its number, so the engine sees that nothing has changed.
    pub fn follow(&mut self, id: Id) -> u32 {
        if let Some(&(tag, _)) = self.given.last().filter(|g| g.1 == id) {
            return tag;
        }
        self.last = self.last.wrapping_add(1);
        self.given.push((self.last, id));
        self.last
    }
    /// The song an event is about, to be told to the player. `None`: nobody wants to know any more.
    pub fn song(&self, tag: u32) -> Option<Id> {
        self.given.iter().find(|g| g.0 == tag).map(|g| g.1)
    }
    /// This one is heard now: what was ordered before it is over.
    pub fn began(&mut self, tag: u32) {
        if let Some(i) = self.given.iter().position(|g| g.0 == tag) {
            self.given.drain(..i);
        }
    }
    /// Together with `Player::renumber`. A song that is gone may still begin a moment later. The player has to hear of that, so
    /// it becomes one that is in no library.
    pub fn renumber(&mut self, new: &dyn Fn(Id) -> Option<Id>) {
        for g in &mut self.given {
            g.1 = new(g.1).unwrap_or(Id::MAX);
        }
    }
}
