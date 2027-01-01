// SPDX-License-Identifier: MIT
//! Looks through the card. Files that have the same path and size as before are not opened again.
use crate::build::{Build, Found, Seen, LIST};
use crate::table::{push, put, put_name, room, Film, Rec, Side, Str};
use crate::table::{ALBUM_GAIN, ASK, BROKEN, COMPILATION, MAX_TEXT, NONE, PIECE, SOUND, TRACK_GAIN, UNREAD};
use crate::{inside, mark, mixed, more, names, part_mark, Library, HOME, MAX_SONGS};
use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    sync::Arc,
    vec::Vec,
};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use ft_base::{files, why, Entry, Error, Files, Res, Source};

// The directory signature covers its direct members. Recheck a reference
// that may depend on children, even if this directory is unchanged.
const NESTED_REFERENCE: u16 = 1 << 15;
use ft_media::{Info, Place};
use ft_text::{fold::fold, Order, READ};

/// Folders inside folders, the root not counted.
pub const DEPTH: usize = 12;
/// Many keep each single in a folder of its own.
pub(crate) const MAX_DIRS: usize = 8_000;
const MAX_LISTS: usize = crate::lists::MOST;
pub(crate) const MAX_FILMS: usize = 2_000;
const MAX_PICTURES: usize = 4_000;
/// All paths and file names together. Leaves a megabyte for titles, artists, albums.
pub(crate) const MAX_NAMES: usize = 4 << 20;
/// In one folder
const MAX_SHEETS: usize = 500;

