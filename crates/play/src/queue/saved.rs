// SPDX-License-Identifier: MIT
//! The queue as a file. Songs are written as marks, because their numbers change with the library.
//!
//!   version, flags, origin, chance | pushed songs, guest | rows, present row, head | the list
//!
//! The list is written in one of two ways:
//!   rows       the marks of the list and the order of the round. A long list is cut to the part around the present song.
//!   reference  "the songs of this origin, mixed with this seed", for a long list that is still exactly that.
//! What was heard before is not written: after a restart `back` goes back row by row.
use super::{mix, Now, Origin, Queue, Repeat};
use crate::Names;
use alloc::{vec, vec::Vec};
use ft_base::{Error, Rd, Res, Rng, Wr};

const VERSION: u8 = 1;
/// The card takes about 120 KB in a second, and there is something to save with every song.
const BYTES: usize = 20_000;
const ROWS: usize = 2_000;
const PUSHED: usize = 200;
/// Everything but the songs
const HEAD: usize = 64;

const SHUFFLE: u8 = 1;
const GUEST: u8 = 2;
const REFERENCE: u8 = 4;
const ALL: u8 = 8;
const ONE: u8 = 16;
/// Older references remember the last row passed, which may be a failed follower.
const PRESENT: u8 = 32;

impl Queue {
    /// At most 20 KB, added to `out`.
    pub fn save(&self, n: &dyn Names, out: &mut Vec<u8>) {
        let len = self.list.len();
        let (row, guest) = match self.now {
            Now::Nothing => (0, None),
            Now::Row(r) => (r, None),
            Now::Guest(id) => (self.head, Some(id)),
        };
        let pushed = &self.pushed[..self.pushed.len().min(PUSHED)];
        let room = (BYTES - HEAD - pushed.len() * 8) / if self.shuffle { 10 } else { 8 };
        let room = room.min(ROWS);
        let reference = len > room
            && self.shuffle == self.mixed.is_some()
            && n.list(self.from).is_some_and(|today| today == self.list);

        let flag = |on: bool, bit: u8| if on { bit } else { 0 };
        let last = self.head.saturating_sub(1);
        let present = reference && guest.is_none() && row != last;
        let flags = flag(self.shuffle, SHUFFLE)
            | flag(present, PRESENT)
            | flag(guest.is_some(), GUEST)
            | flag(reference, REFERENCE)
            | flag(self.repeat == Repeat::All, ALL)
            | flag(self.repeat == Repeat::One, ONE);
        let (kind, mark) = origin(self.from);
        let mut w = Wr { data: core::mem::take(out) };
        w.u8(VERSION).u8(flags).u8(kind).u64(mark).u32(self.rng.state());
        w.u16(pushed.len() as u16);
        for &id in pushed.iter().chain(&guest) {
            w.u64(n.mark(id));
        }
        if reference {
            let (seed, first) = self.mixed.unwrap_or_default();
            w.u32(len as u32).u32(row as u32).u32(self.head as u32).u32(seed).u32(first);
            w.u64(n.mark(self.id(if present { row } else { last })));
        } else {
            // a tenth of the rows from before the present song, the others from behind it
            let from = row.saturating_sub(room / 10).min(len.saturating_sub(room));
            let round: Vec<usize> = (from..len.min(from + room)).map(|r| self.at(r)).collect();
            let mut list = round.clone();
            list.sort_unstable();
            let head = (self.head - from).min(list.len());
            w.u32(list.len() as u32).u32((row - from) as u32).u32(head as u32);
            for &i in &list {
                w.u64(n.mark(self.list[i]));
            }
            if self.shuffle {
                for i in &round {
                    w.u16(list.partition_point(|k| k < i) as u16);
                }
            }
        }
        *out = w.data;
    }

