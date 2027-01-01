// SPDX-License-Identifier: MIT
//! Every song on the card, in memory, in every order the screens show: at most 20,000 in about 4 MB.
//! Reading the card is cut into short steps; the finished library is swapped in as a whole.
//!
//! Files (all in `/3ds/Fliptune/`, made by this app, thrown away and rebuilt when damaged):
//!   `library.ftl`  the index        `covers.fcv`  small covers       `marks.a/.b`  stars, times heard, last heard
//!   `lists/*.m3u8` own lists. Everything of the DSi edition is only ever read.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use ft_media::{Codec, Gain, Place, Wrapping};
use table::{whole, Alb, Art, Dir, Name, Rec, Shelf, Side, Str, NONE};

#[cfg(test)]
mod albums;
mod build;
pub mod covers;
mod cue;
pub mod dsi;
#[cfg(test)]
mod endings;
#[cfg(test)]
pub mod fake;
pub mod find;
mod foreign;
#[cfg(test)]
mod guide;
pub mod index;
pub mod lists;
pub mod marks;
mod names;
mod picture;
pub mod scan;
mod sort;
mod table;
#[cfg(test)]
mod tests;

pub use covers::Covers;
pub use find::Finder;
pub use index::{Load, Store};
pub use lists::Lists;
pub use marks::{Loud, Marks};
pub use scan::Scan;

pub const MAX_SONGS: usize = 20_000;
pub const HOME: &str = "/3ds/Fliptune";

#[derive(Clone, Copy, Debug, Default)]
pub struct Song<'a> {
    pub id: u32,
    /// Folder and file name; joined they are the path
    pub dir: &'a str,
    pub file: &'a str,
    /// The file name without its ending when the file has no title
    pub title: &'a str,
    pub artist: &'a str,
    pub ms: u32,
    pub track: u16,
    pub disc: u8,
    pub year: u16,
    pub codec: Option<Codec>,
    pub rate: u32,
    pub bits: u8,
    pub channels: u8,
    pub kbps: u16,
    pub gain: Gain,
    pub cover: Place,
    pub lyrics: Place,
    /// A number of no album if it is only a sound, see `Library::songs`
    pub album: u32,
    /// The artist it is under: the album artist, or its own one
    pub performer: u32,
    pub folder: u32,
    /// Numbers of no genre if there is none, or only one
    pub genres: [u32; 2],
    /// Opened, but nothing here can play it
    pub broken: bool,
    /// One of several songs in this file, by a cue sheet: from, to (or the end), in 1/75 s
    pub part: Option<(u32, Option<u32>)>,
    /// One of several songs in this file, by the file itself; 0 if not
    pub piece: u16,
}
impl Song<'_> {
    /// The file it is in
    pub fn path(&self) -> String {
        ft_base::files::join(self.dir, self.file)
    }
    /// What `Library::by_path` finds it by: the path, and `*3` behind it for the third song of a file
    pub fn address(&self) -> String {
        numbered(self.path(), if self.part.is_some() { self.track } else { self.piece })
    }
    /// What the engine opens: the path, and for a song that only the file itself can find its number. For the others see
    /// `part`.
    pub fn source(&self) -> String {
        numbered(self.path(), self.piece)
    }
}
fn numbered(mut path: String, n: u16) -> String {
    if n > 0 {
        path.push('*');
        path.push_str(&n.to_string());
    }
    path
}
/// Songs without an album name are together under their folder's name.
#[derive(Clone, Copy, Debug)]
pub struct Album<'a> {
    pub name: &'a str,
    /// Album artist, or the artist if all songs have the same one, or empty (various)
    pub artist: &'a str,
    pub year: u16,
    pub ms: u32,
    /// By disc, track, file name
    pub songs: &'a [u32],
    /// Stays the same when the library is built anew
    pub mark: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Artist<'a> {
    /// Empty for the songs that name nobody; that one is always the last
    pub name: &'a str,
    /// By year. Also the ones of others with a song by this artist in them
    pub albums: &'a [u32],
    /// In the order of the albums
    pub songs: &'a [u32],
    pub mark: u64,
}
/// Songs are in at most two.
#[derive(Clone, Copy, Debug)]
pub struct Genre<'a> {
    /// As most songs write it. Empty for the songs that say nothing about it; that one is always the last
    pub name: &'a str,
    /// All with a song of this genre in them
    pub albums: &'a [u32],
    /// In the order of the albums
    pub songs: &'a [u32],
    pub mark: u64,
}
#[derive(Clone, Copy, Debug)]
pub struct Folder<'a> {
    /// `/music/가요`; the root is `/`
    pub path: &'a str,
    pub parent: Option<u32>,
    /// Only folders with songs somewhere inside
    pub folders: &'a [u32],
    pub songs: &'a [u32],
    pub mark: u64,
}
/// A place to jump to in a sorted list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    /// See `ft_text::order::names`
    pub shelf: u8,
    pub row: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorted {
    Songs,
    Albums,
    Artists,
    Genres,
}

