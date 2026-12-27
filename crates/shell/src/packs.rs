// SPDX-License-Identifier: GPL-3.0-only
//! What lies inside the app: fonts, groups of pictures, packs of sounds.
use crate::trade::{News, Pack, Sent};
use crate::worker::{Did, Job, Patience, Turn, READ};
use alloc::{boxed::Box, format, sync::Arc, vec::Vec};
use ft_base::{room, Error, Files, Rd, Res, Source};
use ft_draw::{Font, Group, Need, Room, Type};
use ft_engine::{Bank, Sound};
use ft_table::art;
use ft_text::tongue::{self, Tongue};
use ft_view::{
    art::FACE,
    words::{self, Words},
};

/// The last two are seldom seen: they come behind the first pictures. Of the second files
/// (`more-…`) only the heads are read, the rest when a name needs it.
const FONTS: [(Font, &str); 9] = [
    (Font::Small, "small"),
    (Font::Small, "more-small"),
    (Font::Body, "body"),
    (Font::Body, "more-body"),
    (Font::Bold, "bold"),
    (Font::Title, "more-title"),
    (Font::Title, "title"),
    (Font::Pen, "pen"),
    (Font::Pen, "more-pen"),
];
const PEN: usize = 7;
fn second(i: usize) -> bool {
    FONTS[i].1.starts_with("more")
}
/// More than any part of a second file is long
const PART: usize = 64 << 10;
/// The largest file worth trying
const LIMIT: usize = 4 << 20;
/// Tries before a file counts as one that cannot be read. They take a minute.
const TRIES: u32 = 6;

