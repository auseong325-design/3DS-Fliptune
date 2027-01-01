// SPDX-License-Identifier: MIT
//! Makes a library out of what the scan has found: numbers folders and songs, puts songs together into albums, sorts.
//! All of it in small pieces, so that nobody has to wait for it.
//!
//! What belongs to one album:
//! - Songs without an album name: those of one folder, under its name.
//! - Songs with an album artist, or whose neighbours (same folder, same album name) agree on one: album name and that artist.
//! - Songs whose neighbours all have the same artist: album name and artist.
//! - Neighbours with different artists: a compilation, album name and folder. Unless their track numbers collide and most
//!   artists have several songs: then these are albums that only have the same name.
//!
//! `CD1`, `Disc 2` at the end of the name of an album or folder does not count as part of the name. `Various Artists` as the
//! album artist holds an album together, but nobody has that name: its songs are under their own artists.
//!
//! What lies on the card and is in no list but that of its folder:
//! - Sounds: very short files that say nothing about themselves, in folders that hold little else.
//! - The same song once more: same title, artists and album, and as long to a tenth of a second. The better one of them
//!   stands for both. Different albums keep all of their songs, but one with nothing else than what is in another one of
//!   the same name is not shown: a folder that somebody has copied.
use crate::names::{disc, is_various};
use crate::sort::{Groups, Sort};
use crate::table::{
    filled, halves, push, put, put_name, room, tighten, whole, Alb, Art, Dir, Film, Name, Rec, Shelf, Side, Str, NONE,
    ORDER,
};
use crate::table::{ASK, BROKEN, COMPILATION, MAX_TEXT, SOUND};
use crate::{inside, mark, more, part_mark, Head, Library, Sorted, FNV};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::{
    cmp::{Ordering, Reverse},
    mem,
};
use ft_base::{Error, Res};
use ft_text::{fold::fold_into, order::REVISION, Order, READ};

/// Work of one step, in cycles of an old 3DS: a million is 3.7 ms. All costs in here are estimates: instructions counted
/// in an emulator, 1.4 cycles for each, and what the memory is likely to add.
pub const STEP: i32 = 1_000_000;
/// Comparing two names in a sort, with the memory it has to fetch
const COMPARE: i32 = 300;
/// Folding a name
fn fold_cost(len: usize) -> i32 {
    300 + 50 * len as i32
}

/// Marks a list among the things beside the music. Folders have smaller numbers.
pub const LIST: u16 = 0x8000;

/// A folder as it was found.
#[derive(Clone, Copy, Default)]
pub struct Seen {
    pub name: Str,
    pub parent: u16,
    pub depth: u8,
    /// Its files are called `01 Song`, `02 Song`
    pub numbered: bool,
    /// What a program has written behind their names, see `names::tail`
    pub tail: Str,
    /// Songs in it, without the folders inside it
    pub songs: u16,
    /// Sum of the marks of its pictures
    pub pictures: u64,
    /// See `Dir::sheets`
    pub sheets: [u16; 2],
}
/// What is on the card, in the order in which it was found. Folders come before what is in them; the first is the root.
#[derive(Default)]
pub struct Found {
    pub with_usf: bool,
    pub text: String,
    pub dirs: Vec<Seen>,
    /// For each song of the old library its folder in `dirs`, or `NONE` if it is gone or has changed
    pub place: Vec<u16>,
    /// The other songs; `folder` is one of `dirs`, `artist` and so on are from `names`
    pub songs: Vec<Rec>,
    pub names: Names,
    /// Genres of the new songs, as they are written
    pub kinds: Names,
    /// For each song of the old library its genres among `kinds`, if its file has been asked for them now (`ASK` if not)
    pub asked: Vec<[u16; 2]>,
    /// Lists and pictures, `name` without the path; `LIST` is added to the folder of a list
    pub sides: Vec<Side>,
    /// Whole path and size of the files with a moving picture
    pub films: Vec<Film>,
    /// Sum of the marks of all lists
    pub lists: u64,
    /// Bytes of all paths and file names. They must fit; titles and other names take what is left.
    pub must: usize,
}
impl Found {
    /// Nothing more is found: the tables give back what they have too much, the highest in memory first, so that each can move
    /// up into the hole that the one before it has left. The last library needs a large piece of memory beside them.
    pub fn tighten(&mut self) {
        let mut all = [
            (self.text.as_ptr() as usize, 0),
            (self.dirs.as_ptr() as usize, 1),
            (self.place.as_ptr() as usize, 2),
            (self.songs.as_ptr() as usize, 3),
            (self.names.list.as_ptr() as usize, 4),
            (self.sides.as_ptr() as usize, 5),
        ];
        all.sort_unstable_by(|a, b| b.cmp(a));
        for (_, which) in all {
            match which {
                0 if self.text.len() >= ft_base::upper::HUGE => self.text.shrink_to_fit(),
                0 => {}
                1 => tighten(&mut self.dirs),
                2 => tighten(&mut self.place),
                3 => tighten(&mut self.songs),
                4 => tighten(&mut self.names.list),
                _ => tighten(&mut self.sides),
            }
        }
    }
    /// Songs inside each folder, further down too.
    pub fn below(&self) -> Res<Vec<u16>> {
        let mut n = room(self.dirs.len())?;
        n.extend(self.dirs.iter().map(|d| d.songs));
        for i in (1..n.len()).rev() {
            n[self.dirs[i].parent as usize] += n[i];
        }
        Ok(n)
    }
    /// A number that changes when a list comes or goes, or a picture with music anywhere below it, or a cue sheet right
    /// beside music.
    pub fn beside(&self, below: &[u16]) -> u64 {
        let pictures = self.dirs.iter().zip(below).filter(|(_, &songs)| songs > 0).map(|(d, _)| d.pictures);
        let sheets = self.dirs.iter().filter(|d| d.songs > 0).map(|d| (d.sheets[0] as u64) << 16 | d.sheets[1] as u64);
        pictures.chain(sheets).fold(self.lists, u64::wrapping_add)
    }
    /// Puts the path of a folder together.
    pub fn path(&self, dir: u16) -> String {
        let mut way = [Str::EMPTY; 1 + crate::scan::DEPTH];
        let (mut n, mut at) = (0, dir as usize);
        while at > 0 && n < way.len() {
            way[n] = self.dirs[at].name;
            (n, at) = (n + 1, self.dirs[at].parent as usize);
        }
        let mut s = String::new();
        for name in way[..n].iter().rev() {
            s.push('/');
            s.push_str(name.of(&self.text));
        }
        if s.is_empty() {
            "/".into()
        } else {
            s
        }
    }
}