    /// Songs that are gone are left out, as `renumber` does it.
    pub fn load(data: &[u8], n: &dyn Names) -> Res<Queue> {
        let mut r = Rd::new(data);
        if r.u8()? != VERSION {
            return Err(Error::Unsupported("queue of another version"));
        }
        let flags = r.u8()?;
        let has = |bit: u8| flags & bit != 0;
        let from = origin_of(r.u8()?, r.u64le()?)?;
        let rng = Rng::from_state(r.u32le()?);
        let count = r.u16le()? as usize;
        let pushed = marks(&mut r, count)?;
        let guest = if has(GUEST) { Some(r.u64le()?) } else { None };
        let repeat = match (has(ALL), has(ONE)) {
            (_, true) => Repeat::One,
            (all, _) => [Repeat::Off, Repeat::All][all as usize],
        };
        let mut q = Queue { shuffle: has(SHUFFLE), repeat, from, rng, ..Queue::new(0) };

        let (len, row, head) = (r.u32le()? as usize, r.u32le()? as usize, r.u32le()? as usize);
        if head > len || guest.is_none() && row >= head && len > 0 {
            return Err(Error::Bad("place in the queue"));
        }
        let place = |q: &mut Queue| {
            q.head = head;
            q.now = if len > 0 { Now::Row(row) } else { Now::Nothing };
        };
        if has(REFERENCE) {
            let (seed, first, mark) = (r.u32le()?, r.u32le()?, r.u64le()?);
            let today = n.list(from).unwrap_or_default();
            let last = if has(PRESENT) && guest.is_none() { row } else { head.saturating_sub(1) };
            if q.shuffle && today.len() == len {
                mix(&mut q.order, len, first as usize, &mut Rng::from_state(seed));
                q.mixed = Some((seed, first));
            }
            if today.len() == len && len > 0 && n.mark(today[q.at(last)]) == mark {
                q.list = today;
                place(&mut q);
            } else {
                // the library has changed: the list as it is today, with a new round around the present song
                let id = n.id(mark);
                let at = today.iter().position(|&t| Some(t) == id).unwrap_or(last.min(today.len().saturating_sub(1)));
                q.start(today, at, from);
            }
        } else {
            let songs = marks(&mut r, len)?;
            if q.shuffle {
                q.order = order(&mut r, len)?;
            }
            q.list = (0..len as u32).collect();
            place(&mut q);
            if guest.is_some() {
                q.now = Now::Guest(0);
            }
            q.keep(|k, _| n.id(songs[k]));
        }
        q.pushed = pushed.iter().filter_map(|&m| n.id(m)).collect();
        if let Some(mark) = guest {
            q.now = n.id(mark).map_or(Now::Nothing, Now::Guest);
        }
        q.land();
        Ok(q)
    }
}

fn marks(r: &mut Rd, count: usize) -> Res<Vec<u64>> {
    if count > r.left() / 8 {
        return Err(Error::Short);
    }
    (0..count).map(|_| r.u64le()).collect()
}
/// Every row exactly once
fn order(r: &mut Rd, len: usize) -> Res<Vec<u32>> {
    let mut seen = vec![false; len];
    let mut row = |_| match r.u16le()? as usize {
        i if i < len && !seen[i] => {
            seen[i] = true;
            Ok(i as u32)
        }
        _ => Err(Error::Bad("order of the queue")),
    };
    (0..len).map(&mut row).collect()
}

fn origin(o: Origin) -> (u8, u64) {
    match o {
        Origin::Songs => (0, 0),
        Origin::Album(m) => (1, m),
        Origin::Artist(m) => (2, m),
        Origin::Folder(m) => (3, m),
        Origin::List(m) => (4, m),
        Origin::Favourites => (5, 0),
        Origin::Recent => (6, 0),
        Origin::Search => (7, 0),
        Origin::Tape => (8, 0),
        Origin::Genre(m) => (9, m),
    }
}
fn origin_of(kind: u8, mark: u64) -> Res<Origin> {
    Ok(match kind {
        0 => Origin::Songs,
        1 => Origin::Album(mark),
        2 => Origin::Artist(mark),
        3 => Origin::Folder(mark),
        4 => Origin::List(mark),
        5 => Origin::Favourites,
        6 => Origin::Recent,
        7 => Origin::Search,
        8 => Origin::Tape,
        9 => Origin::Genre(mark),
        _ => return Err(Error::Bad("origin of the queue")),
    })
}
