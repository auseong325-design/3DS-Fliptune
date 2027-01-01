// SPDX-License-Identifier: GPL-3.0-only
//! The library: reading the index, looking through the card, writing the index, stars, lists of songs.
use crate::changes::Changes;
use crate::model::{length, together};
use crate::sleeves::Sleeve;
use crate::trade::{Look, News, Package};
use crate::worker::{Did, Job, Patience, Turn};
use alloc::{boxed::Box, format, sync::Arc, vec::Vec};
use core::cell::Cell;
use ft_base::{files, moves, room::gathered, Date, Error, Files, Res};
use ft_library::{
    covers::{bare, Known},
    dsi, renumber, Library, Lists, Load, Marks, Scan, Sorted, Store,
};
use ft_play::{Id, Names, Origin, Player, Saved};
use ft_text::{
    order::{names, Readings},
    Order,
};
use ft_view::model::{Head, Note};

/// After every start the card is looked through, but not while the screens are still being built.
const SCAN_AFTER: u32 = 5_000;
/// Milliseconds between two looks for a card that is gone, and between two numbers of songs on the screen
const CARD_EVERY: u32 = 2_000;
const TELL_EVERY: u32 = 250;
const LISTS_AGAIN: u32 = 500;
/// Tries to read the index: without it the whole card has to be read, which takes minutes.
const TRIES: u32 = 4;
/// So many albums are asked for their covers in one step.
const ALBUMS: usize = 256;
/// While a scan goes on, the index is written only so often: that of 20,000 songs takes a dozen seconds.
const STORE_EVERY: u32 = 120_000;
/// Of a write that stood still for seconds, the scan makes no use for as long.
const SCANS: u32 = 300;

/// The library on its way to the screens, a piece at each step
struct Making {
    lib: Arc<Library>,
    /// It is what the index file holds.
    stored: bool,
    /// All folders were looked at: a song that is not in it is not on the card.
    whole: bool,
    part: u32,
    package: Package,
    /// Only a long queue saved by reference needs a playlist before the first index.
    first_list: Option<(u64, Box<Lists>)>,
    patience: Patience,
    /// The mark of a song before and after its file got another name
    renamed: Option<(u64, u64)>,
}
enum Opening {
    Marks,
    Covers,
    Index,
    Loading(Box<Load>),
    Over,
}
pub struct Books {
    /// The library that was told last, and how many were told
    pub lib: Arc<Library>,
    pub number: u32,
    pub marks: Marks,
    /// What the DSi edition left, at the very first start
    old: Option<dsi::Found>,
    /// A song and a queue of the last time wait for the names of all songs: with the first few of a card that has lost its
    /// index they would be gone.
    waits: bool,
    /// That queue as it was saved
    queue: Vec<u8>,
    /// The card is gone.
    pub gone: bool,
    /// There is another card than before: what was kept of the old one must not be written onto it.
    pub other: bool,
    look_at: u32,

    opening: Opening,
    /// Nothing of this card was told yet.
    anew: bool,
    making: Option<Making>,
    pub lists: Option<Lists>,
    pub changes: Changes,
    /// A song that could not even be begun with
    pub failed: Option<u64>,
    /// A card that did not answer is asked for them again then.
    lists_at: u32,
    store: Option<Store>,
    /// `lib` is not in the index file yet
    unstored: bool,
    stored_at: u32,

