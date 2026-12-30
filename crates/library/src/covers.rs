// SPDX-License-Identifier: MIT
//! Small covers, 128x128, ready for the picture chip, in one file. Every album is decoded once in its life.
//!
//! `covers.fcv` is a row of places of 33,280 bytes: the picture (RGB565 in tiles), then 512 bytes that say whose it is.
//! `covers.a/.b` (see `ft_base::slots`) hold the same heads together, so that nobody has to walk through the large file.
//! What was written after the table is found by its heads; if both tables are lost, everything is.
//!
//! One rule keeps old and new apart: a place is written over only after a table has been saved that no longer names it.
//! Heads older than the table are leftovers.
pub use crate::picture::{bare, inside_key, key, small, sources, Look, Origin, Seen};
use crate::{HOME, MAX_SONGS};
use alloc::{boxed::Box, collections::VecDeque, format, string::String, vec::Vec};
use core::cmp::Reverse;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use ft_base::slots::{Saving, Slots};
use ft_base::{crc32, Error, Files, Rd, Res, Source, Wr};

pub const SIZE: usize = 128;
pub const BYTES: usize = SIZE * SIZE * 2;
/// 128 MB of the card. Beyond that the covers make room that were not seen for the longest time.
pub const MOST: usize = 4_000;

/// One place in the file: whole sectors, so that every read starts on one
const PLACE: usize = BYTES + 512;
const PIECE: usize = 16 << 10;
const HEAD: usize = 32;
/// Pictures in memory at most, until the card has time for them
pub const WAITING: usize = 8;
/// How often a card that does not answer is asked for the old covers before new ones are begun
const TRIES: u8 = 5;
/// So many covers make room at once, because a table has to be saved before the first of them is written over.
const BATCH: usize = 64;
const KIND: u32 = u32::from_le_bytes(*b"CVT2");
const LIMIT: usize = 12 + MOST * 24 + MAX_SONGS * 8;