/// Names of artists and albums, each kept once.
#[derive(Default)]
pub struct Names {
    pub list: Vec<Name>,
    groups: Groups,
}
impl Names {
    /// `spare`: bytes the text may still grow. When it is used up, new names are lost. `s` may have a reading, see `put_name`.
    pub fn add(&mut self, text: &mut String, spare: &mut usize, s: &str) -> Res<u16> {
        if s.is_empty() || s.len() > *spare {
            return Ok(NONE);
        }
        // capitals count here: every spelling is shown as it is written
        let name = s.split(READ).next().unwrap_or("");
        let exact = name.bytes().fold(FNV, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
        let (n, new) = self.groups.of(exact)?;
        if new {
            *spare -= s.len();
            push(&mut self.list, Name { text: put_name(text, s)?, artist: NONE })?;
        } else if s.len() > name.len() && self.list[n as usize].text.read(text).is_empty() {
            // the files before this one did not know how it is read
            *spare -= s.len();
            self.list[n as usize].text = put_name(text, s)?;
        }
        Ok(n)
    }
}

/// Things to be sorted by name.
#[derive(Default)]
struct ByName {
    keys: Vec<u8>,
    at: Vec<u32>,
    sort: Option<Sort<u32>>,
}
impl ByName {
    /// Room for `n` names with `bytes` letters, so that a megabyte need not be moved whenever it grows.
    fn room(n: usize, bytes: usize) -> Res<ByName> {
        Ok(ByName { keys: room(bytes + bytes / 3 + 2 * n)?, at: room(n)?, sort: None })
    }
    /// `read`: how the name is read, if that is known
    fn add(&mut self, order: &Order, name: &str, read: &str) -> Res<i32> {
        let name = if order.by_reading(name, read) { read } else { name };
        // what is behind that decides nothing but equal beginnings, and `tie` can do that
        let name = &name[..name.floor_char_boundary(255)];
        let longest = 4 * name.len() + 2;
        if self.keys.capacity() - self.keys.len() < longest {
            // seldom: letters that are longer in a key. Not twice as much as usual, that may be more than there is
            self.keys.try_reserve_exact(longest + self.keys.len() / 8 + 1024).map_err(|_| Error::NoMemory)?;
        }
        push(&mut self.at, self.keys.len() as u32)?;
        order.key(name, &mut self.keys);
        Ok(1_000 + 250 * name.len() as i32)
    }
    fn key(&self, i: u32) -> &[u8] {
        let end = self.at.get(i as usize + 1).map_or(self.keys.len(), |&e| e as usize);
        &self.keys[self.at[i as usize] as usize..end]
    }
    /// Where the shelves of list `list` begin in this order. A key begins with its shelf.
    fn shelves(&self, list: u8, order: &[u32], out: &mut Vec<Shelf>) -> Res<()> {
        let mut row = 0;
        while let Some(&i) = order.get(row) {
            let shelf = self.key(i)[0];
            push(out, Shelf { row: row as u16, shelf, list })?;
            row += order[row..].partition_point(|&i| self.key(i)[0] <= shelf);
        }
        Ok(())
    }
    /// The numbers of the names in their order, when it is done. `first` and `tie` decide before and after the names.
    fn sort(
        &mut self,
        first: impl Fn(u32, u32) -> Ordering,
        tie: impl Fn(u32, u32) -> Ordering,
    ) -> Res<Option<Vec<u32>>> {
        let mut sort = match self.sort.take() {
            Some(s) => s,
            None => {
                let mut all = room(self.at.len())?;
                all.extend(0..self.at.len() as u32);
                Sort::new(all)?
            }
        };
        let done = sort
            .step(64, |&a, &b| first(a, b).then_with(|| self.key(a).cmp(self.key(b))).then_with(|| tie(a, b)).is_lt());
        if done.is_none() {
            self.sort = Some(sort);
        }
        Ok(done)
    }
}

/// Stands for `Various Artists` among the numbers of artists.
const VARIOUS: u16 = NONE - 1;
/// Two files whose lengths differ by less, in milliseconds, may hold the same song: every format has a different edge.
const ALIKE: u32 = 100;
/// So many songs with the same title are compared with each other.
const TITLES: usize = 12;

/// What a name is worth when it is compared.
#[derive(Clone, Copy, Default)]
struct Worth {
    /// 0: `Various Artists`
    artist: u64,
    /// The same without `(Disc 2)`; 0 if nothing is left
    album: u64,
    len: u16,
    disc: u8,
}
/// The folder that gives an album without a name its name
#[derive(Clone, Copy, Default)]
struct Home {
    key: u64,
    name: Str,
    disc: u8,
}
/// Songs with the same album name in the same folder
#[derive(Clone, Copy)]
struct Neighbours {
    /// Their album artist, the first one that comes up
    by: u16,
    /// There is a second one
    split: bool,
    artist: u16,
    artists: u16,
    songs: u16,
    collide: bool,
    compilation: bool,
}

/// Things that are looked up by a key while songs are put together
#[derive(Default)]
struct Known {
    artists: Groups,
    albums: Groups,
    genres: Groups,
    neighbours: Groups,
    /// Which artists are among the neighbours
    members: Groups,
    /// Track numbers among the neighbours, and who had them first
    tracks: Groups,
    track_of: Vec<u16>,
}

/// The library while it grows. Songs may be read meanwhile (`Scan::beside`): how many there are and what their files are called
/// stays, all else about them is taken at the moment when they are written.
#[derive(Default)]
pub struct Build {
    lib: Library,
    order: Arc<Order>,
    /// The place in `STAGES`, and the next thing to be done there
    stage: usize,
    at: usize,
    /// Room for so many bytes of titles and names that come up meanwhile
    late: usize,
    names: Names,
    kinds: Names,
    /// Songs of each spelling of a genre, and the spelling of each genre that most have
    votes: Vec<u32>,
    best: Vec<u16>,
    /// Bytes that titles and names may still take
    spare: usize,
    by_name: ByName,
    pairs: Option<Sort<u64>>,
    list: Vec<u64>,
    by_mark: Option<Sort<u32>>,
    /// Songs to be written: number in the old library, or behind that in the found ones
    from: Vec<u32>,
    sorted: Vec<u32>,
    /// Bytes of their text, and of their titles alone
    text: usize,
    titles: usize,
    /// New numbers for folders as found, names of the old library, names as found, artists and albums as they came up
    dirs: Vec<u16>,
    old_names: Vec<u16>,
    new_names: Vec<u16>,
    new_artists: Vec<u16>,
    new_albums: Vec<u16>,
    homes: Vec<Home>,
    worth: Vec<Worth>,
    known: Known,
    neighbours: Vec<Neighbours>,
    group_of: Vec<u16>,
    /// How many songs of a folder are nothing but sounds, `NONE`: all, it belongs to a game
    sounds: Vec<u16>,
    /// Folders with a song that says something about itself
    told: Vec<bool>,
    /// The album in which a better file with the same song is, `NONE` if there is no better one
    twins: Vec<u16>,
    buf: String,
    finish: Finish,
}
/// Does one small thing and says what it cost.
type Work = fn(&mut Build, &Library, &Found) -> Res<i32>;
/// Each one needs what those before it have made.
const STAGES: [Work; 32] = [
    Build::folder_names,
    Build::folders,
    Build::homes,
    Build::beside,
    Build::file_names,
    Build::sort_songs,
    Build::write_songs,
    Build::weigh_names,
    Build::meet_neighbours,
    Build::join_albums,
    Build::artist_names,
    Build::sort_artists,
    Build::album_names,
    Build::sort_albums,
    Build::number_songs,
    Build::titles,
    Build::sort_titles,
    Build::find_twins,
    Build::drop_copies,
    Build::album_places,
    Build::sort_pairs,
    Build::album_songs,
    Build::artist_places,
    Build::sort_pairs,
    Build::artist_songs,
    Build::genre_names,
    Build::genre_keys,
    Build::sort_genres,
    Build::genre_places,
    Build::sort_pairs,
    Build::genre_songs,
    Build::finish,
];

fn mix(a: u64, b: u64) -> u64 {
    b.to_le_bytes().iter().fold(a, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
fn or(a: u16, b: u16) -> u16 {
    if a != NONE {
        a
    } else {
        b
    }
}
/// Films by the name of the file, folders after that: small letters like large ones, and `2` before `10`.
pub(crate) fn film_order(a: &str, b: &str) -> Ordering {
    let name = |p: &str| {
        let from = p.rfind('/').map_or(0, |i| i + 1);
        from..p.rfind('.').filter(|&i| i > from).unwrap_or(p.len())
    };
    let (mut x, mut y) = (a[name(a)].chars().peekable(), b[name(b)].chars().peekable());
    let number = |i: &mut core::iter::Peekable<core::str::Chars>| {
        let mut n = 0u64;
        while let Some(d) = i.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(d as u64);
            i.next();
        }
        n
    };
    loop {
        let digits = |i: &mut core::iter::Peekable<core::str::Chars>| i.peek().is_some_and(char::is_ascii_digit);
        let order = if digits(&mut x) && digits(&mut y) {
            number(&mut x).cmp(&number(&mut y))
        } else {
            match (x.next(), y.next()) {
                (None, None) => return a.cmp(b),
                (c, d) => c.map(|c| c.to_ascii_lowercase()).cmp(&d.map(|d| d.to_ascii_lowercase())),
            }
        };
        if order.is_ne() {
            return order;
        }
    }
}
fn no_order(_: u32, _: u32) -> Ordering {
    Ordering::Equal
}
/// Puts `v` into this order. Answers the new number of each.
fn arrange<T: Copy>(v: &mut Vec<T>, order: &[u32]) -> Res<Vec<u16>> {
    let (mut new, mut numbers) = (room(v.len())?, filled(v.len(), 0)?);
    for (i, &old) in order.iter().enumerate() {
        new.push(v[old as usize]);
        numbers[old as usize] = i as u16;
    }
    *v = new;
    Ok(numbers)
}
/// A song that will be in the new library: its record, its folder as found, its text.
fn source<'a>(old: &'a Library, found: &'a Found, i: u32) -> (&'a Rec, u16, &'a str) {
    match (i as usize).checked_sub(old.len()) {
        None => (&old.songs[i as usize], found.place[i as usize], &old.text),
        Some(i) => (&found.songs[i], found.songs[i].folder, &found.text),
    }
}

impl Build {
    pub fn new(order: Arc<Order>) -> Box<Build> {
        Box::new(Build { order, ..Build::default() })
    }
    /// While songs are being read
    pub fn meanwhile(order: Arc<Order>) -> Box<Build> {
        Box::new(Build { late: 32 << 10, order, ..Build::default() })
    }
    /// A few milliseconds of work. The library when it is complete.
    pub fn step(&mut self, old: &Library, found: &Found) -> Res<Option<Library>> {
        let mut left = STEP;
        while left > 0 {
            let Some(work) = STAGES.get(self.stage) else { return Ok(Some(mem::take(&mut self.lib))) };
            left -= work(self, old, found)?.max(20);
        }
        #[cfg(test)]
        crate::tests::note(STEP - left);
        Ok(None)
    }
    /// The next one of `n` things. When there is none, this stage is over.
    fn next(&mut self, n: usize) -> Option<usize> {
        if self.at < n {
            self.at += 1;
            return Some(self.at - 1);
        }
        self.done();
        None
    }
    fn done(&mut self) {
        (self.at, self.stage) = (0, self.stage + 1);
    }

