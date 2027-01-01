// SPDX-License-Identifier: MIT
//! The songs to come. Three sorts of rows: the list that was started, songs pushed in with "next" (they come first, once),
//! and songs put at the end.
//!
//! The *round* is the list in the order in which it is played: the order of the list, or a mixed one with shuffle. `head` cuts
//! it in two: rows before it lie behind us, the present song included; rows from it on are to come. Pushed songs stand
//! between the two, outside of the round.
use crate::Id;
use alloc::vec::Vec;
use ft_base::Rng;

mod saved;

/// Rows a list may grow to.
const MAX: usize = 20_000;
/// So many songs `back` finds in the order they were really heard; beyond them it goes back row by row.
const HEARD: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}
/// Where a list was started from, for "back to where I was" and for the title above the queue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Songs,
    /// All albums in display order, each in disc and track order.
    Albums,
    /// Mark of the album, artist, genre, folder or list
    Album(u64),
    Artist(u64),
    Genre(u64),
    /// Play All includes the descendants of the folder.
    Folder(u64),
    /// Starting on a song row plays just the files in this folder.
    FolderRows(u64),
    List(u64),
    Favourites,
    Recent,
    Search,
    /// A side of a mixtape: it stops at its end, also when everything else repeats
    Tape,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: Id,
    /// Pushed in with "next", still waiting
    pub pushed: bool,
    /// Before the present song in this round: heard, or passed over
    pub past: bool,
    pub now: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Now {
    /// Only when there are no rows at all
    #[default]
    Nothing,
    /// A row of the round, always before `head`
    Row(usize),
    /// A song from outside of the round: pushed in, or heard before the round was mixed
    Guest(Id),
}
/// What stands in a row as it is shown.
enum Place {
    Round(usize),
    Guest,
    Pushed(usize),
}

#[derive(Clone, Debug)]
pub struct Queue {
    list: Vec<Id>,
    /// With shuffle: the round, as rows of `list`. Empty without.
    order: Vec<u32>,
    /// What `order` was made from (state of `rng`, first row), until somebody moves its rows by hand
    mixed: Option<(u32, u32)>,
    head: usize,
    now: Now,
    pushed: Vec<Id>,
    /// Songs heard before the present one, and whether they were guests
    heard: Vec<(Id, bool)>,
    from: Origin,
    shuffle: bool,
    repeat: Repeat,
    rng: Rng,
    /// There was no memory for what was wanted last, and all stayed as it was
    pub(crate) refused: bool,
}
impl Default for Queue {
    fn default() -> Self {
        Queue::new(0)
    }
}

/// All `n` rows of a list in a mixed order, beginning with `first`.
fn mix(v: &mut Vec<u32>, n: usize, first: usize, rng: &mut Rng) {
    v.clear();
    v.extend(0..n as u32);
    if first < n {
        v.swap(0, first);
        rng.shuffle(&mut v[1..]);
    }
}
fn move_one<T>(v: &mut [T], from: usize, to: usize) {
    if from < to {
        v[from..=to].rotate_left(1);
    } else {
        v[to..=from].rotate_right(1);
    }
}

