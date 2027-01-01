// SPDX-License-Identifier: GPL-3.0-only
//! What the main thread and the worker say to each other. Three ways, none of which ever waits:
//!   `Order`  things to be done, one after another
//!   `Wants`  what the screens need now; only the newest counts, so what is not wanted any more is dropped by itself
//!   `News`   what the worker has found, read or made
use crate::changes::Change;
use crate::drawn::Drawn;
use crate::sleeves::Sleeve;
use alloc::{boxed::Box, collections::VecDeque, string::String, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use ft_base::sync::{Try, Tx};
use ft_base::Date;
use ft_draw::{Font, Group, Need};
use ft_engine::{Bank, Wake};
use ft_library::find::{Counts, Hit};
use ft_library::{covers::Colours, Library, Lists, Loud};
use ft_media::Place;
use ft_play::{Id, Player};
use ft_view::model::{Head, Line, Note};
use ft_view::words::Words;

/// A picture for the picture chip: RGB565 in tiles
pub type Tiles = Arc<Vec<u8>>;

/// At shutdown the last renames may still be queued. Bind the saved marks
/// to the worker's confirmed file names before sealing the state slot.
#[derive(Clone, Debug, PartialEq)]
pub struct FinalSave {
    pub state: crate::state::State,
    pub keys: Vec<(u32, u64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// What the owner did with a song, by its mark
    Star(u64, bool),
    Jacket(crate::jackets::Request),
    Heard(u64, Date),
    /// How loud it is, from playing it
    Loud(u64, Loud),
    /// The state of the player, to be written when there is time
    Save(Vec<u8>),
    /// At shutdown the worker may still be finalising playlist names. The
    /// keys are local to this session and never go on the card.
    AfterLists(Box<FinalSave>),
    /// A song is heard: from now on the next start wants to know whether this one ended well
    Playing,
    /// Another question for the search, with its number
    Find(u32, String),
    /// Say why this file cannot be played, a song with this name.
    Why(String, String),
    /// Look through the card again, also at the files that could not be played
    Rescan,
    /// Names are to be sorted in this order from now on, a number of `ft_text::Order`
    Sort(u8),
    /// A song could not be read: is there still a card?
    Check,
    /// What the page or the toy with this number wants to find again
    Keep(u8, Vec<u8>),
    /// A page of the drawer has something to do
    Page(ft_view::work::Work),
    /// The owner has changed a list, or a file
    Change(Change),
}

/// Something that belongs to a song: its large cover or its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    /// The same for songs that surely have the same
    pub key: u64,
    pub path: Arc<str>,
    /// Where it is inside of the song. Length 0: only something beside the song can help.
    pub place: Place,
    /// The part of the file that the song is, see `ft_library::Song`: words are written for the whole
    pub part: Option<(u32, Option<u32>)>,
    /// `None` as long as there is no library
    pub album: Option<u32>,
    /// A cover that somebody has drawn for it
    pub drawn: Option<String>,
    pub preview: bool,
}
/// The most important first, and only what is not there yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    /// How many news the main thread had seen when it wrote this
    pub seen: u32,
    /// Counts the libraries: albums are numbers of this one
    pub library: u32,
    /// The language whose words are wanted, by its number in the settings. 0: they are there
    pub language: i32,
    /// Letters that names have and the fonts in memory lack
    pub letters: Vec<Need>,
    /// Groups of pictures for what the screens show, and those that will be wanted later
    pub groups: Vec<u16>,
    pub soon: Vec<u16>,
    /// All packs of sounds that should be ready. Empty: whatever is there is good enough
    pub sounds: Vec<u16>,
    pub pics: Vec<Piece>,
    pub words: Option<Piece>,
    /// Small covers, by album
    pub covers: Vec<u32>,
}