/// Folders of the system and of other apps, in the root of the card. Names that begin with a dot are left out everywhere.
/// What an app that is not named here has brought is told from songs by its length, see `SHORT`.
const NOT_MUSIC: [&str; 22] = [
    "Nintendo 3DS",
    "luma",
    "_nds",
    "_dsimusic",
    "gm9",
    "cias",
    "boot9strap",
    "private",
    "DCIM",
    "System Volume Information",
    "$RECYCLE.BIN",
    "Themes",
    "Splashes",
    "Badges",
    "CTGP-7",
    "JKSV",
    "threeSD",
    "cheats",
    "retroarch",
    "moonshl2",
    "TTMenu",
    "_gba",
];
/// Milliseconds. What is shorter and says nothing about itself is a sound of a game rather than a song, if most of its
/// folder is like that: a short piece between the songs of a record is one of them.
const SHORT: u32 = 5_000;
/// What programs write when they do not know the name
const NOBODY: [&str; 6] =
    ["unknown artist", "unknown album", "<unknown>", "알 수 없는 앨범", "알 수 없는 음악가", "알 수 없는 아티스트"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub folders: u32,
    /// Songs found so far, and how many of them had to be opened
    pub songs: u32,
    pub read: u32,
    /// How many of the songs found are done, once the folders are all known
    pub done: u32,
    pub known: bool,
    /// Folders that could not be read, or that lie too deep (12) or are too many (8,000)
    pub skipped: u32,
    /// Songs beyond the 20,000
    pub over: u32,
    /// Something is missing because there is too much of it: songs, folders, or letters in their names
    pub full: bool,
}
/// How to look into a file. The tests bring their own.
#[derive(Clone, Copy)]
pub struct Reader {
    pub playable: fn(&str) -> bool,
    pub probe: fn(&mut dyn Source, &str) -> Res<Info>,
}
/// A folder may have all 20,000 songs. Keep its place and its counts across card reads.
#[derive(Default)]
struct Folder {
    dir: u16,
    path: String,
    pages: Option<Box<dyn files::Directory>>,
    first_dir: usize,
    first_song: usize,
    pictures: [usize; 2],
    // Only for this folder, including when a listing spans several pages.
    references: Vec<(String, u64)>,
    siblings: u32,
    reference_bytes: usize,
}
enum Stage {
    /// Next folder
    Walk,
    /// Next page of this folder, then the titles that can be guessed from its names
    Folder(Folder),
    Titles(usize, u16),
    /// Next cue sheet of this folder
    Sheet(usize, u16),
    /// Next one of the new songs
    Read(usize),
    /// Next one of the old songs, whether its file is to be asked for what an older version did not want to know
    Ask(usize),
    Build(Box<Build>, After),
    Done,
}
/// What goes on once a library has been put together: the next folder, asking the old songs, or nothing
#[derive(Clone, Copy)]
enum After {
    Walk,
    Ask,
    End,
}
/// Of so many steps one is a file while a library is put together: a file takes several times as long, and the names of all
/// songs should be there soon.
const TURNS: u8 = 12;
/// So many of the old songs are looked at in one step for one that is to be asked
const LOOK: usize = 1_000;
/// So many songs are enough for a first library while the folders of a new card are still being walked, and then eight times as many
const FIRST_PART: u32 = 50;
pub struct Scan {
    /// Bytes of memory that are free: a library on the way is given only if the last one will find its place beside it
    pub room: usize,
    pub(crate) old: Arc<Library>,
    order: Arc<Order>,
    pub(crate) found: Found,
    stage: Stage,
    /// Folders still to be looked through, the next one at the end. What is inside one comes before those beside it, so that
    /// the first songs are there soon, however many artists there are.
    todo: Vec<u16>,
    /// A library on the way that is put together while files are still being read, in turns with that: with many songs it
    /// takes seconds, and the numbers on the screen have to go on
    beside: Option<Box<Build>>,
    turn: u8,
    /// A file with several songs waits until that is done: a library with only the first of them would be a wrong one.
    waits: bool,
    pub(crate) progress: Progress,
    reader: Reader,
    // Only the built-in reader sees the raw ID3 fields. Reset at a folder change.
    legacy: Option<(u16, Option<ft_text::Charset>)>,
    link: bool,
    pub(crate) retry: bool,
    parts: bool,
    pub(crate) next_part: u32,
    /// Old songs that have been asked
    asked: usize,
    /// Only one file has changed (`of_change`): nobody is asked for anything else.
    change: bool,
    pictures: usize,
    lists: usize,
    /// Files that are songs or films, by folder, name and size
    maybe: Vec<(u16, Str, u32)>,
    /// Of the folder that was looked through last: its cue sheets that are to be read, where its new songs begin, and its
    /// number in the old library
    pub(crate) sheets: Vec<Str>,
    pub(crate) here: (usize, u32),
    /// It has files that may be the sound of a disc.
    pub(crate) images: bool,
    /// The number in the old library of the folder that is looked through, as soon as one of its songs is found again
    before: u16,
    /// Bytes that titles and other names may still take, so that the paths and file names of a full card have room
    pub(crate) spare: usize,
}
impl Scan {
    pub fn new(old: Arc<Library>) -> Scan {
        let mut scan = Scan::with(old, Reader { playable: ft_media::song_ending, probe: ft_media::probe });
        scan.legacy = Some((NONE, None));
        scan
    }
    /// Keep New-exclusive tracks out of older consoles, including those inside albums.
    pub fn for_console(old: Arc<Library>, new: bool) -> Scan {
        let mut scan = Self::new(old);
        scan.found.with_usf = new;
        if !new {
            scan.reader.playable = |e| !ft_media::new_ending(e) && ft_media::song_ending(e);
        }
        scan
    }
    pub fn with(old: Arc<Library>, reader: Reader) -> Scan {
        Scan {
            old,
            order: Arc::default(),
            found: Found { with_usf: true, ..Found::default() },
            stage: Stage::Walk,
            todo: Vec::new(),
            beside: None,
            turn: 0,
            waits: false,
            progress: Progress::default(),
            reader,
            legacy: None,
            link: false,
            retry: false,
            parts: false,
            next_part: FIRST_PART,
            asked: 0,
            change: false,
            pictures: 0,
            lists: 0,
            maybe: Vec::new(),
            room: usize::MAX,
            sheets: Vec::new(),
            here: (0, 0),
            images: false,
            before: NONE,
            spare: MAX_TEXT - MAX_NAMES,
        }
    }
    /// Include only Fliptune's PC music folder under the otherwise excluded /3ds.
    pub fn with_link(mut self) -> Self {
        self.link = true;
        self
    }
    /// How the names in the next libraries are sorted
    pub fn sort_by(&mut self, order: Arc<Order>) {
        self.order = order;
    }
    /// Does it do nothing but that?
    pub fn only_sorts(&self) -> bool {
        self.change && self.progress.songs as usize == self.old.len() && self.found.songs.is_empty()
    }
    /// The same library in another order. Nothing is read from the card for it. Goes on with `step`.
    pub fn anew(old: Arc<Library>, order: Arc<Order>) -> Res<Scan> {
        let mut s = Scan::new(old).with_link();
        s.sort_by(order);
        s.of_known(None)
    }
    /// Opens the files again that could not be played last time: when the owner asks for a new look at the card.
    pub fn retry(mut self) -> Scan {
        self.retry = true;
        self
    }
    /// For a card that is new: `step` gives a library with the names of the files after the first 50 songs, 400, 3,200, and
    /// once all folders are known. Then again whenever another quarter has been read. It is the last one when `finished` says so. Storing them on the way
    /// means that a scan that was cut off goes on where it was.
    pub fn in_parts(mut self) -> Scan {
        self.parts = true;
        self
    }
    /// Only one file of a known card has changed: it is called `name` now, or it is gone. All else is taken over as it was and
    /// not looked for on the card; of a song with a new name just that one file is opened. Goes on with `step`.
    pub fn of_change(self, id: u32, name: Option<&str>) -> Res<Scan> {
        self.with_link().of_known(Some((id, name)))
    }
    /// The library as it was, but for this one file
    fn of_known(mut self, change: Option<(u32, Option<&str>)>) -> Res<Scan> {
        let s = &mut self;
        let old = s.old.clone();
        // A rename or sort does not rescan packed albums or change the console that indexed them.
        s.found.with_usf = old.with_usf;
        s.begin()?;
        s.todo.clear();
        s.change = true;
        let mut dirs: Vec<u16> = room(old.folders())?;
        for (i, d) in old.dirs.iter().enumerate() {
            let path = d.path.of(&old.text);
            let dir = match dirs.get(d.parent as usize).filter(|_| i > 0) {
                Some(&parent) => s.dir(parent, files::name(path))?,
                None => s.way(path)?,
            };
            dirs.push(dir);
            s.found.must += path.len();
            s.found.dirs[dir as usize].sheets = d.sheets;
        }
        let changed = change.map_or(&[][..], |(id, _)| old.beside_it(id));
        for (i, r) in old.songs.iter().enumerate().filter(|&(i, _)| !changed.contains(&(i as u32))) {
            s.keep(i as u32, *dirs.get(r.folder as usize).ok_or(Error::Bad("index"))?);
        }
        for side in &old.sides {
            let name = side.name.of(&old.text);
            match dirs.get(side.folder as usize) {
                Some(&dir) => s.beside(dir, name)?,
                None => {
                    let dir = s.way(files::folder(name))?;
                    s.beside(dir | LIST, files::name(name))?;
                }
            }
        }
        for (path, size) in old.looked_at() {
            let path = put(&mut s.found.text, path)?;
            push(&mut s.found.films, Film::new(path, size))?;
        }
        // The next look through the card compares with this sum. Pictures are not known one by one: their part of it stays.
        s.found.lists = old.beside.wrapping_sub(s.found.beside(&s.found.below()?));
        if let Some((id, Some(name))) = change {
            let (r, first) = (*old.rec(id), s.found.songs.len());
            let dir = *dirs.get(r.folder as usize).ok_or(Error::Bad("index"))?;
            let file = put(&mut s.found.text, name)?;
            push(
                &mut s.found.songs,
                Rec { size: r.size, file, folder: dir, flags: UNREAD, genre: [NONE; 2], ..Rec::default() },
            )?;
            s.count(dir, name.len());
            s.before = r.folder;
            s.habits(dir, first)?;
            s.describe(first, &Info::default())?;
        }
        s.stage = Stage::Read(0);
        Ok(self)
    }
    fn dir(&mut self, parent: u16, name: &str) -> Res<u16> {
        let n = self.found.dirs.len();
        self.folder(parent, name)?;
        if self.found.dirs.len() == n {
            return Err(Error::TooBig);
        }
        Ok(n as u16)
    }
    /// The folder with this path, made with all above it if it is not there yet
    fn way(&mut self, path: &str) -> Res<u16> {
        let mut at = 0;
        for name in path.split('/').filter(|n| !n.is_empty()) {
            let found = &self.found;
            let same = |d: &Seen| d.parent == at && d.name.of(&found.text).eq_ignore_ascii_case(name);
            at = match found.dirs.iter().skip(1).position(same) {
                Some(i) => i as u16 + 1,
                None => self.dir(at, name)?,
            };
        }
        Ok(at)
    }
    pub fn finished(&self) -> bool {
        matches!(self.stage, Stage::Done)
    }
    /// What the scan does now, and the libraries it gives, are about nothing but the genres of songs that are known already
    pub fn only_asks(&self) -> bool {
        self.asked > 0
    }
    pub fn progress(&self) -> Progress {
        self.progress
    }
    /// One page of a folder (a whole folder on cards without pages), one file or a piece of sorting. The same `Arc`
    /// as before if nothing has changed. An error means that the card is gone or the memory is full, and the old library still
    /// stands. The scan is over then, unless everything is read and only the last library found no room: `finished` tells, and
    /// the next step tries to build it again.
    pub fn step(&mut self, files: &dyn Files) -> Res<Option<Arc<Library>>> {
        let done = self.go(files);
        let again = matches!((&done, &self.stage), (Err(Error::NoMemory), Stage::Build(_, After::End)));
        if done.is_err() && !again {
            self.stage = Stage::Done;
        }
        done
    }
    fn go(&mut self, files: &dyn Files) -> Res<Option<Arc<Library>>> {
        self.turn = (self.turn + 1) % TURNS;
        if let Some(build) = self.beside.as_mut().filter(|_| self.turn > 0 || self.waits) {
            let done = build.step(&self.old, &self.found);
            if matches!(done, Ok(None)) {
                return Ok(None);
            }
            (self.beside, self.waits) = (None, false);
            return match done {
                // no room for one more library now; there may be in the end
                Err(Error::NoMemory) => Ok(None),
                done => Ok(done?.filter(|lib| self.fits(lib)).map(Arc::new)),
            };
        }
        let walked = self.todo.is_empty();
        let part = self.parts && !(walked && self.maybe.is_empty()) && self.progress.songs >= self.next_part;
        match &mut self.stage {
            // the first songs are to be there at once: what may be a film is looked into for the libraries after that
            Stage::Walk if part && (walked || self.maybe.is_empty() || self.next_part == FIRST_PART) => {
                self.next_part *= 8;
                self.stage = Stage::Build(Build::new(self.order.clone()), After::Walk);
            }
            Stage::Walk => {
                if self.found.dirs.is_empty() {
                    self.begin()?;
                }
                if let Some(dir) = self.todo.pop_if(|_| !part) {
                    let folder = Folder {
                        dir,
                        path: self.found.path(dir),
                        first_dir: self.found.dirs.len(),
                        first_song: self.found.songs.len(),
                        ..Folder::default()
                    };
                    self.walk(files, folder)?;
                } else if let Some(m) = self.maybe.pop() {
                    self.decide(files, m)?;
                } else {
                    return self.walked();
                }
            }
            Stage::Folder(folder) => {
                let folder = core::mem::take(folder);
                self.walk(files, folder)?;
            }
            &mut Stage::Titles(first, dir) => self.titles(first, dir)?,
            Stage::Sheet(i, dir) => {
                let (i, dir) = (core::mem::replace(i, *i + 1), *dir);
                match self.sheets.get(i) {
                    Some(&name) => self.sheet(files, dir, name)?,
                    None => self.stage = Stage::Walk,
                }
            }
            Stage::Read(i) => {
                let i = core::mem::replace(i, *i + 1);
                let n = self.found.songs.len();
                if i == n {
                    let next = if self.to_ask() > 0 && !self.change { After::Ask } else { After::End };
                    self.beside = None;
                    self.found.tighten();
                    self.stage = Stage::Build(Build::new(self.order.clone()), next);
                } else {
                    self.waits = !self.read(files, i)?;
                    if self.waits {
                        self.stage = Stage::Read(i);
                        return Ok(None);
                    }
                    self.progress.done += 1;
                    if self.parts && i + 1 < n && (i + 1) % (n / 4).max(250) == 0 && self.beside.is_none() {
                        self.beside = Some(Build::meanwhile(self.order.clone()));
                    }
                }
            }
            &mut Stage::Ask(i) => self.stage = self.ask(files, i)?,
            Stage::Build(build, next) => {
                let next = match *next {
                    After::Walk => Stage::Walk,
                    After::Ask => Stage::Ask(0),
                    After::End => Stage::Done,
                };
                match build.step(&self.old, &self.found) {
                    Ok(None) => {}
                    Ok(Some(lib)) => {
                        let last = matches!(next, Stage::Done);
                        self.stage = next;
                        if last || self.fits(&lib) {
                            return Ok(Some(Arc::new(lib)));
                        }
                    }
                    // no room for one more library now; there may be in the end
                    Err(Error::NoMemory) if !matches!(next, Stage::Done) => self.stage = next,
                    Err(Error::NoMemory) => {
                        self.stage = Stage::Build(Build::new(self.order.clone()), After::End);
                        return Err(Error::NoMemory);
                    }
                    Err(e) => return Err(e),
                }
            }
            Stage::Done => return Ok(Some(self.old.clone())),
        }
        Ok(None)
    }