impl Queue {
    pub fn new(seed: u32) -> Self {
        Queue {
            list: Vec::new(),
            order: Vec::new(),
            mixed: None,
            head: 0,
            now: Now::Nothing,
            pushed: Vec::new(),
            heard: Vec::new(),
            from: Origin::Songs,
            shuffle: false,
            repeat: Repeat::Off,
            rng: Rng::new(seed),
            refused: false,
        }
    }
    /// Starts a list at one of its rows. Pushed songs stay pushed. With shuffle the chosen song comes first, the others are
    /// mixed behind it. `at` outside of the list: the first row, or with shuffle any of them.
    pub fn start(&mut self, songs: Vec<Id>, at: usize, from: Origin) {
        if songs.is_empty() {
            return;
        }
        let at = match at {
            _ if at < songs.len() => at,
            _ if self.shuffle => self.rng.below(songs.len() as u32) as usize,
            _ => 0,
        };
        self.replace_list(songs, at, from, self.shuffle);
    }
    /// Play just the explicit selection, in tap order. Commit only after both
    /// buffers fit so a rejected selection leaves even Play Next untouched.
    pub(crate) fn start_picked(&mut self, songs: Vec<Id>) -> bool {
        if songs.is_empty() || songs.len() > MAX || !self.replace_list(songs, 0, Origin::Songs, false) {
            return false;
        }
        self.pushed.clear();
        if self.repeat == Repeat::One {
            self.repeat = Repeat::Off;
        }
        true
    }
    fn replace_list(&mut self, songs: Vec<Id>, at: usize, from: Origin, shuffle: bool) -> bool {
        let before = core::mem::replace(&mut self.list, songs);
        if !self.room(0) {
            self.list = before;
            return false;
        }
        self.shuffle = shuffle;
        self.from = from;
        self.heard.clear();
        self.enter(at);
        true
    }
    /// A row of the list becomes the present song, and the round is made anew around it.
    fn enter(&mut self, at: usize) {
        let row = if self.shuffle {
            self.mix(at);
            0
        } else {
            self.unmix();
            at
        };
        self.now = Now::Row(row);
        self.head = row + 1;
    }
    fn mix(&mut self, first: usize) {
        self.mixed = Some((self.rng.state(), first as u32));
        mix(&mut self.order, self.list.len(), first, &mut self.rng);
    }
    fn unmix(&mut self) {
        self.mixed = None;
        self.order.clear();
    }
    /// Is there memory for so many songs more? Asked before the list gets longer: a list as long as this may be refused its 80 KB.
    /// The order has its room from then on, so that shuffle needs none later.
    fn room(&mut self, more: usize) -> bool {
        let all = self.list.len() + more;
        let ok =
            self.list.try_reserve(more).is_ok() && self.order.try_reserve(all.saturating_sub(self.order.len())).is_ok();
        self.refused |= !ok;
        ok
    }
    /// Was something left out since the last question because there was no memory for it?
    pub fn refused(&mut self) -> bool {
        core::mem::take(&mut self.refused)
    }
    pub fn origin(&self) -> Origin {
        self.from
    }
    /// Follow the playlist file only after its new path is known on the card.
    pub fn renamed_list(&mut self, old: u64, new: u64) -> bool {
        if old == new || self.from != Origin::List(old) {
            return false;
        }
        self.from = Origin::List(new);
        true
    }