/// The one that covers most of a picture, and one that stands out from it
pub type Colours = [[u8; 3]; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// In the file, at this place, with its two colours
    Yes(u32, Colours),
    /// Looked for, there is none
    None,
    /// Nobody has looked yet, or it is still `waiting`
    No,
}
/// One place of the file, 24 bytes in the head and in the table
#[derive(Default)]
struct Cover {
    album: u64,
    /// Checksum of the picture
    sum: u32,
    /// The clock when it was written or last shown, 0 if nothing is here
    seen: AtomicU32,
    colours: Colours,
}
impl Cover {
    fn seen(&self) -> u32 {
        self.seen.load(Relaxed)
    }
    fn used(&self) -> bool {
        self.seen() > 0
    }
    fn write(&self, w: &mut Wr) {
        w.u64(self.album).u32(self.sum).u32(self.seen()).bytes(self.colours.as_flattened()).u16(0);
    }
    fn read(r: &mut Rd) -> Res<Cover> {
        let (album, sum, seen) = (r.u64le()?, r.u32le()?, r.u32le()?.into());
        let colours = [r.array()?, r.array()?];
        r.skip(2)?;
        Ok(Cover { album, sum, seen, colours })
    }
    fn head(&self) -> Vec<u8> {
        let mut w = Wr::new();
        self.write(w.bytes(b"FTC2"));
        let sum = crc32(0, &w.data);
        w.u32(sum).data.resize(PLACE - BYTES, 0);
        w.data
    }
    fn from_head(head: &[u8; HEAD]) -> Res<Cover> {
        let mut r = Rd::new(head);
        let (magic, cover) = (r.u32le()?, Cover::read(&mut r)?);
        if magic != u32::from_le_bytes(*b"FTC2") || crc32(0, &head[..HEAD - 4]) != r.u32le()? {
            return Err(Error::Bad("cover: head"));
        }
        Ok(cover)
    }
}
struct Job {
    cover: Cover,
    data: Vec<u8>,
    done: usize,
    place: Option<usize>,
}
pub struct Covers {
    file: String,
    most: usize,
    /// By place
    covers: Vec<Cover>,
    /// The places in use, by album
    order: Vec<u16>,
    /// Albums without a picture, sorted
    none: Vec<u64>,
    /// Places that the saved table does not name
    spare: Vec<u16>,
    /// Counts what is written and shown, and how far it was in the last table
    clock: AtomicU32,
    saved: u32,
    /// The card did not answer yet when it was asked for the old covers, so often. 0: they are read.
    unread: u8,
    table: Slots,
    /// A table on its way, and the places that are free once it is there
    saving: Option<(Saving, Vec<u16>)>,
    /// Pictures that wait to be written, the oldest first
    jobs: VecDeque<Job>,
    /// What the saved table does not know yet
    changes: usize,
}
impl Covers {
    pub fn open(files: &dyn Files) -> Covers {
        Covers::open_with(files, MOST)
    }
    fn open_with(files: &dyn Files, most: usize) -> Covers {
        let mut c = Covers {
            file: format!("{HOME}/covers.fcv"),
            most,
            covers: Vec::new(),
            order: Vec::new(),
            none: Vec::new(),
            spare: Vec::new(),
            clock: AtomicU32::new(1),
            saved: 1,
            unread: 0,
            table: Slots::new(&format!("{HOME}/covers"), KIND, LIMIT),
            saving: None,
            jobs: VecDeque::new(),
            changes: 0,
        };
        c.unread = c.load(files).is_err() as u8;
        c
    }
    /// Reads what was there before. An error if the card does not answer: whoever wrote now would write over the old covers.
    fn load(&mut self, files: &dyn Files) -> Res<()> {
        let table = match self.table.load(files) {
            Err(e) if self.silent(e) => return Err(e),
            table => table,
        };
        let file = match files.open(&self.file) {
            Err(e) if self.silent(e) => return Err(e),
            file => file.unwrap_or_else(|_| Box::new(&[][..])),
        };
        if table.and_then(|d| self.parse(&d)).is_err() {
            (self.covers, self.none, self.clock) = (Vec::new(), Vec::new(), AtomicU32::new(1));
        }
        self.spare.clear();
        self.look(file).inspect_err(|_| {
            self.covers.clear();
            self.spare.clear();
        })?;
        self.saved = *self.clock.get_mut();
        Ok(())
    }
    /// Does the error say nothing about the file, and is it worth asking again?
    fn silent(&self, e: Error) -> bool {
        self.unread < TRIES && matches!(e, Error::Io(_) | Error::NoMemory)
    }
    fn parse(&mut self, data: &[u8]) -> Res<()> {
        let mut r = Rd::new(data);
        let (covers, none, clock) = (r.u32le()? as usize, r.u32le()? as usize, r.u32le()?);
        if covers > MOST || none > MAX_SONGS || r.left() != covers * 24 + none * 8 {
            return Err(Error::Bad("covers: counts"));
        }
        self.covers.try_reserve(covers).map_err(|_| Error::NoMemory)?;
        self.none.try_reserve(none).map_err(|_| Error::NoMemory)?;
        for _ in 0..covers {
            self.covers.push(Cover::read(&mut r)?);
        }
        for _ in 0..none {
            self.none.push(r.u64le()?);
        }
        self.none.sort_unstable();
        self.none.dedup();
        self.clock = clock.max(1).into();
        Ok(())
    }
    /// Reads the heads of the places that the table does not name: what was written after it, or all of them.
    fn look(&mut self, mut file: Box<dyn Source>) -> Res<()> {
        let unread = self.unread;
        self.covers.resize_with((file.len() / PLACE as u64).min(self.most as u64) as usize, Cover::default);
        let table = *self.clock.get_mut();
        let mut next = table;
        for (i, c) in self.covers.iter_mut().enumerate().filter(|(_, c)| !c.used()) {
            let mut head = [0; HEAD];
            let read = file.read_full((i * PLACE + BYTES) as u64, &mut head);
            match read.and_then(|_| Cover::from_head(&head)) {
                Err(e @ Error::Io(_)) if unread < TRIES => return Err(e),
                Ok(new) if new.seen() >= table => {
                    next = next.max(new.seen().saturating_add(1));
                    self.changes += 1;
                    *c = new;
                }
                _ => self.spare.push(i as u16),
            }
        }
        self.clock = next.into();
        self.order = (0..self.covers.len() as u16).filter(|&i| self.covers[i as usize].used()).collect();
        self.order.sort_unstable_by_key(|&i| (self.covers[i as usize].album, Reverse(self.covers[i as usize].seen())));
        // an album that is there twice: the newer picture counts
        let covers = &mut self.covers;
        self.order.dedup_by(|b, a| {
            let same = covers[*a as usize].album == covers[*b as usize].album;
            if same {
                covers[*b as usize] = Cover::default();
            }
            same
        });
        Ok(())
    }
    fn tick(&self) -> u32 {
        self.clock.fetch_add(1, Relaxed)
    }
    fn find(&self, album: u64) -> Result<usize, usize> {
        self.order.binary_search_by_key(&album, |&i| self.covers[i as usize].album)
    }
    /// `album` is what `key` says, here and everywhere below. A place is only good until the next `step`.
    pub fn known(&self, album: u64) -> Known {
        if let Ok(i) = self.find(album) {
            return Known::Yes(self.order[i] as u32, self.covers[self.order[i] as usize].colours);
        }
        self.none.binary_search(&album).map_or(Known::No, |_| Known::None)
    }
    /// RGB565 in tiles, straight into `out`. `Error::Bad` if the picture is damaged: then `forget` the album and look again.
    pub fn read(&self, files: &dyn Files, place: u32, out: &mut [u8]) -> Res<()> {
        self.read_from(&mut *files.open(&self.file)?, place, out)
    }
    /// The same from the open `file`, for several in a row. It must be closed before the next `step`.
    pub fn read_from(&self, file: &mut dyn Source, place: u32, out: &mut [u8]) -> Res<()> {
        let cover = self.covers.get(place as usize).filter(|c| c.used()).ok_or(Error::Missing)?;
        let out = out.get_mut(..BYTES).ok_or(Error::Short)?;
        file.read_full(place as u64 * PLACE as u64, out)?;
        if crc32(0, out) != cover.sum {
            return Err(Error::Bad("cover: checksum"));
        }
        cover.seen.store(self.tick(), Relaxed);
        Ok(())
    }
    pub fn file(&self) -> &str {
        &self.file
    }
    /// Remembers what was found for an album: pixels and colours, or that there is nothing. Written behind the others;
    /// a power cut costs this cover, not the file.
    pub fn add(&mut self, files: &dyn Files, album: u64, px: Option<(&[u8], Colours)>) -> Res<()> {
        while !self.step(files)? {}
        match px {
            Some((px, colours)) => self.begin(album, px.to_vec(), colours)?,
            None => self.nothing(album),
        }
        while !self.step(files)? {}
        Ok(())
    }
    /// The same without writing: the picture waits until `step` puts it onto the card. At most `WAITING` can wait.
    pub fn begin(&mut self, album: u64, mut px: Vec<u8>, colours: Colours) -> Res<()> {
        if px.len() != BYTES {
            return Err(Error::Bad("cover: size"));
        }
        self.jobs.retain(|j| j.cover.album != album || j.done > 0);
        if self.jobs.len() >= WAITING {
            return Err(Error::Full);
        }
        px.try_reserve_exact(PLACE - BYTES).map_err(|_| Error::NoMemory)?;
        let cover = Cover { album, sum: crc32(0, &px), seen: 0.into(), colours };
        self.jobs.push_back(Job { cover, data: px, done: 0, place: None });
        Ok(())
    }
    /// The picture of an album that is not on the card yet
    pub fn waiting(&self, album: u64) -> Option<(&[u8], Colours)> {
        self.jobs.iter().rfind(|j| j.cover.album == album).map(|j| (&j.data[..BYTES], j.cover.colours))
    }
    /// There is no picture for this album. Goes to the card with the next table.
    pub fn nothing(&mut self, album: u64) {
        self.forget(album);
        if let (Err(i), true) = (self.none.binary_search(&album), self.none.len() < MAX_SONGS) {
            self.none.insert(i, album);
            self.changes += 1;
        }
    }
    /// Nobody has looked for this album yet. A picture of it that waits is dropped.
    pub fn forget(&mut self, album: u64) {
        self.jobs.retain(|j| j.cover.album != album);
        self.let_go(album);
    }
    /// The same for what is on the card.
    fn let_go(&mut self, album: u64) {
        if let Ok(i) = self.find(album) {
            self.covers[self.order.remove(i) as usize] = Cover::default();
            self.changes += 1;
        }
        if let Ok(i) = self.none.binary_search(&album) {
            self.none.remove(i);
            self.changes += 1;
        }
    }
    /// Nobody has looked for the albums without a picture yet: for a library that has changed.
    pub fn forget_none(&mut self) {
        self.changes += self.none.len();
        self.none.clear();
    }
    /// The file is as large as it may become. From now on add only what is on the screen, or the covers push out each other
    /// without end.
    pub fn full(&self) -> bool {
        self.order.len() + BATCH >= self.most
    }
    fn due(&self) -> bool {
        self.changes >= BATCH + (self.order.len() + self.none.len()) / 16
    }
    /// One write of at most 16.5 KB, if there is something to write. True when there is not. After an error the
    /// picture still waits.
    pub fn step(&mut self, files: &dyn Files) -> Res<bool> {
        if self.unread > 0 {
            let read = self.load(files);
            self.unread = if read.is_ok() { 0 } else { self.unread + 1 };
            read?;
        } else if let Some((mut table, spare)) = self.saving.take() {
            match self.table.step(files, &mut table) {
                Ok(true) => self.spare = spare,
                Ok(false) => self.saving = Some((table, spare)),
                Err(e) => {
                    self.changes += 1;
                    return Err(e);
                }
            }
        } else if let Some(mut job) = self.jobs.pop_front() {
            let free = (self.covers.len() < self.most).then_some(self.covers.len());
            let Some(place) = job.place.or_else(|| self.spare.pop().map(usize::from)).or(free) else {
                self.jobs.push_front(job);
                self.make_room();
                self.save_table()?;
                return Ok(false);
            };
            let from = job.done;
            if from > 0 {
                job.cover.seen = self.tick().into();
                job.data.append(&mut job.cover.head());
            }
            let to = if from > 0 { job.data.len() } else { PIECE };
            let written = files.write_at(&self.file, (place * PLACE + from) as u64, &job.data[from..to]);
            match written {
                Ok(()) if from > 0 => {
                    self.put(place, job.cover);
                    return Ok(self.idle());
                }
                Ok(()) => (job.done, job.place) = (to, Some(place)),
                // from the beginning, and in another place if there is one
                Err(e) => {
                    job.data.truncate(BYTES);
                    (job.done, job.place) = (0, None);
                    if place < self.covers.len() {
                        self.spare.insert(0, place as u16);
                    }
                    // the file is shorter than it was: somebody else had the card, so everything is read anew
                    self.unread = matches!(e, Error::Bad(_)) as u8;
                }
            }
            self.jobs.push_front(job);
            written?;
        } else if self.due() {
            self.save_table()?;
        }
        Ok(self.idle())
    }
    /// No work due now. The last step that made this true may itself have written to the card.
    pub fn idle(&self) -> bool {
        self.saving.is_none() && self.jobs.is_empty() && !self.due()
    }
    fn put(&mut self, place: usize, cover: Cover) {
        self.let_go(cover.album);
        if let Err(i) = self.find(cover.album) {
            self.order.insert(i, place as u16);
        }
        if place == self.covers.len() {
            self.covers.push(Cover::default());
        }
        self.covers[place] = cover;
        self.changes += 1;
    }
    /// Lets go of the covers that were not seen for the longest time.
    fn make_room(&mut self) {
        let n = (self.order.len() + BATCH).saturating_sub(self.most);
        if n > 0 {
            let mut old: Vec<(u32, u64)> =
                self.covers.iter().filter(|c| c.used()).map(|c| (c.seen(), c.album)).collect();
            old.select_nth_unstable(n - 1);
            for &(_, album) in &old[..n] {
                self.let_go(album);
            }
        }
    }
    fn save_table(&mut self) -> Res<()> {
        let mut w = Wr::new();
        w.data.try_reserve_exact(12 + self.covers.len() * 24 + self.none.len() * 8).map_err(|_| Error::NoMemory)?;
        w.u32(self.covers.len() as u32).u32(self.none.len() as u32).u32(self.clock.load(Relaxed));
        for c in &self.covers {
            c.write(&mut w);
        }
        for &n in &self.none {
            w.u64(n);
        }
        let spare = (0..self.covers.len() as u16).filter(|&i| !self.covers[i as usize].used()).collect();
        self.saving = Some((self.table.start(&w.data)?, spare));
        self.changes = 0;
        self.saved = self.clock.load(Relaxed);
        Ok(())
    }
    /// Is there something the card does not know yet?
    pub fn fresh(&self) -> bool {
        self.changes > 0 || self.saving.is_some() || !self.jobs.is_empty()
    }
    /// Writes everything that is left. Not needed before the end: covers are found again without the table. When covers
    /// have to make room, this also keeps which ones were shown.
    pub fn save(&mut self, files: &dyn Files) -> Res<()> {
        while !self.step(files)? {}
        if self.changes > 0 || self.full() && self.clock.load(Relaxed) != self.saved {
            self.save_table()?;
            while !self.step(files)? {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Moody, Mortal, Rng};
    use std::sync::atomic::AtomicU32 as Count;

    const FILE: &str = "/3ds/Fliptune/covers.fcv";

    fn card() -> Mem {
        let m = Mem::new();
        m.make_dir("/3ds").unwrap();
        m.make_dir(HOME).unwrap();
        m
    }
    fn px(album: u64) -> Vec<u8> {
        (0..BYTES).map(|i| ((i as u64 * (album | 1)) >> 3) as u8 ^ album as u8).collect()
    }
    fn colours(album: u64) -> Colours {
        [[album as u8, 1, 2], [3, 4, (album >> 8) as u8]]
    }
    fn add(c: &mut Covers, files: &dyn Files, album: u64) -> Res<()> {
        c.add(files, album, Some((&px(album), colours(album))))
    }
    /// Is the cover there? Whatever is there has to be the right one.
    fn has(c: &Covers, files: &dyn Files, album: u64) -> bool {
        let Known::Yes(place, two) = c.known(album) else { return false };
        let mut out = vec![0; BYTES];
        c.read(files, place, &mut out).unwrap();
        assert!(out == px(album) && two == colours(album), "{album}");
        true
    }

    #[test]
    fn there_and_back() {
        let m = card();
        let mut c = Covers::open(&m);
        assert_eq!((c.known(1), c.fresh(), c.save(&m)), (Known::No, false, Ok(())));
        assert!(m.paths().is_empty());
        for album in [9, 3, 7] {
            add(&mut c, &m, album).unwrap();
        }
        c.add(&m, 5, None).unwrap();
        c.add(&m, 3, None).unwrap();
        c.add(&m, 3, None).unwrap();
        assert_eq!(c.add(&m, 4, Some((&[0; 9], colours(4)))), Err(Error::Bad("cover: size")));
        assert_eq!(m.size(FILE).unwrap(), 3 * 33_280);
        for save in [false, true] {
            assert!(has(&c, &m, 9) && has(&c, &m, 7));
            assert_eq!((c.known(4), c.known(5), c.known(3)), (Known::No, Known::None, Known::None));
            if save {
                c.save(&m).unwrap();
                assert!(!c.fresh());
                c = Covers::open(&m);
                assert!(!c.fresh());
            }
        }
        // the place of 3 is used again, and a second picture for 9 takes the place of the first
        add(&mut c, &m, 11).unwrap();
        c.add(&m, 9, Some((&px(12), colours(12)))).unwrap();
        assert_eq!(m.size(FILE).unwrap(), 4 * 33_280);
        for _ in 0..2 {
            let Known::Yes(place, two) = c.known(9) else { panic!() };
            let mut out = vec![0; BYTES + 5];
            c.read(&m, place, &mut out).unwrap();
            assert!(out[..BYTES] == px(12) && two == colours(12) && has(&c, &m, 11));
            assert_eq!(
                (c.read(&m, place, &mut out[..9]), c.read(&m, 99, &mut out)),
                (Err(Error::Short), Err(Error::Missing))
            );
            c = Covers::open(&m);
        }
        c.forget_none();
        assert_eq!(c.known(5), Known::No);
    }
    #[test]
    fn pictures_wait_for_the_card() {
        let m = card();
        let mut c = Covers::open(&m);
        for album in 0..WAITING as u64 {
            c.begin(album, px(album), colours(album)).unwrap();
        }
        c.begin(3, px(4), colours(4)).unwrap();
        assert_eq!(c.begin(99, px(99), colours(99)), Err(Error::Full));
        assert!(c.waiting(3) == Some((&px(4), colours(4))) && c.waiting(99).is_none() && c.known(3) == Known::No);
        let mut steps = 1;
        while !c.step(&m).unwrap() {
            steps += 1;
        }
        assert_eq!((steps, m.size(FILE)), (2 * WAITING, Ok(8 * 33_280)));
        assert!(c.waiting(3).is_none() && (0..8).filter(|&a| a != 3).all(|a| has(&c, &m, a)));
        assert!(matches!(c.known(3), Known::Yes(7, two) if two == colours(4)));
    }
    #[test]
    fn everything_is_found_again_without_the_table() {
        let m = card();
        let mut c = Covers::open(&m);
        for album in 0..150 {
            add(&mut c, &m, album * 5).unwrap();
        }
        c.save(&m).unwrap();
        for i in ["a", "b"] {
            m.write(&format!("{HOME}/covers.{i}"), b"FTS1 something else").unwrap();
        }
        let mut c = Covers::open(&m);
        assert!((0..150).all(|a| has(&c, &m, a * 5)));
        c.save(&m).unwrap();
        // the large file is gone: nothing is left of the table
        m.remove(FILE).unwrap();
        assert!((0..750).all(|a| Covers::open(&m).known(a) == Known::No));
    }
    #[test]
    fn a_file_that_somebody_took_away() {
        let m = card();
        let mut c = Covers::open(&m);
        (1..=9).for_each(|album| add(&mut c, &m, album).unwrap());
        c.save(&m).unwrap();
        m.remove(FILE).unwrap();
        assert!(add(&mut c, &m, 10).is_err());
        for album in [11, 3] {
            add(&mut c, &m, album).unwrap();
        }
        assert!([10, 11, 3].iter().all(|&a| has(&c, &m, a)) && c.known(4) == Known::No);
        assert_eq!(m.size(FILE).unwrap(), 3 * 33_280);
    }
    #[test]
    fn albums_without_a_picture() {
        let m = card();
        let mut c = Covers::open(&m);
        for album in 0..MAX_SONGS as u64 + 5 {
            c.nothing(album * 3);
        }
        c.save(&m).unwrap();
        let mut c = Covers::open(&m);
        assert!((0..MAX_SONGS as u64).all(|a| c.known(a * 3) == Known::None && c.known(a * 3 + 1) == Known::No));
        assert_eq!(c.known(MAX_SONGS as u64 * 3), Known::No);
        c.forget_none();
        assert_eq!((c.known(0), c.fresh()), (Known::No, true));
    }
    #[test]
    fn writes_are_small_and_the_table_is_saved_now_and_then() {
        struct Counting(Mem, core::cell::RefCell<Vec<(bool, usize)>>);
        unsafe impl Sync for Counting {}
        impl Files for Counting {
            fn open(&self, path: &str) -> Res<Box<dyn Source>> {
                self.0.open(path)
            }
            fn list(&self, dir: &str, each: &mut dyn FnMut(ft_base::Entry) -> bool) -> Res<()> {
                self.0.list(dir, each)
            }
            fn size(&self, path: &str) -> Res<u64> {
                self.0.size(path)
            }
            fn write(&self, path: &str, data: &[u8]) -> Res<()> {
                self.1.borrow_mut().push((path == FILE, data.len()));
                self.0.write(path, data)
            }
            fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
                assert_eq!(at % 512, 0);
                self.1.borrow_mut().push((path == FILE, data.len()));
                self.0.write_at(path, at, data)
            }
            fn remove(&self, _: &str) -> Res<()> {
                unreachable!()
            }
            fn rename(&self, _: &str, _: &str) -> Res<()> {
                unreachable!()
            }
            fn make_dir(&self, _: &str) -> Res<()> {
                unreachable!()
            }
        }
        let m = Counting(card(), Default::default());
        let mut c = Covers::open(&m);
        for album in 0..200 {
            c.begin(album, px(album), colours(album)).unwrap();
            assert!(!c.idle());
            while !c.step(&m).unwrap() {}
            assert!(c.idle());
        }
        let writes = m.1.borrow();
        assert_eq!(writes.iter().filter(|w| w.0).count(), 400);
        assert!(writes.iter().all(|w| w.1 <= PIECE + 512));
        let table = writes.iter().filter(|w| !w.0).count();
        assert!((1..4).contains(&table), "{table}");
        // what the last table does not know is found all the same
        assert!((0..200).all(|a| has(&Covers::open(&m), &m, a)));
    }
    #[test]
    fn a_picture_waits_when_the_card_does_not_answer() {
        for bad in 1..=2 {
            let (m, calls) = (card(), Count::new(0));
            let fails = |call: &str, _: &str| call == "write_at" && calls.fetch_add(1, Relaxed) + 1 == bad;
            let c = Moody { card: &m, fails };
            let mut covers = Covers::open(&m);
            for album in 1..=2 {
                covers.begin(album, px(album), colours(album)).unwrap();
            }
            let errors = (0..9).filter(|_| covers.step(&c).is_err()).count();
            assert_eq!((errors, covers.waiting(1).is_some()), (1, false));
            assert!(has(&covers, &m, 1) && has(&covers, &m, 2));
            assert_eq!(m.size(FILE).unwrap(), 2 * 33_280);
            assert!(has(&Covers::open(&m), &m, 1));
        }
        // and for as long as the card is full
        let (m, mut c) = (card(), Covers::open(&card()));
        let full = Moody { card: &m, fails: |call: &str, _: &str| call == "write_at" };
        c.begin(1, px(1), colours(1)).unwrap();
        for _ in 0..20 {
            assert!(c.step(&full).is_err() && c.waiting(1) == Some((&px(1), colours(1))));
        }
        while !c.step(&m).unwrap() {}
        assert!(has(&c, &m, 1));
    }
    #[test]
    fn forgotten_means_that_nothing_waits_either() {
        for steps in 0..2 {
            for nothing in [false, true] {
                let m = card();
                let mut c = Covers::open(&m);
                add(&mut c, &m, 9).unwrap();
                c.begin(5, px(5), colours(5)).unwrap();
                (0..steps).for_each(|_| _ = c.step(&m).unwrap());
                let want = if nothing {
                    c.nothing(5);
                    Known::None
                } else {
                    c.forget(5);
                    Known::No
                };
                assert!(c.waiting(5).is_none());
                while !c.step(&m).unwrap() {}
                assert_eq!(c.known(5), want);
                add(&mut c, &m, 6).unwrap();
                for _ in 0..2 {
                    assert!(has(&c, &m, 6) && has(&c, &m, 9) && c.known(5) == want);
                    c.save(&m).unwrap();
                    c = Covers::open(&m);
                }
            }
        }
    }
    #[test]
    fn a_card_that_does_not_answer_at_first_keeps_its_covers() {
        let m = card();
        let mut c = Covers::open(&m);
        for album in 0..5 {
            add(&mut c, &m, album).unwrap();
        }
        c.nothing(50);
        c.save(&m).unwrap();
        for what in ["covers.fcv", "covers"] {
            let calls = Count::new(0);
            let fails =
                |call: &str, path: &str| call == "open" && path.contains(what) && calls.fetch_add(1, Relaxed) < 4;
            let sick = Moody { card: &m, fails };
            let mut c = Covers::open(&sick);
            c.nothing(51);
            c.begin(7, px(7), colours(7)).unwrap();
            let mut errors = 0;
            while !c.step(&sick).unwrap_or(false) {
                errors += 1;
                assert!(errors < 20);
            }
            for _ in 0..2 {
                assert!((0..5).chain([7]).all(|a| has(&c, &m, a)), "{what}");
                assert_eq!((c.known(50), c.known(51)), (Known::None, Known::None));
                c.save(&m).unwrap();
                c = Covers::open(&m);
            }
            c.forget(7);
            c.save(&m).unwrap();
        }
        // the same for what was written after the table
        struct Shaky(Box<dyn Source>);
        impl Source for Shaky {
            fn len(&self) -> u64 {
                self.0.len()
            }
            fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
                if at > 5 * 33_280 {
                    return Err(Error::Io(7));
                }
                self.0.read_at(at, buf)
            }
        }
        let mut c = Covers::open(&m);
        add(&mut c, &m, 60).unwrap();
        add(&mut c, &m, 61).unwrap();
        let mut c = Covers::open(&m);
        c.covers.iter_mut().skip(5).for_each(|c| *c = Cover::default());
        assert_eq!(c.look(Box::new(Shaky(m.open(FILE).unwrap()))), Err(Error::Io(7)));
        // one that never answers for the table again does not stop the covers for ever
        let bad = Moody { card: &m, fails: |call: &str, path: &str| call == "open" && !path.ends_with("fcv") };
        let mut c = Covers::open(&bad);
        c.begin(8, px(8), colours(8)).unwrap();
        for _ in 0..9 {
            let _ = c.step(&bad);
        }
        assert!(has(&c, &m, 8) && (0..5).all(|a| has(&c, &m, a)));
    }
    #[test]
    fn what_was_seen_counts_the_next_time_too() {
        let m = card();
        let mut c = Covers::open_with(&m, 100);
        for album in 0..100 {
            add(&mut c, &m, album).unwrap();
        }
        c.save(&m).unwrap();
        let mut c = Covers::open_with(&m, 100);
        assert!((0..20).all(|a| has(&c, &m, a)));
        c.save(&m).unwrap();
        let mut c = Covers::open_with(&m, 100);
        add(&mut c, &m, 200).unwrap();
        assert!((0..20).all(|a| has(&c, &m, a)));
        // a card with fewer albums is not written for this
        let m = card();
        let mut c = Covers::open(&m);
        add(&mut c, &m, 1).unwrap();
        c.save(&m).unwrap();
        assert!(has(&c, &m, 1));
        c.save(&m).unwrap();
        assert_eq!(m.paths().len(), 2);
    }
    #[test]
    fn those_not_seen_for_the_longest_time_make_room() {
        let m = card();
        let mut c = Covers::open_with(&m, 100);
        for album in 0..100 {
            add(&mut c, &m, album).unwrap();
            assert_eq!(c.full(), album >= 35);
        }
        assert!((0..20).all(|a| has(&c, &m, a)));
        for album in 100..120 {
            add(&mut c, &m, album).unwrap();
        }
        assert!(c.full());
        for _ in 0..2 {
            for album in 0..120 {
                assert_eq!(has(&c, &m, album), !(20..84).contains(&album), "{album}");
            }
            c = Covers::open_with(&m, 100);
        }
        assert_eq!(m.size(FILE).unwrap(), 100 * 33_280);
    }
    #[test]
    fn a_power_cut_costs_only_the_last_cover() {
        let near = [0, 1, 16_384, 32_768, 32_800, 33_280].iter().flat_map(|&n: &usize| n.saturating_sub(2)..n + 3);
        for bytes in near.chain((0..33_300).step_by(2_777)) {
            let m = card();
            let mut c = Covers::open(&m);
            add(&mut c, &m, 1).unwrap();
            c.save(&m).unwrap();
            add(&mut c, &m, 2).unwrap();
            let m = Mortal::new(m, bytes);
            assert_eq!(add(&mut c, &m, 3).is_ok(), !m.dead());
            let m = m.card;
            let mut c = Covers::open(&m);
            assert!(has(&c, &m, 1) && has(&c, &m, 2));
            // the head is 32 bytes and as many zeros as the sector needs
            assert_eq!(has(&c, &m, 3), bytes >= 33_280, "{bytes}");
            add(&mut c, &m, 4).unwrap();
            assert!([1, 2, 4].iter().all(|&a| has(&c, &m, a) && has(&Covers::open(&m), &m, a)));
        }
    }
    #[test]
    fn any_order_of_work_and_cuts() {
        let mut r = Rng::new(11);
        for _ in 0..12 {
            let mut m = card();
            let mut there: Vec<u64> = Vec::new();
            for _ in 0..12 {
                let card = Mortal::new(m, 1 + r.below(900_000) as usize);
                let mut c = Covers::open_with(&card, 70);
                // at most the one that was being written is missing, or as many as make room at once
                let lost = there.iter().filter(|&&a| c.known(a) == Known::No).count();
                assert!(lost <= 1 + BATCH && (there.len() >= 70 || lost <= 1), "{lost} of {}", there.len());
                let res = (0..40).try_for_each(|_| {
                    let album = r.below(200) as u64;
                    match r.below(12) {
                        0 => c.add(&card, album, None),
                        1 => c.save(&card),
                        3 => c.step(&card).map(|_| c.forget(album)),
                        4..=6 => {
                            let _ = c.begin(album, px(album), colours(album));
                            c.step(&card).map(|_| ())
                        }
                        2 => {
                            let _ = card.dead() || has(&c, &card, album);
                            Ok(())
                        }
                        _ => add(&mut c, &card, album),
                    }
                });
                assert_eq!(res.is_err(), card.dead());
                m = card.card;
                let c = Covers::open_with(&m, 70);
                there = (0..200).filter(|&a| has(&c, &m, a)).collect();
            }
        }
    }
    #[test]
    fn damage_never_shows_a_wrong_picture() {
        let m = card();
        let mut c = Covers::open(&m);
        for album in 0..6 {
            add(&mut c, &m, album).unwrap();
        }
        c.nothing(77);
        c.save(&m).unwrap();
        let names = [FILE, "/3ds/Fliptune/covers.a"];
        let good = names.map(|n| m.read(n, 1 << 20).unwrap());
        let mut r = Rng::new(2);
        for _ in 0..400 {
            let i = r.below(2) as usize;
            let mut v = good[i].clone();
            for _ in 0..1 + r.below(3) {
                v[r.below(good[i].len() as u32) as usize] ^= 1 << r.below(8);
            }
            if r.below(3) == 0 {
                v.truncate(r.below(good[i].len() as u32) as usize);
            }
            m.write(names[i], &v).unwrap();
            m.write(names[1 - i], &good[1 - i]).unwrap();
            let mut c = Covers::open(&m);
            for album in 0..6 {
                if let Known::Yes(place, two) = c.known(album) {
                    let mut out = vec![0; BYTES];
                    match c.read(&m, place, &mut out) {
                        Ok(()) => assert!(out == px(album) && two == colours(album)),
                        Err(_) => c.forget(album),
                    }
                }
            }
            // and it can be mended
            for album in 0..6 {
                if c.known(album) == Known::No {
                    add(&mut c, &m, album).unwrap();
                }
                assert!(has(&c, &m, album));
            }
            let _ = Covers::open(&m).parse(&v);
        }
    }
}
