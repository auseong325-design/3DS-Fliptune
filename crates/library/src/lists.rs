// SPDX-License-Identifier: MIT
//! Lists of songs: those found on the card (M3U, M3U8, PLS, WPL, ASX), and own ones.
//!
//! Any of them can be changed. Lines that lead to no song and remarks that nobody here understands keep their places. A file
//! that this player has not written becomes an M3U8 with the first change; what happens to the old one is for the caller to
//! say (`Writing::step`).
//!
//! Lists come from anywhere: other players, other computers, other cards. A line is taken as a path of this card first. If
//! no song has it, small and capital letters and letters written apart count as equal. After that the file name has to be
//! enough, together with as many of its folders as fit, if that leaves only one song.
use crate::{dsi, foreign, mark, Library, Song, HOME};
use alloc::{borrow::Cow, boxed::Box, format, string::String, sync::Arc, vec::Vec};
use core::str::from_utf8;
use ft_base::files::{ext, folder, join, name, stem};
use ft_base::moves::{clear, Moves, Op};
use ft_base::{Error, Files, Res, Source};
use ft_media::render::split;
use ft_text::charset::{decode, guess, Charset};
use ft_text::fold::compose;
use ft_text::{order::Readings, Order};

/// The scanner and the player must agree on the number of playlists.
pub const MOST: usize = 256;
/// Songs in one list
pub const LONGEST: usize = 5_000;
/// Of a longer file only the beginning is read.
const BYTES: usize = 2 << 20;
/// Bytes of lines without a song that are kept in memory, of all lists together. A list with more is only shown.
const KEPT: usize = 1 << 20;
/// Endings of files that are lists
pub(crate) const ENDINGS: [&str; 10] = ["m3u8", "m3u", "pls", "wpl", "asx", "xspf", "jspf", "b4s", "zpl", "aimppl4"];
/// In every list that this player has written. The first change of another file leaves the old one somewhere.
const OURS: &str = "#FLIPTUNE";
/// Longer lines are not paths, and taking them apart would cost more memory than there is.
const LINE: usize = 8 << 10;
/// How often a card that does not answer is asked for the same file
const TRIES: u8 = 3;
const PIECE: usize = 16 << 10;
/// The work of one step: about 6 ms of an old 3DS (estimated)
const LINES: usize = 200;
const SONGS: usize = 250;

#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub name: String,
    pub path: String,
    pub songs: Vec<u32>,
    /// Lines that lead to no song of the library
    pub lost: u32,
    /// In the folder of this player
    pub own: bool,
    /// It was read to its end, so it may be changed: writing back a part would cut it off.
    pub whole: bool,
    /// This player has written it.
    pub ours: bool,
    pub mark: u64,
    /// For whoever changes it: stays the same while name and path do not. 0 until then
    pub key: u32,
    /// The lines without a song, with the remarks before them, and how many songs are before each. They are written back: the
    /// files may return.
    gone: Vec<(usize, String)>,
}
impl List {
    fn new(path: String) -> List {
        List {
            name: stem(name(&path)).into(),
            songs: Vec::new(),
            lost: 0,
            own: folder(&path).eq_ignore_ascii_case(&home()),
            whole: true,
            ours: false,
            mark: mark(&path),
            key: 0,
            gone: Vec::new(),
            path,
        }
    }
    /// A list of its own that is not on the card yet, called so
    pub fn made(called: &str, songs: Vec<u32>) -> List {
        let called = one_line(called);
        let path = format!("{}/{}.m3u8", home(), file_name(&called));
        List { name: called, songs, ours: true, ..List::new(path) }
    }
    /// There is room for so many more.
    pub fn room(&self) -> usize {
        LONGEST.saturating_sub(self.songs.len() + self.lost as usize)
    }
    pub fn add(&mut self, songs: &[u32]) {
        self.songs.extend(&songs[..songs.len().min(self.room())]);
    }
    /// The song in this row goes; what stands between the others stays.
    pub fn take_out(&mut self, row: usize) {
        if row < self.songs.len() {
            self.songs.remove(row);
            self.gone.iter_mut().filter(|g| g.0 > row).for_each(|g| g.0 -= 1);
        }
    }
    pub fn shift(&mut self, from: usize, to: usize) {
        if from < self.songs.len() && to < self.songs.len() {
            let song = self.songs.remove(from);
            self.songs.insert(to, song);
            for g in &mut self.gone {
                g.0 -= (g.0 > from) as usize;
                g.0 += (g.0 > to) as usize;
            }
        }
    }
    /// Another name. The file follows it, in the folder where it is.
    pub fn call(&mut self, called: &str) {
        self.name = one_line(called);
        self.path = join(folder(&self.path), &format!("{}.m3u8", file_name(&self.name)));
    }
    /// The songs get the numbers of another library. One that is not in it stays as a line.
    pub fn renumber(&mut self, old: &Library, to: &[Option<u32>]) {
        let new = |id: &u32| to.get(*id as usize).copied().flatten();
        if self.songs.iter().all(|id| new(id).is_some()) {
            self.songs.iter_mut().for_each(|id| *id = new(id).unwrap_or(*id));
            return;
        }
        let (was, lines) = (core::mem::take(&mut self.songs), core::mem::take(&mut self.gone));
        let mut lines = lines.into_iter().peekable();
        for (n, id) in was.iter().enumerate() {
            while let Some((_, line)) = lines.next_if(|g| g.0 <= n) {
                self.gone.push((self.songs.len(), line));
            }
            match new(id) {
                Some(id) => self.songs.push(id),
                None if (*id as usize) < old.len() => {
                    self.lost += 1;
                    let line = line_of(old.song(*id), folder(&self.path));
                    self.gone.push((self.songs.len(), line));
                }
                None => {}
            }
        }
        let n = self.songs.len();
        self.gone.extend(lines.map(|g| (n, g.1)));
    }
}
/// How a list in the folder `dir` calls a song: without the whole way from the root, so that it is right on every computer
fn line_of(s: Song, dir: &str) -> String {
    let path = beside(&s.source(), dir);
    s.part.map_or(String::new(), |(from, to)| format!("#DSI-CUE:{from},{}\n", to.unwrap_or(0))) + &path
}
/// `/music/a/1.mp3` seen from `/music/b`: `../a/1.mp3`
fn beside(path: &str, dir: &str) -> String {
    let mut from = dir.split('/').filter(|p| !p.is_empty()).peekable();
    let mut to = path.split('/').filter(|p| !p.is_empty()).peekable();
    while from.peek().is_some_and(|a| to.peek().is_some_and(|b| a.eq_ignore_ascii_case(b))) {
        from.next();
        to.next();
    }
    let mut out = "../".repeat(from.count());
    let rest = to.collect::<Vec<_>>().join("/");
    if out.is_empty() && rest.starts_with(['#', ' ', '\t']) {
        // a line that begins so is a remark
        out.push_str("./");
    }
    out + &rest
}
fn home() -> String {
    format!("{HOME}/lists")
}
/// The songs are numbers of one library: with a new library begin with new `Lists`, but bring every `Saving` to its end
/// first.
#[derive(Default)]
pub struct Lists {
    pub all: Vec<List>,
    /// Files still to read, the first one last; `None` before the first step
    todo: Option<Vec<String>>,
    now: Option<Reading>,
    names: Names,
    /// How often the card did not answer for the present file
    tries: u8,
    /// Bytes of lines without a song in all lists so far
    kept: usize,
    done: bool,
}
impl Lists {
    /// Before publishing the first index, read just the playlist named by a
    /// saved queue. Continue with step() afterwards, using the same handles,
    /// retry limits, memory budget and final sort. A missing list is settled too.
    pub fn step_first(&mut self, files: &dyn Files, lib: &Library, wanted: u64) -> Res<bool> {
        if self.now.is_none() {
            if let Some(todo) = &mut self.todo {
                let Some(i) = todo.iter().rposition(|path| mark(path) == wanted) else { return Ok(true) };
                todo[i..].rotate_left(1);
            }
        }
        self.step(files, lib)?;
        Ok(false)
    }