    /// The row of the list that stands in this row of the round.
    fn at(&self, r: usize) -> usize {
        self.order.get(r).map_or(r, |&i| i as usize)
    }
    fn id(&self, r: usize) -> Id {
        self.list[self.at(r)]
    }
    fn guest(&self) -> bool {
        matches!(self.now, Now::Guest(_))
    }
    pub fn now(&self) -> Option<Id> {
        match self.now {
            Now::Nothing => None,
            Now::Row(r) => Some(self.id(r)),
            Now::Guest(id) => Some(id),
        }
    }
    /// What will come by itself after the present song. The same answer until something changes.
    pub fn next(&self) -> Option<Id> {
        if self.repeat == Repeat::One {
            return self.now();
        }
        if let Some(&id) = self.pushed.first() {
            return Some(id);
        }
        if self.head < self.list.len() {
            return Some(self.id(self.head));
        }
        let first = self.first(&mut self.rng.clone());
        self.list.get(first).copied().filter(|_| self.repeat == Repeat::All && self.from != Origin::Tape)
    }
    /// The row of the list with which the next round begins: with shuffle any but the one that is ending now.
    fn first(&self, rng: &mut Rng) -> usize {
        let n = self.list.len();
        if !self.shuffle || n < 2 {
            return 0;
        }
        let last = match self.now {
            Now::Row(r) => self.at(r),
            _ if self.head > 0 => self.at(self.head - 1),
            _ => return rng.below(n as u32) as usize,
        };
        let i = rng.below(n as u32 - 1) as usize;
        i + (i >= last) as usize
    }
    fn new_round(&mut self) {
        if self.shuffle {
            let mut rng = self.rng;
            let first = self.first(&mut rng);
            self.rng = rng;
            self.mix(first);
        }
        self.head = 0;
    }
    /// Makes what follows the present song. False: nothing follows, nothing has changed.
    fn follow(&mut self, again: bool) -> bool {
        if !self.pushed.is_empty() {
            self.now = Now::Guest(self.pushed.remove(0));
            return true;
        }
        if self.head == self.list.len() {
            if !again || self.list.is_empty() {
                return false;
            }
            self.new_round();
        }
        self.now = Now::Row(self.head);
        self.head += 1;
        true
    }
    fn remember(&mut self, id: Id, guest: bool) {
        if self.heard.len() == HEARD {
            self.heard.remove(0);
        }
        self.heard.push((id, guest));
    }
    /// The present song is over (`user` false; repeat-one stays on it) or was skipped (`user` true).
    /// `None`: nothing follows, the present song stays.
    pub fn advance(&mut self, user: bool) -> Option<Id> {
        let (id, guest) = (self.now()?, self.guest());
        if self.repeat == Repeat::One && !user {
            return Some(id);
        }
        if !self.follow(self.repeat != Repeat::Off && self.from != Origin::Tape) {
            return None;
        }
        self.remember(id, guest);
        self.now()
    }
    /// After the last song: to the beginning of the list, with shuffle in a new order.
    pub fn rewind(&mut self) -> Option<Id> {
        let (id, guest) = (self.now()?, self.guest());
        if !self.list.is_empty() {
            self.remember(id, guest);
            self.new_round();
            self.now = Now::Row(0);
            self.head = 1;
        }
        self.now()
    }
    /// The song that would come next cannot be played: it counts as heard, and the one behind it comes next.
    pub fn pass(&mut self) {
        if !self.pushed.is_empty() {
            self.pushed.remove(0);
            return;
        }
        if self.head == self.list.len() {
            // it is the first of the next round, so that one begins now, and the present song is a guest in it
            let Some(id) = self.now().filter(|_| self.repeat == Repeat::All && self.list.len() > 1) else { return };
            self.new_round();
            self.now = Now::Guest(id);
        }
        self.head += 1;
    }
    /// To the song before, in the order in which they were really heard. The present song comes again after it.
    pub fn back(&mut self) -> Option<Id> {
        self.now()?;
        let here = if let Now::Row(r) = self.now { r } else { self.head };
        // Going back puts a guest at the front of Play Next. Keep the
        // history and the current song untouched if there is no room.
        if let Now::Guest(id) = self.now {
            if !self.is_pushed(id) && self.pushed.try_reserve(1).is_err() {
                self.refused = true;
                return None;
            }
        }
        let to = match self.heard.pop() {
            Some((id, true)) => Now::Guest(id),
            Some((id, false)) => self.find(id, here).map_or(Now::Guest(id), Now::Row),
            None => Now::Row(here.checked_sub(1)?),
        };
        if let Now::Guest(id) = self.now {
            self.unpush(id);
            self.pushed.insert(0, id);
        }
        self.head = if let Now::Row(r) = to { r + 1 } else { here };
        self.now = to;
        self.now()
    }
    /// The nearest row of the round with this song: behind us, or without shuffle anywhere.
    fn find(&self, id: Id, here: usize) -> Option<usize> {
        let ahead = if self.shuffle { here..here } else { here..self.list.len() };
        (0..here).rev().chain(ahead).find(|&r| self.id(r) == id)
    }

