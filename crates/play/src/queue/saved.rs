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
use alloc::{borrow::Cow, vec, vec::Vec};
use ft_base::{room::zeros, Error, Rd, Res, Rng, Wr};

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
/// Existing version-one saves used title order and recursive folders.
/// The new scopes keep the original kind, mark and byte layout.
const BY_ALBUM: u8 = 64;
const FOLDER_ROWS: u8 = 128;

impl crate::Saved {
    /// When closing and renaming at once the file name becomes final only on
    /// the worker. The rest of the saved round, including its seed, stays intact.
    pub fn follow_list(&mut self, moved: &dyn Fn(u64) -> u64) {
        let mut r = Rd::new(&self.data);
        // Player::save prefixes the queue with the time and the present song.
        if r.u32le().is_err() || r.u64le().is_err() || r.u8() != Ok(VERSION) || r.u8().is_err() {
            return;
        }
        let Ok(kind) = r.u8() else { return };
        let start = r.at;
        let Ok(id) = r.u64le() else { return };
        if matches!(origin_of(kind, id), Ok(Origin::List(_))) {
            self.data[start..start + 8].copy_from_slice(&moved(id).to_le_bytes());
        }
    }
}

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
        let reference =
            len > room && self.shuffle == self.mixed.is_some() && n.rows(self.from).as_deref() == Some(&self.list[..]);

        let flag = |on: bool, bit: u8| if on { bit } else { 0 };
        let last = self.head.saturating_sub(1);
        let present = reference && guest.is_none() && row != last;
        let flags = flag(self.shuffle, SHUFFLE)
            | flag(present, PRESENT)
            | flag(guest.is_some(), GUEST)
            | flag(reference, REFERENCE)
            | flag(self.from == Origin::Albums, BY_ALBUM)
            | flag(matches!(self.from, Origin::FolderRows(_)), FOLDER_ROWS)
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
        let from = match origin_of(r.u8()?, r.u64le()?)? {
            Origin::Songs if has(BY_ALBUM) => Origin::Albums,
            Origin::Folder(m) if has(FOLDER_ROWS) => Origin::FolderRows(m),
            other => other,
        };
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
            let today = match n.rows(from) {
                Some(Cow::Borrowed(rows)) => ft_base::room::copy(rows)?,
                Some(Cow::Owned(rows)) => rows,
                None => Vec::new(),
            };
            let last = if has(PRESENT) && guest.is_none() { row } else { head.saturating_sub(1) };
            // The list itself may fit while the separate shuffle order does not.
            // Keep that list playable, positioned at the same song, in file order.
            if q.shuffle && !today.is_empty() {
                if q.order.try_reserve_exact(today.len()).is_err() {
                    q.shuffle = false;
                    q.refused = true;
                } else if len <= super::MAX && q.order.try_reserve_exact(len).is_ok() {
                    // Even when the list changed length, its former order tells us
                    // which occurrence of a repeated song was playing.
                    mix(&mut q.order, len, first as usize, &mut Rng::from_state(seed));
                    q.mixed = Some((seed, first));
                }
            }
            if today.len() == len && len > 0 && (!q.shuffle || q.mixed.is_some()) && n.mark(today[q.at(last)]) == mark {
                q.list = today;
                place(&mut q);
            } else {
                // the library has changed: the list as it is today, with a new round around the present song
                let id = n.id(mark);
                if today.is_empty() && guest.is_none() && matches!(from, Origin::List(_)) {
                    // The playlist can disappear independently of its music.
                    if let Some(id) = id {
                        q.start(vec![id], 0, from);
                    }
                } else if !today.is_empty() {
                    // A repeated title may be the same file several times. A
                    // change at the end must not jump to its first occurrence.
                    let near = if q.shuffle && last == 0 { first as usize } else { q.at(last) };
                    let at = today
                        .iter()
                        .enumerate()
                        .filter(|(_, song)| Some(**song) == id)
                        .map(|(i, _)| i)
                        .min_by_key(|i| i.abs_diff(near))
                        .unwrap_or(last.min(today.len().saturating_sub(1)));
                    q.list = today;
                    q.enter(at);
                    // A pushed song can precede the entire round. No row of
                    // that round has played yet, even after the list changed.
                    if guest.is_some() && head == 0 {
                        q.head = 0;
                    }
                }
            }
        } else {
            let songs = marks(&mut r, len)?;
            if q.shuffle {
                q.order = order(&mut r, len)?;
            }
            q.list = zeros(len)?;
            place(&mut q);
            if guest.is_some() {
                q.now = Now::Guest(0);
            }
            q.keep(|k, _| n.id(u64::from_le_bytes(songs[k])));
        }
        q.pushed.try_reserve_exact(pushed.len()).map_err(|_| Error::NoMemory)?;
        q.pushed.extend(pushed.iter().filter_map(|&m| n.id(u64::from_le_bytes(m))));
        if let Some(mark) = guest {
            q.now = n.id(mark).map_or(Now::Nothing, Now::Guest);
        }
        q.land();
        Ok(q)
    }
}

/// The saved bytes already contain the marks. Borrow them without aligning
/// or copying the whole table while the new queue is being allocated.
fn marks<'a>(r: &mut Rd<'a>, count: usize) -> Res<&'a [[u8; 8]]> {
    if count > r.left() / 8 {
        return Err(Error::Short);
    }
    Ok(r.take(count * 8)?.as_chunks::<8>().0)
}
/// Every row exactly once
fn order(r: &mut Rd, len: usize) -> Res<Vec<u32>> {
    let mut seen = zeros::<bool>(len)?;
    let mut rows = zeros(len)?;
    for row in &mut rows {
        let i = r.u16le()? as usize;
        if i >= len || seen[i] {
            return Err(Error::Bad("order of the queue"));
        }
        seen[i] = true;
        *row = i as u32;
    }
    Ok(rows)
}

fn origin(o: Origin) -> (u8, u64) {
    match o {
        Origin::Songs | Origin::Albums => (0, 0),
        Origin::Album(m) => (1, m),
        Origin::Artist(m) => (2, m),
        Origin::Folder(m) | Origin::FolderRows(m) => (3, m),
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