    /// Reads every list the scan has found, a piece of one at each step. True when all are there: own ones first, by name.
    /// An error means that the card did not answer. The next step asks again; what never answers is left out after a while.
    pub fn step(&mut self, files: &dyn Files, lib: &Library) -> Res<bool> {
        let Some(todo) = &mut self.todo else {
            let (own, others) = (own(files), dsi::lists(files));
            if let Some(&e) = [&own, &others].iter().find_map(|r| r.as_ref().err()) {
                if again(&mut self.tries, e) {
                    return Err(e);
                }
            }
            // Bound each source, then count only the lists that can actually
            // be shown. A disc set or a radio station must not displace the
            // last music list when a new one is added in the player's folder.
            let mut all = own.unwrap_or_default();
            all.truncate(MOST);
            all.extend(others.unwrap_or_default().into_iter().take(MOST));
            all.extend(lib.lists().take(MOST).map(String::from));
            all.reverse();
            (self.todo, self.tries) = (Some(all), 0);
            return Ok(false);
        };
        if self.names.wanted && !self.names.done {
            self.names.step(lib);
        } else if let Some(mut r) = self.now.take() {
            match r.step(lib, &mut self.names) {
                Ok(false) => self.now = Some(r),
                Ok(true) => {
                    self.tries = 0;
                    self.kept += r.list.gone.iter().map(|g| g.1.len()).sum::<usize>();
                    if self.kept > KEPT {
                        self.kept -= r.list.gone.drain(..).map(|g| g.1.len()).sum::<usize>();
                        r.list.whole = false;
                    }
                    // the others are lists of something else: discs of games, stations on the net
                    if r.list.own || r.list.ours || !r.list.songs.is_empty() {
                        self.all.push(r.list);
                        if self.all.len() == MOST {
                            todo.clear();
                        }
                    }
                }
                Err(e) if again(&mut self.tries, e) => {
                    todo.push(r.list.path);
                    return Err(e);
                }
                Err(_) => {}
            }
        } else if let Some(path) = todo.pop() {
            match Reading::open(files, &path) {
                Ok(r) => self.now = Some(r),
                Err(e) if again(&mut self.tries, e) => {
                    todo.push(path);
                    return Err(e);
                }
                Err(_) => {}
            }
        } else if !self.done {
            // Chinese characters in the order of their numbers: a list or two are not worth a table
            let order = Order::new(lib.order().unwrap_or(Order::default().number()), Readings::None);
            self.names = Names::default();
            self.all.sort_by_cached_key(|l| {
                let mut key = alloc::vec![!l.own as u8];
                order.key(&l.name, &mut key);
                key
            });
            self.done = true;
        }
        Ok(self.done)
    }
    /// A new playlist must not displace an existing one on the next scan.
    pub fn room(&self) -> usize {
        MOST.saturating_sub(self.all.len())
    }
}
/// A list as the card is to have it
#[derive(Clone)]
pub struct Put {
    pub lib: Arc<Library>,
    pub list: List,
    /// Where it was read from or written to last; `None`: it is new
    pub from: Option<String>,
    /// That file is not from this player.
    pub foreign: bool,
}
impl core::fmt::Debug for Put {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{:?} from {:?}", self.list, self.from)
    }
}
impl PartialEq for Put {
    fn eq(&self, o: &Put) -> bool {
        self.list == o.list && self.from == o.from && self.foreign == o.foreign
    }
}
impl Put {
    /// `before`: what the list was before this change
    pub fn new(lib: &Arc<Library>, list: &mut List, before: Option<&List>) -> Put {
        if ext(&list.path) != "m3u8" {
            let dir = folder(&list.path);
            list.path = join(dir, &format!("{}.m3u8", stem(name(&list.path))));
        }
        (list.ours, list.mark) = (true, mark(&list.path));
        let foreign = before.is_some_and(|b| !b.ours);
        Put { lib: lib.clone(), list: list.clone(), from: before.map(|b| b.path.clone()), foreign }
    }
    /// Two changes, one after the other, before the first is on the card
    pub fn then(&mut self, next: Put) {
        (self.lib, self.list) = (next.lib, next.list);
    }
    fn text(&self) -> Res<String> {
        let (list, lib) = (&self.list, &self.lib);
        if !list.whole {
            return Err(Error::Bad("only the beginning was read"));
        }
        let mut out = format!("#EXTM3U\n#PLAYLIST:{}\n{OURS}\n", one_line(&list.name));
        let dir = folder(&list.path);
        let up = 3 * dir.split('/').count();
        let long = |s: Song, names| {
            // `*123`, or the line for a part
            let more = up + if s.part.is_some() { 40 } else { 6 };
            let tags = s.title.len() + s.artist.len() + 40;
            s.dir.len() + s.file.len() + 2 + more + if names { tags } else { 0 }
        };
        let gone = || list.gone.iter().map(|g| g.1.len() + 1);
        let room = |names| list.songs.iter().map(|&s| long(lib.song(s), names)).chain(gone()).sum::<usize>();
        let most = BYTES - out.len();
        // thousands of songs in deep folders: the paths alone are enough to find them again
        let names = room(true) <= most;
        let room = room(names);
        if list.songs.len() + list.lost as usize > LONGEST || room > most {
            return Err(Error::TooBig);
        }
        out.try_reserve_exact(room).map_err(|_| Error::NoMemory)?;
        let mut add = |tag: &str, value: &str| {
            for s in [tag, value, "\n"] {
                out.push_str(s);
            }
        };
        let mut gone = list.gone.iter().peekable();
        for (n, &id) in list.songs.iter().enumerate() {
            while let Some((_, lines)) = gone.next_if(|g| g.0 <= n) {
                add("", lines);
            }
            let s = lib.song(id);
            if names {
                add(&format!("#EXTINF:{},", s.ms / 1000), &one_line(s.title));
            }
            if names && !s.artist.is_empty() {
                add("#EXTART:", &one_line(s.artist));
            }
            add("", &line_of(s, dir));
        }
        gone.for_each(|(_, lines)| add("", lines));
        Ok(out)
    }
}
/// Takes the first file, a copy of the second, to where old lists are kept. True when it is there; else it is called again.
pub type Aside<'a> = &'a mut dyn FnMut(&dyn Files, &str, &str) -> Res<bool>;
/// One writer on Worker. Never borrow a name beside somebody else's list, even temporarily.
const PENDING: &str = "/3ds/Fliptune/lists/pending";
pub struct Writing {
    put: Put,
    data: Vec<u8>,
    done: usize,
    original: u64,
    stage: Stage,
}
enum Stage {
    /// Looks for a name that is free, unless the list stays where it is.
    Name,
    Data,
    /// The new one is whole. Of a file from elsewhere a copy is made first, this much of it is there.
    Copy(u64),
    Aside,
    Swap(Moves),
    Over,
}
impl Writing {
    /// `TooBig` if it could not be read again as a whole.
    pub fn new(put: Put) -> Res<Writing> {
        let data = put.text()?.into_bytes();
        Ok(Writing { put, data, done: 0, original: 0, stage: Stage::Name })
    }
    /// Where the list is, once the first step has gone well
    pub fn path(&self) -> &str {
        &self.put.list.path
    }
    /// The old file is not needed any more, or there is none
    fn stays(&self) -> bool {
        self.put.from.as_ref().is_some_and(|f| mark(f) == mark(&self.put.list.path))
    }
    /// Writes at most 16 KB. True when the new list is in its place. After an error the next step goes on.
    pub fn step(&mut self, files: &dyn Files, aside: Aside) -> Res<bool> {
        match &mut self.stage {
            Stage::Name => {
                // A previous swap may still need the staged file after a failed rename.
                ft_base::moves::recover(files)?;
                if let Some(from) = &self.put.from {
                    match files.size(from) {
                        Ok(n) => self.original = n,
                        Err(Error::Missing) => {
                            // Nothing to replace. Somebody may still take that name before we finish.
                            self.put.from = None;
                            self.put.foreign = false;
                        }
                        Err(e) => return Err(e),
                    }
                }
                if !self.stays() {
                    self.put.list.path = free(files, &self.put.list.path)?;
                }
                files.make_dir(&home())?;
                self.stage = Stage::Data;
            }
            Stage::Data => {
                if self.done > 0 {
                    match files.size(PENDING) {
                        Ok(n) if n == self.done as u64 => {}
                        // a write that failed
                        Ok(_) | Err(Error::Missing) => self.done = 0,
                        Err(e) => return Err(e),
                    }
                }
                let to = self.data.len().min(self.done + PIECE);
                match self.done {
                    0 => files.write(PENDING, &self.data[..to])?,
                    at if at < to => files.write_at(PENDING, at as u64, &self.data[at..to])?,
                    _ => {}
                }
                self.done = to;
                if to == self.data.len() {
                    self.stage = if self.put.foreign { Stage::Copy(0) } else { self.swap() };
                }
            }
            Stage::Copy(done) => {
                let from = self.put.from.as_deref().unwrap_or("");
                let mut file = match files.open(from) {
                    Ok(file) => file,
                    // somebody has taken it away: nothing to keep
                    Err(Error::Missing) => {
                        self.put.from = None;
                        self.stage = self.swap();
                        return Ok(false);
                    }
                    Err(e) => return Err(e),
                };
                let mut piece = alloc::vec![0; PIECE.min(file.len().saturating_sub(*done) as usize)];
                file.read_full(*done, &mut piece)?;
                match *done {
                    0 => {
                        files.make_dir(&home())?;
                        files.write(&copy(), &piece)?;
                    }
                    at => files.write_at(&copy(), at, &piece)?,
                }
                *done += piece.len() as u64;
                if *done >= file.len() {
                    self.stage = Stage::Aside;
                }
            }
            Stage::Aside => {
                if aside(files, &copy(), self.put.from.as_deref().unwrap_or(""))? {
                    self.stage = self.swap();
                }
            }
            Stage::Swap(moves) => {
                // Before publishing a rename both the source and its replacement must still be whole.
                if !moves.published() {
                    if let Some(from) = &self.put.from {
                        if files.size(from)? != self.original || files.size(PENDING)? != self.data.len() as u64 {
                            return Err(Error::Bad("list changed"));
                        }
                    }
                }
                if moves.step(files)? {
                    self.stage = Stage::Over;
                }
            }
            Stage::Over => return Ok(true),
        }
        Ok(matches!(self.stage, Stage::Over))
    }
    fn swap(&self) -> Stage {
        let path = &self.put.list.path;
        // Claim the new name with the original itself. One journal also installs the edited text.
        let mut ops = Vec::new();
        if let Some(from) = &self.put.from {
            if !self.stays() {
                ops.push(Op::Move(from.clone(), path.clone()));
            }
            ops.push(Op::Swap(PENDING.into(), path.clone()));
        } else {
            ops.push(Op::Move(PENDING.into(), path.clone()));
        }
        Stage::Swap(Moves::new(ops))
    }
    /// It cannot be written: takes away what there is of it.
    pub fn give_up(self, files: &dyn Files) {
        if let Stage::Data | Stage::Copy(_) | Stage::Aside = self.stage {
            let _ = clear(files, PENDING);
            let _ = clear(files, &copy());
        }
    }
}
fn copy() -> String {
    format!("{HOME}/lists/old")
}
/// A path that nothing has yet: `a.m3u8`, else `a 2.m3u8`
pub fn free(files: &dyn Files, path: &str) -> Res<String> {
    let (base, ending) = (stem(path), &path[stem(path).len()..]);
    for n in 1..10_000 {
        let path = if n == 1 { path.into() } else { format!("{base} {n}{ending}") };
        match files.size(&path) {
            Ok(_) => {}
            Err(Error::Missing) => return Ok(path),
            Err(e) => return Err(e),
        }
    }
    Err(Error::Full)
}
/// After an error with a file: ask for it again?
fn again(tries: &mut u8, e: Error) -> bool {
    *tries += 1;
    let again = matches!(e, Error::Io(_) | Error::NoMemory) && *tries < TRIES;
    if !again {
        *tries = 0;
    }
    again
}
/// Paths of the files in a folder that have one of these endings, by name
pub(crate) fn inside(files: &dyn Files, dir: &str, endings: &[&str]) -> Res<Vec<String>> {
    let mut all = Vec::new();
    let read = files.list(dir, &mut |e| {
        if !e.dir && endings.contains(&&*ext(e.name)) {
            all.push(join(dir, e.name));
        }
        true
    });
    all.sort_unstable();
    match read {
        // no such folder is as good as an empty one
        Ok(()) | Err(Error::Missing) => Ok(all),
        Err(e) => Err(e),
    }
}
fn own(files: &dyn Files) -> Res<Vec<String>> {
    inside(files, &home(), &ENDINGS)
}
/// A name as one line
fn one_line(s: &str) -> String {
    s.trim().chars().take(200).map(|c| if c.is_control() { ' ' } else { c }).collect()
}
/// A name that FAT and Windows take, without an ending
pub fn file_name(s: &str) -> String {
    let s: String =
        s.chars().take(60).map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let s = s.trim_matches([' ', '.']);
    let first = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let device = |d: &&str| first.strip_prefix(*d).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if s.is_empty() || ["CON", "PRN", "AUX", "NUL"].contains(&&*first) || ["COM", "LPT"].iter().any(device) {
        return format!("_{s}");
    }
    s.into()
}

