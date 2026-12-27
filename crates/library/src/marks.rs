// SPDX-License-Identifier: MIT
//! What the owner has done with songs: stars, how often and when they were heard, and how loud they turned out to be. Kept by
//! path marks, saved in two turns.
//!
//! Contents of `marks.a` and `marks.b` (least significant byte first): how many songs, stars and recent ones (u16 each),
//! two bytes 0; for every song its mark (u64), when it was heard last (u32, seconds since 1970, 0 = never), how often (u16)
//! and its loudness (u16, 0 = not measured); then the stars and the recent ones as places in that table (u16). 20,000 songs are 360 KB, a usual card has a few.
use crate::HOME;
use alloc::{format, vec::Vec};
use ft_base::slots::{Saving, Slots};
use ft_base::{Date, Error, Files, Rd, Res, Wr};
use ft_media::Gain;

/// Beyond this the songs without a star that were not heard for the longest time are forgotten.
pub const MOST: usize = 20_000;
const RECENT: usize = 200;
const KIND: u32 = u32::from_le_bytes(*b"MRK1");
const LIMIT: usize = 8 + MOST * 18 + RECENT * 2;
/// The highest bit of `Row::loud`. Only here, never on the card
const STAR: u16 = 1 << 15;
/// Milliseconds between two saves
const PAUSE: u64 = 60_000;