    fn folder_names(&mut self, _: &Library, found: &Found) -> Res<i32> {
        let Some(i) = self.next(found.dirs.len()) else { return Ok(0) };
        self.by_name.add(&self.order, found.dirs[i].name.of(&found.text), "")
    }
    fn folders(&mut self, _: &Library, found: &Found) -> Res<i32> {
        let name = |i: u32| found.dirs[i as usize].name.of(&found.text);
        let Some(order) = self.by_name.sort(no_order, |a, b| name(a).cmp(name(b)))? else { return Ok(64 * COMPARE) };
        self.number_folders(found, &order)?;
        let how = (REVISION as u16) << 8 | self.order.number() as u16;
        push(&mut self.lib.shelves, Shelf { row: how, shelf: 0, list: ORDER })?;
        self.by_name = ByName::default();
        self.done();
        Ok(500 * order.len() as i32)
    }
    /// Numbers the folders that have songs in them: each one, then what is inside it, by name.
    fn number_folders(&mut self, found: &Found, order: &[u32]) -> Res<()> {
        let (below, n) = (found.below()?, found.dirs.len());
        // the folders inside folder `i` will be `kids[start[i]..start[i + 1]]`
        let mut start = filled(n + 1, 0u16)?;
        for (dir, _) in found.dirs.iter().zip(&below).skip(1).filter(|(_, &b)| b > 0) {
            start[dir.parent as usize + 1] += 1;
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut kids = filled(start[n] as usize, 0u16)?;
        let mut next = start.clone();
        for &i in order.iter().filter(|&&i| i > 0 && below[i as usize] > 0) {
            let next = &mut next[found.dirs[i as usize].parent as usize];
            kids[*next as usize] = i as u16;
            *next += 1;
        }
        let kids_of = |i: u16| &kids[start[i as usize] as usize..start[i as usize + 1] as usize];

        let mut top = 0;
        while let (0, &[only]) = (found.dirs[top as usize].songs, kids_of(top)) {
            top = only;
        }
        let lib = &mut self.lib;
        self.dirs = filled(n, NONE)?;
        let (mut todo, mut was, mut first) = (room(n)?, room(n)?, 0);
        // a card without music has no folders either, as in `Library::empty`
        if below[0] > 0 {
            todo.push(top);
        }
        while let Some(i) = todo.pop() {
            let seen = &found.dirs[i as usize];
            let (parent, path) = if i == top {
                (0, put(&mut lib.text, &found.path(top))?)
            } else {
                let parent = self.dirs[seen.parent as usize];
                let above = lib.dirs[parent as usize].path;
                self.buf.clear();
                self.buf.push_str(above.of(&lib.text).trim_end_matches('/'));
                self.buf.push('/');
                self.buf.push_str(seen.name.of(&found.text));
                (parent, put(&mut lib.text, &self.buf)?)
            };
            self.dirs[i as usize] = lib.dirs.len() as u16;
            let (here, below) = (seen.songs, below[i as usize]);
            push(
                &mut lib.dirs,
                Dir {
                    path,
                    parent,
                    kids: [0; 2],
                    first,
                    here,
                    below,
                    sheets: if here == 0 { [0; 2] } else { seen.sheets },
                },
            )?;
            first += seen.songs;
            was.push(i);
            todo.extend(kids_of(i).iter().rev());
        }
        for (dir, &i) in lib.dirs.iter_mut().zip(&was) {
            dir.kids = [lib.kids.len() as u16, kids_of(i).len() as u16];
            for &kid in kids_of(i) {
                push(&mut lib.kids, self.dirs[kid as usize] as u32)?;
            }
        }
        self.spare = MAX_TEXT.saturating_sub(found.must + lib.text.len());
        lib.beside = found.beside(&below);
        lib.with_usf = found.with_usf;
        for f in &found.films {
            let path = put(&mut lib.text, f.path.of(&found.text))?;
            push(&mut lib.films, Film::new(path, f.size()))?;
        }
        let text = &lib.text;
        let order = |f: &Film| crate::hidden_input(f.path.of(text));
        lib.films.sort_unstable_by(|a, b| {
            order(a).cmp(&order(b)).then_with(|| film_order(a.path.of(text), b.path.of(text)))
        });
        lib.real = lib.films.partition_point(|f| !order(f));
        Ok(())
    }
    fn homes(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.dirs.len()) else { return Ok(0) };
        let path = self.lib.dirs[i].path;
        push(&mut self.homes, home(&mut self.lib.text, path)?)?;
        Ok(1_000 + 30 * path.len as i32)
    }
    fn beside(&mut self, _: &Library, found: &Found) -> Res<i32> {
        let lib = &mut self.lib;
        let Some(&Side { name, folder }) = found.sides.get(self.at) else {
            lib.sides.sort_unstable_by_key(|s| (s.folder, s.name.at()));
            self.done();
            return Ok(500 * found.sides.len() as i32);
        };
        self.at += 1;
        self.buf.clear();
        let folder = if folder & LIST != 0 {
            self.buf.push_str(found.path(folder & !LIST).trim_end_matches('/'));
            self.buf.push('/');
            NONE
        } else if self.dirs[folder as usize] != NONE {
            self.dirs[folder as usize]
        } else {
            return Ok(20);
        };
        self.buf.push_str(name.of(&found.text));
        if self.buf.len() <= self.spare {
            self.spare -= self.buf.len();
            push(&mut lib.sides, Side { name: put(&mut lib.text, &self.buf)?, folder })?;
        }
        Ok(500)
    }
    fn file_names(&mut self, old: &Library, found: &Found) -> Res<i32> {
        if self.at == 0 {
            self.by_name = ByName::room(old.len() + found.songs.len(), found.must)?;
        }
        let Some(i) = self.next(old.len() + found.songs.len()) else { return self.reserve(old, found) };
        if found.place.get(i) == Some(&NONE) {
            return Ok(20);
        }
        let (r, _, text) = source(old, found, i as u32);
        push(&mut self.from, i as u32)?;
        self.text += r.file.len as usize + if r.title.inside(r.file) { 0 } else { r.title.whole(text).len() };
        self.by_name.add(&self.order, r.file.of(text), "")
    }
    /// Memory for all songs at once
    fn reserve(&mut self, old: &Library, found: &Found) -> Res<i32> {
        let of_old = old.names.iter().chain(&old.kinds).map(|n| n.text.whole(&old.text));
        let of_new = found.names.list.iter().chain(&found.kinds.list).map(|n| n.text.whole(&found.text));
        let names = of_old.chain(of_new).map(str::len).sum::<usize>();
        self.lib.text.try_reserve_exact(self.text + names + self.late).map_err(|_| Error::NoMemory)?;
        self.lib.songs = room(self.from.len())?;
        self.group_of = room(self.from.len())?;
        self.sounds = filled(self.lib.dirs.len(), 0)?;
        self.told = filled(self.lib.dirs.len(), false)?;
        self.old_names = filled(old.names.len(), NONE)?;
        self.new_names = filled(found.names.list.len(), NONE)?;
        Ok(10 * (old.names.len() + found.names.list.len()) as i32)
    }
    /// The order in which songs get their numbers: by folder, by file name. Those of one file stay as they are.
    fn sort_songs(&mut self, old: &Library, found: &Found) -> Res<i32> {
        let (from, dirs) = (&self.from, &self.dirs);
        let folder = |i: u32| dirs[source(old, found, from[i as usize]).1 as usize];
        let file = |i: u32| {
            let (r, _, text) = source(old, found, from[i as usize]);
            r.file.of(text)
        };
        if let Some(order) = self.by_name.sort(|a, b| folder(a).cmp(&folder(b)), |a, b| file(a).cmp(file(b)))? {
            (self.sorted, self.by_name) = (order, ByName::default());
            self.done();
        }
        Ok(64 * COMPARE)
    }
    fn write_songs(&mut self, old: &Library, found: &Found) -> Res<i32> {
        let Some(i) = self.next(self.sorted.len()) else {
            self.lib.names = mem::take(&mut self.names).list;
            self.lib.kinds = mem::take(&mut self.kinds).list;
            (self.from, self.sorted, self.old_names, self.new_names) = Default::default();
            self.worth = room(self.lib.names.len())?;
            self.games()?;
            return Ok(20 * self.lib.dirs.len() as i32);
        };
        let i = self.from[self.sorted[i] as usize];
        let (r, folder, text) = source(old, found, i);
        let is_old = (i as usize) < old.len();
        let mut new = Rec { folder: self.dirs[folder as usize], ..*r };
        let (genre, kinds, from) = match found.asked.get(i as usize).filter(|a| is_old && a[0] != ASK) {
            None if is_old => (r.genre, &old.kinds, &old.text),
            None => (r.genre, &found.kinds.list, &found.text),
            Some(&asked) => (asked, &found.kinds.list, &found.text),
        };
        for (new, n) in new.genre.iter_mut().zip(genre) {
            *new = match kinds.get(n as usize) {
                Some(kind) => self.kinds.add(&mut self.lib.text, &mut self.spare, kind.text.of(from))?,
                None => n,
            };
        }
        let (list, numbers) =
            if is_old { (&old.names, &mut self.old_names) } else { (&found.names.list, &mut self.new_names) };
        let mut name = |n: u16| -> Res<u16> {
            while numbers.len() <= n as usize && (n as usize) < list.len() {
                push(numbers, NONE)?;
            }
            let Some(number) = numbers.get_mut(n as usize) else { return Ok(NONE) };
            if *number == NONE {
                *number = self.names.add(&mut self.lib.text, &mut self.spare, list[n as usize].text.whole(text))?;
            }
            Ok(*number)
        };
        new.artist = name(r.artist)?;
        new.album_name = name(r.album_name)?;
        new.album_artist = name(r.album_artist)?;
        new.file = put(&mut self.lib.text, r.file.of(text))?;
        new.title = if r.title.inside(r.file) {
            let from = r.title.at() - r.file.at();
            new.file.part(from, from + r.title.len as usize)
        } else if r.title.whole(text).len() <= self.spare {
            self.spare -= r.title.whole(text).len();
            put_name(&mut self.lib.text, r.title.whole(text))?
        } else {
            new.file
        };
        self.titles += new.title.len as usize;
        self.sounds[new.folder as usize] += (r.flags & SOUND != 0) as u16;
        let told = new.artist != NONE || new.album_name != NONE || !r.title.inside(r.file);
        self.told[new.folder as usize] |= told;
        self.lib.songs.push(new);
        Ok(1000)
    }