    /// "Next": comes right after the present song, behind others pushed earlier. Already pushed: nothing changes.
    pub fn push(&mut self, id: Id) {
        if self.now == Now::Nothing {
            self.append(&[id]);
        } else if !self.is_pushed(id) {
            if self.pushed.try_reserve(1).is_ok() {
                self.pushed.push(id);
            } else {
                self.refused = true;
            }
        }
    }
    pub fn unpush(&mut self, id: Id) {
        self.pushed.retain(|&p| p != id);
    }
    /// Waiting to come next
    pub fn is_pushed(&self, id: Id) -> bool {
        self.pushed.contains(&id)
    }
    /// Behind everything, as long as there is room. The first song in an empty queue becomes the present one.
    pub fn append(&mut self, ids: &[Id]) {
        let n = self.list.len();
        let ids = &ids[..ids.len().min(MAX.saturating_sub(n))];
        if !self.room(ids.len()) {
            return;
        }
        self.list.extend(ids);
        if self.shuffle {
            self.order.extend(n as u32..self.list.len() as u32);
            self.mixed = None;
        }
        self.land();
    }
    /// The present song stays the present song when the order is mixed or put right again. On: a new round, all other songs
    /// are to come. Off: the list goes on from the present song.
    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle || on && !self.room(0) {
            return;
        }
        self.shuffle = on;
        match self.now {
            Now::Row(r) => self.enter(self.at(r)),
            _ if on => self.new_round(),
            _ => {
                self.head = self.head.checked_sub(1).map_or(0, |r| self.at(r) + 1);
                self.unmix();
            }
        }
    }
    pub fn shuffle(&self) -> bool {
        self.shuffle
    }
    pub fn set_repeat(&mut self, r: Repeat) {
        self.repeat = r;
    }
    pub fn repeat(&self) -> Repeat {
        self.repeat
    }

    /// Rows as they are shown: heard ones, the present one, pushed ones, the rest in the order they will come.
    pub fn len(&self) -> usize {
        self.list.len() + self.guest() as usize + self.pushed.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn place(&self, i: usize) -> Option<Place> {
        let pushed = self.head + self.guest() as usize;
        let rest = pushed + self.pushed.len();
        Some(match i {
            _ if i < self.head => Place::Round(i),
            _ if i < pushed => Place::Guest,
            _ if i < rest => Place::Pushed(i - pushed),
            _ if i < self.len() => Place::Round(i - rest + self.head),
            _ => return None,
        })
    }
    pub fn row(&self, i: usize) -> Option<Row> {
        let row = |id, pushed, now| Row { id, pushed, past: i < self.head && !now, now };
        Some(match self.place(i)? {
            Place::Round(r) => row(self.id(r), false, self.now == Now::Row(r)),
            Place::Guest => row(self.now()?, false, true),
            Place::Pushed(k) => row(self.pushed[k], true, false),
        })
    }
    /// The present song and all that will come by themselves, in the order of the rows, without the work for whole rows.
    pub fn ahead(&self) -> impl Iterator<Item = Id> + '_ {
        let round = (self.head..self.list.len()).map(|r| self.id(r));
        self.now().into_iter().chain(self.pushed.iter().copied()).chain(round)
    }
    pub fn now_row(&self) -> Option<usize> {
        match self.now {
            Now::Nothing => None,
            Now::Row(r) => Some(r),
            Now::Guest(_) => Some(self.head),
        }
    }
    /// Jumps to a row. In the order of the list the rows in between are passed over; with shuffle, and among pushed songs, they
    /// are still to come.
    pub fn go(&mut self, i: usize) -> Option<Id> {
        let (id, guest) = (self.now()?, self.guest());
        if self.now_row() == Some(i) {
            return Some(id);
        }
        match self.place(i)? {
            Place::Pushed(k) => self.now = Now::Guest(self.pushed.remove(k)),
            Place::Round(r) if self.shuffle => {
                self.mixed = None;
                if r >= self.head {
                    self.head += 1;
                }
                move_one(&mut self.order, r, self.head - 1);
                self.now = Now::Row(self.head - 1);
            }
            Place::Round(r) => {
                self.now = Now::Row(r);
                self.head = r + 1;
            }
            Place::Guest => {}
        }
        self.remember(id, guest);
        self.now()
    }
    /// Without the present song the next one takes its place, or the first one if it was the last.
    pub fn remove(&mut self, i: usize) {
        let (Some(place), Some(Row { id, .. })) = (self.place(i), self.row(i)) else { return };
        match place {
            Place::Round(r) => self.take_out(r),
            Place::Guest => self.now = Now::Nothing,
            Place::Pushed(k) => {
                self.pushed.remove(k);
                return;
            }
        }
        // `back` should not bring it back either
        self.heard.retain(|h| h.0 != id);
        self.land();
    }
    fn take_out(&mut self, r: usize) {
        // A single deletion needs no temporary renumbering table, even for
        // a full card. Only the row and the list index beyond it move by one.
        let gone = self.at(r);
        self.list.remove(gone);
        if self.shuffle {
            self.order.remove(r);
            for k in &mut self.order {
                *k -= (*k as usize > gone) as u32;
            }
        }
        self.mixed = None;
        self.head -= (r < self.head) as usize;
        if let Now::Row(i) = self.now {
            self.now = if r == i { Now::Nothing } else { Now::Row(i - (r < i) as usize) };
        }
    }
    /// If the present song is gone, another one has to take its place.
    fn land(&mut self) {
        if self.now == Now::Nothing {
            self.follow(true);
        }
    }
    /// Takes rows out of the list or gives them other songs: `f` gets the row and its song.
    fn keep(&mut self, f: impl Fn(usize, Id) -> Option<Id>) {
        let (old_head, old_now) = (self.head, self.now);
        let (mut head, mut now) = (0, self.now);
        let mut visit = |row: usize, stays: bool| {
            if old_now == Now::Row(row) {
                now = if stays { Now::Row(head) } else { Now::Nothing };
            }
            head += (stays && row < old_head) as usize;
            stays
        };
        let all = self.list.len();
        if self.order.is_empty() {
            let mut row = 0;
            self.list.retain_mut(|id| {
                let new = f(row, *id);
                let keep = visit(row, new.is_some());
                row += 1;
                if let Some(song) = new {
                    *id = song;
                }
                keep
            });
        } else {
            self.keep_mixed(f);
            let mut row = 0;
            self.order.retain(|&id| {
                let keep = visit(row, id != u32::MAX);
                row += 1;
                keep
            });
        }
        (self.head, self.now) = (head, now);
        if self.list.len() != all {
            self.mixed = None;
        }
    }
    /// Reindex a shuffled round without allocating a second table. For each
    /// group of 32 songs, remember how many earlier ones survived, and which
    /// of the 32 survived. One KiB covers 4096 songs, at most five passes on
    /// a full card. A new index can only be smaller, never in a later block.
    fn keep_mixed(&mut self, f: impl Fn(usize, Id) -> Option<Id>) {
        const BLOCK: usize = 4096;
        let mut stay = [(0u32, 0u32); BLOCK / 32];
        let mut left = 0;
        for start in (0..self.list.len()).step_by(BLOCK) {
            let end = self.list.len().min(start + BLOCK);
            for k in start..end {
                let group = &mut stay[(k - start) / 32];
                if k % 32 == 0 {
                    *group = (left as u32, 0);
                }
                if let Some(id) = f(k, self.list[k]) {
                    group.1 |= 1 << (k % 32);
                    self.list[left] = id;
                    left += 1;
                }
            }
            for index in &mut self.order {
                let k = *index as usize;
                if (start..end).contains(&k) {
                    let (before, these) = stay[(k - start) / 32];
                    let bit = 1 << (k % 32);
                    *index = if these & bit == 0 { u32::MAX } else { before + (these & (bit - 1)).count_ones() };
                }
            }
        }
        self.list.truncate(left);
    }
    /// Final row for the move, with the same numbering as row(). Past songs
    /// can only return after the current one, including skipped tracks. A
    /// duplicate of an existing Play Next cannot itself be a second push.
    pub fn move_target(&self, from: usize, to: usize) -> Option<usize> {
        let place = self.place(from)?;
        if self.now_row() == Some(from) {
            return None;
        }
        let head = self.head + self.guest() as usize - (from < self.head) as usize;
        let mut to = to.min(self.len() - 1).max(head);
        if let Place::Round(r) = place {
            let end = head + self.pushed.len();
            if to < end && self.is_pushed(self.id(r)) {
                to = end;
            }
        }
        Some(to)
    }
    /// Moves a row, so that it is row `to` afterwards. Rows can only be put behind the present song, which does not move itself.
    /// A song of the list that is put among the pushed ones is pushed, a pushed one put behind them belongs to the list.
    pub fn shift(&mut self, from: usize, to: usize) {
        let Some(to) = self.move_target(from, to).filter(|&to| to != from) else { return };
        let Some(place) = self.place(from) else { return };
        // row numbers from here on: without the row that moves, counted from the first one behind the present song
        let past = from < self.head;
        let head = self.head - past as usize;
        let to = to - (head + self.guest() as usize);
        match place {
            Place::Pushed(k) => {
                // Reserve the round before unpinning the song. On a low-memory
                // console even the old "next" row must survive a failed move.
                let behind = to.checked_sub(self.pushed.len());
                if behind.is_some() && !self.room(1) {
                    return;
                }
                let id = self.pushed.remove(k);
                match behind {
                    None => self.pushed.insert(to, id),
                    Some(n) => self.insert(head + 1 + n, id),
                }
            }
            Place::Round(r) => {
                let id = self.id(r);
                if to < self.pushed.len() {
                    if self.pushed.try_reserve(1).is_err() {
                        self.refused = true;
                        return;
                    }
                    self.take_out(r);
                    self.pushed.insert(to, id);
                    return;
                }
                let to = head + to.saturating_sub(self.pushed.len());
                if self.shuffle {
                    self.mixed = None;
                    move_one(&mut self.order, r, to);
                } else {
                    move_one(&mut self.list, r, to);
                }
                self.head = head;
                if let Now::Row(now) = &mut self.now {
                    *now -= (r < *now) as usize;
                }
            }
            Place::Guest => {}
        }
    }
    /// A new row of the round, still to come. The caller has reserved one slot.
    fn insert(&mut self, r: usize, id: Id) {
        if self.shuffle {
            self.order.insert(r, self.list.len() as u32);
            self.list.push(id);
            self.mixed = None;
        } else {
            self.list.insert(r, id);
        }
    }
    /// Another list in place of this one while it goes on: somebody changes the tape that plays. The present song stays the present
    /// one at its new place. If it is not on it any more, the next one takes its place, as with `remove`: then the answer is true.
    /// What was pushed stays pushed.
    pub fn relist(&mut self, songs: Vec<Id>) -> bool {
        if songs.is_empty() || self.now == Now::Nothing {
            return false;
        }
        let same = |(a, b): &(&Id, &Id)| a == b;
        let front = self.list.iter().zip(&songs).take_while(same).count();
        let most = self.list.len().min(songs.len()) - front;
        let back = self.list.iter().rev().zip(songs.iter().rev()).take(most).take_while(same).count();
        let (old, new) = (self.list.len() - back, songs.len() - back);
        let to = |k: usize| match k {
            _ if k < front => Some(k),
            _ if k >= old => Some(k - old + new),
            // what was moved, or stands among what was: of two equal ones the nearer
            _ => (front..new).filter(|&i| songs[i] == self.list[k]).min_by_key(|i| i.abs_diff(k)),
        };
        let now = if let Now::Row(r) = self.now { to(self.at(r)) } else { None };
        let head = self.head.checked_sub(1).map_or(0, |r| to(self.at(r)).map_or(front, |k| k + 1));
        let before = core::mem::replace(&mut self.list, songs);
        if !self.room(0) {
            self.list = before;
            return false;
        }
        let list = &self.list;
        self.heard.retain(|h| h.1 || list.contains(&h.0));
        match (now, self.now) {
            (Some(k), _) => self.enter(k),
            (None, now) => {
                // mixed anew, what is to come is everything
                (self.head, self.now) = (head, Now::Nothing);
                if self.shuffle {
                    self.mix(head.min(self.list.len() - 1));
                    self.head = 0;
                }
                if let Now::Guest(_) = now {
                    self.now = now;
                } else {
                    self.land();
                    return true;
                }
            }
        }
        false
    }
    /// Leaves only the present song.
    pub fn clear(&mut self) {
        let Some(id) = self.now() else { return };
        self.list = Vec::from([id]);
        self.pushed.clear();
        self.heard.clear();
        self.enter(0);
    }
    /// A new library: other numbers for the same songs, some may be gone. If the present one is, the next one that is still
    /// there takes its place.
    pub fn renumber(&mut self, new: &dyn Fn(Id) -> Option<Id>) {
        self.keep(|_, id| new(id));
        let update = |id: &mut Id| match new(*id) {
            Some(song) => {
                *id = song;
                true
            }
            None => false,
        };
        self.pushed.retain_mut(update);
        self.heard.retain_mut(|(id, _)| update(id));
        if let Now::Guest(id) = self.now {
            self.now = new(id).map_or(Now::Nothing, Now::Guest);
        }
        self.land();
    }
}