    /// A library on the way stays until the last one takes its place, which has more in it and is built beside it.
    fn fits(&self, lib: &Library) -> bool {
        lib.bytes() + lib.bytes() / 2 <= self.room
    }
    fn begin(&mut self) -> Res<()> {
        self.found.place = room(self.old.len())?;
        self.found.place.resize(self.old.len(), NONE);
        self.found.dirs = room(64)?;
        self.found.dirs.push(Seen::default());
        push(&mut self.todo, 0)
    }
    /// All folders are known: is there anything to do?
    fn walked(&mut self) -> Res<Option<Arc<Library>>> {
        let (p, new) = (&mut self.progress, self.found.songs.len());
        (p.known, p.done) = (true, p.songs - new as u32);
        let sum = |a: u64, (path, size): (&str, u32)| a.wrapping_add(mixed(mark(path) ^ size as u64));
        let films = self.found.films.iter().map(|f| (f.path.of(&self.found.text), f.size())).fold(0, sum);
        let same = new == 0 && p.songs as usize == self.old.len() && films == self.old.looked_at().fold(0, sum);
        if same
            && (self.old.with_usf == self.found.with_usf || self.old.is_empty())
            && self.found.beside(&self.found.below()?) == self.old.beside
        {
            if self.to_ask() > 0 {
                self.stage = Stage::Ask(0);
                return Ok(None);
            }
            self.stage = Stage::Done;
            return Ok(Some(self.old.clone()));
        }
        if self.parts && new > 50 {
            self.beside = Some(Build::meanwhile(self.order.clone()));
        }
        self.stage = Stage::Read(0);
        Ok(None)
    }
    /// How many of the old songs that are still there have not been asked for their genre
    fn to_ask(&self) -> usize {
        let songs = self.old.songs.iter().zip(&self.found.place);
        songs.filter(|(r, &place)| r.genre[0] == ASK && place != NONE).count()
    }
    /// Asks the next old song from `i` on for its genre, and says what comes then. Nothing else about it is touched: the lists
    /// are right already. Now and then a library is given, so that the work is not lost when the player is closed.
    fn ask(&mut self, files: &dyn Files, i: usize) -> Res<Stage> {
        let old = self.old.clone();
        if self.found.asked.is_empty() {
            self.found.asked = crate::table::filled(old.len(), [ASK, NONE])?;
        }
        let waits =
            |i: usize| old.songs[i].genre[0] == ASK && self.found.place[i] != NONE && self.found.asked[i][0] == ASK;
        let end = old.len().min(i + LOOK);
        let Some(i) = (i..end).find(|&i| waits(i)) else {
            if end < old.len() {
                return Ok(Stage::Ask(end));
            }
            self.beside = None;
            return Ok(Stage::Build(Build::new(self.order.clone()), After::End));
        };
        let song = old.song(i as u32);
        let genre = match files.open(&song.path()).and_then(|mut f| (self.reader.probe)(&mut *f, song.file)) {
            Ok(info) => self.genre(&info.genre)?,
            Err(e @ (Error::Io(_) | Error::Missing)) if !alive(files) => return Err(e),
            // it was fine the last time: the next scan asks once more
            Err(Error::NoMemory | Error::Io(_)) => return Ok(Stage::Ask(i + 1)),
            Err(_) => [NONE; 2],
        };
        for &id in old.beside_it(i as u32) {
            self.found.asked[id as usize] = genre;
        }
        self.asked += 1;
        let part = (old.len() / 8).clamp(250, 2_000);
        if self.asked.is_multiple_of(part) && self.beside.is_none() {
            self.beside = Some(Build::meanwhile(self.order.clone()));
        }
        Ok(Stage::Ask(i + 1))
    }
    fn walk(&mut self, files: &dyn Files, mut folder: Folder) -> Res<()> {
        let Folder { dir, first_dir, first_song, .. } = folder;
        let path = &folder.path;
        let start = inside(path);
        let opened = if folder.pages.is_none() {
            self.sheets.clear();
            self.images = false;
            self.before = NONE;
            self.found.must += path.len();
            files.directory(path).map(|p| folder.pages = p)
        } else {
            Ok(())
        };
        let mut full = Ok(());
        // among the apps only the music and the films that came from the PC; in the drawer of the DSi edition only the mixtapes, for
        // what somebody has spoken into it is not music
        let only = [("/3ds", &["Fliptune"][..]), (HOME, &["music", "video"]), ("/Drawer", &["Mixtapes"])]
            .into_iter()
            .find(|o| o.0.eq_ignore_ascii_case(path));
        let mut each = |e: Entry| {
            if only.is_none_or(|o| e.dir && o.1.iter().any(|n| n.eq_ignore_ascii_case(e.name))) {
                if !e.dir && !e.name.starts_with('.') {
                    // FAT can list a bank before or after its sequence. Compute the
                    // sum once in listing order, without opening any of its members.
                    let h = mixed(more(start, e.name) ^ e.size);
                    folder.siblings = folder.siblings.wrapping_add((h ^ (h >> 32)) as u32);
                    if refers(e.name) && (self.reader.playable)(&files::ext(e.name)) {
                        if self.progress.songs as usize + folder.references.len() >= MAX_SONGS
                            || self.found.must + folder.reference_bytes + e.name.len() > MAX_NAMES
                        {
                            self.progress.over += 1;
                            self.progress.full = true;
                            return true;
                        }
                        let mut own = String::new();
                        if own.try_reserve_exact(e.name.len()).is_err() {
                            full = Err(Error::NoMemory);
                            return false;
                        }
                        own.push_str(e.name);
                        folder.reference_bytes += own.len();
                        full = push(&mut folder.references, (own, e.size));
                        return full.is_ok();
                    }
                }
                full = self.entry(dir, start, e, &mut folder.pictures);
            }
            full.is_ok()
        };
        let read = opened.and_then(|()| match &mut folder.pages {
            Some(pages) => pages.page(&mut each),
            None => files.list(path, &mut each).map(|()| false),
        });
        full?;
        let unread = match read {
            Ok(true) => {
                self.stage = Stage::Folder(folder);
                return Ok(());
            }
            Ok(false) => false,
            Err(Error::NoMemory) => return Err(Error::NoMemory),
            Err(e) if !alive(files) => return Err(e),
            Err(Error::Missing) => false,
            Err(_) => true,
        };
        if !folder.references.is_empty() {
            let sum = &mut self.found.dirs[dir as usize].sheets;
            sum[0] = sum[0].wrapping_add(folder.siblings as u16);
            sum[1] = sum[1].wrapping_add((folder.siblings >> 16) as u16) & !NESTED_REFERENCE;
            for (name, size) in folder.references {
                self.song(dir, start, Entry { name: &name, dir: false, size })?;
            }
        }
        self.progress.skipped += unread as u32;
        if self.found.dirs[dir as usize].songs == 0 {
            self.empty_sheets(dir)?;
        }
        if unread || !self.sheets.is_empty() {
            let folder = self.old.folder_by_mark(mark(path)).unwrap_or(NONE as u32);
            self.here = (first_song, folder);
            if unread {
                self.remember(dir, folder, path, first_dir)?;
            } else {
                self.keep_parts(dir, folder)?;
            }
        }
        if first_song < self.found.songs.len() {
            self.habits(dir, first_song)?;
        }
        self.todo.try_reserve(self.found.dirs.len() - first_dir).map_err(|_| Error::NoMemory)?;
        self.todo.extend((first_dir as u16..self.found.dirs.len() as u16).rev());
        self.titles(first_song, dir)
    }
    fn titles(&mut self, first: usize, dir: u16) -> Res<()> {
        let end = (first + 32).min(self.found.songs.len());
        for i in first..end {
            self.describe(i, &Info::default())?;
        }
        if end < self.found.songs.len() {
            self.stage = Stage::Titles(end, dir);
        } else {
            self.progress.folders += 1;
            self.stage = if self.sheets.is_empty() { Stage::Walk } else { Stage::Sheet(0, dir) };
        }
        Ok(())
    }
    fn entry(&mut self, dir: u16, start: u64, e: Entry, pictures: &mut [usize; 2]) -> Res<()> {
        if e.name.starts_with('.') {
            return Ok(());
        }
        if e.dir {
            let skip = dir == 0
                && ((!self.link && e.name.eq_ignore_ascii_case("3ds"))
                    || NOT_MUSIC.iter().any(|n| n.eq_ignore_ascii_case(e.name)));
            return if skip { Ok(()) } else { self.folder(dir, e.name) };
        }
        let ext = files::ext(e.name);
        match &ext[..] {
            ending if crate::lists::ENDINGS.contains(&ending) && self.lists < MAX_LISTS => {
                self.lists += 1;
                self.found.lists = self.found.lists.wrapping_add(mixed(more(start, e.name)));
                self.beside(dir | LIST, e.name)
            }
            // `mac` was Monkey's Audio before it was MacPaint
            _ if self.pictures < MAX_PICTURES && ft_image::supported(e.name) && !(self.reader.playable)(&ext) => {
                let cover = is_cover(e.name);
                pictures[cover as usize] += 1;
                if pictures[cover as usize] > [2, 8][cover as usize] {
                    return Ok(());
                }
                self.pictures += 1;
                let sum = &mut self.found.dirs[dir as usize].pictures;
                *sum = sum.wrapping_add(mixed(more(start, e.name)));
                self.beside(dir, e.name)
            }
            // what a sheet may mean, besides the songs
            "bin" | "img" | "raw" => {
                self.weigh(dir, start, e);
                self.images = true;
                Ok(())
            }
            "cue" => {
                self.weigh(dir, start, e);
                if self.known(dir, more(start, e.name), e.size as u32).is_some() {
                    self.song(dir, start, e)?;
                }
                if self.sheets.len() >= MAX_SHEETS || e.name.len() > self.spare {
                    return Ok(());
                }
                self.spare -= e.name.len();
                push(&mut self.sheets, put(&mut self.found.text, e.name)?)
            }
            "avi" | "divx" | "xvid" | "m4v" | "mpg" | "mpeg" | "vob" | "mts" | "m2ts" | "dpg" | "flv" | "f4v"
            | "ivf" | "ogv" | "ogm" | "rv" | "smk" | "bik" | "thp" | "moflex" | "mods" | "roq" | "cin" | "cpk"
            | "film" | "vqa" | "mve" | "4xm" | "vmd" | "anm" | "rpl" | "cmv" | "tgq" | "tgv" | "tqi" | "cdxl"
            | "xl" | "fli" | "flc" | "flx" | "amv" => self.film(dir, e.name, e.size as u32),
            // Only a look inside tells whether there is a picture beside the sound.
            "mp4" | "mov" | "3ga" | "3gp" | "3g2" | "ott" | "ftm" | "dsf" | "mkv" | "webm" | "ts" | "wmv" | "asf"
            | "rm" | "rmvb" | "str" | "xa" | "wve" | "mad" => {
                let path = files::join(&self.found.path(dir), e.name);
                let size = e.size as u32;
                if !self.retry
                    && (ext != "dsf" || self.old.with_usf == self.found.with_usf)
                    && self.old.looked_at().any(|f| f == (&path, size))
                {
                    self.film(dir, e.name, size)
                } else if (ext != "dsf" || self.old.with_usf == self.found.with_usf)
                    && self.old.by_path(&path).is_some_and(|id| self.old.rec(id).size == size)
                {
                    self.song(dir, start, e)
                } else {
                    let name = put(&mut self.found.text, e.name)?;
                    push(&mut self.maybe, (dir, name, size))
                }
            }
            ext if ft_media::holds(ext) => {
                let path = files::join(&self.found.path(dir), e.name);
                let size = e.size as u32;
                // The same archive may have gained members, even if it held no playable files before.
                let reuse = self.found.with_usf == self.old.with_usf || !ft_media::packed::known(ext);
                if reuse && self.known(dir, more(start, e.name), size).is_some() {
                    self.song(dir, start, e)
                } else if reuse && !self.retry && self.old.looked_at().any(|f| f == (&path, size)) {
                    self.film(dir, e.name, size)
                } else {
                    let name = put(&mut self.found.text, e.name)?;
                    push(&mut self.maybe, (dir, name, size))
                }
            }
            _ if (self.reader.playable)(&ext) || e.name.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("mdat.")) => {
                self.song(dir, start, e)
            }
            _ => Ok(()),
        }
    }
    /// Looks into one of those that can be either. What cannot be read stays with the songs, where it gets another chance.
    fn decide(&mut self, files: &dyn Files, (dir, name, size): (u16, Str, u32)) -> Res<()> {
        let folder = self.found.path(dir);
        let name = String::from(name.of(&self.found.text));
        if crate::holds(&name) {
            return self.contents(files, dir, &name, size);
        }
        let read = files.open(&files::join(&folder, &name)).and_then(|mut f| {
            // Ordinary Direct Stream Digital shares its ending with Dreamcast PSF.
            if !self.found.with_usf && files::ext(&name) == "dsf" && f.len() >= 4 {
                let mut head = [0; 4];
                f.read_full(0, &mut head)?;
                if &head == b"PSF\x12" {
                    return Ok(None);
                }
            }
            (self.reader.probe)(&mut *f, &name).map(Some)
        });
        let info = match read {
            Ok(None) => return self.film(dir, &name, size),
            Ok(Some(info)) if info.film => return self.film(dir, &name, size),
            Ok(value) => value,
            Err(e @ (Error::Io(_) | Error::Missing)) if !alive(files) => return Err(e),
            // OTT also means an OpenDocument template. FTM can be a different editor's project.
            Err(Error::Bad(_) | Error::Short | Error::Unsupported(_) | Error::TooBig)
                if matches!(files::ext(&name).as_str(), "ott" | "ftm") =>
            {
                return self.film(dir, &name, size)
            }
            // Transport streams keep their place unless a ZX tracker header was recognized.
            Err(_) if name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("ts")) => {
                return self.film(dir, &name, size);
            }
            Err(_) => None,
        };
        let i = self.found.songs.len();
        self.song(dir, inside(&folder), Entry { name: &name, dir: false, size: size as u64 })?;
        if i < self.found.songs.len() {
            match info {
                Some(info) => self.describe_song(i, &info)?,
                None => self.describe(i, &Info::default())?,
            }
        }
        Ok(())
    }
    pub(crate) fn film(&mut self, dir: u16, name: &str, size: u32) -> Res<()> {
        let path = files::join(&self.found.path(dir), name);
        if self.found.films.len() >= MAX_FILMS || path.len() > self.spare {
            self.progress.full |= !crate::holds(name);
            return Ok(());
        }
        self.spare -= path.len();
        let path = put(&mut self.found.text, &path)?;
        push(&mut self.found.films, Film::new(path, size))
    }
    fn folder(&mut self, parent: u16, name: &str) -> Res<()> {
        let depth = self.found.dirs[parent as usize].depth + 1;
        let full = self.found.dirs.len() >= MAX_DIRS || self.found.must > MAX_NAMES;
        if depth as usize > DEPTH || full {
            self.progress.skipped += 1;
            self.progress.full |= full;
            return Ok(());
        }
        let name = put(&mut self.found.text, name)?;
        push(&mut self.found.dirs, Seen { name, parent, depth, ..Seen::default() })
    }
    fn beside(&mut self, folder: u16, name: &str) -> Res<()> {
        if name.len() > self.spare {
            return Ok(());
        }
        self.spare -= name.len();
        let name = put(&mut self.found.text, name)?;
        push(&mut self.found.sides, Side { name, folder })
    }
    fn song(&mut self, dir: u16, start: u64, e: Entry) -> Res<()> {
        if self.progress.songs as usize >= MAX_SONGS || self.found.must + e.name.len() > MAX_NAMES {
            self.progress.over += 1;
            self.progress.full = true;
            return Ok(());
        }
        // A case-only rename keeps the mark, but a title made from the filename must change too.
        // An instrument bank or the target of a TXTP may change independently.
        let known = self.known(dir, more(start, e.name), e.size as u32).filter(|&id| {
            !refers(e.name)
                || !self.retry
                    && self.old.with_usf == self.found.with_usf
                    && self.old.dir(self.old.rec(id).folder).sheets == self.found.dirs[dir as usize].sheets
        });
        if let Some(id) = known.filter(|&id| self.old.rec(id).is_part() || self.old.file(id) == e.name) {
            let old = self.old.clone();
            let all = if old.rec(id).by_itself() { old.beside_it(id) } else { &[id] };
            all.iter().for_each(|&i| self.keep(i, dir));
            return Ok(());
        }
        self.new_song(dir, e)
    }
    fn new_song(&mut self, dir: u16, e: Entry) -> Res<()> {
        let file = put(&mut self.found.text, e.name)?;
        push(
            &mut self.found.songs,
            Rec { size: e.size as u32, file, folder: dir, flags: UNREAD, genre: [NONE; 2], ..Rec::default() },
        )?;
        self.count(dir, e.name.len());
        self.progress.read += 1;
        Ok(())
    }
    /// The old song that a file still is, or the first one in it
    fn known(&self, dir: u16, mark: u64, size: u32) -> Option<u32> {
        let old = &self.old;
        let pieces = || old.by_mark(part_mark(mark, 1)).filter(|&id| old.rec(id).by_itself());
        let id = old.by_mark(mark).or_else(pieces).filter(|&id| self.found.place[id as usize] == NONE)?;
        let r = old.rec(id);
        // Sync can change the tags without changing the byte length.
        let again = r.flags & UNREAD != 0
            || self.retry
                && (r.flags & BROKEN != 0
                    || self.link
                        && self.found.path(dir).get(..HOME.len()).is_some_and(|p| p.eq_ignore_ascii_case(HOME)));
        (r.size == size && !again).then_some(id)
    }
    /// The sheets of a folder, and what they may mean, have one sum for the next time.
    fn weigh(&mut self, dir: u16, start: u64, e: Entry) {
        let sheet = mixed(more(more(start, e.name), &e.size.to_string()));
        let sum = &mut self.found.dirs[dir as usize].sheets;
        *sum = [sum[0].wrapping_add(sheet as u16), sum[1].wrapping_add((sheet >> 16) as u16)];
    }
    /// How the files of a folder are called, those from the last time too; its new songs begin at `first`.
    fn habits(&mut self, dir: u16, first: usize) -> Res<()> {
        let (old, found) = (&self.old, &mut self.found);
        let kept = old.folder(self.before as u32).songs.iter().filter(|&&id| found.place[id as usize] == dir);
        let new = found.songs[first..].iter().map(|r| r.file.of(&found.text));
        let all = || new.clone().chain(kept.clone().map(|&id| old.file(id))).map(files::stem);
        let numbered = all().any(names::is_numbered);
        let tail = String::from(names::tail(all())?);
        let seen = &mut found.dirs[dir as usize];
        seen.numbered = numbered;
        if tail.len() <= self.spare {
            self.spare -= tail.len();
            seen.tail = put(&mut found.text, &tail)?;
        }
        Ok(())
    }
    pub(crate) fn count(&mut self, dir: u16, name: usize) {
        self.found.dirs[dir as usize].songs += 1;
        self.found.must += name;
        self.progress.songs += 1;
    }
    /// Takes a new song out again.
    pub(crate) fn forget(&mut self, i: usize) -> Rec {
        let r = self.found.songs.swap_remove(i);
        self.uncount(r.folder, r.file.len as usize);
        self.progress.read -= 1;
        r
    }
    pub(crate) fn uncount(&mut self, dir: u16, name: usize) {
        self.found.dirs[dir as usize].songs -= 1;
        self.found.must -= name;
        self.progress.songs -= 1;
    }
    pub(crate) fn keep(&mut self, id: u32, dir: u16) {
        self.found.place[id as usize] = dir;
        self.before = self.old.songs[id as usize].folder;
        self.count(dir, self.old.songs[id as usize].file.len as usize);
    }
    /// A folder cannot be read although the card can: what was known about it stays.
    fn remember(&mut self, dir: u16, folder: u32, path: &str, first: usize) -> Res<()> {
        let old = self.old.clone();
        // what looked new among the files that could be seen
        for i in (self.here.0..self.found.songs.len()).rev() {
            let name = self.found.songs[i].file.of(&self.found.text);
            if old.folder(folder).songs.iter().any(|&id| old.file(id).eq_ignore_ascii_case(name)) {
                self.forget(i);
            }
        }
        self.sheets.clear();
        // the next time its sheets are read for sure, if there are really new ones
        let new = (self.found.songs.len() > self.here.0) as u16;
        let [a, b] = old.dir(folder as u16).sheets;
        self.found.dirs[dir as usize].sheets = [a.wrapping_add(new), b];
        for &id in old.folder(folder).songs {
            if self.found.place[id as usize] == NONE && (self.progress.songs as usize) < MAX_SONGS {
                self.keep(id, dir);
            }
        }
        // the old library begins with the lowest folder that holds everything; this one may be on the way there
        let below = old.folder(0).path.strip_prefix(path).and_then(|p| p.strip_prefix('/')?.split('/').next());
        let folders = old.folder(folder).folders.iter().map(|&f| files::name(old.folder(f).path));
        for name in folders.chain(below) {
            if !self.found.dirs[first..].iter().any(|d| d.name.of(&self.found.text).eq_ignore_ascii_case(name)) {
                self.folder(dir, name)?;
            }
        }
        Ok(())
    }

    /// Opens a file and asks what is in it. Discs are read together with what lies beside them.
    fn look(&mut self, files: &dyn Files, dir: u16, folder: &str, name: &str) -> Res<Info> {
        let mut f = files.open(&files::join(folder, name))?;
        if ft_media::packed::known(&files::ext(name)) {
            return ft_media::packed::for_console(&mut *f, name, true, self.found.with_usf);
        }
        let near = Near { files, folder, new: self.found.with_usf, nested: AtomicBool::new(false) };
        let info = ft_media::probe_with(&mut *f, name, &mut None, Some(&near));
        if near.nested.load(Relaxed) && refers(name) {
            self.found.dirs[dir as usize].sheets[1] |= NESTED_REFERENCE;
        }
        info
    }
    /// An image of a disc, or a packed file: an album if there is music in it. Otherwise it is noted down, and with its size
    /// unchanged nobody opens it again.
    pub(crate) fn contents(&mut self, files: &dyn Files, dir: u16, name: &str, size: u32) -> Res<()> {
        let folder = self.found.path(dir);
        if ft_media::disc::describes(&files::ext(name)) && self.twin(dir, &folder, name) {
            return Ok(());
        }
        // sheets of folders with songs are read whenever one of its files has changed
        let known = self.found.dirs[dir as usize].songs > 0 && files::ext(name) == "cue";
        // of a new card the names are to be there soon: what the songs say about themselves is read with that of the others
        let soon = self.parts && ft_media::packed::known(&files::ext(name));
        let info = if soon {
            files
                .open(&files::join(&folder, name))
                .and_then(|mut f| ft_media::packed::for_console(&mut *f, name, false, self.found.with_usf))
        } else {
            self.look(files, dir, &folder, name)
        };
        let info = match info {
            Ok(info) => info,
            Err(e @ (Error::Io(_) | Error::Missing)) if !alive(files) => return Err(e),
            // the card stumbled, or the other half of the image is not there yet
            Err(Error::Io(_) | Error::NoMemory | Error::Missing) => return Ok(()),
            Err(_) if known => return Ok(()),
            // there is music in it, but nobody gets it out: the owner should hear why, and not look for it in vain
            Err(Error::Unsupported(why::LOCKED | why::PIECES | why::RARE | why::LARGE)) => {
                let i = self.found.songs.len();
                self.new_song(dir, Entry { name, dir: false, size: size as u64 })?;
                self.found.songs[i].flags = BROKEN;
                return self.describe(i, &Info::default());
            }
            Err(_) => return self.film(dir, name, size),
        };
        let i = self.found.songs.len();
        self.new_song(dir, Entry { name, dir: false, size: size as u64 })?;
        if i < self.found.songs.len() {
            self.describe_song(i, &info)?;
        }
        if soon {
            self.found.songs[i..].iter_mut().for_each(|r| r.flags |= UNREAD);
        }
        Ok(())
    }
    /// The same disc often has two descriptions with one name, for two programs. One of them is enough.
    fn twin(&self, dir: u16, folder: &str, name: &str) -> bool {
        let stem = files::stem(name);
        let mut others = ["cue", "ccd", "mds", "toc", "gdi"].into_iter().filter(|e| *e != files::ext(name));
        let is = |r: &Rec| {
            let file = r.file.of(&self.found.text);
            r.folder == dir
                && r.flags & PIECE != 0
                && files::stem(file).eq_ignore_ascii_case(stem)
                && ft_media::disc::describes(&files::ext(file))
        };
        others.any(|e| {
            let mark = part_mark(mark(&files::join(folder, &format!("{stem}.{e}"))), 1);
            self.old.by_mark(mark).is_some_and(|id| self.found.place[id as usize] != NONE)
        }) || self.found.songs.iter().any(is)
    }

    /// False if the file has to wait until the library on the way is done.
    fn read(&mut self, files: &dyn Files, i: usize) -> Res<bool> {
        let r = self.found.songs[i];
        if r.flags & UNREAD == 0 {
            // already known from a film check or an earlier part of the same file
            return Ok(true);
        }
        let name = r.file.of(&self.found.text);
        let path = files::join(&self.found.path(r.folder), name);
        let look = (crate::holds(name) || refers(name)).then(|| String::from(name));
        let opened = match look {
            Some(name) => self.look(files, r.folder, files::folder(&path), &name),
            None => files.open(&path).and_then(|mut f| {
                if let Some((dir, hint)) = &mut self.legacy {
                    if *dir != r.folder {
                        *dir = r.folder;
                        *hint = None;
                    }
                    ft_media::probe_in(&mut *f, name, hint)
                } else {
                    (self.reader.probe)(&mut *f, name)
                }
            }),
        };
        let info = match opened {
            Ok(info) => Some(info),
            Err(e @ (Error::Io(_) | Error::Missing)) if !alive(files) => return Err(e),
            Err(Error::NoMemory) => return Ok(true),
            // the card stumbled: the next scan asks once more before the song counts as broken
            Err(Error::Io(_))
                if !self.old.by_mark(mark(&path)).is_some_and(|id| self.old.rec(id).flags & UNREAD != 0) =>
            {
                return Ok(true)
            }
            Err(_) => None,
        };
        if r.flags & PIECE != 0 {
            // a packed file whose names are known
            if let Some(info) = info {
                let genre = [NONE; 2];
                self.found.songs[i] = Rec { size: r.size, file: r.file, folder: r.folder, genre, ..Rec::default() };
                self.describe_song(i, &info)?;
            }
            let all = self.found.songs[i..].iter_mut().take_while(|s| s.file == r.file);
            all.for_each(|s| s.flags &= !UNREAD);
            return Ok(true);
        }
        if r.is_part() {
            return self.read_parts(i, info.as_ref()).map(|()| true);
        }
        match info {
            Some(info) if (info.pieces.len() > 1 || info.sheet.is_some()) && self.beside.is_some() => return Ok(false),
            Some(info) => self.describe_song(i, &info)?,
            None => self.found.songs[i].flags = BROKEN,
        }
        Ok(true)
    }
    fn describe_song(&mut self, i: usize, info: &Info) -> Res<()> {
        fill(&mut self.found.songs[i], info);
        self.describe(i, info)?;
        if let Some(sheet) = &info.sheet {
            self.chapters(i, info, sheet)?;
        } else if info.pieces.len() > 1 || !info.details.is_empty() {
            self.pieces(i, info)?;
        }
        Ok(())
    }
    /// Names and numbers of a song: from the file, or from its name what the file does not tell.
    fn describe(&mut self, i: usize, info: &Info) -> Res<()> {
        let found = &mut self.found;
        let mut r = found.songs[i];
        let file = String::from(r.file.of(&found.text));
        let name = files::stem(&file);
        let folder = found.dirs[r.folder as usize];
        let guess = names::guess(name, folder.numbered, folder.tail.of(&found.text));
        let (mut title, mut artist) = (tidy(&info.title), tidy(&info.artist));
        // A whole folder of short ringtones or program cues can be intentional.
        if info.ms < SHORT
            && info.ms > 0
            && artist.is_empty()
            && tidy(&info.album).is_empty()
            && (title.is_empty() || title == name)
            && !ft_media::short_track(&files::ext(&file))
            && !(info.codec == Some(ft_media::Codec::Render) && files::ext(&file) == "dsf")
        {
            r.flags |= SOUND;
        }
        // `Someone - Song` is only taken apart when nothing in the file speaks against it
        let split = match (&artist[..], &title[..]) {
            ("", "") => true,
            ("", title) => title == &name[guess.title.clone()],
            (artist, _) => artist.eq_ignore_ascii_case(&name[guess.artist.clone()]),
        };
        if title == name {
            // written by a program that knew nothing else: the number in front is no part of it
            title.clear();
        }
        let from = if split || guess.artist.is_empty() { guess.title.start } else { guess.artist.start };
        if split && artist.is_empty() {
            let is = &name[guess.artist];
            artist = names::spaced(is, guess.lines).unwrap_or_else(|| is.into());
        }
        if title.is_empty() {
            title = names::spaced(&name[from..guess.title.end], guess.lines).unwrap_or_default();
        }
        let known = |s: &str, read| if s.trim().is_empty() { "" } else { read };
        let said = &info.said;
        let read = {
            let title = if title.is_empty() { &name[from..guess.title.end] } else { &title[..] };
            with_reading(title, known(&info.title, &said.title))
        };
        r.title = match file.find(&title[..]) {
            _ if read.contains(READ) && read.len() <= self.spare => {
                self.spare -= read.len();
                put_name(&mut found.text, &read)?
            }
            _ if title.is_empty() || title.len() > self.spare => r.file.part(from, guess.title.end),
            Some(at) => r.file.part(at, at + title.len()),
            None => {
                self.spare -= title.len();
                put(&mut found.text, &title)?
            }
        };
        r.artist = self.name_read(&artist, known(&info.artist, &said.artist))?;
        r.album_name = self.name_read(&info.album, &said.album)?;
        r.album_artist = self.name_read(&info.album_artist, &said.album_artist)?;
        r.genre = self.genre(&info.genre)?;
        r.track = if info.track > 0 { info.track } else { guess.track };
        r.disc = if info.disc > 0 { info.disc } else { guess.disc };
        self.found.songs[i] = r;
        Ok(())
    }
    /// The first two genres of `A; B; C`
    pub(crate) fn genre(&mut self, s: &str) -> Res<[u16; 2]> {
        let mut genre = [NONE; 2];
        for (to, name) in genre.iter_mut().zip(s.split(';').map(tidy).filter(|g| !g.is_empty())) {
            *to = self.found.kinds.add(&mut self.found.text, &mut self.spare, &name)?;
        }
        Ok(genre)
    }
    pub(crate) fn name(&mut self, s: &str) -> Res<u16> {
        self.name_read(s, "")
    }
    pub(crate) fn name_read(&mut self, s: &str, read: &str) -> Res<u16> {
        self.found.names.add(&mut self.found.text, &mut self.spare, &with_reading(&tidy(s), read))
    }
}
/// The files beside the one that is looked into
fn refers(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        ["txtp", "bcseq", "cseq", "bfseq", "fseq", "brseq", "rseq", "bcwsd", "cwsd", "ssar", "bms"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    })
}
struct Near<'a> {
    nested: AtomicBool,
    new: bool,
    files: &'a dyn Files,
    folder: &'a str,
}
impl ft_media::render::Beside for Near<'_> {
    fn new_console(&self) -> bool {
        self.new
    }
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        if name.contains(['/', '\\']) {
            self.nested.store(true, Relaxed);
        }
        self.files.open(&files::join(self.folder, name))
    }
}
/// Everything about a song except its names.
pub(crate) fn fill(r: &mut Rec, i: &Info) {
    // files on this card are smaller than 4 GB; a place beyond that is a mistake
    let place = |p: Place| if p.at + p.len as u64 > u32::MAX as u64 { [0; 2] } else { [p.at as u32, p.len] };
    let flag = |on: bool, f: u8| if on { f } else { 0 };
    r.ms = i.ms;
    r.rate = i.rate;
    (r.cover, r.lyrics) = (place(i.cover), place(i.lyrics));
    r.kinds = i.cover.kind as u8 | (i.lyrics.kind as u8) << 4;
    r.year = i.year;
    r.kbps = likely(i);
    (r.bits, r.channels) = (i.bits, i.channels);
    r.gain = [i.gain.track.unwrap_or(0), i.gain.album.unwrap_or(0)];
    r.peak = [i.gain.track_peak, i.gain.album_peak];
    r.codec = i.codec.map_or(0, |c| c as u8);
    r.flags = flag(i.codec.is_none(), BROKEN)
        | flag(i.compilation, COMPILATION)
        | flag(i.gain.track.is_some(), TRACK_GAIN)
        | flag(i.gain.album.is_some(), ALBUM_GAIN);
}
/// The bit rate, or 0 if it is more than the bare sound would need: then the length is a mistake, as in a file that was cut
/// off, and whoever reckons with it would think that such a song can never have more than a moment in hand.
fn likely(i: &Info) -> u16 {
    let bare = i.rate as u64 * i.channels as u64 * i.bits.max(32) as u64 / 1000;
    if i.ms > 0 && i.kbps as u64 <= bare {
        i.kbps
    } else {
        0
    }
}
/// Is there still a card?
pub(crate) fn alive(files: &dyn Files) -> bool {
    files.list("/", &mut |_| false).is_ok()
}
fn is_cover(name: &str) -> bool {
    let name = name.to_lowercase();
    ["cover", "folder", "front", "album", "앨범", "표지", "커버"].iter().any(|w| name.contains(w))
}
/// A name with its reading behind it, as `put_name` wants it, if the reading tells anything: `Beatles, The` does not.
fn with_reading(name: &str, read: &str) -> String {
    // so many bytes are 30 kana. Tens of thousands of songs may have one, and memory is small
    const LONGEST: usize = 90;
    let read = tidy(read);
    let read = read[..read.floor_char_boundary(LONGEST)].trim_end();
    let latin = |s: &str| s.chars().all(|c| c < '\u{370}');
    if name.is_empty() || latin(name) && latin(read) || fold(read).is_empty() || fold(read) == fold(name) {
        return name.into();
    }
    [name, &String::from(READ), read, &String::from(READ)].concat()
}
/// One line without blanks around it, of a sensible length, without the page it was taken from; empty when it only says
/// that nobody knows.
pub(crate) fn tidy(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if out.len() > 400 {
            break;
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    let nobody = NOBODY.iter().any(|n| {
        out.get(..n.len()).is_some_and(|s| s.eq_ignore_ascii_case(n))
            && matches!(out[n.len()..].trim_start().as_bytes(), [] | [b'(', ..])
    });
    if nobody || names::is_page(&out) {
        out.clear();
    }
    let name = names::without_page(&out, 0..out.len());
    out.truncate(name.end);
    out.drain(..name.start);
    out
}
#[test]
fn a_bit_rate_that_cannot_be() {
    let song = |ms, kbps, rate, channels, bits| Info { ms, kbps, rate, channels, bits, ..Info::default() };
    for (i, kbps) in [
        (song(200_000, 1411, 44_100, 2, 16), 1411),
        (song(200_000, 24_576, 192_000, 2, 64), 24_576),
        (song(200_000, 8, 8000, 1, 0), 8),
        // the last page of an Ogg file is gone, and its beginning says next to nothing
        (song(0, 65_535, 48_000, 2, 0), 0),
        (song(2, 59_000, 48_000, 2, 0), 0),
    ] {
        assert_eq!(likely(&i), kbps);
    }
}