/// What is known about the small cover of an album
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Unknown,
    /// Somebody has looked, there is none
    Nothing,
    Known(Colours),
}
/// A library, and all that has to change with it.
#[derive(Default)]
pub struct Package {
    pub lib: Arc<Library>,
    /// Numbers in the library before → numbers in this one
    pub songs: Vec<Option<u32>>,
    /// The file of this one has another name now: its mark before, its number in this library
    pub renamed: Option<(u64, u32)>,
    pub albums: Vec<Option<u32>>,
    pub artists: Vec<Option<u32>>,
    pub genres: Vec<Option<u32>>,
    pub folders: Vec<Option<u32>>,
    /// By album
    pub sleeves: Vec<Sleeve>,
    /// Songs, albums, artists, genres
    pub heads: [Vec<Head>; 4],
    /// The first one, or the first one of another card: stars and songs heard are to be taken from here. Else only those of
    /// songs that were not known until now.
    pub anew: bool,
    /// Those with a star, in the order in which they were given, and the ones heard last, the newest first
    pub stars: Vec<Id>,
    pub recent: Vec<Id>,
    /// Those that were measured
    pub loud: Vec<(Id, Loud)>,
    /// Length of all songs together
    pub ms: u32,
    /// Files that cannot be played, by kind
    pub left_out: Vec<(String, u32)>,
    /// The queue of the last time, at the first library, if all it needs is in there: for thousands of songs that is too much
    /// for one picture
    pub player: Option<Player>,
    /// The one playlist referred to by the saved queue. Other lists arrive later.
    pub resume_list: Option<(u64, Vec<Id>)>,
    /// What the DSi edition was playing, at the first start: songs, row, milliseconds
    pub resume: Option<(Vec<Id>, usize, u32)>,
}
/// The sounds of a group in the bank
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pack {
    pub group: u16,
    pub first: u16,
    pub count: u16,
}

