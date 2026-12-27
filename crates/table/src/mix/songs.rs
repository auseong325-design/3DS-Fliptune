// SPDX-License-Identifier: GPL-3.0-only
//! What is on a tape: two sides of songs, their order, what is written on its label. Every change can be taken back until the tape
//! is as it was when it was opened.
use alloc::{format, string::String, vec, vec::Vec};
use ft_drawer::tape::{Kind, Tape, Track};
use ft_view::Model;

/// How much may be kept to take changes back, in bytes. The first state always stays.
const PAST: usize = 128 << 10;
/// Songs looked up in the library between two pictures
const LOOKS: usize = 12;
/// The recipient stands in the line of the tape, where a DSi has room for 64 bytes of what it does not know.
const TO: &str = "to=";
pub const TO_LIMIT: usize = 45;
pub const DATE_LIMIT: usize = 31;
pub const TITLE_LIMIT: usize = 95;
/// More songs than anybody puts on a tape. A longer list from somewhere else is read to here, and what is made of it is a copy.
pub const MOST: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Songs by their number in `Songs::pool`; side B begins at `split`
    order: Vec<u16>,
    split: usize,
    pub kind: Kind,
    pub color: u8,
    pub title: String,
    pub date: String,
    pub to: String,
}
impl Look {
    fn bytes(&self) -> usize {
        2 * self.order.len() + self.title.len() + self.date.len() + self.to.len() + 96
    }
}
/// Where a song is in the library
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Not looked for yet
    Unknown,
    Here(u32),
    Gone,
}
#[derive(Default)]
pub struct Songs {
    /// Everything of the file that is not a song, as it was
    frame: Tape,
    /// Every song that was ever on it since it was opened
    pool: Vec<Track>,
    places: Vec<Place>,
    pub look: Look,
    past: Vec<Look>,
    /// The library may have changed since the songs were looked for.
    stamp: u32,
    /// The next one to look for, and the next one to measure if the library does not know how long it is
    next: usize,
    measure: usize,
    changes: u32,
    /// It was a longer list.
    cut: bool,
    /// A plain list that has no sides yet: they are made when it is known how long its songs are.
    loose: bool,
}
/// Who a tape is for
pub fn to_of(t: &Tape) -> &str {
    t.extra.iter().find_map(|e| e.strip_prefix(TO)).unwrap_or("")
}
pub fn sides(k: Kind) -> usize {
    1 + (k != Kind::Cd80) as usize
}
/// Where a part of a file begins
fn cue(t: &Track) -> Option<u32> {
    t.directives.iter().find_map(|d| d.trim().strip_prefix("#DSI-CUE:")?.split(',').next()?.parse().ok())
}
/// Are these the songs on it, in this order?
pub fn holds(t: &Tape, m: &dyn Model, folder: &str, songs: &[(u32, u32)]) -> bool {
    let same = |(t, s): (&Track, &(u32, u32))| m.song_of(&t.path, folder, cue(t)) == Some(s.0);
    t.tracks.len() == songs.len() && t.tracks.iter().zip(songs).all(same)
}
impl Songs {
    pub fn new(mut tape: Tape) -> Songs {
        let pool = core::mem::take(&mut tape.tracks);
        let to = tape.extra.iter().position(|e| e.starts_with(TO)).map(|i| tape.extra.remove(i));
        let mut look = Look {
            order: (0..pool.len().min(MOST) as u16).collect(),
            split: tape.split.unwrap_or(pool.len()).min(pool.len()).min(MOST),
            kind: tape.kind,
            color: tape.color,
            title: core::mem::take(&mut tape.title),
            date: core::mem::take(&mut tape.date),
            to: to.map_or(String::new(), |t| t[TO.len()..].into()),
        };
        if look.kind == Kind::Cd80 {
            look.split = look.order.len();
        }
        let places = vec![Place::Unknown; pool.len()];
        let (cut, loose) = (pool.len() > MOST, tape.split.is_none() && look.kind != Kind::Cd80);
        let mut songs = Songs { frame: tape, pool, places, look, cut, loose, ..Songs::default() };
        songs.settle();
        songs
    }
    /// It was a list too long to be written back as a whole, whatever has been taken off since.
    pub fn is_cut(&self) -> bool {
        self.cut
    }
    /// A list from somewhere else gets the shortest tape it fits on.
    fn settle(&mut self) {
        if self.loose && self.past.is_empty() && self.over(false) > 0 {
            self.loose = false;
            self.share_out();
        }
    }
    /// The file as it is to be written
    pub fn tape(&self, side_b: bool) -> Tape {
        let l = &self.look;
        let mut t = self.frame.clone();
        (t.kind, t.color, t.side_b) = (l.kind, l.color, side_b && l.kind != Kind::Cd80);
        (t.title, t.date) = (l.title.clone(), l.date.clone());
        if !l.to.is_empty() {
            t.extra.push(format!("{TO}{}", l.to.replace(',', " ")));
        }
        t.tracks = l.order.iter().map(|&i| self.pool[i as usize].clone()).collect();
        t.split = (l.kind != Kind::Cd80 && l.split < l.order.len()).then_some(l.split);
        t
    }
    fn range(&self, b: bool) -> core::ops::Range<usize> {
        if b {
            self.look.split..self.look.order.len()
        } else {
            0..self.look.split
        }
    }
    fn side(&self, b: bool) -> &[u16] {
        &self.look.order[self.range(b)]
    }
    pub fn count(&self, b: bool) -> usize {
        self.side(b).len()
    }
    pub fn track(&self, b: bool, i: usize) -> Option<&Track> {
        Some(&self.pool[*self.side(b).get(i)? as usize])
    }
    pub fn place(&self, b: bool, i: usize) -> Place {
        self.side(b).get(i).map_or(Place::Gone, |&n| self.places[n as usize])
    }
    /// Seconds of a side up to a song
    pub fn before(&self, b: bool, i: usize) -> u32 {
        let secs = self.side(b).iter().take(i).map(|&n| self.pool[n as usize].seconds.unwrap_or(0));
        secs.fold(0, u32::saturating_add)
    }
    pub fn seconds(&self, b: bool) -> u32 {
        self.before(b, usize::MAX)
    }
    pub fn over(&self, b: bool) -> u32 {
        self.seconds(b).saturating_sub(self.look.kind.seconds())
    }
    /// Songs of a side that can be played, each with its row
    pub fn playable(&self, b: bool) -> Vec<(usize, u32)> {
        let here = |(i, &n): (usize, &u16)| match self.places[n as usize] {
            Place::Here(id) => Some((i, id)),
            _ => None,
        };
        self.side(b).iter().enumerate().filter_map(here).collect()
    }
    /// All of them have been looked for.
    pub fn is_through(&self) -> bool {
        self.next == self.pool.len()
    }
    /// Looks for some songs in the library. True when something of what is seen has changed.
    pub fn find(&mut self, m: &dyn Model, folder: &str) -> bool {
        if core::mem::replace(&mut self.stamp, m.stamp()) != m.stamp() {
            self.next = 0;
        }
        let from = self.next;
        self.next = (from + LOOKS).min(self.pool.len());
        let mut new = false;
        for n in from..self.next {
            let t = &mut self.pool[n];
            let id = m.song_of(&t.path, folder, cue(t));
            let place = id.map_or(Place::Gone, Place::Here);
            new |= core::mem::replace(&mut self.places[n], place) != place;
            if let Some(i) = id.map(|id| m.info(id)) {
                // measured, not changed: a tape that is only looked at is not written
                t.seconds = t.seconds.or(Some(i.ms.div_ceil(1000)).filter(|&s| s > 0));
                if t.title.is_empty() {
                    t.title = i.title.into();
                }
            }
        }
        if self.next == self.pool.len() {
            self.settle();
        }
        new
    }
    /// A song that has been found and nobody knows how long it is, as on the first day, while the library is still being made: its
    /// number and its file. Each is asked for once.
    pub fn unmeasured(&mut self, m: &dyn Model) -> Option<(usize, String)> {
        while self.measure < self.next {
            let n = self.measure;
            self.measure += 1;
            if let (Place::Here(id), None) = (self.places[n], self.pool[n].seconds) {
                let (path, part) = m.file_of(id);
                if part.is_none() {
                    return Some((n, path));
                }
            }
        }
        None
    }
    pub fn measured(&mut self, n: usize, ms: u32) {
        if let Some(t) = self.pool.get_mut(n) {
            t.seconds = t.seconds.or(Some(ms.div_ceil(1000)).filter(|&s| s > 0));
        }
        self.settle();
    }
    /// Every change goes through here.
    pub fn change(&mut self, f: impl FnOnce(&mut Look)) -> bool {
        let before = self.look.clone();
        f(&mut self.look);
        if self.look == before {
            return false;
        }
        self.past.push(before);
        while self.past.len() > 2 && self.past.iter().map(Look::bytes).sum::<usize>() > PAST {
            self.past.remove(1);
        }
        self.changes += 1;
        true
    }
    pub fn undo(&mut self) -> bool {
        let Some(l) = self.past.pop() else { return false };
        self.look = l;
        self.changes += 1;
        true
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    /// Another number after every change
    pub fn changes(&self) -> u32 {
        self.changes
    }
    /// Puts songs of the library behind the others of a side. How many there was room for in the list
    pub fn add(&mut self, m: &dyn Model, b: bool, ids: &[u32]) -> usize {
        self.put(m, b, &ids.iter().map(|&id| (id, 0)).collect::<Vec<_>>())
    }
    /// The same with how many seconds each lasts, for whoever knows it better than the library
    pub fn put(&mut self, m: &dyn Model, b: bool, ids: &[(u32, u32)]) -> usize {
        let room = MOST.saturating_sub(self.look.order.len());
        let first = self.pool.len();
        if first + ids.len() > u16::MAX as usize {
            return 0;
        }
        for &(id, secs) in ids.iter().take(room) {
            let (i, (path, part)) = (m.info(id), m.file_of(id));
            let line = |s: &str| s.replace(['\n', '\r', '\0'], " ");
            let mut directives = Vec::new();
            for (tag, s) in [("#EXTART:", i.artist), ("#EXTALB:", i.album)] {
                if !s.is_empty() {
                    directives.push(format!("{tag}{}", line(s)));
                }
            }
            if let Some((from, to)) = part {
                directives.push(format!("#DSI-CUE:{from},{to}"));
            }
            let seconds = Some(if i.ms > 0 { i.ms.div_ceil(1000) } else { secs }).filter(|&s| s > 0);
            self.pool.push(Track { path, title: line(i.title), seconds, directives, attributes: String::new() });
            self.places.push(Place::Here(id));
        }
        let new = first as u16..self.pool.len() as u16;
        let n = new.len();
        self.change(|l| {
            let at = if b { l.order.len() } else { l.split };
            l.order.splice(at..at, new);
            if !b {
                l.split += n;
            }
        });
        n
    }
    pub fn remove(&mut self, b: bool, i: usize) {
        let at = self.range(b).start + i;
        if i < self.count(b) {
            self.change(|l| {
                l.order.remove(at);
                l.split -= !b as usize;
            });
        }
    }
    /// Within its side
    pub fn shift(&mut self, b: bool, from: usize, to: usize) {
        let (start, n) = (self.range(b).start, self.count(b));
        if from < n && to < n {
            self.change(|l| {
                let s = l.order.remove(start + from);
                l.order.insert(start + to, s);
            });
        }
    }
    /// To the end of the other side
    pub fn across(&mut self, b: bool, i: usize) {
        let at = self.range(b).start + i;
        if i < self.count(b) && self.look.kind != Kind::Cd80 {
            self.change(|l| {
                let s = l.order.remove(at);
                if b {
                    l.order.insert(l.split, s);
                    l.split += 1;
                } else {
                    l.order.push(s);
                    l.split -= 1;
                }
            });
        }
    }
    pub fn set_kind(&mut self, k: Kind) {
        let was = self.look.kind;
        let split = self.shared(k);
        self.change(|l| {
            l.kind = k;
            match k {
                Kind::Cd80 => l.split = l.order.len(),
                _ if was == Kind::Cd80 => l.split = split,
                _ => {}
            }
        });
    }
    /// Where side B begins when side A is filled first
    fn shared(&self, k: Kind) -> usize {
        let mut sum = 0u32;
        let full = |&n: &u16| {
            sum = sum.saturating_add(self.pool[n as usize].seconds.unwrap_or(0));
            sum > k.seconds()
        };
        self.look.order.iter().position(full).map_or(self.look.order.len(), |i| i.max(1))
    }
    /// What does not fit on side A goes on on side B.
    pub fn go_on(&mut self) {
        if self.look.kind != Kind::Cd80 && self.look.split == self.look.order.len() {
            self.look.split = self.shared(self.look.kind);
        }
    }
    /// The shortest tape that holds everything, side A first
    fn share_out(&mut self) {
        let fits = |s: &Songs, k: Kind| {
            let at = s.shared(k);
            s.look.order[at..].iter().map(|&n| s.pool[n as usize].seconds.unwrap_or(0) as u64).sum::<u64>()
                <= k.seconds() as u64
        };
        let k = if fits(self, Kind::C60) { Kind::C60 } else { Kind::C90 };
        (self.look.split, self.look.kind) = (self.shared(k), k);
    }
}