/// The lines of a file
struct Text {
    /// Until everything is read
    file: Option<Box<dyn Source>>,
    data: Vec<u8>,
    size: usize,
    /// Nothing was left out
    whole: bool,
    at: usize,
    set: Charset,
    /// Of a list that is no M3U
    foreign: Option<String>,
}
impl Text {
    fn open(files: &dyn Files, path: &str) -> Res<Text> {
        let file = files.open(path)?;
        let foreign = Some(ext(path)).filter(|e| foreign::known(e));
        let size = file.len().min(if foreign.is_some() { foreign::MOST } else { BYTES } as u64) as usize;
        let mut data = Vec::new();
        data.try_reserve_exact(size).map_err(|_| Error::NoMemory)?;
        Ok(Text { whole: file.len() == size as u64, file: Some(file), data, size, at: 0, set: Charset::Utf8, foreign })
    }
    /// Reads 32 KB. True when everything is there.
    fn fill(&mut self) -> Res<bool> {
        let Some(file) = &mut self.file else { return Ok(true) };
        let (from, to) = (self.data.len(), self.size.min(self.data.len() + 2 * PIECE));
        self.data.resize(to, 0);
        file.read_full(from as u64, &mut self.data[from..])?;
        if to == self.size {
            self.file = None;
            self.look();
            if let Some(ext) = &self.foreign {
                let text = decode(&self.data[self.at..], self.set);
                (self.data, self.at) = (foreign::lines(ext, &text).into_bytes(), 0);
                self.set = Charset::Utf8;
            }
        }
        Ok(false)
    }
    /// Finds out which letters these are.
    fn look(&mut self) {
        let data = &mut self.data;
        let last_line = |d: &[u8]| d.iter().rposition(|&b| b == b'\n').unwrap_or(0);
        if !self.whole {
            data.truncate(last_line(data));
        }
        match data[..] {
            [0xFF, 0xFE, ..] => *data = decode(&data[2..], Charset::Utf16Le).into_bytes(),
            [0xFE, 0xFF, ..] => *data = decode(&data[2..], Charset::Utf16Be).into_bytes(),
            [0xEF, 0xBB, 0xBF, ..] => self.at = 3,
            _ => {
                // not if only the last letter is cut: a file that was not written to its end
                if let Some(e) = from_utf8(data).err().filter(|e| e.error_len().is_some()) {
                    // the line that is not UTF-8 and some behind it tell what they are
                    let odd = &data[last_line(&data[..e.valid_up_to()])..];
                    self.set = guess(if odd.len() > PIECE { &odd[..last_line(&odd[..PIECE])] } else { odd });
                }
            }
        }
    }
    /// The present line, and where the next one begins
    fn line(&mut self) -> Option<(Cow<'_, str>, usize)> {
        let rest = self.data.get(self.at..).filter(|r| !r.is_empty())?;
        let end = rest.iter().position(|b| b"\r\n".contains(b)).unwrap_or(rest.len());
        let line = match self.set {
            _ if end > LINE => {
                // The next path may still play, but this line could not be
                // retained. Never replace the original with our partial view.
                self.whole = false;
                "".into()
            }
            Charset::Utf8 => String::from_utf8_lossy(&rest[..end]),
            set => decode(&rest[..end], set).into(),
        };
        Some((line, self.at + end + 1))
    }
}
struct Reading {
    text: Text,
    list: List,
    /// Length (0 if unknown) and start of a CUE track in 1/75 s, if specified.
    secs: u32,
    from: Option<u32>,
    invalid: bool,
    /// Which song of the file, said by the DSi edition
    number: u16,
    /// Remarks since the last path. With a path that leads to a song only those stay that say nothing about it.
    remarks: String,
    about: String,
}
impl Reading {
    fn open(files: &dyn Files, path: &str) -> Res<Reading> {
        let (text, list) = (Text::open(files, path)?, List::new(path.into()));
        Ok(Reading {
            text,
            list,
            secs: 0,
            from: None,
            invalid: false,
            number: 0,
            remarks: String::new(),
            about: String::new(),
        })
    }
    /// Reads a piece or goes through some lines. True at the end.
    fn step(&mut self, lib: &Library, names: &mut Names) -> Res<bool> {
        if !self.text.fill()? {
            return Ok(false);
        }
        for _ in 0..LINES {
            let full = self.list.songs.len() + self.list.lost as usize >= LONGEST;
            let Some((line, next)) = self.text.line().filter(|_| !full) else {
                let left = self.text.data.get(self.text.at..).unwrap_or(&[]);
                self.list.whole &= self.text.whole && left.trim_ascii().is_empty();
                keep(&mut self.list, &mut self.remarks, &mut self.about, None);
                if !self.list.whole {
                    self.list.gone = Vec::new();
                }
                return Ok(true);
            };
            let line = line.trim_matches([' ', '\t']);
            if let Some(info) = line.strip_prefix("#EXTINF:") {
                let digits = info.trim_start().bytes().take(6).take_while(u8::is_ascii_digit);
                self.secs = digits.fold(0, |n, b| n * 10 + (b - b'0') as u32);
                note(&mut self.about, line);
            } else if let Some(name) = line.strip_prefix("#PLAYLIST:").map(one_line).filter(|n| !n.is_empty()) {
                self.list.name = name;
            } else if line == OURS {
                self.list.ours = true;
            } else if line.trim_start_matches('\u{feff}') == "#EXTM3U" {
            } else if ["#EXTART:", "#EXTALB:"].iter().any(|tag| line.starts_with(tag)) {
                note(&mut self.about, line);
            } else if let Some(n) = line.strip_prefix("#DSI-TRACK:") {
                match n.trim().parse() {
                    Ok(n) => self.number = n,
                    Err(_) => self.invalid = true,
                }
                note(&mut self.about, line);
            } else if let Some(part) = line.strip_prefix("#DSI-CUE:") {
                self.from = part.split(',').next().and_then(|n| n.trim().parse().ok());
                self.invalid |= self.from.is_none();
                note(&mut self.about, line);
            } else if line.starts_with('#') {
                note(&mut self.remarks, line);
            } else if !line.is_empty() {
                let (file, mut number) = numbered(line);
                if number == 0 {
                    number = self.number;
                }
                let Ok(song) = find(lib, names, file, folder(&self.list.path), self.secs) else {
                    return Ok(false);
                };
                let one = self.from.is_some() || number > 0;
                // Resolve the part before discarding its tags. An absent part of a
                // known file must survive an edit just like an absent file.
                let song = song.filter(|_| !self.invalid).and_then(|id| {
                    if one {
                        lib.select_part(id, self.from, number)
                    } else {
                        Some(id)
                    }
                });
                keep(&mut self.list, &mut self.remarks, &mut self.about, song.is_none().then_some(line));
                match song {
                    Some(id) if one => {
                        // Parts listed separately can be a single unsplit file here.
                        if lib.rec(id).is_part() || self.list.songs.last() != Some(&id) {
                            self.list.songs.push(id);
                        }
                    }
                    Some(id) => {
                        // A single path can expand to an entire CUE sheet or
                        // multi-song file, even on the very last input line.
                        let songs = lib.beside_it(id);
                        let room = self.list.room();
                        self.list.whole &= songs.len() <= room;
                        self.list.songs.extend(songs.iter().take(room));
                    }
                    None => self.list.lost += 1,
                }
                (self.secs, self.from, self.number, self.invalid) = (0, None, 0, false);
            }
            self.text.at = next;
        }
        Ok(false)
    }
}
/// Remembers what stands before a path, and the path itself if it is `lost`. What the lines say about the song goes with it.
fn keep(list: &mut List, remarks: &mut String, about: &mut String, lost: Option<&str>) {
    if let Some(path) = lost {
        about.lines().chain([path]).for_each(|l| note(remarks, l));
    }
    about.clear();
    if !remarks.is_empty() {
        list.gone.push((list.songs.len(), core::mem::take(remarks)));
    }
}
/// One more line
fn note(to: &mut String, line: &str) {
    if !to.is_empty() {
        to.push('\n');
    }
    to.push_str(line);
}
/// The names of the files are needed first; come back when they are there.
struct Later;
/// The song that a line of a list in the folder `base` means
fn find(lib: &Library, names: &mut Names, line: &str, base: &str, secs: u32) -> Result<Option<u32>, Later> {
    let ways = [path(line, base), percent(line).and_then(|l| path(&l, base))];
    if ways[0].is_none() {
        return Ok(None);
    }
    let song = ways.iter().flatten().find_map(|p| lib.by_path(p));
    if song.is_some() {
        return Ok(song);
    }
    names.wanted = true;
    if !names.done {
        return Err(Later);
    }
    let song = ways.iter().flatten().find_map(|p| names.find(lib, p, secs));
    Ok(song)
}