    pub scan: Option<Scan>,
    /// After each piece of the index the scan has the card for as long as that took: a large one is written for many seconds.
    turn: u32,
    /// When the next scan begins, `None`: when somebody asks for it
    pub scan_at: Option<u32>,
    /// Somebody has asked for it and wants to hear what came of it
    asked: bool,
    /// The number of the order that names are wanted in, and that order as long as somebody sorts
    sort: u8,
    pub order: Option<Arc<Order>>,
    /// There was no memory for that one.
    unsorted: Option<u8>,
    /// The library before the scan
    before: Arc<Library>,
    told: u32,
    /// What came of a scan, to be said as soon as the library is told
    note: Option<Note>,
    patience: Patience,
}
impl Default for Books {
    fn default() -> Books {
        let lib = Arc::new(Library::empty());
        Books {
            before: lib.clone(),
            lib,
            number: 0,
            marks: Marks::default(),
            old: None,
            waits: false,
            queue: Vec::new(),
            gone: false,
            other: false,
            look_at: 0,
            opening: Opening::Marks,
            anew: true,
            making: None,
            lists: None,
            changes: Changes::default(),
            failed: None,
            lists_at: 0,
            store: None,
            unstored: false,
            stored_at: 0,
            scan: None,
            turn: 0,
            scan_at: None,
            asked: false,
            sort: Order::default().number(),
            order: None,
            unsorted: None,
            told: 0,
            note: None,
            patience: Patience::default(),
        }
    }
}
/// The numbers of old things among new ones, by their marks.
fn moved(old: usize, was: impl Fn(u32) -> u64, new: usize, is: impl Fn(u32) -> u64) -> Res<Vec<Option<u32>>> {
    let mut to = gathered((0..new as u32).map(|i| (is(i), i)))?;
    to.sort_unstable();
    let find = |mark| to.binary_search_by_key(&mark, |t| t.0).ok().map(|k| to[k].1);
    gathered((0..old as u32).map(|i| find(was(i))))
}
/// Songs for `ft_play` as far as the library alone knows them. Of a queue that is a whole shelf only its name was saved: then
/// note the origin, so a referenced playlist can be read before the main thread resumes it.
struct Shelved<'a>(&'a Library, Cell<Option<Origin>>);
impl Names for Shelved<'_> {
    fn mark(&self, id: Id) -> u64 {
        self.0.mark(id)
    }
    fn id(&self, mark: u64) -> Option<Id> {
        self.0.by_mark(mark)
    }
    fn list(&self, from: Origin) -> Option<Vec<Id>> {
        self.1.set(Some(from));
        None
    }
}
impl Making {
    /// True when the package is complete. A part that finds no memory can be asked for again.
    fn step(
        &mut self,
        old: &Library,
        marks: &Marks,
        queue: &mut Vec<u8>,
        dsi: &mut Option<dsi::Found>,
        t: &mut Turn,
    ) -> Res<bool> {
        let (new, p) = (&self.lib, &mut self.package);
        match self.part {
            0 => {
                p.songs = renumber(old, new)?;
                if let Some((was, is)) = self.renamed {
                    let id = new.by_mark(is);
                    p.renamed = id.map(|id| (was, id));
                    if let Some(to) = old.by_mark(was).and_then(|id| p.songs.get_mut(id as usize)) {
                        *to = id;
                    }
                }
            }
            1 => {
                p.albums = moved(old.albums(), |i| old.album(i).mark, new.albums(), |i| new.album(i).mark)?;
                p.artists = moved(old.artists(), |i| old.artist(i).mark, new.artists(), |i| new.artist(i).mark)?;
                p.genres = moved(old.genres(), |i| old.genre(i).mark, new.genres(), |i| new.genre(i).mark)?;
            }
            2 => p.folders = moved(old.folders(), |i| old.folder(i).mark, new.folders(), |i| new.folder(i).mark)?,
            3 => {
                p.sleeves.try_reserve_exact(new.albums() - p.sleeves.len()).map_err(|_| Error::NoMemory)?;
                let look = |i| match t.covers.as_ref().map_or(Known::No, |c| c.known(t.drawn.key(new, i))) {
                    Known::Yes(_, two) => Look::Known(two),
                    Known::None => Look::Nothing,
                    // it need not change its paper later, when somebody looks for a picture of it
                    Known::No if bare(new, i, t.os.card()) => Look::Nothing,
                    Known::No => Look::Unknown,
                };
                let from = p.sleeves.len();
                p.sleeves.extend((from..new.albums()).take(ALBUMS).map(|i| Sleeve::from(look(i as u32))));
                if p.sleeves.len() < new.albums() {
                    return Ok(false);
                }
            }
            4 => {
                let song = |marks: &[u64]| gathered(marks.iter().filter_map(|&m| new.by_mark(m)));
                (p.stars, p.recent) = (song(marks.stars())?, song(marks.recent())?);
                p.loud = gathered(marks.loud().filter_map(|(m, l)| Some((new.by_mark(m)?, l))))?;
                let names = new.order().map(names).unwrap_or_default();
                p.heads = [Sorted::Songs, Sorted::Albums, Sorted::Artists, Sorted::Genres].map(|s| {
                    let heads = new.heads(s).iter();
                    heads.filter_map(|h| Some(Head { letter: names.get(h.shelf as usize)?, row: h.row })).collect()
                });
            }
            5 if !queue.is_empty() => {
                let saved = Saved { data: core::mem::take(queue) };
                let names = Shelved(new, Cell::new(None));
                let player = Player::restore(&saved, &names).ok();
                p.player = player.filter(|p| p.queue.now().is_some() && names.1.get().is_none());
                if let Some(Origin::List(mark)) = names.1.get() {
                    self.first_list = Some((mark, Box::default()));
                }
            }
            6 if self.first_list.is_some() => {
                if let Some((mark, lists)) = &mut self.first_list {
                    if !lists.step_first(t.os.card(), new, *mark)? {
                        return Ok(false);
                    }
                    if let Some(list) = lists.all.iter().find(|l| l.mark == *mark) {
                        p.resume_list = Some((*mark, gathered(list.songs.iter().copied())?));
                    }
                }
            }
            _ => {
                p.ms = together(new.songs().iter().map(|&id| length(new, id)));
                for &id in new.songs() {
                    if new.is_broken(id) {
                        let kind = files::ext(new.song(id).file).to_uppercase();
                        match p.left_out.iter_mut().find(|l| l.0 == kind) {
                            Some(l) => l.1 += 1,
                            None => p.left_out.push((kind, 1)),
                        }
                    }
                }
                p.left_out.sort_by_key(|l| core::cmp::Reverse(l.1));
                p.resume = dsi.take_if(|_| self.whole).and_then(|f| resume(f, new));
                return Ok(true);
            }
        }
        self.part += 1;
        Ok(false)
    }
}
impl Books {
    /// `queue`: there is a song of the last time, and this was around it.
    pub fn new(queue: Option<Vec<u8>>) -> Books {
        Books { waits: queue.is_some(), queue: queue.unwrap_or_default(), ..Books::default() }
    }
    #[cfg(test)]
    pub fn calm(&self) -> bool {
        self.changes.idle() && self.making.is_none() && self.lists.is_none() && self.scan_at.is_none()
    }
    /// Look through the card again, also at the files that could not be played.
    pub fn rescan(&mut self) {
        (self.asked, self.scan, self.scan_at) = (true, None, Some(0));
        self.patience = Patience::default();
    }
    /// Names are to be sorted in this order. What is there already is sorted anew when there is time, see `resort`.
    pub fn sort_by(&mut self, order: u8) {
        if self.sort != order {
            (self.sort, self.order, self.unsorted) = (order, None, None);
        }
    }
    /// The order that is wanted, with what it needs to know about Chinese characters
    pub fn ordered(&mut self, rom: &dyn Files) -> Arc<Order> {
        let n = self.sort;
        let new = || {
            let file = Order::file(n).and_then(|name| rom.read(name, 128 << 10).ok());
            Arc::new(Order::new(n, file.map_or(Readings::None, |data| Readings::new(n, data))))
        };
        self.order.get_or_insert_with(new).clone()
    }
    /// Sorts the library that is there, without the card. `None`: it is right as it is.
    fn resort(&mut self, t: &mut Turn) -> Option<Did> {
        let sorting = self.scan.as_ref().is_some_and(Scan::only_sorts);
        if self.scan.is_some() && !sorting || self.lib.is_empty() {
            return None;
        }
        if self.lib.order() == Some(self.sort) || self.unsorted == Some(self.sort) {
            self.scan.take_if(|_| sorting);
            return None;
        }
        if let Some(ms) = self.patience.left(t.now) {
            return Some(Did::Later(ms));
        }
        if !t.may_read() {
            return Some(Did::HELD);
        }
        if self.order.is_none() {
            // the owner has gone on to another language meanwhile
            self.scan = None;
        }
        let order = self.ordered(t.os.rom());
        let scan = self.scan.take().map_or_else(|| Scan::anew(self.lib.clone(), order), Ok);
        match scan.and_then(|mut s| Ok((s.step(t.os.card())?, s))) {
            Ok((new, scan)) => {
                if let Some(new) = new {
                    self.package(new, false, false);
                }
                self.scan = Some(scan).filter(|s| !s.finished());
                self.patience = Patience::default();
            }
            Err(e) => {
                t.trouble("order", e);
                self.patience.failed(t.now);
                if self.patience.fails >= TRIES {
                    (self.unsorted, self.patience) = (Some(self.sort), Patience::default());
                }
            }
        }
        Some(Did::Something)
    }
    /// Is the card still there? `doubt`: somebody could not read it and waits for the answer.
    pub fn look(&mut self, doubt: bool, now: u32, card: &dyn Files, may: &(dyn Fn() -> bool + Sync)) -> Option<bool> {
        if !doubt && (!self.gone || now < self.look_at) {
            return None;
        }
        self.look_at = now + CARD_EVERY;
        let here = card.list("/", &mut |_| false).is_ok();
        if here && self.gone {
            // what a pulled card has left half done
            if let None | Some(Err(Error::Io(_))) = ft_base::files::guarded(card, may, moves::recover) {
                return None;
            }
            ft_drawer::store::doubt();
            // whatever was done to it meanwhile
            (self.scan, self.scan_at) = (None, Some(now));
            if !self.marks.at_home(card) {
                let (lib, number) = (self.lib.clone(), self.number);
                let changes = core::mem::take(&mut self.changes).moved();
                *self = Books { lib, number, changes, other: true, look_at: self.look_at, ..Books::default() };
            }
        }
        let news = doubt || here == self.gone;
        self.gone = !here;
        news.then_some(here)
    }
    fn package(&mut self, lib: Arc<Library>, stored: bool, whole: bool) {
        let package = Package { lib: lib.clone(), anew: self.anew, ..Package::default() };
        self.making = Some(Making {
            lib,
            stored,
            whole,
            part: 0,
            package,
            first_list: None,
            renamed: None,
            patience: Patience::default(),
        });
    }
    /// The library after a change of a single file
    pub fn told_change(&mut self, lib: Arc<Library>, renamed: Option<(u64, u64)>) {
        self.package(lib, false, false);
        if let Some(m) = &mut self.making {
            m.renamed = renamed;
        }
    }
    /// Is the library of the last time still to come?
    pub fn first(&self) -> bool {
        !matches!(self.opening, Opening::Over) || self.number == 0 && self.making.is_some()
    }
    /// Reads what is there from the last time. `None`: done
    fn open(&mut self, t: &mut Turn) -> Option<Did> {
        if matches!(self.opening, Opening::Over) {
            return None;
        }
        if let Some(ms) = self.patience.left(t.now) {
            return Some(Did::Later(ms));
        }
        if !t.may_read() {
            return Some(Did::HELD);
        }
        let card = t.os.card();
        let mut trouble = None;
        match &mut self.opening {
            Opening::Marks => {
                // what a cut has left half done, before anybody looks at the card
                match t.guarded(moves::recover) {
                    None => return Some(Did::HELD),
                    Some(Err(e)) => {
                        t.trouble("moves", e);
                        if matches!(e, Error::Io(_)) && self.patience.fails < 3 {
                            self.patience.failed(t.now);
                            return Some(Did::Something);
                        }
                    }
                    Some(Ok(())) => {}
                }
                let (marks, first) = Marks::load_for_start(card);
                self.marks = marks;
                if first {
                    self.old = Some(inherit(&mut self.marks, card));
                }
                self.opening = Opening::Covers;
            }
            Opening::Covers => {
                *t.covers = Some(ft_library::Covers::open(card));
                self.opening = Opening::Index;
            }
            Opening::Index => {
                (self.opening, trouble) = match Load::open(card) {
                    Ok(l) => (Opening::Loading(Box::new(l)), None),
                    Err(e) => (Opening::Over, Some(e)),
                };
            }
            Opening::Loading(load) => match load.step() {
                Ok(None) => {}
                Ok(Some(lib)) => {
                    self.opening = Opening::Over;
                    if !lib.is_empty() && lib.fits_console(t.os.console().new) {
                        self.scan_at = Some(t.now + SCAN_AFTER);
                        self.package(Arc::new(lib), true, true);
                    }
                }
                Err(e) => (self.opening, trouble) = (Opening::Over, Some(e)),
            },
            Opening::Over => {}
        }
        if let Some(e) = trouble.filter(|e| *e != Error::Missing) {
            t.trouble("index", e);
            if matches!(e, Error::Io(_) | Error::NoMemory) && self.patience.fails + 1 < TRIES {
                self.patience.failed(t.now);
                self.opening = Opening::Index;
                return Some(Did::Something);
            }
        }
        if matches!(self.opening, Opening::Over) {
            self.patience = Patience::default();
        }
        if matches!(self.opening, Opening::Over) && self.making.is_none() {
            // nothing there, or damaged
            self.scan_at = Some(t.now);
        }
        Some(Did::Something)
    }
    fn scan(&mut self, t: &mut Turn) -> Did {
        if let Some(did) = self.resort(t) {
            return did;
        }
        let Some(at) = self.scan_at else { return Did::Nothing };
        if let Some(ms) = self.patience.left(t.now).or(at.checked_sub(t.now).filter(|&ms| ms > 0)) {
            return Did::Later(ms);
        }
        if !t.may_read() {
            return Did::HELD;
        }
        let other = self.order.is_none();
        let order = self.ordered(t.os.rom());
        let scan = self.scan.get_or_insert_with(|| {
            self.before = self.lib.clone();
            let mut scan = Scan::for_console(self.lib.clone(), t.os.console().new).with_link();
            if self.anew || self.lib.is_empty() {
                scan = scan.in_parts();
            }
            if self.asked {
                scan = scan.retry();
            }
            scan
        });
        if other {
            scan.sort_by(order);
        }
        scan.room = t.os.memory();
        let new = match scan.step(t.os.card()) {
            Ok(new) => new,
            Err(e) => {
                t.trouble("scan", e);
                self.patience.failed(t.now);
                // if only the last step found no room, the card need not be read again
                if scan.finished() || self.patience.fails >= TRIES {
                    self.scan = None;
                    t.out.tell(News::Scan(None));
                    // Read again and again, the card would empty the battery. What was found on the way is there.
                    if e == Error::NoMemory && self.patience.fails > TRIES {
                        (self.scan_at, self.asked, self.patience) = (None, false, Patience::default());
                        self.before = self.lib.clone();
                        self.note = Some(Note::TooMany);
                    }
                }
                return Did::Something;
            }
        };
        let (p, over, only_asks) = (scan.progress(), scan.finished(), scan.only_asks());
        // looking whether anything has changed is nobody's business
        let seen = self.asked || p.read > 0 || self.before.is_empty();
        let new = new.filter(|new| self.anew || !Arc::ptr_eq(new, &self.lib));
        // together with new lists, or these would pass for all there is
        if seen && !over && (new.is_some() || t.now.wrapping_sub(self.told) >= TELL_EVERY) {
            self.told = t.now;
            t.out.tell(News::Scan(Some((p.done, p.songs))));
        }
        if let Some(new) = new.filter(|_| p.known || !self.waits) {
            if let Some(covers) = t.covers.as_mut().filter(|_| !only_asks) {
                covers.forget_none();
            }
            self.package(new, false, p.known);
        }
        if over {
            (self.scan, self.scan_at, self.patience) = (None, None, Patience::default());
            self.order = None;
            if seen {
                t.out.tell(News::Scan(None));
            }
            if p.over > 0 {
                t.os.log(&format!("{} songs too many", p.over));
            }
            if p.skipped > 0 {
                t.os.log(&format!("{} folders not read", p.skipped));
            }
            let now = self.making.as_ref().map_or(&self.lib, |m| &m.lib);
            let changed = !Arc::ptr_eq(now, &self.before);
            if seen && p.full {
                self.note = Some(Note::TooMany);
            } else if self.asked || changed && !self.before.is_empty() {
                // what is in no list is not worth a word
                let only = |a: &Library, b: &Library| {
                    let there = renumber(a, b).unwrap_or_default();
                    there.iter().zip(0..).filter(|&(there, i)| there.is_none() && a.row(i).is_some()).count()
                };
                let (new, gone) = (only(now, &self.before) as u32, only(&self.before, now) as u32);
                // Updating metadata, covers or genres in the background needs no acknowledgement.
                // An explicit rescan always gets a result, even with no additions or removals.
                if self.asked || (new, gone) != (0, 0) {
                    self.note = Some(Note::Scanned(new, gone));
                }
            }
            self.asked = false;
            self.before = now.clone();
        }
        Did::Something
    }
    /// Writes the index.
    fn store(&mut self, t: &mut Turn) -> Did {
        let early = self.scan.is_some() && t.now.wrapping_sub(self.stored_at) < STORE_EVERY;
        if self.store.is_none() && (!self.unstored || early) {
            return Did::Nothing;
        }
        if !t.may_write() {
            return Did::HELD;
        }
        if self.store.is_none() {
            (self.store, self.unstored) = (Some(Store::new(self.lib.clone())), false);
        }
        let Some(store) = &mut self.store else { return Did::Nothing };
        let Some(done) = t.guarded(|card| store.step(card)) else {
            // Serialization may have filled the buffer before the hold.
            self.store = None;
            self.unstored = true;
            return Did::HELD;
        };
        let end = (t.os.micros() / 1_000) as u32;
        self.turn = end + (end - t.now).min(SCANS);
        match done {
            Ok(false) => {}
            Ok(true) => (self.store, self.stored_at) = (None, t.now),
            Err(e) => {
                // the next start reads the card once more, that is all
                t.trouble("index", e);
                self.store = None;
            }
        }
        Did::Something
    }
}
impl Job for Books {
    fn step(&mut self, t: &mut Turn) -> Did {
        if let Some(did) = self.open(t) {
            return did;
        }
        if let Some(m) = &mut self.making {
            if let Some(ms) = m.patience.left(t.now) {
                return Did::Later(ms);
            }
            if m.part == 6 && m.first_list.is_some() && !t.may_read() {
                return Did::HELD;
            }
            let done = m.step(&self.lib, &self.marks, &mut self.queue, &mut self.old, t);
            match &done {
                // the main thread gives covers away for it
                Err(e) => {
                    t.trouble("lists", *e);
                    m.patience.failed(t.now);
                }
                Ok(_) => m.patience = Patience::default(),
            }
            if done == Ok(true) {
                if let Some(m) = self.making.take() {
                    self.unstored = !m.stored;
                    self.lib = m.lib;
                    self.number += 1;
                    self.anew = false;
                    t.out.tell(News::Library(Box::new(m.package)));
                    self.lists = Some(m.first_list.map_or_else(Lists::default, |(_, lists)| *lists));
                }
            }
            return Did::Something;
        }
        if let Some(note) = self.note.take() {
            t.out.tell(News::Say(note));
        }
        if let Some(did) = self.change(t) {
            return did;
        }
        if self.lists.is_some() && t.may_read() && t.now >= self.lists_at {
            let done = self.lists.as_mut().map_or(Ok(true), |l| l.step(t.os.card(), &t.lib));
            match done {
                Ok(false) => {}
                Ok(true) => {
                    let lists = Box::new(self.lists.take().unwrap_or_default());
                    t.out.tell(News::Lists(lists, self.changes.heard));
                }
                Err(e) => {
                    // what never answers is left out by `Lists` itself
                    t.trouble("lists", e);
                    self.lists_at = t.now + LISTS_AGAIN;
                }
            }
            return Did::Something;
        }
        if self.marks.due(t.now as u64) && t.may_write() {
            let Some(saved) = t.guarded(|card| self.marks.step(card, t.now as u64)) else {
                self.marks.hurry();
                return Did::HELD;
            };
            if let Err(e) = saved {
                t.trouble("marks", e);
            }
            return Did::Something;
        }
        // stars and times wait for their minute
        let marks = if self.marks.fresh() { Did::Later(5_000) } else { Did::Nothing };
        let marks = marks.or(if self.lists.is_some() { Did::Later(LISTS_AGAIN) } else { Did::Nothing });
        if t.now < self.turn && self.store.is_some() && self.scan.is_some() {
            if let Did::Something = self.scan(t) {
                return Did::Something;
            }
        }
        match self.store(t) {
            Did::Something => Did::Something,
            rest => rest.or(marks).or(self.scan(t)),
        }
    }
}
/// The first start: stars and songs heard come over from the DSi edition.
fn inherit(marks: &mut Marks, card: &dyn Files) -> dsi::Found {
    let old = dsi::look(card);
    for path in &old.favourites {
        marks.star(ft_library::mark(path), true);
    }
    for path in old.recent.iter().rev() {
        marks.heard(ft_library::mark(path), Date::from_seconds(0));
    }
    old
}
/// The queue of the DSi edition, or else the folder of its last song: songs, row, milliseconds
fn resume(old: dsi::Found, lib: &Library) -> Option<(Vec<Id>, usize, u32)> {
    let (path, secs) = old.last?;
    let (song, secs) = lib.at(&path, secs)?;
    let (paths, at) = old.queue;
    // A path can occur twice. Count the surviving songs before this occurrence as the queue expands.
    let mut first = 0;
    let songs = if paths.is_empty() {
        gathered(lib.folder(lib.song(song).folder).songs.iter().copied()).ok()?
    } else {
        gathered(
            paths
                .iter()
                .enumerate()
                .flat_map(|(i, p)| {
                    let parts = lib.songs_of(p);
                    if i < at {
                        first += parts.len();
                    }
                    parts
                })
                .copied(),
        )
        .ok()?
    };
    let row = first + songs.get(first..)?.iter().position(|&s| s == song)?;
    Some((songs, row, secs.saturating_mul(1_000)))
}