#[derive(Clone, Copy)]
struct Row {
    song: u64,
    last: u32,
    times: u16,
    loud: u16,
}
/// How loud a song was when it was played, in 15 bits: 128 times the loudness below full scale in quarters of a decibel (LUFS),
/// and its largest value in 1/64. 0: nobody knows yet. What is softer than -30 LUFS counts as that: silence stays silence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loud(u16);
impl Loud {
    pub fn new(lufs: f32, peak: f32) -> Loud {
        // rounded up: what is made louder must not be cut off
        let peak = (peak * 64.0 + 1.0) as u16;
        Loud(((-lufs * 4.0 + 0.5) as u16).clamp(1, 120) << 7 | peak.min(127))
    }
    /// The same as tags would say it: the way to -18 LUFS
    pub fn gain(self) -> Option<Gain> {
        let quarters = self.0 >> 7;
        (quarters > 0).then(|| Gain {
            track: Some(quarters as i16 * 25 - 1800),
            track_peak: (self.0 & 127) * 512,
            ..Gain::default()
        })
    }
}
pub struct Marks {
    /// Sorted by song; only songs that have a star, were heard or measured
    rows: Vec<Row>,
    /// In the order in which they were given
    stars: Vec<u64>,
    /// The newest first. Kept as a list because clocks are set back.
    recent: Vec<u64>,
    slots: Slots,
    saving: Option<Saving>,
    changed: bool,
    /// The card did not answer when it was asked for the old state.
    unread: bool,
    next: u64,
}
impl Default for Marks {
    fn default() -> Marks {
        Marks {
            rows: Vec::new(),
            stars: Vec::new(),
            recent: Vec::new(),
            slots: Slots::new(&format!("{HOME}/marks"), KIND, LIMIT),
            saving: None,
            changed: false,
            unread: false,
            next: 0,
        }
    }
}
impl Marks {
    pub fn load(files: &dyn Files) -> Marks {
        Self::load_for_start(files).0
    }
    /// Also tells whether neither file exists. Decide from the same two reads, before importing old favourites.
    pub fn load_for_start(files: &dyn Files) -> (Marks, bool) {
        let mut m = Marks::default();
        let read = m.slots.load(files);
        let first = matches!(read, Err(Error::Missing));
        m.unread = m.take(read).is_err();
        (m, first)
    }
    /// Is this the card that they were read from? False: another one, with marks of its own.
    pub fn at_home(&self, files: &dyn Files) -> bool {
        self.unread || self.slots.at_home(files)
    }
    /// An error only if there may be an old state that could not be read. A damaged one counts as none.
    fn take(&mut self, read: Res<Vec<u8>>) -> Res<()> {
        match read {
            Ok(d) => {
                if let Err(e) = self.parse(&d) {
                    (self.rows, self.stars, self.recent) = Default::default();
                    if e == Error::NoMemory {
                        return Err(e);
                    }
                }
                Ok(())
            }
            Err(e @ (Error::Io(_) | Error::NoMemory)) => Err(e),
            Err(_) => Ok(()),
        }
    }
    fn parse(&mut self, data: &[u8]) -> Res<()> {
        let mut r = Rd::new(data);
        let [rows, stars, recent, _] = [r.u16le()?, r.u16le()?, r.u16le()?, r.u16le()?].map(usize::from);
        if rows > MOST || r.left() != rows * 16 + (stars + recent) * 2 {
            return Err(Error::Bad("marks: counts"));
        }
        self.rows.try_reserve_exact(rows).map_err(|_| Error::NoMemory)?;
        for _ in 0..rows {
            let row = Row { song: r.u64le()?, last: r.u32le()?, times: r.u16le()?, loud: r.u16le()? & !STAR };
            if self.rows.last().is_some_and(|l| l.song >= row.song) {
                return Err(Error::Bad("marks: order"));
            }
            self.rows.push(row);
        }
        for i in 0..stars + recent {
            let row = self.rows.get_mut(r.u16le()? as usize).ok_or(Error::Bad("marks: place"))?;
            if i < stars {
                row.loud |= STAR;
                self.stars.push(row.song);
            } else {
                self.recent.push(row.song);
            }
        }
        Ok(())
    }
    fn at(&self, song: u64) -> Result<usize, usize> {
        self.rows.binary_search_by_key(&song, |r| r.song)
    }
    fn row(&self, song: u64) -> Option<&Row> {
        self.at(song).ok().map(|i| &self.rows[i])
    }
    /// The row of a song, a new one if there is none yet. `None` when the table is full of stars.
    fn make(&mut self, song: u64) -> Option<&mut Row> {
        if self.at(song).is_err() && self.rows.len() >= MOST {
            let old =
                (0..self.rows.len()).filter(|&i| self.rows[i].loud & STAR == 0).min_by_key(|&i| self.rows[i].last)?;
            let gone = self.rows.remove(old).song;
            self.recent.retain(|&s| s != gone);
        }
        let i = self.at(song).unwrap_or_else(|i| {
            self.rows.insert(i, Row { song, last: 0, times: 0, loud: 0 });
            i
        });
        Some(&mut self.rows[i])
    }
    pub fn starred(&self, song: u64) -> bool {
        self.row(song).is_some_and(|r| r.loud & STAR != 0)
    }
    pub fn star(&mut self, song: u64, on: bool) {
        if self.starred(song) == on {
            return;
        }
        let Some(row) = self.make(song) else { return };
        row.loud ^= STAR;
        let nothing = row.times == 0 && row.loud == 0;
        if on {
            self.stars.push(song);
        } else {
            self.stars.retain(|&s| s != song);
        }
        if nothing {
            self.rows.retain(|r| r.song != song);
        }
        self.changed = true;
    }
    /// The file of this song is about to get another name: what is known about it is known under both, so that a cut in between
    /// loses nothing. `forget` ends it.
    pub fn both(&mut self, old: u64, new: u64) {
        let Some(&row) = self.row(old).filter(|_| old != new) else { return };
        // whatever was called like this before is gone
        self.forget(new);
        let Some(to) = self.make(new) else { return };
        *to = Row { song: new, ..row };
        for list in [&mut self.stars, &mut self.recent] {
            if let Some(i) = list.iter().position(|&s| s == old) {
                list.insert(i, new);
            }
        }
        self.recent.truncate(RECENT);
        self.changed = true;
    }
    pub fn forget(&mut self, song: u64) {
        if let Ok(i) = self.at(song) {
            self.rows.remove(i);
            self.stars.retain(|&s| s != song);
            self.recent.retain(|&s| s != song);
            self.changed = true;
        }
    }
    /// What there is to save does not wait for its minute.
    pub fn hurry(&mut self) {
        self.next = 0;
    }
    /// Heard to the end, or for more than half
    pub fn heard(&mut self, song: u64, when: Date) {
        let Some(row) = self.make(song) else { return };
        row.last = when.seconds().clamp(1, u32::MAX as i64) as u32;
        row.times = row.times.saturating_add(1);
        self.recent.retain(|&s| s != song);
        self.recent.insert(0, song);
        self.recent.truncate(RECENT);
        self.changed = true;
    }
    pub fn times(&self, song: u64) -> u32 {
        self.row(song).map_or(0, |r| r.times as u32)
    }
    pub fn measured(&mut self, song: u64, loud: Loud) {
        let Some(row) = self.make(song) else { return };
        row.loud = row.loud & STAR | loud.0;
        self.changed = true;
    }
    /// All songs of which it is known
    pub fn loud(&self) -> impl Iterator<Item = (u64, Loud)> + '_ {
        self.rows.iter().map(|r| (r.song, Loud(r.loud & !STAR))).filter(|l| l.1 != Loud::default())
    }
    pub fn last(&self, song: u64) -> Option<Date> {
        self.row(song).filter(|r| r.last > 0).map(|r| Date::from_seconds(r.last as i64))
    }
    /// The newest first, at most 200, every song once
    pub fn recent(&self) -> &[u64] {
        &self.recent
    }
    /// In the order in which they were given
    pub fn stars(&self) -> &[u64] {
        &self.stars
    }
    /// Is there something to save?
    pub fn fresh(&self) -> bool {
        self.changed || self.saving.is_some()
    }
    /// Everything at once, for the moment when the player is left.
    pub fn save(&mut self, files: &dyn Files) -> Res<()> {
        if self.fresh() {
            self.begin(files)?;
        }
        while !self.piece(files)? {}
        Ok(())
    }
    /// Whether this step will use the card, including the last piece.
    pub fn due(&self, now: u64) -> bool {
        self.saving.is_some() || (self.changed || self.unread) && now >= self.next
    }
    /// For quiet moments: saves by itself, at most 16 KB at each step and at most once a minute. `now` is in milliseconds.
    /// True when there is nothing to do for the moment.
    pub fn step(&mut self, files: &dyn Files, now: u64) -> Res<bool> {
        if !self.due(now) {
            return Ok(true);
        }
        if self.saving.is_none() {
            self.next = now + PAUSE;
            if self.unread {
                // the old state is missed on the screen even if there is nothing to save; reading it takes a while, and
                // meanwhile the music may need the card, so writing is for the next step
                self.join(files)?;
                self.next = now;
                return Ok(!self.changed);
            }
            self.begin(files)?;
        }
        // A rename can request a newer snapshot while an older one is still being written.
        Ok(self.piece(files)? && !self.due(now))
    }
    fn begin(&mut self, files: &dyn Files) -> Res<()> {
        self.join(files)?;
        let mut w = Wr::new();
        w.data.try_reserve_exact(LIMIT.min(8 + self.rows.len() * 18 + RECENT * 2)).map_err(|_| Error::NoMemory)?;
        w.u16(self.rows.len() as u16).u16(self.stars.len() as u16).u16(self.recent.len() as u16).u16(0);
        for r in &self.rows {
            w.u64(r.song).u32(r.last).u16(r.times).u16(r.loud & !STAR);
        }
        for &s in self.stars.iter().chain(&self.recent) {
            w.u16(self.at(s).unwrap_or(0) as u16);
        }
        self.saving = Some(self.slots.start(&w.data)?);
        self.changed = false;
        Ok(())
    }
    fn piece(&mut self, files: &dyn Files) -> Res<bool> {
        let Some(mut s) = self.saving.take() else { return Ok(true) };
        let done = self.slots.step(files, &mut s);
        match done {
            Ok(true) => {}
            Ok(false) => self.saving = Some(s),
            Err(_) => self.changed = true,
        }
        done
    }
    /// Puts what was done since the start onto the state that could not be read then. Without this a save would wipe it out.
    fn join(&mut self, files: &dyn Files) -> Res<()> {
        if !self.unread {
            return Ok(());
        }
        let read = self.slots.load_for_update(files);
        let mut old = Marks { next: self.next, slots: self.slots.clone(), ..Default::default() };
        old.take(read)?;
        for r in &self.rows {
            if let Some(o) = old.make(r.song) {
                o.times = o.times.saturating_add(r.times);
                o.loud = if r.loud & !STAR > 0 { r.loud & !STAR | o.loud & STAR } else { o.loud };
                o.last = if r.last > 0 { r.last } else { o.last };
            }
        }
        for &s in &self.stars {
            old.star(s, true);
        }
        old.recent.retain(|s| !self.recent.contains(s));
        self.recent.append(&mut old.recent);
        self.recent.truncate(RECENT);
        self.recent.retain(|&s| old.at(s).is_ok());
        old.recent = core::mem::take(&mut self.recent);
        old.changed = self.changed;
        *self = old;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::{Mem, Moody, Mortal, Rng};

    fn card() -> Mem {
        let m = Mem::new();
        m.make_dir("/3ds").unwrap();
        m.make_dir(HOME).unwrap();
        m
    }
    fn day(n: u32) -> Date {
        Date::from_seconds(1_700_000_000 + n as i64)
    }
    type All = (Vec<(u64, u32, bool, Option<Date>)>, Vec<u64>, Vec<u64>);
    #[test]
    fn a_new_name_keeps_what_is_known() {
        let mut m = Marks::load(&card());
        (1..6).for_each(|s| m.heard(s, day(s as u32)));
        [2, 4].iter().for_each(|&s| m.star(s, true));
        m.measured(4, Loud::new(-9.0, 0.9));
        let was = all(&m);
        // 8 was never heard, 3 was another song that is gone
        m.both(4, 3);
        m.both(8, 7);
        m.both(2, 2);
        assert_eq!((m.stars(), m.recent()), (&[2, 3, 4][..], &[5, 3, 4, 2, 1][..]));
        m.forget(4);
        assert_eq!((m.stars(), m.recent()), (&[2, 3][..], &[5, 3, 2, 1][..]));
        let of = |all: &All, s: u64| all.0.iter().find(|r| r.0 == s).cloned();
        let now = all(&m);
        assert_eq!(of(&now, 3).map(|r| (r.1, r.2, r.3)), of(&was, 4).map(|r| (r.1, r.2, r.3)));
        assert_eq!((of(&now, 4), now.0.len()), (None, 4));
        assert!(now.0.is_sorted_by_key(|r| r.0));
    }
    #[test]
    fn loudness() {
        let of = |lufs, peak| Loud::new(lufs, peak).gain().map(|g| (g.track.unwrap(), g.track_peak));
        assert_eq!(of(-9.3, 0.5), Some((-875, 33 * 512)));
        assert_eq!(of(-30.0, 1.0), Some((1200, 65 * 512)));
        // whatever comes, it is a number, and never "not measured"
        assert_eq!((of(2.0, 9.0), of(-90.0, 0.0)), (Some((-1775, 127 * 512)), Some((1200, 512))));
        assert!([f32::NAN, f32::INFINITY, f32::MIN].iter().all(|&v| of(v, v).is_some()));
        assert_eq!(Loud::default().gain(), None);

        let c = card();
        let (a, b) = (Loud::new(-9.0, 0.9), Loud::new(-14.0, 0.7));
        let mut m = Marks::load(&c);
        m.heard(1, day(1));
        m.star(2, true);
        [1, 2, 3].iter().for_each(|&s| m.measured(s, a));
        m.measured(2, b);
        assert!(m.starred(2) && !m.starred(3) && m.times(1) == 1);
        let all: Vec<_> = m.loud().collect();
        assert_eq!(all, [(1, a), (2, b), (3, a)]);
        m.save(&c).unwrap();
        assert_eq!(Marks::load(&c).loud().collect::<Vec<_>>(), all);
        // a song without a star is still a measured one
        m.star(2, false);
        assert_eq!(m.loud().count(), 3);
        // on top of a state that could not be read
        let mut n = Marks::load(&Mortal::new(Mem::new(), 0));
        n.measured(1, b);
        n.heard(3, day(2));
        n.save(&c).unwrap();
        assert_eq!(n.loud().collect::<Vec<_>>(), [(1, b), (2, b), (3, a)]);
        assert!(n.starred(2));
    }
    /// Everything that can be asked
    fn all(m: &Marks) -> All {
        let rows = m.rows.iter().map(|r| (r.song, m.times(r.song), m.starred(r.song), m.last(r.song))).collect();
        (rows, m.stars().to_vec(), m.recent().to_vec())
    }

    #[test]
    fn stars_and_times() {
        let c = card();
        let mut m = Marks::load(&c);
        assert!(!m.fresh() && !m.starred(5) && m.times(5) == 0 && m.last(5).is_none());
        for (s, on) in [(5, true), (9, true), (3, true), (9, false), (4, false), (5, true)] {
            m.star(s, on);
        }
        assert_eq!(m.stars(), [5, 3]);
        assert_eq!(m.rows.len(), 2);
        for i in 0..300 {
            m.heard(1000 + i, day(i as u32));
        }
        // the clock was set back: still the newest
        m.heard(1200, day(0));
        m.heard(5, day(1));
        assert_eq!((m.recent().len(), &m.recent()[..3]), (200, &[5, 1200, 1299][..]));
        assert_eq!((m.times(1200), m.last(1200), m.times(5), m.starred(5)), (2, Some(day(0)), 1, true));
        m.star(5, false);
        assert_eq!((m.times(5), m.starred(5)), (1, false));
        assert!(m.fresh());
        m.save(&c).unwrap();
        assert!(!m.fresh());
        assert_eq!(all(&Marks::load(&c)), all(&m));
        assert_eq!(c.paths().len(), 1);
        m.save(&c).unwrap();
        assert_eq!(c.paths().len(), 1);
    }
    #[test]
    fn a_full_table_forgets_the_oldest_without_a_star() {
        let c = card();
        let mut m = Marks::default();
        m.star(1, true);
        for i in 0..MOST as u32 + 5 {
            m.heard(100 + (i as u64) * 7, day(i));
        }
        assert_eq!((m.rows.len(), m.starred(1)), (MOST, true));
        assert_eq!((m.times(100), m.times(135), m.times(142)), (0, 0, 1));
        m.save(&c).unwrap();
        assert!(c.size("/3ds/Fliptune/marks.a").unwrap() <= LIMIT as u64 + 20);
        assert_eq!(all(&Marks::load(&c)), all(&m));
        // nothing but stars: no room, no harm
        for i in 0..MOST as u64 + 9 {
            m.star(i * 3, true);
        }
        m.heard(77_777_777, day(9));
        assert_eq!((m.rows.len(), m.stars.len(), m.times(77_777_777)), (MOST, MOST, 0));
        m.save(&c).unwrap();
        assert_eq!(all(&Marks::load(&c)), all(&m));
    }
    #[test]
    fn at_most_once_a_minute_and_in_small_pieces() {
        let c = card();
        let mut m = Marks::load(&c);
        assert_eq!(m.step(&c, 5), Ok(true));
        for i in 0..2_500 {
            m.heard(i, day(1));
        }
        // 8 + 40,000 + 400 + 20 bytes
        assert_eq!((m.step(&c, 10), m.step(&c, 11)), (Ok(false), Ok(false)));
        m.star(1, true);
        assert!(m.due(12));
        assert_eq!(m.step(&c, 12), Ok(true));
        assert!(!m.due(12));
        assert!(m.fresh());
        assert_eq!((Marks::load(&c).rows.len(), Marks::load(&c).starred(1)), (2_500, false));
        assert_eq!((m.step(&c, 60_009), Marks::load(&c).starred(1)), (Ok(true), false));
        while !m.step(&c, 60_010).unwrap() {}
        assert!(Marks::load(&c).starred(1) && !m.fresh());
    }
    #[test]
    fn a_rename_waits_for_both_names_even_during_a_save() {
        let c = card();
        let mut m = Marks::load(&c);
        for i in 0..1_500 {
            m.heard(i, day(1));
        }
        m.star(1, true);
        assert!(!m.step(&c, 10).unwrap());
        m.both(1, 2_000);
        // The worker may move the file as soon as step reports completion.
        for now in 11..20 {
            m.hurry();
            if m.step(&c, now).unwrap() {
                let saved = Marks::load(&c);
                assert!(saved.starred(1) && saved.starred(2_000));
                return;
            }
        }
        panic!("marks never finished");
    }
    #[test]
    fn a_power_cut_costs_only_what_is_new() {
        for bytes in 0..150 {
            let c = card();
            let mut m = Marks::load(&c);
            m.star(1, true);
            m.save(&c).unwrap();
            m.heard(2, day(2));
            m.save(&c).unwrap();
            let old = all(&m);
            m.star(3, true);
            let c = Mortal::new(c, bytes);
            let saved = m.save(&c).is_ok();
            assert_eq!(m.fresh(), !saved);
            let mut n = Marks::load(&c.card);
            let whole = bytes > 20 + 8 + 3 * 16 + 2 * 2 + 2;
            assert_eq!(all(&n) == all(&m), whole, "{bytes}");
            assert!(whole || all(&n) == old);
            // and it goes on from there
            n.star(4, true);
            n.save(&c.card).unwrap();
            assert_eq!(all(&Marks::load(&c.card)), all(&n));
        }
    }
    #[test]
    fn a_card_that_did_not_answer_loses_nothing() {
        let c = card();
        let mut m = Marks::default();
        m.star(1, true);
        m.heard(2, day(1));
        m.heard(3, day(2));
        m.save(&c).unwrap();
        let mut n = Marks::load(&Mortal::new(Mem::new(), 0));
        assert!(n.unread && !n.fresh());
        n.star(4, true);
        n.heard(2, day(3));
        n.save(&c).unwrap();
        for n in [&n, &Marks::load(&c)] {
            assert_eq!((n.stars(), n.recent(), n.times(2), n.last(2)), (&[1, 4][..], &[2, 3][..], 2, Some(day(3))));
        }
    }
    #[test]
    fn a_silent_generation_never_costs_a_star() {
        for (n, last) in [(2, "marks.b"), (3, "marks.a")] {
            let m = card();
            let mut old = Marks::default();
            for i in 1..=n {
                old.star(i, true);
                old.save(&m).unwrap();
            }
            let silent = Moody { card: &m, fails: |c: &str, p: &str| c == "open" && p.ends_with(last) };
            let mut next = Marks::load(&silent);
            next.star(8, true);
            for _ in 0..6 {
                assert!(next.save(&silent).is_err());
                assert_eq!(Marks::load(&m).stars(), old.stars());
            }
            next.save(&m).unwrap();
            old.star(8, true);
            assert_eq!(Marks::load(&m).stars(), old.stars());
        }
    }
    #[test]
    fn stars_come_back_when_the_card_does() {
        let c = card();
        let mut m = Marks::default();
        m.star(1, true);
        m.save(&c).unwrap();
        let sick = Moody { card: &c, fails: |call: &str, _: &str| call == "open" };
        let mut n = Marks::load(&sick);
        assert!(!n.starred(1));
        assert!(n.step(&sick, 5).is_err());
        // at most once a minute
        assert_eq!((n.step(&c, 6), n.starred(1)), (Ok(true), false));
        assert_eq!((n.step(&c, 70_000), n.starred(1), n.fresh()), (Ok(true), true, false));
        assert_eq!(c.paths().len(), 1);
        // damaged and not to be read is not the same as damaged: a new state would count as older than the other one
        m.star(2, true);
        m.save(&c).unwrap();
        c.write("/3ds/Fliptune/marks.a", b"x").unwrap();
        let mut n = Marks::load(&Moody { card: &c, fails: |_: &str, path: &str| path.ends_with(".b") });
        n.star(3, true);
        n.save(&c).unwrap();
        assert_eq!(Marks::load(&c).stars(), [1, 2, 3]);
    }
    #[test]
    fn damage_is_nothing() {
        let c = card();
        let mut m = Marks::default();
        for i in 0..50 {
            m.heard(i * 11, day(i as u32));
            m.star(i * 11, i % 3 == 0);
        }
        m.save(&c).unwrap();
        let good = c.read("/3ds/Fliptune/marks.a", LIMIT).unwrap();
        let mut r = Rng::new(3);
        for _ in 0..2_000 {
            let mut v = good.clone();
            v[r.below(good.len() as u32) as usize] ^= 1 << r.below(8);
            v.truncate(good.len() - r.below(2) as usize * r.below(good.len() as u32) as usize);
            c.write("/3ds/Fliptune/marks.a", &v).unwrap();
            assert!(Marks::load(&c).rows.is_empty());
            // the same behind the checksum
            let _ = Marks::default().parse(&v[20.min(v.len())..]);
        }
    }
}