pub enum News {
    /// In the order of `ft_draw::Font`. Empty: it cannot be had
    Font(Font, Vec<u8>),
    /// The head of its second file, and a part of one. Empty: it cannot be had
    More(Font, Vec<u8>),
    Letters(Need, Vec<u8>),
    /// The words of the screens in a language that is not in the program
    Tongue(&'static Words),
    /// The languages there are, by their numbers in the settings
    Tongues(Vec<u8>),
    /// `None`: it cannot be had
    Group(u16, Option<Group>),
    Sounds(Arc<Bank>, Vec<Pack>),
    /// The large cover with this key, 256x256. `None`: there is none
    Pic(u64, Option<Tiles>),
    Preview(u64, Option<Tiles>),
    Words(u64, Option<Vec<Line>>, Option<alloc::boxed::Box<ft_view::cdg::Graphics>>),
    /// What is known about the cover of an album now, and if it was wanted the cover, 128x128
    Cover(u32, Look, Option<Tiles>),
    /// Covers that somebody has drawn, and the albums that have another one now
    Drawn(Arc<Drawn>, Vec<u32>),
    Library(Box<Package>),
    /// All lists of the card, and how many changes to lists had been heard of when they were read
    Lists(Box<Lists>, u32),
    /// The list with this key is on the card now, here.
    Listed(u32, String),
    /// The song with this mark could not be thrown away or get another name.
    Stays(u64),
    Found {
        question: u32,
        hits: Vec<Hit>,
        counts: Counts,
        done: bool,
    },
    /// What the pages and toys have kept on this card
    Kept(crate::kept::Notes),
    /// Songs looked at and songs found, `None` when it is over
    Scan(Option<(u32, u32)>),
    /// Is there a card?
    Card(bool),
    Say(Note),
    /// Something did not fit: covers have to make room
    NoMemory,
}

/// Seen by both threads
pub struct Shared {
    wants: Try<Wants>,
    fresh: AtomicBool,
    /// The clock (ms) at which the music would stop if the card stood still from now on; `NEVER` if nothing plays
    dry_at: AtomicU32,
    /// Milliseconds needed for a read. A write always needs the full reserve.
    read: AtomicU32,
    /// Works of the pages that are not over
    pub works: AtomicU32,
}
const NEVER: u32 = u32::MAX;
/// Real cards have stood still for 4.8 s in the middle of a write.
const READ: u32 = 3_000;
const WRITE: u32 = 8_000;
impl Shared {
    pub fn new() -> Self {
        Shared {
            wants: Try::default(),
            fresh: AtomicBool::new(false),
            dry_at: AtomicU32::new(NEVER),
            read: AtomicU32::new(READ),
            works: AtomicU32::new(0),
        }
    }
    /// False: the worker is looking at the old ones at this moment, try again later.
    pub fn want(&self, w: &Wants) -> bool {
        let Some(mut to) = self.wants.get() else { return false };
        to.clone_from(w);
        self.fresh.store(true, Relaxed);
        true
    }
    /// New wishes, if there are any, in exchange for old ones, whose memory is used again.
    pub fn wanted(&self, w: &mut Wants) -> bool {
        let Some(mut from) = self.wants.get().filter(|_| self.fresh.load(Relaxed)) else { return false };
        core::mem::swap(&mut *from, w);
        self.fresh.store(false, Relaxed);
        true
    }
    /// `None`: nothing plays, the card is free.
    pub fn set_safe(&self, now: u32, ms: Option<u32>) {
        self.dry_at.store(ms.map_or(NEVER, |ms| now.saturating_add(ms).min(NEVER - 1)), Relaxed);
    }
    /// `reach`: the most milliseconds of music that the engine can have in hand of this song. A song with a high bit rate
    /// may never have 3 seconds. Writes can wait for a pause.
    pub fn set_reach(&self, reach: u32) {
        self.read.store((reach / 2).min(READ), Relaxed);
    }
    /// Milliseconds of music that must be in hand for writing
    pub fn for_writing(&self) -> u32 {
        WRITE
    }
    /// May the card be read, may it be written to?
    pub fn card(&self, now: u32) -> (bool, bool) {
        let dry_at = self.dry_at.load(Relaxed);
        let left = if dry_at == NEVER { NEVER } else { dry_at.saturating_sub(now) };
        (left > self.read.load(Relaxed), left > WRITE)
    }
}

/// The end of the news where the worker puts them in.
pub struct Out {
    tx: Tx<News>,
    late: VecDeque<News>,
    wake: Arc<dyn Wake>,
    /// How many were told so far
    told: u32,
}
impl Out {
    pub fn new(tx: Tx<News>, wake: Arc<dyn Wake>) -> Out {
        Out { tx, late: VecDeque::new(), wake, told: 0 }
    }
    pub fn tell(&mut self, n: News) {
        self.told = self.told.wrapping_add(1);
        self.late.push_back(n);
        self.flush();
    }
    /// Something is ready that is no news: the main thread looks at its pages.
    pub fn ring(&self) {
        self.wake.main();
    }
    /// True when nothing waits here any more.
    pub fn flush(&mut self) -> bool {
        while let Some(n) = self.late.pop_front() {
            if let Err(n) = self.tx.put(n) {
                self.late.push_front(n);
                break;
            }
            self.wake.main();
        }
        self.late.is_empty()
    }
}
/// Things that were sent but not seen yet by whoever wrote the present wishes: they are still in them.
pub struct Sent<K>(Vec<(u32, K)>);
impl<K> Default for Sent<K> {
    fn default() -> Self {
        Sent(Vec::new())
    }
}
impl<K: PartialEq> Sent<K> {
    /// Call it right after telling.
    pub fn add(&mut self, out: &Out, k: K) {
        self.0.push((out.told, k));
    }
    pub fn has(&mut self, wants: &Wants, k: &K) -> bool {
        self.0.retain(|s| (s.0.wrapping_sub(wants.seen) as i32) > 0);
        self.0.iter().any(|s| s.1 == *k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Nobody;
    impl Wake for Nobody {
        fn feeder(&self) {}
        fn cook(&self) {}
        fn main(&self) {}
    }
    #[test]
    fn music_comes_first() {
        let s = Shared::new();
        assert_eq!(s.card(0), (true, true), "nothing plays");
        s.set_safe(1_000, Some(9_000));
        assert_eq!(s.card(1_000), (true, true));
        assert_eq!(s.card(3_000), (true, false), "nobody has told anything new for 2 s");
        assert_eq!(s.card(7_500), (false, false));
        assert_eq!(s.card(70_000), (false, false));
        s.set_reach(4_000);
        assert_eq!(s.card(7_500), (true, false));
        assert_eq!(s.card(6_500), (true, false), "a 4.8 s stall would outlast this song buffer");
        assert_eq!(s.card(2_000), (true, false));
        assert_eq!(s.card(1_999), (true, true));
        s.set_safe(70_000, None);
        assert_eq!(s.card(80_000), (true, true));
    }
    #[test]
    fn only_the_newest_wishes_count() {
        let (s, mut mine) = (Shared::new(), Wants::default());
        assert!(!s.wanted(&mut mine));
        assert!(s.want(&Wants { covers: alloc::vec![1], ..Wants::default() }));
        assert!(s.want(&Wants { covers: alloc::vec![2], ..Wants::default() }));
        assert!(s.wanted(&mut mine));
        assert_eq!(mine.covers, [2]);
        assert!(!s.wanted(&mut mine));
    }
    #[test]
    fn what_is_on_its_way_is_not_sent_twice() {
        let (tx, mut rx) = ft_base::sync::fifo(1);
        let mut out = Out::new(tx, Arc::new(Nobody));
        let mut sent = Sent::default();
        for k in [5, 6] {
            out.tell(News::NoMemory);
            sent.add(&out, k);
        }
        assert!(!out.flush(), "there is room for one");
        let seen = |seen| Wants { seen, ..Wants::default() };
        assert!(sent.has(&seen(0), &5) && sent.has(&seen(0), &6));
        assert!(rx.take().is_some() && out.flush());
        assert!(!sent.has(&seen(1), &5) && sent.has(&seen(1), &6));
        assert!(!sent.has(&seen(2), &6));
    }
}