    fn weigh_names(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.names.len()) else { return Ok(0) };
        let name = self.lib.names[i].text.of(&self.lib.text);
        let mut key = |s: &str| key(s, &mut self.buf);
        let artist = if is_various(name) { 0 } else { key(name) };
        let (album, len, disc) = match disc(name) {
            None => (key(name), name.len(), 0),
            Some((0, disc)) => (0, 0, disc),
            Some((len, disc)) => (key(&name[..len]), len, disc),
        };
        self.worth.push(Worth { artist, album, len: len as u16, disc });
        Ok(2 * fold_cost(name.len()))
    }
    /// Folders at the top of the card that hold mostly sounds, and no song that says what it is, belong to games: the
    /// music between the sounds is theirs too.
    fn games(&mut self) -> Res<()> {
        let dirs = &self.lib.dirs;
        // for each folder the one at the top that it is in; what lies in none has itself
        let mut top: Vec<u16> = room(dirs.len())?;
        let mut sounds = filled(dirs.len(), 0u16)?;
        for (i, d) in dirs.iter().enumerate() {
            let at_top = i == 0 || d.parent == 0 && dirs[0].path.len == 1;
            let t = if at_top { i } else { top[d.parent as usize] as usize };
            top.push(t as u16);
            sounds[t] += self.sounds[i];
            self.told[t] |= self.told[i];
        }
        for (i, &t) in top.iter().enumerate() {
            let (t, n) = (t as usize, dirs[t as usize].below);
            if dirs[t].path.len > 1 && 2 * sounds[t] > n && !self.told[t] {
                self.sounds[i] = NONE;
            }
        }
        Ok(())
    }
    /// Is it a sound of a game, among others of its kind?
    fn is_sound(&self, r: &Rec) -> bool {
        let n = self.sounds[r.folder as usize];
        if n == NONE {
            let name = r.file.of(&self.lib.text);
            return !name.rsplit_once('.').is_some_and(|(_, ext)| ft_media::short_track(ext));
        }
        r.flags & SOUND != 0 && 2 * n > self.lib.dirs[r.folder as usize].here
    }
    /// Does this name say `Various Artists`?
    fn is_nobody(&self, name: u16) -> bool {
        self.worth.get(name as usize).is_some_and(|w| w.artist == 0)
    }
    /// The artist of a song and that of its album, which may be `VARIOUS`
    fn both(&mut self, r: &Rec) -> Res<(u16, u16)> {
        let various = self.is_nobody(r.album_artist) || r.album_artist == NONE && self.is_nobody(r.artist);
        Ok((self.artist(r.artist)?, if various { VARIOUS } else { self.artist(r.album_artist)? }))
    }
    /// The artist of a name
    fn artist(&mut self, name: u16) -> Res<u16> {
        let Some(n) = self.lib.names.get_mut(name as usize) else { return Ok(NONE) };
        if n.artist == NONE {
            let key = self.worth[name as usize].artist;
            if key == 0 {
                return Ok(NONE);
            }
            let (artist, new) = self.known.artists.of(key)?;
            if new {
                push(&mut self.lib.artists, Art { mark: halves(key), name: n.text, ..Art::default() })?;
            }
            n.artist = artist;
        }
        Ok(n.artist)
    }
    fn album_worth(&self, r: &Rec) -> Worth {
        self.worth.get(r.album_name as usize).copied().unwrap_or_default()
    }
    fn disc(&self, r: &Rec) -> u8 {
        // many files of a second disc say that they are from the first one
        let told = [r.disc.saturating_sub(1), self.album_worth(r).disc, self.homes[r.folder as usize].disc];
        match told {
            [0, 0, 0] => r.disc,
            [0, 0, folder] => folder,
            [0, album, _] => album,
            _ => r.disc,
        }
    }
    /// Gets to know the neighbours of a song.
    fn meet_neighbours(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.len()) else { return Ok(0) };
        let r = self.lib.songs[i];
        let (artist, by) = self.both(&r)?;
        let album = self.album_worth(&r).album;
        if album == 0 {
            self.group_of.push(NONE);
            return Ok(500);
        }
        let known = &mut self.known;
        let (group, new) = known.neighbours.of(mix(self.homes[r.folder as usize].key, album))?;
        self.group_of.push(group);
        if new {
            let first =
                Neighbours { by, split: false, artist, artists: 0, songs: 0, collide: false, compilation: false };
            push(&mut self.neighbours, first)?;
        }
        let track = (group as u64) << 32 | (self.disc(&r) as u64) << 16 | r.track as u64;
        let (known, all) = (&mut self.known, &mut self.neighbours[group as usize]);
        all.songs += 1;
        all.compilation |= r.flags & COMPILATION != 0;
        all.by = or(all.by, by);
        all.split |= by != NONE && all.by != by;
        if artist != NONE {
            all.artist = or(all.artist, artist);
            all.artists += known.members.of((group as u64) << 16 | artist as u64)?.1 as u16;
            if r.track > 0 {
                let (track, new) = known.tracks.of(track)?;
                if new {
                    push(&mut known.track_of, artist)?;
                }
                all.collide |= known.track_of[track as usize] != artist;
            }
        }
        Ok(1500)
    }
    /// Puts a song into its album.
    fn join_albums(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.len()) else {
            (self.known, self.neighbours, self.group_of) = Default::default();
            (self.worth, self.homes) = Default::default();
            return Ok(0);
        };
        let r = self.lib.songs[i];
        if self.is_sound(&r) {
            self.lib.songs[i] = Rec { album: NONE, performer: NONE, ..r };
            return Ok(200);
        }
        let (artist, by) = self.both(&r)?;
        let home = self.homes[r.folder as usize];
        let (mut performer, name, key) = match self.neighbours.get(self.group_of[i] as usize) {
            None => (or(by, artist), home.name, mix(home.key, 1)),
            Some(all) => {
                let album = self.album_worth(&r);
                let name = self.lib.names[r.album_name as usize].text.part(0, album.len as usize);
                let agreed = match all {
                    Neighbours { by, split: false, .. } if *by != NONE => *by,
                    Neighbours { artist, artists: 0 | 1, .. } => *artist,
                    _ => NONE,
                };
                let same_name_only = all.collide && !all.compilation && 2 * all.artists <= all.songs;
                let owner = or(or(by, agreed), if same_name_only { artist } else { NONE });
                match self.lib.artists.get(owner as usize) {
                    _ if owner == VARIOUS => (artist, name, mix(album.album, VARIOUS as u64)),
                    Some(a) => (owner, name, mix(album.album, whole(a.mark))),
                    None => (artist, name, mix(mix(album.album, home.key), 2)),
                }
            }
        };
        if performer >= VARIOUS {
            let (nobody, new) = self.known.artists.of(FNV)?;
            if new {
                push(&mut self.lib.artists, Art { mark: halves(FNV), ..Art::default() })?;
            }
            performer = nobody;
        }
        let (album, new) = self.known.albums.of(key)?;
        if new {
            push(&mut self.lib.albums, Alb { mark: halves(key), name, performer, ..Alb::default() })?;
        }
        let a = &mut self.lib.albums[album as usize];
        a.ms = a.ms.saturating_add(r.ms);
        a.year = a.year.max(r.year);
        if a.performer != performer {
            a.performer = NONE;
        }
        let mut new = Rec { album, performer, disc: self.disc(&r), ..r };
        if self.is_nobody(r.artist) {
            // that is about the album, and says nothing about the song
            (new.artist, new.album_artist) = (NONE, or(r.album_artist, r.artist));
        }
        self.lib.songs[i] = new;
        Ok(1000)
    }

    fn artist_names(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.artists.len()) else { return Ok(0) };
        let name = self.lib.artists[i].name;
        self.by_name.add(&self.order, name.of(&self.lib.text), name.read(&self.lib.text))
    }
    fn sort_artists(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let lib = &mut self.lib;
        let name = |i: u32| lib.artists[i as usize].name.of(&lib.text);
        let nobody_last = |a, b| name(a).is_empty().cmp(&name(b).is_empty());
        let order = self.by_name.sort(nobody_last, |a, b| name(a).cmp(name(b)))?;
        let Some(order) = order else { return Ok(64 * COMPARE) };
        self.by_name.shelves(Sorted::Artists as u8, &order, &mut lib.shelves)?;
        self.new_artists = arrange(&mut lib.artists, &order)?;
        let named = lib.names.iter_mut().map(|n| &mut n.artist).chain(lib.albums.iter_mut().map(|a| &mut a.performer));
        for artist in named.filter(|a| **a != NONE) {
            *artist = self.new_artists[*artist as usize];
        }
        let cost = 50 * (lib.artists.len() + lib.names.len() + lib.albums.len());
        self.by_name = ByName::default();
        self.done();
        Ok(cost as i32)
    }
    fn album_names(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.albums.len()) else { return Ok(0) };
        let name = self.lib.albums[i].name;
        self.by_name.add(&self.order, name.of(&self.lib.text), name.read(&self.lib.text))
    }
    fn sort_albums(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let lib = &mut self.lib;
        let rest = |i: u32| {
            let a = &lib.albums[i as usize];
            (a.performer, a.year, whole(a.mark))
        };
        let order = self.by_name.sort(no_order, |a, b| rest(a).cmp(&rest(b)))?;
        let Some(order) = order else { return Ok(64 * COMPARE) };
        self.by_name.shelves(Sorted::Albums as u8, &order, &mut lib.shelves)?;
        self.new_albums = arrange(&mut lib.albums, &order)?;
        self.by_name = ByName::default();
        self.done();
        Ok(100 * order.len() as i32)
    }

    /// The numbers of albums and artists as they are now
    fn number_songs(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.len()) else { return Ok(0) };
        let r = &mut self.lib.songs[i];
        if r.album != NONE {
            r.album = self.new_albums[r.album as usize];
            r.performer = self.new_artists[r.performer as usize];
        }
        Ok(100)
    }
    /// Every song with its album, disc, track and number in one number, to be sorted
    fn album_places(&mut self, _: &Library, _: &Found) -> Res<i32> {
        if self.at == 0 {
            self.list = room(self.lib.len())?;
        }
        let Some(i) = self.next(self.lib.len()) else { return Ok(0) };
        let r = &self.lib.songs[i];
        if r.album == NONE || self.twins[i] == r.album {
            return Ok(50);
        }
        // songs without a number come after the others
        let track = if r.track == 0 { u16::MAX } else { r.track };
        self.list.push((r.album as u64) << 40 | (r.disc.max(1) as u64) << 32 | (track as u64) << 16 | i as u64);
        Ok(200)
    }
    fn sort_pairs(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let mut sort = match self.pairs.take() {
            Some(s) => s,
            None => Sort::new(mem::take(&mut self.list))?,
        };
        match sort.step(64, |a, b| a < b) {
            Some(list) => {
                self.list = list;
                self.done();
            }
            None => self.pairs = Some(sort),
        }
        Ok(64 * COMPARE / 2)
    }
    fn album_songs(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.list.len()) else {
            self.list = room(2 * self.lib.album_songs.len())?;
            return Ok(0);
        };
        let a = &mut self.lib.albums[(self.list[i] >> 40) as usize];
        if a.songs[1] == 0 {
            a.songs[0] = i as u16;
        }
        a.songs[1] += 1;
        push(&mut self.lib.album_songs, self.list[i] as u16 as u32)?;
        Ok(200)
    }
    /// The same for artists: year, album, place in `album_songs`. A song belongs to the artist of its album and to its own.
    fn artist_places(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.album_songs.len()) else { return Ok(0) };
        let lib = &self.lib;
        let r = &lib.songs[lib.album_songs[i] as usize];
        let year = match lib.albums[r.album as usize].year {
            0 => 0xFFF,
            y => y.min(0xFFE),
        };
        let place = (year as u64) << 32 | (r.album as u64) << 16 | i as u64;
        self.list.push((r.performer as u64) << 44 | place);
        let own = lib.name(r.artist).1;
        if own != NONE && own != r.performer {
            self.list.push((own as u64) << 44 | place);
        }
        Ok(300)
    }
    fn artist_songs(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.list.len()) else {
            self.list = Vec::new();
            return Ok(0);
        };
        let (lib, place) = (&mut self.lib, self.list[i]);
        let (a, album) = (&mut lib.artists[(place >> 44) as usize], (place >> 16) as u16 as u32);
        let first = a.albums[1] == 0;
        if first {
            (a.songs[0], a.albums[0]) = (lib.artist_songs.len() as u16, lib.artist_albums.len() as u16);
        }
        if first || lib.artist_albums.last() != Some(&album) {
            a.albums[1] += 1;
            push(&mut lib.artist_albums, album)?;
        }
        let song = lib.album_songs[place as u16 as usize];
        // the better one is under the same artist, or not under the one of this album
        let (twin, r) = (self.twins[song as usize], &lib.songs[song as usize]);
        let own = lib.names.get(r.artist as usize).map_or(NONE, |n| n.artist) as u64;
        let there = |album: u16| own == place >> 44 || lib.albums[album as usize].performer as u64 == place >> 44;
        if twin == NONE || !there(twin) {
            a.songs[1] += 1;
            push(&mut lib.artist_songs, song)?;
        }
        Ok(250)
    }

    /// The genre of each spelling, and the spelling that most songs have
    fn genre_names(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let (kinds, songs) = (self.lib.kinds.len(), self.lib.songs.len());
        if self.at == 0 && self.votes.len() < kinds {
            self.votes = filled(kinds, 0)?;
            for n in self.lib.songs.iter().filter(|r| r.album != NONE).flat_map(|r| r.genre) {
                self.votes.get_mut(n as usize).into_iter().for_each(|v| *v += 1);
            }
            return Ok(50 * songs as i32);
        }
        let Some(i) = self.next(kinds) else {
            if self.lib.songs.iter().any(|r| r.genre == [NONE; 2] && r.album != NONE) {
                push(&mut self.lib.genres, Art { mark: halves(FNV), ..Art::default() })?;
            }
            (self.votes, self.best, self.known) = Default::default();
            return Ok(20 * songs as i32);
        };
        if self.votes[i] == 0 {
            return Ok(20);
        }
        let name = self.lib.kinds[i].text;
        let key = key(name.of(&self.lib.text), &mut self.buf);
        let (genre, new) = self.known.genres.of(key)?;
        if new {
            push(&mut self.lib.genres, Art { mark: halves(key), name, ..Art::default() })?;
            push(&mut self.best, i as u16)?;
        }
        self.lib.kinds[i].artist = genre;
        let best = &mut self.best[genre as usize];
        if self.votes[i] > self.votes[*best as usize] {
            *best = i as u16;
            self.lib.genres[genre as usize].name = name;
        }
        Ok(500 + fold_cost(name.len as usize))
    }
    fn genre_keys(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.genres.len()) else { return Ok(0) };
        let name = self.lib.genres[i].name;
        self.by_name.add(&self.order, name.of(&self.lib.text), name.read(&self.lib.text))
    }
    fn sort_genres(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let lib = &mut self.lib;
        let name = |i: u32| lib.genres[i as usize].name.of(&lib.text);
        let nobody_last = |a, b| name(a).is_empty().cmp(&name(b).is_empty());
        let Some(order) = self.by_name.sort(nobody_last, |a, b| name(a).cmp(name(b)))? else { return Ok(64 * COMPARE) };
        self.by_name.shelves(Sorted::Genres as u8, &order, &mut lib.shelves)?;
        let new = arrange(&mut lib.genres, &order)?;
        for kind in lib.kinds.iter_mut().filter(|k| k.artist != NONE) {
            kind.artist = new[kind.artist as usize];
        }
        self.by_name = ByName::default();
        self.list = room(2 * lib.album_songs.len())?;
        let cost = 50 * (lib.genres.len() + lib.kinds.len());
        self.done();
        Ok(cost as i32)
    }
    /// For every song of an album its genres, each with the place in `album_songs`
    fn genre_places(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.lib.album_songs.len()) else { return Ok(0) };
        let r = &self.lib.songs[self.lib.album_songs[i] as usize];
        let genres = self.lib.genres_of(r).into_iter().filter(|&g| g != NONE);
        self.list.extend(genres.map(|g| (g as u64) << 16 | i as u64));
        Ok(200)
    }
    fn genre_songs(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let Some(i) = self.next(self.list.len()) else {
            (self.list, self.twins) = Default::default();
            return Ok(0);
        };
        let (lib, place) = (&mut self.lib, self.list[i]);
        let genre = (place >> 16) as u16;
        let song = lib.album_songs[place as u16 as usize];
        let album = lib.songs[song as usize].album;
        // the better one may say something else about itself
        let twin = lib.albums.get(self.twins[song as usize] as usize).map_or([0; 2], |a| a.songs);
        let better = crate::piece(&lib.album_songs, twin).iter();
        let there =
            better.clone().any(|&b| lib.genres_of(&lib.songs[b as usize]).contains(&genre) && same(lib, song, b));
        let g = &mut lib.genres[genre as usize];
        let first = g.albums[1] == 0;
        if first {
            (g.songs[0], g.albums[0]) = (lib.genre_songs.len() as u16, lib.genre_albums.len() as u16);
        }
        if first || lib.genre_albums.last() != Some(&(album as u32)) {
            g.albums[1] += 1;
            push(&mut lib.genre_albums, album as u32)?;
        }
        if !there {
            g.songs[1] += 1;
            push(&mut lib.genre_songs, song)?;
        }
        Ok(250 + 100 * twin[1] as i32)
    }

    fn titles(&mut self, _: &Library, _: &Found) -> Res<i32> {
        if self.at == 0 {
            self.by_name = ByName::room(self.lib.len(), self.titles)?;
        }
        let Some(i) = self.next(self.lib.len()) else { return Ok(0) };
        let name = self.lib.songs[i].title;
        self.by_name.add(&self.order, name.of(&self.lib.text), name.read(&self.lib.text))
    }
    fn sort_titles(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let songs = &self.lib.songs;
        let artist = |i: u32| songs[i as usize].performer;
        if let Some(order) = self.by_name.sort(no_order, |a, b| artist(a).cmp(&artist(b)))? {
            self.lib.by_title = order;
            self.twins = filled(self.lib.len(), NONE)?;
            self.done();
        }
        Ok(64 * COMPARE)
    }
    /// The same song in several files. They have the same title, so they stand beside each other.
    fn find_twins(&mut self, _: &Library, _: &Found) -> Res<i32> {
        let lib = &mut self.lib;
        let Some(row) = self.at.checked_add(1).filter(|&next| next < lib.by_title.len()) else {
            lib.by_title.retain(|&id| lib.songs[id as usize].album != NONE && self.twins[id as usize] == NONE);
            let by_name = mem::take(&mut self.by_name);
            by_name.shelves(Sorted::Songs as u8, &lib.by_title, &mut lib.shelves)?;
            let cost = 50 * lib.len() as i32;
            self.done();
            return Ok(cost);
        };
        self.at = row;
        let a = lib.by_title[row - 1];
        let mut cost = COMPARE;
        for &b in lib.by_title[row..].iter().take(TITLES) {
            if self.by_name.key(a) != self.by_name.key(b) {
                break;
            }
            cost += COMPARE;
            let second = |i: u32| self.twins[i as usize] == lib.songs[i as usize].album;
            if second(a) || second(b) || !same(lib, a, b) {
                continue;
            }
            let (worse, better) = if worth(lib, a) < worth(lib, b) { (a, b) } else { (b, a) };
            let (r, album) = (&lib.songs[worse as usize], lib.songs[better as usize].album);
            self.twins[worse as usize] = album;
            if r.album == album {
                lib.albums[album as usize].ms -= r.ms;
            }
        }
        Ok(cost)
    }
    /// Albums that only repeat another one of the same name become part of it.
    fn drop_copies(&mut self, _: &Library, _: &Found) -> Res<i32> {
        const UNKNOWN: u16 = NONE - 1;
        self.done();
        let lib = &mut self.lib;
        let n = lib.albums.len();
        // the only album in which all songs of an album are
        let mut other = filled(n, UNKNOWN)?;
        for (r, &twin) in lib.songs.iter().zip(&self.twins).filter(|(r, &twin)| r.album != NONE && twin != r.album) {
            let other = &mut other[r.album as usize];
            *other = if *other == UNKNOWN || *other == twin { twin } else { NONE };
        }
        let mut place: Vec<u16> = room(n)?;
        place.extend(0..n as u16);
        let end = |place: &[u16], mut i: u16| {
            while place[i as usize] != i {
                i = place[i as usize];
            }
            i
        };
        let like = |a: &Alb, b: &Alb| a.name.of(&lib.text) == b.name.of(&lib.text) && a.performer == b.performer;
        for (i, &to) in other.iter().enumerate().filter(|(_, &to)| to < UNKNOWN) {
            let to = end(&place, to);
            if to as usize != i && like(&lib.albums[i], &lib.albums[to as usize]) {
                place[i] = to;
            }
        }
        if place.iter().zip(0..).all(|(&to, i)| to == i) {
            return Ok(50 * lib.songs.len() as i32);
        }
        // where each one is among those that are left; of one that goes, how many there are before it
        let mut rows: Vec<u16> = room(n)?;
        let mut row = 0;
        for (i, &to) in place.iter().enumerate() {
            rows.push(row);
            row += (to as usize == i) as u16;
        }
        let new = |i: u16| if i == NONE { NONE } else { rows[end(&place, i) as usize] };
        for (r, twin) in lib.songs.iter_mut().zip(&mut self.twins) {
            let (album, to) = (new(r.album), new(*twin));
            if to != NONE && to == album && *twin != r.album && place[r.album as usize] == r.album {
                // of the album that stays, and the better one has come into it
                lib.albums[r.album as usize].ms -= r.ms;
            }
            (r.album, *twin) = (album, to);
        }
        let mut kept = place.iter().zip(0..).map(|(&to, i)| to == i);
        lib.albums.retain(|_| kept.next().unwrap_or(true));
        // no shelf gets empty: the one that stays has the same name
        for s in lib.shelves.iter_mut().filter(|s| s.list == Sorted::Albums as u8) {
            s.row = rows[s.row as usize];
        }
        Ok(200 * lib.songs.len() as i32)
    }
    fn finish(&mut self, _: &Library, _: &Found) -> Res<i32> {
        if self.by_mark.is_none() {
            if let Some(cost) = self.finish.portion(&mut self.lib)? {
                return Ok(cost);
            }
            let mut ids = room(self.lib.len())?;
            ids.extend_from_slice(&self.lib.ids);
            self.by_mark = Some(Sort::new(ids)?);
        }
        let (marks, sort) = (&self.lib.marks, self.by_mark.as_mut());
        if let Some(ids) = sort.and_then(|s| s.step(64, |&a, &b| marks[a as usize] < marks[b as usize])) {
            self.lib.by_mark = ids;
            self.done();
        }
        Ok(64 * COMPARE)
    }
}
/// The same for a name in other capitals or with other signs in it
fn key(name: &str, buf: &mut String) -> u64 {
    buf.clear();
    fold_into(name, buf);
    // `+` and `!!!` are names too
    mark(if buf.is_empty() { name } else { buf })
}
/// Are two files with the same title the same song?
fn same(lib: &Library, a: u32, b: u32) -> bool {
    let (a, b) = (&lib.songs[a as usize], &lib.songs[b as usize]);
    let who = |r: &Rec| lib.name(r.artist).1;
    // a file that does not know its album is a loose copy, if it knows its artist
    let loose = a.artist != NONE && (a.album_name == NONE || b.album_name == NONE);
    let elsewhere = a.disc.max(1) != b.disc.max(1) || a.track != b.track && a.track.min(b.track) > 0;
    a.album != NONE
        && (a.flags | b.flags) & BROKEN == 0
        && a.ms.min(b.ms) > 0
        && a.ms.abs_diff(b.ms) < ALIKE
        && who(a) == who(b)
        && (a.album == b.album || a.album_name == b.album_name || loose)
        // pieces of silence are all alike
        && (!elsewhere || a.ms > 30_000)
}
/// Which one of two files with the same song is the better one: nothing lost, with a picture, more in each second, with a
/// place on its album, the first.
fn worth(lib: &Library, id: u32) -> (bool, bool, u16, bool, Reverse<u32>) {
    let r = &lib.songs[id as usize];
    (r.bits > 0, r.cover[1] > 0, r.kbps, r.track > 0, Reverse(id))
}
/// The name and the key of the album that songs without an album name make in this folder.
fn home(text: &mut String, path: Str) -> Res<Home> {
    let p = path.of(text);
    let name = p.rfind('/').map_or(0, |i| i + 1);
    let (len, disc) = disc(&p[name..]).unwrap_or((p.len() - name, 0));
    // nothing left: it is the folder above that has the name
    let p = p[..name + len].trim_end_matches('/');
    let (key, name) = (mark(p), p.rfind('/').map_or(0, |i| i + 1));
    let name = if name == p.len() { put(text, "SD")? } else { path.part(name, p.len()) };
    Ok(Home { key, name, disc })
}