/// Numbers that do not exist (from an older library, say) give things without a name, never a panic.
#[derive(Default)]
pub struct Library {
    text: String,
    /// In the order of the folders, inside a folder by file name
    songs: Vec<Rec>,
    names: Vec<Name>,
    dirs: Vec<Dir>,
    albums: Vec<Alb>,
    artists: Vec<Art>,
    /// By folder, the lists at the end
    sides: Vec<Side>,
    shelves: Vec<Shelf>,
    /// Behind the films: images of discs and packed files that were found to have no music in them, so that nobody opens them
    /// again
    films: Vec<table::Film>,
    /// How many of them are films
    real: usize,
    /// Genres in every spelling, and each one once
    kinds: Vec<Name>,
    genres: Vec<Art>,
    by_title: Vec<u32>,
    album_songs: Vec<u32>,
    artist_songs: Vec<u32>,
    artist_albums: Vec<u32>,
    kids: Vec<u32>,
    genre_songs: Vec<u32>,
    genre_albums: Vec<u32>,
    by_mark: Vec<u32>,
    /// Sum of the marks of all lists and pictures, to see whether some came or went
    beside: u64,
    /// Packed albums were indexed with New-family track support.
    with_usf: bool,

    // the rest is made anew after loading, see `build::Finish`
    /// 0, 1, 2…
    ids: Vec<u32>,
    marks: Vec<u64>,
    /// Bare file name to first song, only when a sheet starts that file after track 1.
    later: Vec<(u64, u32)>,
    /// Where a song is in `by_title`, or `NONE`
    rows: Vec<u16>,
    /// Folded names of all albums, artists, songs by title, and where each begins
    folds: String,
    fold_at: Vec<u32>,
    heads: [Vec<Head>; 4],
    /// Some names have Chinese characters in them, some kana
    han: bool,
    kana: bool,
}
static NO_SONG: Rec = Rec {
    size: 0,
    ms: 0,
    rate: 0,
    cover: [0; 2],
    lyrics: [0; 2],
    file: Str::EMPTY,
    title: Str::EMPTY,
    artist: NONE,
    album_name: NONE,
    album_artist: NONE,
    album: NONE,
    performer: NONE,
    folder: NONE,
    track: 0,
    year: 0,
    kbps: 0,
    gain: [0; 2],
    peak: [0; 2],
    disc: 0,
    codec: 0,
    bits: 0,
    channels: 0,
    kinds: 0,
    flags: table::BROKEN,
    genre: [NONE; 2],
};
/// The piece of a list that a record names.
fn piece<T>(v: &[T], [at, n]: [u16; 2]) -> &[T] {
    v.get(at as usize..at as usize + n as usize).unwrap_or(&[])
}
fn place(at: [u32; 2], kind: u8) -> Place {
    let kind = match kind & 15 {
        1 => Wrapping::Unsync,
        2 => Wrapping::OggBase64,
        3 => Wrapping::Id3Text,
        4 => Wrapping::Ogg,
        6 => Wrapping::Deflate,
        7 => Wrapping::Member,
        _ => Wrapping::Plain,
    };
    Place { at: at[0] as u64, len: at[1], kind }
}
fn codec(n: u8) -> Option<Codec> {
    Codec::ALL.into_iter().find(|&c| c as u8 == n)
}
impl Library {
    /// On an older console do not expose a New-family index while the SD is scanned.
    pub fn fits_console(&self, new: bool) -> bool {
        new || !self.with_usf
    }
    pub fn empty() -> Library {
        Library::default()
    }
    /// Files with music, and each piece of those that hold several
    pub fn len(&self) -> usize {
        self.songs.len()
    }
    /// Path and bytes (of the lower 32 bits) of every file with a moving picture
    pub fn films(&self) -> impl ExactSizeIterator<Item = (&str, u32)> {
        self.films[..self.real].iter().map(|f| (f.path.of(&self.text), f.size()))
    }
    /// The films, and what else was opened and has no song in it
    pub(crate) fn looked_at(&self) -> impl Iterator<Item = (&str, u32)> {
        self.films.iter().map(|f| (f.path.of(&self.text), f.size()))
    }
    pub fn film(&self, i: usize) -> Option<(&str, u32)> {
        self.films[..self.real].get(i).map(|f| (f.path.of(&self.text), f.size()))
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn rec(&self, id: u32) -> &Rec {
        self.songs.get(id as usize).unwrap_or(&NO_SONG)
    }
    fn file(&self, id: u32) -> &str {
        self.rec(id).file.of(&self.text)
    }
    fn dir(&self, i: u16) -> Dir {
        self.dirs.get(i as usize).copied().unwrap_or_default()
    }
    /// A name of `names`, and the artist it belongs to
    fn name(&self, i: u16) -> (&str, u16) {
        self.names.get(i as usize).map_or(("", NONE), |n| (n.text.of(&self.text), n.artist))
    }
    /// Length of a song, for adding up many of them
    pub fn ms(&self, id: u32) -> u32 {
        self.rec(id).ms
    }
    pub fn is_broken(&self, id: u32) -> bool {
        self.rec(id).flags & table::BROKEN != 0
    }
    pub fn song(&self, id: u32) -> Song<'_> {
        let r = self.rec(id);
        let gain = |flag, i: usize| (r.flags & flag != 0).then_some(r.gain[i]);
        Song {
            id,
            dir: self.dir(r.folder).path.of(&self.text),
            file: r.file.of(&self.text),
            title: r.title.of(&self.text),
            artist: self.name(r.artist).0,
            ms: r.ms,
            track: r.track,
            disc: r.disc,
            year: r.year,
            codec: codec(r.codec),
            rate: r.rate,
            bits: r.bits,
            channels: r.channels,
            kbps: r.kbps,
            gain: Gain {
                track: gain(table::TRACK_GAIN, 0),
                album: gain(table::ALBUM_GAIN, 1),
                track_peak: r.peak[0],
                album_peak: r.peak[1],
            },
            cover: place(r.cover, r.kinds),
            lyrics: if r.is_part() { Place::default() } else { place(r.lyrics, r.kinds >> 4) },
            album: r.album as u32,
            performer: r.performer as u32,
            folder: r.folder as u32,
            genres: self.genres_of(r).map(|g| g as u32),
            broken: self.is_broken(id),
            part: (r.is_part() && r.flags & table::PIECE == 0)
                .then_some((r.lyrics[0], Some(r.lyrics[1]).filter(|&end| end > 0))),
            piece: if r.flags & table::PIECE != 0 { r.track } else { 0 },
        }
    }
    /// Ids by title: every song once. A file that holds the same one again, or only a sound of a game, is just in its folder.
    pub fn songs(&self) -> &[u32] {
        &self.by_title
    }
    /// The same sequence as taking each displayed album in turn, in disc and track order.
    pub fn songs_by_album(&self) -> &[u32] {
        &self.album_songs
    }
    /// Where a song is in `songs()`
    pub fn row(&self, id: u32) -> Option<u32> {
        self.rows.get(id as usize).filter(|&&r| r != NONE).map(|&r| r as u32)
    }
    /// Albums and artists are numbered in the order they are shown.
    pub fn albums(&self) -> usize {
        self.albums.len()
    }
    pub fn album(&self, i: u32) -> Album<'_> {
        let a = self.albums.get(i as usize).copied().unwrap_or_default();
        Album {
            name: a.name.of(&self.text),
            artist: self.artists.get(a.performer as usize).map_or("", |p| p.name.of(&self.text)),
            year: a.year,
            ms: a.ms,
            songs: piece(&self.album_songs, a.songs),
            mark: whole(a.mark),
        }
    }
    pub fn artists(&self) -> usize {
        self.artists.len()
    }
    pub fn artist(&self, i: u32) -> Artist<'_> {
        let a = self.artists.get(i as usize).copied().unwrap_or_default();
        Artist {
            name: a.name.of(&self.text),
            albums: piece(&self.artist_albums, a.albums),
            songs: piece(&self.artist_songs, a.songs),
            mark: whole(a.mark),
        }
    }
    /// Also in the order they are shown. A song whose file has not been asked yet is in none, see `unasked`.
    pub fn genres(&self) -> usize {
        self.genres.len()
    }
    pub fn genre(&self, i: u32) -> Genre<'_> {
        let g = self.genres.get(i as usize).copied().unwrap_or_default();
        Genre {
            name: g.name.of(&self.text),
            albums: piece(&self.genre_albums, g.albums),
            songs: piece(&self.genre_songs, g.songs),
            mark: whole(g.mark),
        }
    }
    /// Two spellings of the same one count once. A song without any is in the one without a name.
    fn genres_of(&self, r: &Rec) -> [u16; 2] {
        let [a, b] = r.genre.map(|n| self.kinds.get(n as usize).map_or(NONE, |k| k.artist));
        match self.genres.last() {
            Some(g) if g.name.len == 0 && r.genre == [NONE; 2] => [self.genres.len() as u16 - 1, NONE],
            _ => [a, if a == b { NONE } else { b }],
        }
    }
    pub fn folders(&self) -> usize {
        self.dirs.len()
    }
    /// Folder 0 is the lowest one that holds everything.
    pub fn folder(&self, i: u32) -> Folder<'_> {
        let d = self.dirs.get(i as usize).copied().unwrap_or_default();
        let path = d.path.of(&self.text);
        Folder {
            path,
            parent: (i > 0 && !path.is_empty()).then_some(d.parent as u32),
            folders: piece(&self.kids, d.kids),
            songs: piece(&self.ids, [d.first, d.here]),
            mark: mark(path),
        }
    }
    /// The songs of a folder and of all folders inside it
    pub fn inside(&self, folder: u32) -> &[u32] {
        let d = self.dirs.get(folder as usize).copied().unwrap_or_default();
        piece(&self.ids, [d.first, d.below])
    }
    /// The number of the order of its names, see `ft_text::Order`. `None`: one that this program does not have, or not any more
    pub fn order(&self) -> Option<u8> {
        let [revision, number] = self.shelves.iter().find(|s| s.list == table::ORDER)?.row.to_be_bytes();
        (revision == ft_text::order::REVISION && ft_text::Order::known(number)).then_some(number)
    }
    /// The places to jump to. None as long as `order` is not known.
    pub fn heads(&self, of: Sorted) -> &[Head] {
        &self.heads[of as usize]
    }
    /// `mark` of its `address`: the same in every library and on every console
    pub fn mark(&self, id: u32) -> u64 {
        self.marks.get(id as usize).copied().unwrap_or(0)
    }
    pub fn by_mark(&self, mark: u64) -> Option<u32> {
        let i = self.by_mark.partition_point(|&id| self.mark(id) < mark);
        self.by_mark.get(i).copied().filter(|&id| self.mark(id) == mark)
    }
    /// Of a file with several songs the first one, unless `path` has a number like `Song::address`. With a number for a
    /// file that is one song here, that one
    pub fn by_path(&self, path: &str) -> Option<u32> {
        let key = mark(path);
        self.by_mark(key).or_else(|| match lists::numbered(path) {
            (_, 0) => self.by_mark(part_mark(key, 1)).or_else(|| {
                let i = self.later.binary_search_by_key(&key, |r| r.0).ok()?;
                Some(self.later[i].1)
            }),
            (file, _) => self.by_mark(mark(file)),
        })
    }
    fn same_file(&self, id: u32, other: u32) -> bool {
        let (a, b) = (self.rec(id), self.rec(other));
        a.is_part() && b.is_part() && a.folder == b.folder && self.file(id) == self.file(other)
    }
    fn first_in_file(&self, id: u32) -> bool {
        id == 0 || !self.same_file(id, id - 1)
    }
    /// All songs of the file that song `id` is in, most often just that one
    pub fn beside_it(&self, id: u32) -> &[u32] {
        let of_it = |i| self.same_file(id, i);
        let (mut from, mut to) = (id, id + 1);
        while from > 0 && of_it(from - 1) {
            from -= 1;
        }
        while of_it(to) {
            to += 1;
        }
        self.ids.get(from as usize..to as usize).unwrap_or(&[])
    }
    /// The songs that a path means: all of a file that has several, unless it has a number like `Song::address`
    pub fn songs_of(&self, path: &str) -> &[u32] {
        match self.by_path(path) {
            Some(id) if lists::numbered(path).1 == 0 => self.beside_it(id),
            Some(id) => piece(&self.ids, [id as u16, 1]),
            None => &[],
        }
    }
    /// The song that is heard so many seconds after the beginning of a file, and the seconds in that song
    pub fn at(&self, path: &str, secs: u32) -> Option<(u32, u32)> {
        let songs = self.songs_of(path).iter();
        let first = |id: u32| self.song(id).part.map(|p| p.0 / 75);
        let part = songs.rev().find_map(|&id| Some((id, secs.checked_sub(first(id)?)?)));
        part.or_else(|| Some((self.by_path(path)?, secs)))
    }
    pub fn album_by_mark(&self, mark: u64) -> Option<u32> {
        self.albums.iter().position(|a| whole(a.mark) == mark).map(|i| i as u32)
    }
    pub fn artist_by_mark(&self, mark: u64) -> Option<u32> {
        self.artists.iter().position(|a| whole(a.mark) == mark).map(|i| i as u32)
    }
    pub fn genre_by_mark(&self, mark: u64) -> Option<u32> {
        self.genres.iter().position(|g| whole(g.mark) == mark).map(|i| i as u32)
    }
    pub fn folder_by_mark(&self, wanted: u64) -> Option<u32> {
        self.dirs.iter().position(|d| mark(d.path.of(&self.text)) == wanted).map(|i| i as u32)
    }
    /// Folded names of a song for searching: title, artist, album
    pub fn folded(&self, id: u32) -> [&str; 3] {
        let r = self.rec(id);
        let title = self.row(id).map_or("", |row| self.folded_title(row));
        [title, self.folded_artist(self.name(r.artist).1 as u32), self.folded_album(r.album as u32)]
    }
    pub(crate) fn folded_album(&self, i: u32) -> &str {
        if (i as usize) < self.albums.len() {
            self.fold(i as usize)
        } else {
            ""
        }
    }
    pub(crate) fn folded_artist(&self, i: u32) -> &str {
        if (i as usize) < self.artists.len() {
            self.fold(self.albums.len() + i as usize)
        } else {
            ""
        }
    }
    /// Which files a question needs to find names by their sound: of those that it asks for itself only what the names here
    /// can use. Without Chinese characters nobody has to read them from the card, and Latin letters are meant to be Japanese
    /// only where there is something in kana.
    pub fn tables(&self, folded: &str) -> [Option<&'static str>; 2] {
        let [han, kana] = ft_text::Sounds::files(folded);
        [han.filter(|_| self.han), kana.filter(|_| self.han && (self.kana || !folded.is_ascii()))]
    }
    /// By its place in `songs()`
    pub(crate) fn folded_title(&self, row: u32) -> &str {
        self.fold(self.albums.len() + self.artists.len() + row as usize)
    }
    fn fold(&self, i: usize) -> &str {
        match self.fold_at.get(i..i + 2) {
            Some(&[from, to]) => self.folds.get(from as usize..to as usize).unwrap_or(""),
            _ => "",
        }
    }
    /// Paths of all lists found
    pub fn lists(&self) -> impl Iterator<Item = &str> {
        self.beside(NONE)
    }
    /// File names of the pictures in a folder: all that are called like a cover, and two of the others, so that one can see
    /// whether there is only one
    pub fn pictures(&self, folder: u32) -> impl Iterator<Item = &str> {
        self.beside(u16::try_from(folder).unwrap_or(NONE).min(NONE - 1))
    }
    fn beside(&self, folder: u16) -> impl Iterator<Item = &str> {
        let at = self.sides.partition_point(|s| s.folder < folder);
        self.sides[at..].iter().take_while(move |s| s.folder == folder).map(|s| s.name.of(&self.text))
    }
    /// Songs whose files have not been opened yet (see `Scan::in_parts`)
    pub fn unread(&self) -> usize {
        self.songs.iter().filter(|r| r.flags & table::UNREAD != 0).count()
    }
    /// Songs that were known before the player knew genres, and whose files have not been asked since: the scan does that
    /// when it has nothing else to do.
    pub fn unasked(&self) -> usize {
        self.songs.iter().filter(|r| r.genre[0] == table::ASK).count()
    }
    /// Memory in use
    pub fn bytes(&self) -> usize {
        fn of<T>(v: &Vec<T>) -> usize {
            v.capacity() * size_of::<T>()
        }
        let orders = [&self.by_title, &self.album_songs, &self.artist_songs, &self.artist_albums, &self.kids];
        let genres = of(&self.kinds) + of(&self.genres) + of(&self.genre_songs) + of(&self.genre_albums);
        let records = of(&self.songs) + of(&self.names) + of(&self.dirs) + of(&self.albums) + of(&self.artists);
        orders.into_iter().chain([&self.by_mark, &self.ids, &self.fold_at]).map(of).sum::<usize>()
            + records
            + genres
            + of(&self.sides)
            + of(&self.marks)
            + of(&self.later)
            + of(&self.rows)
            + self.text.capacity()
            + self.folds.capacity()
    }
}
/// Cached non-song entries share the film table but must not be listed as videos.
fn hidden_input(name: &str) -> bool {
    let ext = ft_base::files::ext(name);
    matches!(ext.as_str(), "cue" | "ott" | "ftm" | "dsf") || ft_media::holds(&ext)
}
/// Does this file hold songs, or nothing, rather than being one?
fn holds(name: &str) -> bool {
    let ext = ft_base::files::ext(name);
    ext == "cue" || ft_media::holds(&ext)
}
const FNV: u64 = 0xcbf2_9ce4_8422_2325;
/// `mark` of a path: FNV-1a over its small ASCII letters, 64 bit.
pub fn mark(path: &str) -> u64 {
    more(FNV, path)
}
/// For sums of marks: alone, two marks that only exchange a letter or a digit often have the same sum as before.
fn mixed(h: u64) -> u64 {
    let h = (h ^ h >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let h = (h ^ h >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^ h >> 32
}
/// The mark of what `h` is the mark of with `s` behind it.
fn more(h: u64, s: &str) -> u64 {
    s.bytes().fold(h, |h, b| (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x100_0000_01b3))
}
/// The mark of song `number` of a file with this mark, see `Song::address`
fn part_mark(file: u64, number: u16) -> u64 {
    more(more(file, "*"), &number.to_string())
}
/// The mark of a folder as it goes on into those of the files inside it
fn inside(folder: &str) -> u64 {
    more(mark(folder.trim_end_matches('/')), "/")
}
/// The numbers of the songs of `old` in `new`.
pub fn renumber(old: &Library, new: &Library) -> ft_base::Res<Vec<Option<u32>>> {
    let mut all = ft_base::room::zeros(old.len())?;
    let mut n = new.by_mark.iter().peekable();
    for &id in &old.by_mark {
        let mark = old.mark(id);
        while n.next_if(|&&i| new.mark(i) < mark).is_some() {}
        all[id as usize] = n.peek().filter(|&&&i| new.mark(i) == mark).map(|&&i| i);
    }
    Ok(all)
}