impl Library {
    /// The song that a line of a list in the folder `base` means. `from`: where it begins in its file, in 1/75 s, if the list
    /// says so (`#DSI-CUE`)
    pub fn by_line(&self, line: &str, base: &str, from: Option<u32>) -> Option<u32> {
        let ways = [path(line, base), percent(line).and_then(|l| path(&l, base))];
        let id = ways.iter().flatten().find_map(|p| self.by_path(p))?;
        if from.is_none() {
            return Some(id);
        }
        self.select_part(id, from, 0)
    }
    /// Only an unsplit file can stand in for a requested part that is not there.
    fn select_part(&self, id: u32, from: Option<u32>, number: u16) -> Option<u32> {
        if !self.rec(id).is_part() {
            return Some(id);
        }
        self.beside_it(id).iter().copied().find(|&i| {
            let s = self.song(i);
            match (from, s.part) {
                (Some(from), Some(part)) => from == part.0,
                _ => number > 0 && s.track == number,
            }
        })
    }
}
/// `a.nsf*7` is song 7 of that file; no name on the card has a `*`. The file, and the number or 0
pub(crate) fn numbered(text: &str) -> (&str, u16) {
    match split(text) {
        Some((file, n @ 1..)) => (file, n),
        _ => (text, 0),
    }
}
/// What a list calls a song, as a path of this card. `base` is the folder of the list. `None` for things on the net.
pub(crate) fn path(text: &str, base: &str) -> Option<String> {
    let mut whole = text.starts_with(['/', '\\']);
    let mut rest = text;
    let decoded;
    if text.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:")) {
        // file:///C:/a.mp3, file://localhost/a.mp3, file:/a.mp3
        let s = &text[5..];
        let s = s.strip_prefix("//").map_or(s, |s| &s[s.find('/').unwrap_or(0)..]);
        decoded = percent(s);
        rest = decoded.as_deref().unwrap_or(s);
        whole = true;
    }
    // C:\a.mp3, sd:/a.mp3, fat:/a.mp3: whatever the drive was called there, here it is the card
    if let Some((drive, s)) = rest.split_once(':') {
        let drive = drive.trim_start_matches('/');
        if drive.bytes().all(|b| b.is_ascii_alphanumeric()) {
            if s.starts_with("//") {
                return None;
            }
            (rest, whole) = (s, true);
        }
    }
    let mut out = String::from(if whole { "" } else { base.trim_end_matches('/') });
    for part in rest.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => out.truncate(out.rfind('/').unwrap_or(0)),
            _ => {
                out.push('/');
                out.push_str(part);
            }
        }
    }
    (!out.is_empty()).then_some(out)
}
/// `a%20b` → `a b`; `None` if there is nothing like that.
pub(crate) fn percent(s: &str) -> Option<String> {
    if !s.contains('%') {
        return None;
    }
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    let hex = |i: usize| b.get(i).and_then(|&b| (b as char).to_digit(16));
    while i < b.len() {
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            _ => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap_or_else(|e| decode(e.as_bytes(), guess(e.as_bytes())));
    (out.len() < b.len()).then(|| text(out))
}

/// The names of all files, for lines that are not quite right. Made when the first of them turns up.
#[derive(Default)]
struct Names {
    /// Name of the file, name of its folder, song
    rows: Vec<(u32, u32, u32)>,
    /// How many songs were looked at
    at: usize,
    wanted: bool,
    done: bool,
}
impl Names {
    fn step(&mut self, lib: &Library) {
        let to = lib.len().min(self.at + SONGS);
        if self.rows.try_reserve_exact(lib.len() - self.at.min(lib.len())).is_err() {
            // a part of the names would call a song the only one that is not
            (self.rows, self.done) = (Vec::new(), true);
            return;
        }
        // songs come folder by folder
        let mut dir = (u32::MAX, 0);
        for id in self.at..to {
            let s = lib.song(id as u32);
            if s.folder != dir.0 {
                dir = (s.folder, key(name(s.dir)));
            }
            // of several songs in one file only the first
            if !lib.first_in_file(id as u32) {
                continue;
            }
            self.rows.push((key(s.file), dir.1, id as u32));
        }
        self.at = to;
        if to == lib.len() {
            self.rows.sort_unstable();
            self.done = true;
        }
    }
    fn between(&self, from: (u32, u32, u32), to: (u32, u32, u32)) -> &[(u32, u32, u32)] {
        &self.rows[self.rows.partition_point(|r| *r < from)..self.rows.partition_point(|r| *r <= to)]
    }
    fn find(&self, lib: &Library, path: &str, secs: u32) -> Option<u32> {
        let (dir, file) = (folder(path), key(name(path)));
        let near = self.between((file, key(name(dir)), 0), (file, key(name(dir)), u32::MAX));
        let id = match near {
            [] => match self.between((file, 0, 0), (file, u32::MAX, u32::MAX)) {
                [one] => one.2,
                _ => return None,
            },
            [one] => one.2,
            _ => {
                let mut best = (0, None);
                for r in near {
                    let n = alike(lib.song(r.2).dir, dir);
                    if n >= best.0 {
                        best = (n, (n > best.0).then_some(r.2));
                    }
                }
                best.1?
            }
        };
        let song = lib.song(id);
        // another place and another length: another song of the same name
        let other = secs > 0 && song.ms > 0 && secs.abs_diff(song.ms / 1000) > 3 && key(song.dir) != key(dir);
        (!other).then_some(id)
    }
}
/// How many folders are the same, counted from the end
fn alike(a: &str, b: &str) -> usize {
    a.rsplit('/').zip(b.rsplit('/')).take_while(|(a, b)| key(a) == key(b)).count()
}
/// The same for names that differ only in capitals or in letters written apart
fn key(s: &str) -> u32 {
    let composed;
    let s = if s.is_ascii() {
        s
    } else {
        composed = compose(s);
        &composed
    };
    s.chars().flat_map(char::to_lowercase).fold(0x811C_9DC5, |h, c| (h ^ c as u32).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;
    use ft_base::{Mem, Moody, Mortal, Rng};
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::sync::Arc;

    const SONGS: [&str; 11] = [
        "/music/가요/01 봄날.mp3",
        "/music/가요/02 Été.flac",
        "/music/A/CD1/01.mp3",
        "/music/A/CD2/01.mp3",
        "/music/B/CD1/01.mp3",
        "/music/B/CD2/01.mp3",
        "/only here.ogg",
        "/music/100% a.mp3",
        "/music/twice/x.mp3",
        "/other/twice/x.mp3",
        "/music/日本/ソラに歌う.mp3",
    ];
    /// A card with these songs, each 27 seconds long, and with some lists
    fn few(lists: &[(&str, &[u8])]) -> (Mem, Arc<Library>) {
        let tag = fake::Tag { title: "Something", artist: "Someone", ..Default::default() };
        let card = fake::Card::new(&SONGS.map(|path| (path, tag)));
        for (path, text) in lists {
            card.mem.put(path, *text);
        }
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        assert!((0..11).all(|i| lib.song(i).ms / 1000 == 27));
        (card.mem, lib)
    }
    fn read(files: &dyn Files, lib: &Library) -> Vec<List> {
        let mut l = Lists::default();
        while !l.step(files, lib).unwrap() {}
        assert_eq!(l.step(files, lib), Ok(true));
        l.all
    }
    /// The songs as places in `SONGS`
    fn songs(lib: &Library, l: &List) -> Vec<usize> {
        l.songs.iter().map(|&s| SONGS.iter().position(|&p| p == lib.song(s).path()).unwrap()).collect()
    }
    /// The songs and the number of lost lines of one list
    fn one(path: &str, text: impl AsRef<[u8]>) -> (Vec<usize>, u32) {
        let (m, lib) = few(&[(path, text.as_ref())]);
        read(&m, &lib).pop().map_or((vec![], 0), |l| (songs(&lib, &l), l.lost))
    }

    #[test]
    fn paths_of_all_kinds() {
        for (text, want) in [
            ("a.mp3", "/l/m/a.mp3"),
            ("./b/./a.mp3", "/l/m/b/a.mp3"),
            ("..\\a.mp3", "/l/a.mp3"),
            ("../../../../a.mp3", "/a.mp3"),
            ("/x/a.mp3", "/x/a.mp3"),
            ("\\x\\y\\a.mp3", "/x/y/a.mp3"),
            ("\\\\server\\x\\a.mp3", "/server/x/a.mp3"),
            ("C:\\Music\\a.mp3", "/Music/a.mp3"),
            ("sd:/x/a.mp3", "/x/a.mp3"),
            ("FAT:/x/a.mp3", "/x/a.mp3"),
            ("sdmc:/x/a.mp3", "/x/a.mp3"),
            ("sd:x/a.mp3", "/x/a.mp3"),
            ("file:///C:/M%20m/%EB%B4%84.mp3", "/M m/봄.mp3"),
            ("file://localhost/x/a%2.mp3", "/x/a%2.mp3"),
            ("FILE:/x/a.mp3", "/x/a.mp3"),
            ("file://C:/x/a.mp3", "/x/a.mp3"),
            ("봄/a%20b.mp3", "/l/m/봄/a%20b.mp3"),
        ] {
            assert_eq!(path(text, "/l/m").as_deref(), Some(want), "{text}");
        }
        assert_eq!(path("a.mp3", "/").as_deref(), Some("/a.mp3"));
        for text in ["http://a.b/c.mp3", "rtsp://x", "..", "/", "file:", "file://", "mms://a:80/x"] {
            assert_eq!(path(text, "/"), None, "{text}");
        }
    }
    #[test]
    fn lists_of_other_players() {
        let wpl = b"\xEF\xBB\xBF<smil><head><title>Mine</title></head><body><seq><media src=\"D:\\Songs\\Only Here.ogg\"/></seq></body></smil>";
        let asx: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "<asx><entry><ref href='\u{AC00}\u{C694}/01 \u{BD04}\u{B0A0}.mp3'/></entry></asx>"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let pls = b"[playlist]\nFile1=only here.ogg\nFile2=http://a.b/c\n";
        let (m, lib) = few(&[("/music/a.wpl", wpl), ("/music/b.asx", &asx), ("/music/c.PLS", pls)]);
        let first = |l: &List| lib.song(l.songs[0]).file.to_string();
        let all: Vec<_> =
            read(&m, &lib).into_iter().map(|l| (first(&l), l.name, l.songs.len(), l.lost, l.own)).collect();
        assert_eq!(all.len(), 3);
        for (file, name, lost) in [("only here.ogg", "Mine", 0), ("01 봄날.mp3", "b", 0), ("only here.ogg", "c", 1)] {
            assert!(all.contains(&(file.into(), name.into(), 1, lost, false)), "{name}: {all:?}");
        }
    }
    #[test]
    fn songs_are_found_by_what_fits() {
        for (text, want) in [
            // as it is, in other capitals, written apart, with %
            ("01 봄날.mp3", Some(0)),
            ("/MUSIC/가요/01 봄날.MP3", Some(0)),
            ("02 e\u{301}te\u{301}.flac", Some(1)),
            ("02 ÉTÉ.FLAC", Some(1)),
            ("01%20%EB%B4%84%EB%82%A0.mp3", Some(0)),
            ("/music/100% a.mp3", Some(7)),
            // from another computer
            ("D:\\Songs\\A\\CD2\\01.mp3", Some(3)),
            ("D:\\Songs\\C\\CD2\\01.mp3", None),
            ("D:\\Songs\\01.mp3", None),
            ("D:\\Songs\\Only Here.ogg", Some(6)),
            ("D:\\twice\\x.mp3", None),
            ("D:\\other\\twice\\x.mp3", Some(9)),
            ("/other/Twice/x.mp3", Some(9)),
            ("http://a.b/only here.ogg", None),
            ("nothing.mp3", None),
        ] {
            // with a song in front: a list without songs is not shown
            let got = one("/music/가요/l.m3u8", format!("/only here.ogg\n{text}\n"));
            let want = [Some(6), want].into_iter().flatten().collect::<Vec<_>>();
            assert_eq!(got, (want.clone(), 2 - want.len() as u32), "{text}");
        }
        // the length tells songs of the same name apart, but not when the folders are right too
        for (secs, line, n) in [
            (27, "x/only here.ogg", 1),
            (30, "x/only here.ogg", 1),
            (31, "x/only here.ogg", 0),
            (-1, "x/only here.ogg", 1),
            (150, "/Only here.ogg", 1),
            (150, "/music/가요/02 ÉtÉ.flac", 1),
        ] {
            assert_eq!(one("/x.m3u", format!("#EXTINF:{secs},A - B\n{line}")).0.len(), n, "{secs} {line}");
        }
    }
    #[test]
    fn files_of_all_kinds() {
        let text =
            "#EXTM3U\r\n#PLAYLIST: 밤에 듣는\r\n\r\n#EXTINF:27,x\r\n  01 봄날.mp3 \r\n#x\r\n01.mp3\r\n02 été.flac";
        let parts = "#EXTM3U\n#DSI-CUE:0,75\nsd:/only here.ogg\n#DSI-CUE:75,0\nsd:/only here.ogg\n";
        let (m, lib) = few(&[
            ("/music/가요/a.m3u8", text.as_bytes()),
            ("/music/가요/b.M3U", format!("\u{feff}{}", text.replace("\r\n", "\r")).as_bytes()),
            ("/_dsimusic/DSi-0001.m3u8", parts.as_bytes()),
            ("/empty.m3u", b"#EXTM3U\n"),
            ("/game.m3u", b"disc 1.cue\ndisc 2.cue\n"),
            ("/gone.m3u", b"/only here.ogg"),
        ]);
        m.remove("/gone.m3u").unwrap();
        let all = read(&m, &lib);
        let short: Vec<_> = all.iter().map(|l| (&*l.name, &*l.path, songs(&lib, l), l.lost, l.own)).collect();
        assert_eq!(
            short,
            [
                ("밤에 듣는", "/music/가요/a.m3u8", vec![0, 1], 1, false),
                ("밤에 듣는", "/music/가요/b.M3U", vec![0, 1], 1, false),
                ("DSi-0001", "/_dsimusic/DSi-0001.m3u8", vec![6], 0, false),
            ]
        );
        assert_eq!(all[0].mark, mark("/music/가요/A.m3u8"));
        // songs out of one file, as the DSi edition numbers them
        let (songs, lost) =
            one("/a.m3u8", "sd:/only here.ogg*1\nsd:/only here.ogg*12\n/music/a.mp3\nsd:/only here.ogg*0\n");
        assert_eq!((songs, lost), (vec![6], 2));
    }
    #[test]
    fn old_letters() {
        // as Korean and Japanese Windows write them; one byte of ソ and of 表 is a backslash
        let cp949 = b"#EXTM3U\r\n#PLAYLIST:\xB0\xA1\xBF\xE4\r\n\\music\\\xB0\xA1\xBF\xE4\\01 \xBA\xBD\xB3\xAF.mp3\r\n";
        let cp932 = b"#EXTM3U\r\n#PLAYLIST:\x96\xE9\x82\xCC\x95\\\r\nmusic\\\x93\xFA\x96{\\\x83\\\x83\x89\x82\xC9\x89\xCC\x82\xA4.mp3\r\n";
        let text = "\u{feff}#PLAYLIST:가요\r\n/music/가요/01 봄날.mp3";
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for (text, name, song) in [
            (&cp949[..], "가요", 0),
            (cp932, "夜の表", 10),
            (&little, "가요", 0),
            (&big, "가요", 0),
            (text.as_bytes(), "가요", 0),
        ] {
            let (m, lib) = few(&[("/a.m3u", text)]);
            let l = read(&m, &lib).pop().unwrap();
            assert_eq!((&*l.name, songs(&lib, &l), l.lost), (name, vec![song], 0));
        }
    }
    /// Writes a list as the worker does. What goes aside lies in `/aside`.
    fn write(files: &dyn Files, put: Put) -> Res<String> {
        let mut w = Writing::new(put)?;
        while !w.step(files, &mut |f, copy, _| {
            clear(f, "/aside")?;
            f.rename(copy, "/aside").map(|_| true)
        })? {}
        Ok(w.path().into())
    }
    fn save(files: &dyn Files, lib: &Arc<Library>, l: &mut List, before: Option<&List>) -> Res<()> {
        l.path = write(files, Put::new(lib, l, before))?;
        l.mark = mark(&l.path);
        Ok(())
    }
    fn ids(lib: &Library, songs: &[usize]) -> Vec<u32> {
        songs.iter().map(|&i| lib.by_path(SONGS[i]).unwrap()).collect()
    }
    #[test]
    fn legacy_playlist_and_path() {
        let card = fake::Card::new(&[("/Тихий сад.mp3", fake::Tag { title: "Track", ..Default::default() })]);
        card.mem.put("/a.m3u",b"#EXTM3U\n#PLAYLIST:\xce\xf1\xe5\xed\xed\xe5\xe5 \xf3\xf2\xf0\xee\n/\xd2\xe8\xf5\xe8\xe9 \xf1\xe0\xe4.mp3\n");
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        let list = read(&card.mem, &lib).pop().unwrap();
        assert_eq!((&*list.name, list.lost), ("Осеннее утро", 0));
        assert_eq!(list.songs.len(), 1);
    }
    #[test]
    fn own_lists() {
        let (m, lib) = with_home(&[]);
        let mut all = Vec::new();
        for called in [" 산책: 저녁\n", "산책: 저녁", "con", "..."] {
            let mut l = List::made(called, ids(&lib, &[6, 0, 2, 0]));
            save(&m, &lib, &mut l, None).unwrap();
            all.push(l);
        }
        let paths: Vec<_> = all.iter().map(|l| name(&l.path)).collect();
        assert_eq!(paths, ["산책_ 저녁.m3u8", "산책_ 저녁 2.m3u8", "_con.m3u8", "_.m3u8"]);
        let before = all[0].clone();
        all[0].gone = vec![(0, "/a.mp3".into()), (3, "#x\n/b.mp3".into()), (9, "/c.mp3".into())];
        all[0].lost = 3;
        save(&m, &lib, &mut all[0].clone(), Some(&before)).unwrap();
        let text = String::from_utf8(m.read(&all[0].path, 9999).unwrap()).unwrap();
        let head = "#EXTM3U\n#PLAYLIST:산책: 저녁\n#FLIPTUNE\n/a.mp3\n#EXTINF:27,Something\n#EXTART:Someone\n\
                    ../../../only here.ogg\n#EXTINF:27,Something\n#EXTART:Someone\n../../../music/가요/01 봄날.mp3\n";
        assert!(text.starts_with(head), "{text}");
        let again = read(&m, &lib).into_iter().find(|l| l.path == all[0].path).unwrap();
        assert_eq!((&again.songs, again.lost, again.own, again.ours), (&all[0].songs, 3, true, true));
        assert_eq!(again.gone, [(0, "/a.mp3".into()), (3, "#x\n/b.mp3".into()), (4, "/c.mp3".into())]);
        assert_eq!(again.name, "산책: 저녁");
        // another name: the file goes with it, and nothing is overwritten
        let mut other = again.clone();
        other.call("산책: 저녁");
        save(&m, &lib, &mut other, Some(&again)).unwrap();
        assert_eq!(name(&other.path), "산책_ 저녁.m3u8");
        other.call("CON");
        save(&m, &lib, &mut other, Some(&again)).unwrap();
        assert_eq!(name(&other.path), "_CON 2.m3u8");
        assert_eq!(read(&m, &lib).len(), 4);
        other.whole = false;
        assert!(save(&m, &lib, &mut other.clone(), Some(&other)).is_err());
    }
    #[test]
    fn a_list_from_elsewhere_is_not_ruined() {
        let m3u =
            "#EXTM3U\r\n# my remark\r\n#EXTINF:27,x\r\n#EXTALB:y\r\n01 봄날.mp3\r\n#EXTINF:9,Gone\r\n..\\gone.mp3\r\n\
                   http://a.b/c\r\n#y\r\n02 été.flac\r\n../../only here.ogg\r\n# end";
        let pls =
            "[playlist]\nFile1=01 봄날.mp3\nTitle1=x\nFile2=gone.mp3\nFile3=02 été.flac\nFile4=../../only here.ogg\n";
        let wpl = "<smil><body><seq><media src='01 봄날.mp3'/><media src='gone.mp3'/><media src='02 été.flac'/>\
                   <media src='..\\..\\only here.ogg'/></seq></body></smil>";
        for (file, text) in [
            ("a.m3u8", m3u),
            ("a.m3u", m3u),
            ("a.pls", pls),
            ("a.wpl", wpl),
            ("a.ASX", &wpl.replace("media src", "ref href")),
        ] {
            let path = format!("/music/가요/{file}");
            let (m, lib) = with_home(&[(&path, text.as_bytes())]);
            let before = read(&m, &lib).pop().unwrap();
            assert_eq!(songs(&lib, &before), [0, 1, 6], "{file}");
            assert!(before.whole && !before.ours && before.name == "a");
            let mut l = before.clone();
            l.shift(2, 0);
            save(&m, &lib, &mut l, Some(&before)).unwrap();
            assert_eq!((&*l.path, m.read("/aside", 9999).unwrap()), ("/music/가요/a.m3u8", text.as_bytes().to_vec()));
            assert_eq!(m.size(&path).is_ok(), file == "a.m3u8");
            let new = String::from_utf8(m.read(&l.path, 9999).unwrap()).unwrap();
            let gone = if file.contains("m3u") { "#EXTINF:9,Gone\n..\\gone.mp3\nhttp://a.b/c\n" } else { "gone.mp3\n" };
            assert!(new.contains(&format!("\n01 봄날.mp3\n{gone}")), "{new}");
            assert_eq!(
                new.contains("\n#FLIPTUNE\n# my remark\n#EXTINF:27,Something\n#EXTART:Someone\n../../only here.ogg\n"),
                file.contains("m3u")
            );
            assert_eq!(new.ends_with("\n# end\n"), file.contains("m3u"), "{new}");
            // the second change keeps no old one
            m.remove("/aside").unwrap();
            let lib2 = fake::scan(&m, &lib);
            let again = read(&m, &lib2).pop().unwrap();
            assert_eq!((songs(&lib2, &again), again.lost, again.ours), (vec![6, 0, 1], l.lost, true));
            let mut l = again.clone();
            l.take_out(0);
            save(&m, &lib2, &mut l, Some(&again)).unwrap();
            assert_eq!(m.size("/aside"), Err(Error::Missing));
        }
    }
    #[test]
    fn a_song_that_is_gone_stays_as_a_line() {
        let (_, lib) = few(&[]);
        let mut l = List::made("a", ids(&lib, &[0, 6, 2, 6]));
        l.gone = vec![(1, "x".into()), (4, "y".into())];
        l.lost = 2;
        let to: Vec<_> = (0..lib.len() as u32).map(|i| (lib.song(i).path() != SONGS[6]).then_some(i + 1)).collect();
        let was = l.songs.clone();
        l.renumber(&lib, &to);
        assert_eq!((l.songs, l.lost), (vec![was[0] + 1, was[2] + 1], 4));
        let gone: Vec<_> = l.gone.iter().map(|g| (g.0, &*g.1)).collect();
        assert_eq!(gone, [(1, "x"), (1, "../../../only here.ogg"), (2, "../../../only here.ogg"), (2, "y")]);
    }
    #[test]
    fn a_power_cut_leaves_the_old_or_the_new_list() {
        for (path, foreign) in [
            ("/3ds/Fliptune/lists/a.m3u8", false),
            ("/music/a.m3u8", false),
            ("/music/a.m3u8", true),
            ("/music/a.m3u", true),
        ] {
            let (mut early, mut late) = (0, 0);
            let text = format!("#EXTM3U\n{}/only here.ogg\n", if foreign { "" } else { "#FLIPTUNE\n" });
            for bytes in (0..150).chain((150..40_000).step_by(1_997)).chain(40_000..60_000) {
                let (m, lib) = with_home(&[(path, text.as_bytes())]);
                let before = read(&m, &lib).pop().unwrap();
                let mut l = before.clone();
                l.songs = vec![before.songs[0]; 700];
                let m = Mortal::new(m, bytes);
                let done = save(&m, &lib, &mut l, Some(&before)).is_ok();
                ft_base::moves::recover(&m.card).unwrap();
                let lib = fake::scan(&m.card, &lib);
                let all = read(&m.card, &lib);
                let n: Vec<_> = all.iter().map(|l| l.songs.len()).collect();
                match n[..] {
                    [1] => early += 1,
                    [700] => late += 1,
                    _ => panic!("{path} {bytes} {n:?}"),
                }
                assert!(!done || n == [700], "{path} {bytes}");
                // the old one is somewhere
                let old = m.card.read("/aside", 9999).ok();
                assert!(!foreign || n.contains(&1) || old == Some(text.clone().into_bytes()), "{path} {bytes}");
                if done {
                    break;
                }
            }
            assert!(early > 100 && late > 0, "{path} {early} {late}");
        }
    }
    /// A card with a folder for own lists
    fn with_home(lists: &[(&str, &[u8])]) -> (Mem, Arc<Library>) {
        let (m, lib) = few(lists);
        for dir in ["/3ds", HOME] {
            m.make_dir(dir).unwrap();
        }
        (m, lib)
    }
    #[test]
    fn a_card_that_does_not_answer_hides_no_list() {
        let (m, lib) = with_home(&[("/a.m3u", b"/only here.ogg"), ("/3ds/Fliptune/lists/b.m3u8", b"/only here.ogg")]);
        for (call, path) in
            [("open", "/a.m3u"), ("open", "/3ds/Fliptune/lists/b.m3u8"), ("list", "/3ds/Fliptune/lists")]
        {
            let calls = AtomicU32::new(0);
            let fails = |c: &str, p: &str| c == call && p == path && calls.fetch_add(1, Relaxed) < 2;
            let sick = Moody { card: &m, fails };
            let (mut l, mut errors) = (Lists::default(), 0);
            loop {
                match l.step(&sick, &lib) {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => {
                        assert_eq!(e, Error::Io(-2));
                        errors += 1;
                    }
                }
            }
            assert_eq!((l.all.len(), errors), (2, 2), "{path}");
            // what never answers is left out in the end
            let bad = Moody { card: &m, fails: |c: &str, p: &str| c == call && p == path };
            let mut l = Lists::default();
            assert!((0..50).any(|_| l.step(&bad, &lib) == Ok(true)));
            assert_eq!(l.all.len(), 1, "{path}");
        }
        // a name is only free when the card says so
        let bad = Moody { card: &m, fails: |c: &str, _: &str| c == "size" };
        assert!(free(&bad, "/b.m3u8").is_err());
    }
    #[test]
    fn saving_goes_on_after_all_kinds_of_trouble() {
        let calls = ["make_dir", "write", "write_at", "remove", "rename", "size", "open"];
        for (call, n) in calls.into_iter().flat_map(|c| [(c, 0), (c, 1), (c, 2)]) {
            for (path, again) in
                [("/3ds/Fliptune/lists/a.m3u8", false), ("/3ds/Fliptune/lists/a.m3u8", true), ("/b.m3u", false)]
            {
                let (m, lib) = with_home(&[(path, b"/only here.ogg\n#x")]);
                let before = read(&m, &lib).pop().unwrap();
                let mut l = before.clone();
                l.songs = vec![before.songs[0]; 700];
                let count = AtomicU32::new(0);
                let sick = Moody { card: &m, fails: |c: &str, _: &str| c == call && count.fetch_add(1, Relaxed) == n };
                let (mut w, mut steps) = (Writing::new(Put::new(&lib, &mut l, Some(&before))).unwrap(), 0);
                while w.step(&sick, &mut |f, copy, _| f.rename(copy, "/aside").map(|_| true)) != Ok(true) {
                    steps += 1;
                    assert!(steps < 40, "{call} {n}");
                    if again && steps == 1 {
                        // somebody reads the lists and puts right what looks like left behind
                        read(&m, &lib);
                    }
                }
                let lib = fake::scan(&m, &lib);
                let all = read(&m, &lib);
                assert_eq!((all.len(), all[0].songs.len(), all[0].lost), (1, 700, 0), "{call} {n} {again}");
                assert_eq!(m.read("/aside", 99).unwrap(), b"/only here.ogg\n#x");
            }
        }
    }
    #[test]
    fn a_new_list_that_was_cut_keeps_its_whole_lines() {
        let (m, lib) = with_home(&[]);
        save(&m, &lib, &mut List::made("a", ids(&lib, &[0, 1, 10])), None).unwrap();
        let path = "/3ds/Fliptune/lists/a.m3u8";
        let text = m.read(path, 9999).unwrap();
        let ends: Vec<_> = SONGS
            .iter()
            .filter_map(|s| {
                let s = format!("../../..{s}\n");
                text.windows(s.len()).position(|w| w == s.as_bytes()).map(|i| i + s.len() - 1)
            })
            .collect();
        assert_eq!(ends.len(), 3);
        for cut in 0..text.len() {
            m.write(path, &text[..cut]).unwrap();
            let n = ends.iter().filter(|&&e| e <= cut).count();
            assert_eq!(read(&m, &lib)[0].songs.len(), n, "{cut}");
        }
    }
    #[test]
    fn cue_paths_on_the_second_file_still_reach_the_right_songs() {
        let tag = fake::Tag { title: "Disc", ..Default::default() };
        let c = fake::Card::new(&[("/m/a.flac", tag), ("/m/b.flac", tag)]);
        c.mem.put(
            "/m/record.cue",
            b"FILE a.flac WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:05:00\n\
              FILE b.flac WAVE\nTRACK 03 AUDIO\nINDEX 01 00:00:00\nTRACK 04 AUDIO\nINDEX 01 00:05:00\n",
        );
        let lib = fake::scan(&c, &Arc::new(Library::empty()));
        let index = Mem::new();
        crate::tests::store(&index, &lib).unwrap();
        for lib in [&*lib, &crate::tests::load(&index).unwrap()] {
            assert_eq!(lib.len(), 4);
            let third = lib.by_path("/m/b.flac*3").unwrap();
            let fourth = lib.by_path("/m/b.flac*4").unwrap();
            assert_eq!(lib.by_path("/m/b.flac"), Some(third));
            assert_eq!(lib.songs_of("/m/b.flac"), &[third, fourth]);
            assert_eq!(lib.by_path("/m/b.flac*1"), None);
            assert_eq!(lib.by_line("b.flac", "/m", Some(375)), Some(fourth));
            assert_eq!(lib.at("/m/b.flac", 7), Some((fourth, 2)));
        }
    }

    #[test]
    fn cue_paths_in_different_folders_do_not_fall_back_to_a_similar_name() {
        let tag = fake::Tag { title: "Disc", ..Default::default() };
        let paths: Vec<_> = (0..80).map(|i| format!("/{i}/live.flac")).collect();
        let files: Vec<_> = paths.iter().map(|p| (p.as_str(), tag)).collect();
        let c = fake::Card::new(&files);
        for i in 0..paths.len() {
            c.mem.put(
                &format!("/{i}/live.cue"),
                b"FILE live.flac WAVE\nTRACK 07 AUDIO\nINDEX 01 00:00:00\nTRACK 08 AUDIO\nINDEX 01 00:05:00\n",
            );
        }
        let lib = fake::scan(&c, &Arc::new(Library::empty()));
        let index = Mem::new();
        crate::tests::store(&index, &lib).unwrap();
        for lib in [&*lib, &crate::tests::load(&index).unwrap()] {
            assert_eq!(lib.len(), 2 * paths.len());
            for path in &paths {
                let first = lib.by_path(&format!("{path}*7")).unwrap();
                assert_eq!(lib.songs_of(path), &[first, first + 1]);
                assert_eq!(lib.by_path(&path.to_uppercase()), Some(first));
            }
        }
    }

    #[test]
    fn cue_paths_keep_missing_parts_when_the_list_is_edited() {
        let tag = fake::Tag { title: "Disc", ..Default::default() };
        let c = fake::Card::new(&[("/m/side.flac", tag), ("/m/single.mp3", tag)]);
        c.mem.put(
            "/m/side.cue",
            b"FILE side.flac WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:05:00\n",
        );
        let lib = fake::scan(&c, &Arc::new(Library::empty()));
        let path = "/3ds/Fliptune/lists/side.m3u8";
        let missing = "#DSI-CUE:999,0\n/m/side.flac\n/m/side.flac*99\n#DSI-CUE:bad,30\n/m/side.flac\n\
                       #DSI-TRACK:xx\n/m/side.flac\n";
        c.mem.put(path, format!("{missing}/m/single.mp3\n"));
        let list = read(&c.mem, &lib).pop().unwrap();
        let single = lib.by_path("/m/single.mp3").unwrap();
        assert_eq!((list.songs.as_slice(), list.lost), (&[single][..], 4));
        assert_eq!(lib.by_line("/m/side.flac", "", Some(999)), None);
        assert_eq!(lib.by_line("/m/single.mp3", "", Some(999)), Some(single));
        let mut edited = list.clone();
        edited.songs.push(lib.by_path("/m/side.flac*2").unwrap());
        save(&c.mem, &lib, &mut edited, Some(&list)).unwrap();
        let saved = String::from_utf8(c.mem.read(&edited.path, BYTES).unwrap()).unwrap();
        assert!(saved.contains(missing), "{saved}");
        let again = read(&c.mem, &lib).pop().unwrap();
        assert_eq!((again.songs, again.lost), (edited.songs, 4));
    }

    #[test]
    fn a_partial_playlist_cannot_be_written_over_when_the_last_line_expands() {
        let tag = fake::Tag { title: "Disc", ..Default::default() };
        let card = fake::Card::new(&[("/m/side.flac", tag), ("/m/single.mp3", tag)]);
        card.mem.put(
            "/m/side.cue",
            b"FILE side.flac WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:05:00\n",
        );
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        assert_eq!(lib.songs_of("/m/side.flac").len(), 2);
        for (rows, missing, whole) in
            [(LONGEST - 2, false, true), (LONGEST - 1, false, false), (LONGEST - 2, true, false)]
        {
            let prefix = if missing { "gone.mp3\n" } else { "" };
            let text = format!("{prefix}{}/m/side.flac\n", "/m/single.mp3\n".repeat(rows));
            let path = "/3ds/Fliptune/lists/side.m3u8";
            card.mem.put(path, text.as_bytes());
            let l = read(&card.mem, &lib).pop().unwrap();
            assert_eq!(l.songs.len() + l.lost as usize, LONGEST);
            assert_eq!(l.whole, whole, "songs {rows}, missing {missing}");
            if !whole {
                assert!(save(&card.mem, &lib, &mut l.clone(), Some(&l)).is_err());
                assert_eq!(card.mem.read(path, BYTES).unwrap(), text.as_bytes());
            }
        }
    }

    #[test]
    fn a_partial_playlist_cannot_lose_an_oversized_comment() {
        let path = "/3ds/Fliptune/lists/large.m3u8";
        let text = format!("#{}\n/only here.ogg\n", "x".repeat(LINE + 1));
        let (m, lib) = with_home(&[(path, text.as_bytes())]);
        let l = read(&m, &lib).pop().unwrap();
        assert_eq!(l.songs.len(), 1);
        assert!(!l.whole);
        assert!(save(&m, &lib, &mut l.clone(), Some(&l)).is_err());
        assert_eq!(m.read(path, BYTES).unwrap(), text.as_bytes());
    }

    #[test]
    fn an_unrelated_file_cannot_displace_the_last_music_list_after_adding_one() {
        let tag = fake::Tag { title: "Single", ..Default::default() };
        let c = fake::Card::new(&[("/m/single.mp3", tag)]);
        for i in 0..MOST {
            c.mem.put(&format!("/m/{i:03}.m3u8"), b"single.mp3\n");
        }
        let lib = fake::scan(&c, &Arc::new(Library::empty()));
        let first = lib.lists().next().unwrap();
        let last = lib.lists().last().unwrap();
        c.mem.put(first, b"disc-one.chd\ndisc-two.chd\n");
        let before = read(&c.mem, &lib);
        assert_eq!(before.len(), MOST - 1);
        assert!(before.iter().any(|l| l.path == last));
        let mut added = List::made("New", vec![0]);
        save(&c.mem, &lib, &mut added, None).unwrap();
        let after = read(&c.mem, &lib);
        assert_eq!(after.len(), MOST);
        assert!(after.iter().any(|l| l.path == last));
        assert!(after.iter().any(|l| l.path == added.path));
        let mut lists = Lists::default();
        while !lists.step_first(&c, &lib, mark(last)).unwrap() {}
        assert_eq!(lists.all.len(), 1);
        assert_eq!(lists.all[0].path, last);
        while !lists.step(&c, &lib).unwrap() {}
        assert_eq!(lists.all, after);
        assert_eq!(lists.room(), 0);
        c.mem.put("/3ds/Fliptune/lists/Extra.m3u8", b"#EXTM3U\n");
        let overflow = read(&c.mem, &lib);
        assert_eq!(overflow.len(), MOST);
        assert!(overflow.iter().any(|l| l.name == "Extra"));
    }

    #[test]
    fn all_256_indexed_playlists_have_a_place_in_the_player() {
        let tag = fake::Tag { title: "Single", ..Default::default() };
        let card = fake::Card::new(&[("/m/single.mp3", tag)]);
        for i in 0..256 {
            card.mem.put(&format!("/m/{i:03}.m3u8"), b"single.mp3\n");
        }
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        assert_eq!(lib.lists().count(), 256);
        let mut lists = Lists::default();
        while !lists.step(&card, &lib).unwrap() {}
        assert_eq!(lists.all.len(), 256);
        assert!(lists.all.iter().all(|l| l.songs.len() == 1 && l.whole));
        assert_eq!(lists.room(), 0);
    }

    #[test]
    fn nothing_is_written_back_that_was_not_read_to_the_end() {
        let line = "/music/A/CD1/01.mp3\r\n";
        let long = line.repeat(LONGEST + 1);
        for (n, whole) in [(LONGEST - 1, true), (LONGEST, true), (LONGEST + 1, false)] {
            let (m, lib) = with_home(&[("/3ds/Fliptune/lists/a.m3u8", &long.as_bytes()[..n * line.len()])]);
            let l = read(&m, &lib).pop().unwrap();
            assert_eq!((l.songs.len(), l.whole), (n.min(LONGEST), whole), "{n}");
            assert_eq!(save(&m, &lib, &mut l.clone(), Some(&l)).is_ok(), whole);
        }
        let comment = format!("{line}#{}\n{line}", "x".repeat(BYTES));
        let (m, lib) = with_home(&[("/3ds/Fliptune/lists/a.m3u8", comment.as_bytes())]);
        assert!(!read(&m, &lib)[0].whole);
        // and nothing that could not be read again
        let mut l = List::made("b", vec![0; LONGEST + 1]);
        assert_eq!(save(&m, &lib, &mut l, None), Err(Error::TooBig));
        l.take_out(9);
        assert_eq!((l.songs.len(), l.room()), (LONGEST, 0));
        l.add(&[1, 2]);
        save(&m, &lib, &mut l, None).unwrap();
        // remarks without end are not kept in memory
        let remarks = format!("#{}\n{line}", "x".repeat(4_000)).repeat(400);
        let (m, lib) = with_home(&[("/a.m3u8", remarks.as_bytes()), ("/b.m3u8", b"/only here.ogg\n#x")]);
        assert_eq!(read(&m, &lib).iter().map(|l| (l.whole, l.gone.len())).collect::<Vec<_>>(), [(false, 0), (true, 1)]);
    }
    #[test]
    fn a_list_of_long_names_is_saved_without_the_titles() {
        // 200 letters of three bytes, the longest that a card takes, 2,000 times
        let path = format!("/음악/{}/{}.mp3", "가".repeat(200), "나".repeat(100));
        let title = "다".repeat(130);
        let tag = fake::Tag { title: &title, artist: "라", ..Default::default() };
        let card = fake::Card::new(&[(&path, tag)]);
        let lib = fake::scan(&card, &Arc::new(Library::empty()));
        card.mem.make_dir("/3ds").unwrap();
        card.mem.make_dir(HOME).unwrap();
        save(&card, &lib, &mut List::made("a", vec![0; 2_000]), None).unwrap();
        assert_eq!(read(&card, &lib)[0].songs.len(), 2_000);
    }
    #[test]
    fn a_rename_has_one_name_after_every_cut() {
        const OLD: &str = "/music/first.m3u8";
        for bytes in 0..512 {
            let (m, lib) = with_home(&[(OLD, b"#EXTM3U\n#FLIPTUNE\n/only here.ogg\n")]);
            let before = read(&m, &lib).pop().unwrap();
            let mut list = before.clone();
            list.call("second");
            list.songs.push(before.songs[0]);
            let mut w = Writing::new(Put::new(&lib, &mut list, Some(&before))).unwrap();
            let cut = Mortal::new(&m, bytes);
            let done = loop {
                match w.step(&cut, &mut |_, _, _| unreachable!()) {
                    Ok(false) => {}
                    answer => break answer.is_ok(),
                }
            };
            _ = ft_base::moves::recover(&Mortal::new(&m, bytes % 6));
            ft_base::moves::recover(&m).unwrap();
            let old = m.size(OLD).is_ok();
            let new = m.size(&list.path).is_ok();
            assert_ne!(old, new, "cut {bytes}");
            assert_eq!(read(&m, &fake::scan(&m, &lib))[0].songs.len(), if old { 1 } else { 2 });
            if done {
                assert!(new);
                return;
            }
        }
        panic!("did not reach the last write");
    }
    #[test]
    fn a_rename_rechecks_both_files_before_removing_the_old_name() {
        const OLD: &str = "/music/first.m3u8";
        for changed in [false, true] {
            let old = b"#EXTM3U\n#FLIPTUNE\n/only here.ogg\n";
            let (m, lib) = with_home(&[(OLD, old)]);
            let before = read(&m, &lib).pop().unwrap();
            let mut list = before.clone();
            list.call("second");
            let mut w = Writing::new(Put::new(&lib, &mut list, Some(&before))).unwrap();
            while !matches!(w.stage, Stage::Swap(_)) {
                assert!(!w.step(&m, &mut |_, _, _| unreachable!()).unwrap());
            }
            if changed {
                m.put(OLD, *b"another file");
            } else {
                m.remove(PENDING).unwrap();
            }
            assert!(w.step(&m, &mut |_, _, _| unreachable!()).is_err());
            assert_eq!(m.read(OLD, 99).unwrap(), if changed { &b"another file"[..] } else { old });
        }
    }
    #[test]
    fn scans_and_writes_leave_neighbours_alone() {
        let neighbour = "/3ds/Fliptune/lists/a.m3u8.new";
        let (m, lib) = with_home(&[(neighbour, b"someone else's")]);
        let mut list = List::made("a", vec![0; 700]);
        let mut w = Writing::new(Put::new(&lib, &mut list, None)).unwrap();
        let mut step = || w.step(&m, &mut |_, _, _| unreachable!());
        assert!(!step().unwrap());
        assert!(!step().unwrap());
        assert!(read(&m, &lib).is_empty());
        assert_eq!(m.size(&list.path), Err(Error::Missing));
        m.put(&list.path, b"arrived meanwhile".to_vec());
        while let Ok(done) = step() {
            assert!(!done);
        }
        ft_base::moves::recover(&m).unwrap();
        assert_eq!(m.read(&list.path, 99).unwrap(), b"arrived meanwhile");
        assert_eq!(m.read(neighbour, 99).unwrap(), b"someone else's");
    }
    #[test]
    fn other_files_in_the_folder_of_own_lists() {
        let file = |name| format!("{HOME}/lists/{name}");
        let (mine, copied) = (file("notes.new"), file("from a friend.m3u"));
        let (m, lib) = with_home(&[(&mine, b"x"), (&copied, b"D:\\Only Here.ogg")]);
        let all = read(&m, &lib);
        assert_eq!((all.len(), all[0].songs.len(), all[0].own), (1, 1, true));
        assert_eq!(m.read(&mine, 9), Ok(b"x".to_vec()));
    }
    #[test]
    fn a_file_without_lines_is_not_taken_apart() {
        let mut junk = b"/only here.ogg\n".to_vec();
        junk.extend(b"\xb0\xa1/".repeat(500_000));
        junk.extend(b"/only here.ogg\n/only here.ogg");
        assert_eq!(one("/a.m3u", &junk), (vec![6, 6], 0));
    }
    #[test]
    fn long_and_damaged_lists() {
        let line = "/music/A/CD1/01.mp3\n";
        assert_eq!(one("/a.m3u", line.repeat(LONGEST + 9)).0.len(), LONGEST);
        let far = "/a/long/way/to/nowhere/and/back/again\n".repeat(90_000);
        assert_eq!(one("/a.m3u", format!("{line}{far}")), (vec![2], LONGEST as u32 - 1));
        // longer than what is read: the last line is only a part
        assert_eq!(one("/a.m3u", format!("{line}#{}\n{line}", "x".repeat(BYTES))), (vec![2], 0));
        let good = format!("#EXTM3U\n#EXTINF:20,봄\nfile:///C:/%41%EB%B4%84.mp3\n..\\{line}sd:/x/01.mp3\n");
        let (m, lib) = few(&[("/x/a.m3u", b"")]);
        let mut r = Rng::new(9);
        for _ in 0..3_000 {
            let mut v = good.clone().into_bytes();
            for _ in 0..r.below(6) {
                let i = r.below(v.len() as u32) as usize;
                match r.below(4) {
                    0 => v[i] = r.next() as u8,
                    1 if v.len() > 1 => _ = v.remove(i),
                    2 => v.truncate(i + 1),
                    _ => v.insert(i, b"\r\n:/\\%.#\0\xff"[r.below(10) as usize]),
                }
            }
            m.write("/x/a.m3u", &v).unwrap();
            read(&m, &lib);
        }
    }
}