/// What is not kept on the card because it is made faster than it is read: comparing forms of all names, marks,
/// places in the sorted list. Also the last thing `Load` does.
#[derive(Default)]
pub struct Finish {
    at: usize,
    /// Bytes of all names that will be folded
    bytes: usize,
    /// The folder of the last song, and the mark of its path with a `/`
    folder: Option<(u16, u64)>,
    later: Option<Sort<(u64, u32)>>,
}
impl Finish {
    /// Does one small thing and says what it cost, about. `None` when all is done.
    pub fn portion(&mut self, lib: &mut Library) -> Res<Option<i32>> {
        let (songs, names) = (lib.by_title.len(), lib.albums.len() + lib.artists.len());
        let i = self.at;
        self.at += 1;
        if i == 0 {
            lib.ids = room(lib.len())?;
            lib.ids.extend(0..lib.len() as u32);
            lib.rows = filled(lib.len(), NONE)?;
            lib.marks = room(lib.len())?;
        }
        if i < songs {
            let song = lib.by_title[i] as usize;
            lib.rows[song] = i as u16;
            self.bytes += lib.songs[song].title.whole(&lib.text).len();
            return Ok(Some(100));
        }
        let i = i - songs;
        if i == 0 {
            let all = lib.albums.iter().map(|a| a.name).chain(lib.artists.iter().map(|a| a.name));
            self.bytes += all.map(|s| s.whole(&lib.text).len()).sum::<usize>();
            lib.folds.try_reserve_exact(self.bytes).map_err(|_| Error::NoMemory)?;
            lib.fold_at = room(1 + names + songs)?;
            lib.fold_at.push(0);
            // without knowing what is written on the shelves nobody can use them
            let known = lib.order().is_some();
            for s in lib.shelves.iter().filter(|s| known && s.list != ORDER) {
                push(&mut lib.heads[s.list as usize], Head { shelf: s.shelf, row: s.row as u32 })?;
            }
            return Ok(Some(30 * names as i32));
        }
        let i = i - 1;
        if i < names + songs {
            let name = if i < lib.albums.len() {
                lib.albums[i].name
            } else if i < names {
                lib.artists[i - lib.albums.len()].name
            } else {
                lib.songs[lib.by_title[i - names] as usize].title
            };
            let from = lib.folds.len();
            let read = name.read(&lib.text);
            if !read.is_empty() {
                lib.folds.push(READ);
                fold_into(read, &mut lib.folds);
                lib.folds.push(READ);
            }
            let read = read.len();
            fold_into(name.of(&lib.text), &mut lib.folds);
            // the first bytes of nearly all characters, and of kana
            for b in lib.folds.as_bytes()[from..].iter().filter(|&&b| b >= 0xE3) {
                lib.han |= matches!(b, 0xE4..=0xE9);
                lib.kana |= *b == 0xE3;
            }
            lib.fold_at.push(lib.folds.len() as u32);
            return Ok(Some(fold_cost(name.len as usize + read)));
        }
        let id = i - names - songs;
        let Some(song) = lib.songs.get(id) else {
            // A multi-file sheet can number tracks across file boundaries.
            if lib.later.len() > 1 && self.later.is_none() {
                self.later = Some(Sort::new(mem::take(&mut lib.later))?);
            }
            if let Some(sort) = &mut self.later {
                let Some(rows) = sort.step(128, |a, b| a.0 < b.0) else { return Ok(Some(12800)) };
                lib.later = rows;
                self.later = None;
            }
            return Ok(None);
        };
        let start = match self.folder {
            Some((folder, start)) if folder == song.folder => start,
            _ => {
                let start = inside(lib.dir(song.folder).path.of(&lib.text));
                self.folder = Some((song.folder, start));
                start
            }
        };
        let file = more(start, song.file.of(&lib.text));
        if song.is_part() && song.track != 1 && lib.first_in_file(id as u32) {
            push(&mut lib.later, (file, id as u32))?;
        }
        lib.marks.push(if song.is_part() { part_mark(file, song.track) } else { file });
        Ok(Some(100 + 12 * song.file.len as i32))
    }
}