/// A whole file, a piece at each step
pub struct Reading {
    src: Box<dyn Source>,
    from: u64,
    data: Vec<u8>,
    /// In here instead of `data`
    room: Option<Box<dyn Room>>,
    at: usize,
}
impl Reading {
    pub fn new(src: Box<dyn Source>, limit: usize) -> Res<Reading> {
        let n = usize::try_from(src.len()).unwrap_or(usize::MAX);
        Reading::part(src, 0, n, limit)
    }
    /// `n` bytes from `from` on
    fn part(src: Box<dyn Source>, from: u64, n: usize, limit: usize) -> Res<Reading> {
        if n > limit {
            return Err(Error::TooBig);
        }
        Ok(Reading { src, from, data: room::zeros(n)?, room: None, at: 0 })
    }
    /// A whole file, read to where it will stay
    fn into(src: Box<dyn Source>, limit: usize, room: impl Fn(usize) -> Option<Box<dyn Room>>) -> Res<Reading> {
        let n = usize::try_from(src.len()).unwrap_or(usize::MAX);
        match room(n).filter(|r| n <= limit && r.bytes().len() == n) {
            Some(room) => Ok(Reading { src, from: 0, data: Vec::new(), room: Some(room), at: 0 }),
            None => Reading::new(src, limit),
        }
    }
    /// The contents when all is there. Of a file that has a room of its own they are in there.
    pub fn step(&mut self) -> Res<Option<Vec<u8>>> {
        let all = self.room.as_mut().map_or(&mut self.data[..], |r| r.bytes_mut());
        let end = all.len().min(self.at + READ);
        self.src.read_full(self.from + self.at as u64, &mut all[self.at..end])?;
        self.at = end;
        Ok((end == all.len()).then(|| core::mem::take(&mut self.data)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Font(usize),
    Letters(Need),
    /// Of a language, by its number in the settings
    Words(i32),
    /// Which languages there are
    Tongues,
    Group(u16),
    Sounds(u16),
}
impl Item {
    fn open(self, rom: &dyn Files, room: impl Fn(usize) -> Option<Box<dyn Room>>) -> Res<Reading> {
        let group = |g: u16| art::name(g).ok_or(Error::Missing);
        let part = |name: &str, place: Option<(u64, usize)>| {
            let mut src = rom.open(&format!("/fonts/{name}.ftf"))?;
            let (from, n) = match place {
                Some(p) => p,
                None => {
                    let mut first = [0; 8];
                    src.read_full(0, &mut first)?;
                    (0, Type::head(first).ok_or(Error::Bad("font"))?)
                }
            };
            Reading::part(src, from, n, PART)
        };
        let path = match self {
            Item::Font(i) if second(i) => return part(FONTS[i].1, None),
            Item::Letters(n) if n.is_batang() => return part("batang", Some((n.at as u64, n.len as usize))),
            Item::Letters(n) => {
                let i = (0..FONTS.len()).find(|&i| second(i) && FONTS[i].0 == n.font).ok_or(Error::Missing)?;
                return part(FONTS[i].1, Some((n.at as u64, n.len as usize)));
            }
            Item::Font(i) => format!("/fonts/{}.ftf", FONTS[i].1),
            Item::Words(n) => format!("/words/{}.ftw", tongue(n).ok_or(Error::Missing)?.code),
            Item::Tongues => "/words/all.txt".into(),
            Item::Group(g) => return Reading::into(rom.open(&format!("/assets/{}.ftg", group(g)?))?, LIMIT, room),
            Item::Sounds(g) => format!("/assets/{}.fts", group(g)?),
        };
        Reading::new(rom.open(&path)?, LIMIT)
    }
}
/// The language with this number in the settings
fn tongue(n: i32) -> Option<&'static Tongue> {
    tongue::ALL.get(usize::try_from(n).ok()?.checked_sub(1)?)
}
/// The words of a language, read at one go: for the few moments in which there is no worker. English if they cannot be had.
pub fn words(rom: &dyn Files, language: i32) -> &'static Words {
    let read = || {
        let mut file = Item::Words(language).open(rom, |_| None).ok()?;
        let data = loop {
            if let Some(data) = file.step().ok()? {
                break data;
            }
        };
        Words::load(tongue(language)?, &data)
    };
    if words::is_missing(language) {
        read().into_iter().for_each(words::keep);
    }
    words::words(language)
}
#[derive(Default)]
pub struct Packs {
    now: Option<(Item, Reading)>,
    /// So many fonts went out, once for all
    fonts: usize,
    /// Told, but not seen yet
    groups: Sent<u16>,
    /// Languages that went out or cannot be had, and whether the list of them did
    spoken: Vec<i32>,
    tongues: bool,
    letters: Sent<Need>,
    /// The packs that will be the next bank together
    sounds: Vec<(u16, Vec<Sound>)>,
    banks: Sent<Vec<u16>>,
    patience: Patience,
}
impl Job for Packs {
    fn step(&mut self, t: &mut Turn) -> Did {
        let item = self.next(t);
        if self.now.as_ref().map(|n| n.0) != item {
            self.now = None; // not wanted any more, or something else is more urgent now
        }
        let Some(item) = item else { return Did::Nothing };
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        // without fonts there is no page at all; they are 0.9 MB, once. The words of a language are 30 KB.
        if !t.may_read() && !matches!(item, Item::Font(0..PEN) | Item::Words(_)) {
            return Did::HELD;
        }
        let read = match &mut self.now {
            Some((_, r)) => r.step(),
            None => item.open(t.os.rom(), |n| t.os.room(n)).and_then(|mut r| {
                let done = r.step();
                self.now = Some((item, r));
                done
            }),
        };
        match read {
            Ok(None) => return Did::Something,
            Ok(Some(data)) => self.done(item, data, t),
            Err(e) => {
                match e {
                    // Not there, although the card is: to look after the card would bring this question back at once, for ever.
                    Error::Missing if matches!(item, Item::Sounds(_)) => {}
                    Error::Missing => t.os.log("assets: missing"),
                    _ => t.trouble("assets", e),
                }
                match e {
                    Error::Io(_) | Error::NoMemory if e == Error::NoMemory || self.patience.fails < TRIES => {
                        self.patience.failed(t.now);
                        self.now = None;
                        return Did::Something;
                    }
                    // many groups have no sounds of their own
                    _ => self.done(item, Vec::new(), t),
                }
            }
        }
        self.now = None;
        self.patience = Patience::default();
        Did::Something
    }
}
impl Packs {
    fn next(&mut self, t: &mut Turn) -> Option<Item> {
        let w = t.wants;
        if self.fonts == 0 && w.groups.is_empty() && w.soon.is_empty() && w.sounds.is_empty() {
            return None; // the screens have not said yet what comes first
        }
        let font = Item::Font(self.fonts);
        let mut missing = |of: &[u16]| of.iter().find(|g| !self.groups.has(t.wants, g)).map(|&g| Item::Group(g));
        let group = missing(&w.groups);
        // what nobody sees yet comes after the covers that are seen
        let soon = if t.first || !w.covers.is_empty() { None } else { missing(&w.soon) };
        // the opening shows nothing but its own pictures: the fonts are read while it plays
        if t.wants.sounds == [FACE] {
            if let Some(i) = group.filter(|g| *g == Item::Group(FACE)).or_else(|| self.sound(t)) {
                return Some(i);
            }
        }
        // before the fonts: so no page is seen in another language first
        if t.wants.language > 0 && !self.spoken.contains(&t.wants.language) {
            return Some(Item::Words(t.wants.language));
        }
        let letters = t.wants.letters.iter().find(|n| !self.letters.has(t.wants, n)).map(|&n| Item::Letters(n));
        match self.fonts {
            0..PEN => Some(font),
            _ if letters.is_some() => letters,
            _ if group.is_some() || t.first => group,
            i if i < FONTS.len() => Some(font),
            _ if !self.tongues => Some(Item::Tongues),
            _ => self.sound(t).or(soon),
        }
    }
    fn sound(&mut self, t: &mut Turn) -> Option<Item> {
        let wanted = &t.wants.sounds;
        if wanted.is_empty() || self.banks.has(t.wants, wanted) {
            return None;
        }
        self.sounds.retain(|s| wanted.contains(&s.0));
        let missing = wanted.iter().find(|g| !self.sounds.iter().any(|s| s.0 == **g));
        missing.map(|&g| Item::Sounds(g))
    }
    /// `data` is empty if the file cannot be had.
    fn done(&mut self, item: Item, data: Vec<u8>, t: &mut Turn) {
        match item {
            Item::Font(i) => {
                self.fonts = i + 1;
                let font = FONTS[i].0;
                t.out.tell(if second(i) { News::More(font, data) } else { News::Font(font, data) });
            }
            Item::Letters(n) => {
                t.out.tell(News::Letters(n, data));
                self.letters.add(t.out, n);
            }
            Item::Words(n) => {
                self.spoken.push(n);
                match tongue(n).and_then(|t| Words::load(t, &data)) {
                    Some(w) => t.out.tell(News::Tongue(w)),
                    None => t.os.log(&format!("words of language {n} are damaged or missing")),
                }
            }
            Item::Tongues => {
                self.tongues = true;
                let codes = core::str::from_utf8(&data).unwrap_or("").lines();
                let all: Vec<u8> = codes.filter_map(tongue::by_code).map(|i| i as u8 + 1).collect();
                if !all.is_empty() {
                    t.out.tell(News::Tongues(all));
                }
            }
            Item::Group(g) => {
                let room = self.now.as_mut().and_then(|n| n.1.room.take()).unwrap_or_else(|| Box::new(data));
                let group = Group::of(room).ok();
                if group.is_none() {
                    t.os.log(&format!("group {g} is damaged"));
                }
                t.out.tell(News::Group(g, group));
                self.groups.add(t.out, g);
            }
            Item::Sounds(g) => {
                self.sounds.push((g, sounds(&data).unwrap_or_default()));
                if self.sounds.len() < t.wants.sounds.len() {
                    return;
                }
                let (mut bank, mut packs) = (Bank::default(), Vec::new());
                for (group, sounds) in self.sounds.drain(..) {
                    packs.push(Pack { group, first: bank.sounds.len() as u16, count: sounds.len() as u16 });
                    bank.sounds.extend(sounds);
                }
                t.out.tell(News::Sounds(Arc::new(bank), packs));
                self.banks.add(t.out, t.wants.sounds.clone());
            }
        }
    }
}
/// A pack as `tools/sounds.py` writes it
fn sounds(data: &[u8]) -> Res<Vec<Sound>> {
    let mut r = Rd::new(data);
    if r.take(4)? != b"FTS1" {
        return Err(Error::Bad("sounds"));
    }
    let (count, _) = (r.u16le()?, r.u16le()?);
    room::ask(data.len())?;
    let mut all = Vec::new();
    for _ in 0..count.min(256) {
        let (rate, len, at) = (r.u32le()?, r.u32le()? as usize, r.u32le()? as usize);
        let bytes = len.checked_mul(2).and_then(|n| data.get(at..)?.get(..n)).ok_or(Error::Short)?;
        let mut data = Vec::new();
        data.try_reserve_exact(len).map_err(|_| Error::NoMemory)?;
        data.extend(bytes.as_chunks().0.iter().map(|&b| i16::from_le_bytes(b)));
        all.push(Sound { rate, data });
    }
    Ok(all)
}
