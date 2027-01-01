// SPDX-License-Identifier: MIT
//! The index file: the lists of the library one after another as they lie in memory, then what they are and their
//! checksums. The end is written last, so a file without it was never finished.
//!
//! Numbers of songs have 16 bits here and 32 in memory. Folded names, marks and rows are not in the file: making them
//! costs less time than reading them, and writing is ten times slower than reading.
use crate::build::{Finish, STEP};
use crate::scan::{MAX_DIRS, MAX_FILMS};
use crate::table::{bytes, bytes_mut, Plain, Str, ASK, BROKEN, MAX_TEXT, NONE, ORDER, PART, UNREAD};
use crate::{Library, HOME, MAX_SONGS};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{crc32, files::join, Error, Files, Rd, Res, Source, Window, Wr};
use ft_text::order::SHELVES;

const FILE: &str = "library.ftl";
const NEW: &str = "library.new";
// Earlier indexes describe the full decoder set. Changing sets forces a scan,
// including films and the rates and lengths of HE-AAC tracks.
const MAGIC: u32 = u32::from_le_bytes(if ft_media::ALL_CODECS {
    *b"FTL1"
} else if ft_media::EXTENDED_AUDIO {
    *b"FTLA"
} else {
    *b"FTLF"
});
/// To be raised whenever the layout changes, or what is taken out of the music files. Files of the last versions are still
/// read (`upgrade`), so that nobody has to wait until thousands of songs have been opened again:
/// 3 (the first that owners had), 4: films, 5: genres, 6: sheets and chapters inside of the files,
/// 7: how names are read, 8: films of Windows Media and RealMedia told from their music, 9: more kinds of packed files, and
/// covers and sheets inside of them, 10: revised game tracks, loops, tags and legacy APE.
/// 11: the footer records which set of packed tracks the current console can read.
/// 12: covers. 13: audio in phone containers, new archive members and SDAT subtracks.
/// 14: retry Ogg FLAC picture packets without disturbing plain FLAC or Vorbis.
const VERSION: u32 = 14;
const OLDEST: u32 = 3;
const READ: usize = 32 << 10;
const WRITE: usize = 16 << 10;

const PLAIN: usize = 11;
/// The number of their list
const FILMS: usize = 8;
const LISTS: usize = PLAIN + 8;
/// Bytes of one item of each list in the file, how many there may be, and the version that brought it. The first ones lie
/// there as in memory (`plain`), the others are `numbers`.
const SHAPE: [(usize, usize, u32); LISTS] = [
    (1, MAX_TEXT, 0),
    (76, MAX_SONGS, 0),
    (8, 3 * MAX_SONGS, 0),
    (22, MAX_DIRS, 0),
    (28, MAX_SONGS, 0),
    (24, 2 * MAX_SONGS + 1, 0),
    (8, 5_000, 0),
    (4, 4 * SHELVES + 1, 0),
    (10, MAX_FILMS, 4),
    (8, 2 * MAX_SONGS, 5),
    (24, 2 * MAX_SONGS + 1, 5),
    (2, MAX_SONGS, 0),
    (2, MAX_SONGS, 0),
    (2, MAX_SONGS, 0),
    (2, 2 * MAX_SONGS, 0),
    (2, 2 * MAX_SONGS, 0),
    (2, MAX_DIRS, 0),
    (2, 2 * MAX_SONGS, 5),
    (2, 2 * MAX_SONGS, 5),
];
/// Bytes of a song before there were genres: the same without the end
const SONG_4: usize = 72;
/// Bytes of an item of list `i` in a file of this version
fn size(i: usize, version: u32) -> usize {
    if i == 1 && version < 5 {
        SONG_4
    } else {
        SHAPE[i].0
    }
}
/// Magic, version, sum of the marks beside the music, length and checksum of each list, checksum of all that
pub(crate) const END: usize = end_of(VERSION);
const fn end_of(version: u32) -> usize {
    let (mut i, mut lists) = (0, 0);
    while i < LISTS {
        lists += (SHAPE[i].2 <= version) as usize;
        i += 1;
    }
    16 + 8 * lists + if version >= 11 { 8 } else { 4 }
}

fn plain(lib: &Library) -> [&[u8]; PLAIN] {
    [
        lib.text.as_bytes(),
        bytes(&lib.songs),
        bytes(&lib.names),
        bytes(&lib.dirs),
        bytes(&lib.albums),
        bytes(&lib.artists),
        bytes(&lib.sides),
        bytes(&lib.shelves),
        bytes(&lib.films),
        bytes(&lib.kinds),
        bytes(&lib.genres),
    ]
}
macro_rules! numbers {
    ($lib:expr, $($borrow:tt)+) => {[
        $($borrow)+ $lib.by_title,
        $($borrow)+ $lib.by_mark,
        $($borrow)+ $lib.album_songs,
        $($borrow)+ $lib.artist_songs,
        $($borrow)+ $lib.artist_albums,
        $($borrow)+ $lib.kids,
        $($borrow)+ $lib.genre_songs,
        $($borrow)+ $lib.genre_albums,
    ]};
}
const DAMAGED: Error = Error::Bad("index");

/// Reads the index file in steps of at most 32 KB, so that music can be read in between.
pub struct Load {
    src: Window<Box<dyn Source>>,
    version: u32,
    lib: Library,
    text: Vec<u8>,
    /// Bytes of `text` known to be letters
    letters: usize,
    lengths: [usize; LISTS],
    sums: [u32; LISTS],
    /// The list being read, later the one being checked, and the next item in it
    list: usize,
    item: usize,
    at: u64,
    sum: u32,
    stage: Stage,
    finish: Finish,
}
enum Stage {
    Read,
    Check,
    Finish,
    /// Is the list of marks in order?
    Marks,
}
impl Load {
    pub fn open(files: &dyn Files) -> Res<Load> {
        // the new one stands alone when the power went between removing the old one and giving it its name
        Load::look(files, FILE).or_else(|e| Load::look(files, NEW).map_err(|_| e))
    }
    fn look(files: &dyn Files, name: &str) -> Res<Load> {
        Self::from_file(files.open(&join(HOME, name))?)
    }
    fn from_file(src: Box<dyn Source>) -> Res<Load> {
        // A small index fits in one read, including the end. All supported ends fit in the same window.
        let len = src.len();
        let mut src = Window::new(src, len.min(READ as u64) as usize);
        let from = if len <= READ as u64 { 0 } else { len - END as u64 };
        let tail = src.get(from, (len - from) as usize)?;
        let mut version = VERSION;
        // each version has an end of its own length
        let (start, end) = loop {
            let start = tail.len().checked_sub(end_of(version));
            if let Some(start) = start {
                let end = &tail[start..];
                if matches!(&end[..4], b"FTL1" | b"FTLA" | b"FTLF") && end[4..8] == version.to_le_bytes() {
                    break (from + start as u64, end);
                }
            }
            version -= 1;
            if version < OLDEST {
                return Err(start.map_or(Error::Short, |_| Error::Bad("not this kind of index")));
            }
        };
        let mut r = Rd::new(&end[8..]);
        let mut lib = Library { beside: r.u64le()?, ..Library::default() };
        let (mut lengths, mut sums) = ([0; LISTS], [0; LISTS]);
        let mut bytes = 0;
        for (i, (_, most, _)) in SHAPE.into_iter().enumerate().filter(|s| s.1 .2 <= version) {
            let (length, sum) = (&mut lengths[i], &mut sums[i]);
            (*length, *sum) = (r.u32le()? as usize, r.u32le()?);
            if *length > most {
                return Err(Error::TooBig);
            }
            bytes += *length * size(i, version);
        }
        // Through version 10 an archive had exactly the old-model set of tracks.
        if version >= 11 {
            lib.with_usf = match r.u32le()? {
                0 => false,
                1 => true,
                _ => return Err(DAMAGED),
            };
        }
        let songs = lengths[1];
        let whole = crc32(0, &end[..end.len() - 4]) == r.u32le()? && bytes as u64 == start;
        let listed = lengths[PLAIN].max(lengths[PLAIN + 2]);
        if !whole || lengths[PLAIN + 1] != songs || listed > songs || songs > 0 && lengths[3] == 0 {
            return Err(DAMAGED);
        }
        if end[..4] != MAGIC.to_le_bytes() {
            // A valid footer from a different decoder set is a cache miss.
            // Re-scan the files with this edition, keeping all user records.
            return Err(Error::Missing);
        }
        Ok(Load {
            src,
            version,
            lib,
            text: Vec::new(),
            letters: 0,
            lengths,
            sums,
            list: 0,
            item: 0,
            at: 0,
            sum: 0,
            stage: Stage::Read,
            finish: Finish::default(),
        })
    }
    /// The library when it is complete.
    pub fn step(&mut self) -> Res<Option<Library>> {
        if matches!(self.stage, Stage::Read) {
            let from = self.at;
            while self.list < LISTS && self.at < from + READ as u64 {
                let left = READ - (self.at - from) as usize;
                if left < size(self.list, self.version) {
                    break;
                }
                self.read(left)?;
            }
            if self.list == LISTS {
                self.src.exchange(&mut Default::default());
                (self.list, self.stage) = (0, Stage::Check);
            }
            // checksum, letters, copying; the card comes on top
            #[cfg(test)]
            crate::tests::note(28 * (self.at - from) as i32);
            return Ok(None);
        }
        let mut left = STEP;
        while left > 0 {
            left -= match self.stage {
                Stage::Read => 0,
                Stage::Check if self.list == LISTS => {
                    let lib = &mut self.lib;
                    lib.real = lib.films.partition_point(|f| !crate::hidden_input(f.path.of(&lib.text)));
                    self.stage = Stage::Finish;
                    0
                }
                Stage::Check if self.item == self.lengths[self.list] || self.list == 0 => {
                    (self.list, self.item) = (self.list + 1, 0);
                    20
                }
                Stage::Check => {
                    self.item += 1;
                    if self.list == 1 && self.version < VERSION {
                        upgrade(&mut self.lib, self.item - 1, self.version);
                    }
                    if self.list == FILMS && self.version < VERSION {
                        upgrade_film(&mut self.lib, self.item - 1, self.version);
                    }
                    if !sound(&self.lib, self.list, self.item - 1) {
                        return Err(DAMAGED);
                    }
                    if self.list == 1 {
                        400
                    } else {
                        100
                    }
                }
                Stage::Finish => match self.finish.portion(&mut self.lib)? {
                    Some(cost) => cost,
                    None => {
                        (self.stage, self.item) = (Stage::Marks, 1);
                        0
                    }
                },
                Stage::Marks => {
                    let i = self.item;
                    self.item += 1;
                    let mark = |i: usize| self.lib.mark(self.lib.by_mark[i]);
                    if i >= self.lib.len() {
                        return Ok(Some(core::mem::take(&mut self.lib)));
                    }
                    if mark(i - 1) > mark(i) {
                        return Err(DAMAGED);
                    }
                    200
                }
            };
        }
        #[cfg(test)]
        crate::tests::note(STEP - left);
        Ok(None)
    }
    /// The next piece of the present list, of at most `most` bytes.
    fn read(&mut self, most: usize) -> Res<()> {
        let (i, size) = (self.list, size(self.list, self.version));
        let (length, lib) = (self.lengths[i], &mut self.lib);
        let n = (length - self.item).min(most / size);
        let place = match i {
            0 => more(&mut self.text, n, length)?,
            1 => more(&mut lib.songs, n, length)?,
            2 => more(&mut lib.names, n, length)?,
            3 => more(&mut lib.dirs, n, length)?,
            4 => more(&mut lib.albums, n, length)?,
            5 => more(&mut lib.artists, n, length)?,
            6 => more(&mut lib.sides, n, length)?,
            7 => more(&mut lib.shelves, n, length)?,
            8 => more(&mut lib.films, n, length)?,
            9 => more(&mut lib.kinds, n, length)?,
            10 => more(&mut lib.genres, n, length)?,
            _ => more(numbers!(lib, &mut)[i - PLAIN], n, length)?,
        };
        let end = place.len();
        let new = &mut place[end - n * size..];
        self.src.copy(self.at, new)?;
        self.sum = crc32(self.sum, new);
        if i == 1 && size == SONG_4 {
            // the same for songs that have become longer, see below
            let long = SHAPE[1].0;
            for k in 0..n {
                let short = end - (n - k) * size;
                place.copy_within(short..short + size, k * long);
                place[k * long + size..(k + 1) * long].fill(0);
            }
        }
        if i >= PLAIN {
            // the short numbers lie in the upper half; from the front on, each one's long place is free by its turn
            for k in 0..n {
                let short = [place[2 * n + 2 * k], place[2 * n + 2 * k + 1]];
                place[4 * k..4 * k + 4].copy_from_slice(&[short[0], short[1], 0, 0]);
            }
        }
        self.at += (n * size) as u64;
        self.item += n;
        if i == 0 {
            self.letters += letters(&self.text[self.letters..])?;
        }
        if self.item == length {
            if self.sum != self.sums[i] {
                return Err(DAMAGED);
            }
            if i == 0 {
                if self.letters != length {
                    return Err(DAMAGED);
                }
                // SAFETY: `letters` has looked at every byte
                lib.text = unsafe { String::from_utf8_unchecked(core::mem::take(&mut self.text)) };
            }
            (self.list, self.item, self.sum) = (i + 1, 0, 0);
        }
        Ok(())
    }
}
/// `n` more items at the end of a list that will have `length`, as bytes.
fn more<T: Plain>(v: &mut Vec<T>, n: usize, length: usize) -> Res<&mut [u8]> {
    let had = v.len();
    v.try_reserve_exact(length - had).map_err(|_| Error::NoMemory)?;
    v.resize(had + n, T::default());
    Ok(bytes_mut(&mut v[had..]))
}
/// How many bytes are whole letters. The last letter may still be cut in two, anything else is damage.
fn letters(b: &[u8]) -> Res<usize> {
    match core::str::from_utf8(b) {
        Ok(_) => Ok(b.len()),
        Err(e) if e.error_len().is_none() => Ok(e.valid_up_to()),
        Err(_) => Err(DAMAGED),
    }
}
/// Makes a song of an older version what it would be now, as far as that can be known without its file.
fn upgrade(lib: &mut Library, i: usize, version: u32) {
    let s = &mut lib.songs[i];
    // where there is no song nobody is asked
    if version < 5 {
        s.genre = if s.flags & BROKEN == 0 { [ASK, NONE] } else { [NONE; 2] };
    }
    let ext = ft_base::files::ext(s.file.of(&lib.text));
    // what now is told from films by a look inside
    let film = version < 4 && matches!(&ext[..], "mp4" | "mov" | "mkv" | "webm")
        || version < 8 && matches!(&ext[..], "wmv" | "asf" | "rm" | "rmvb");
    // a long one may be a whole record or a book, and nobody has looked for the places in it yet
    let several = version < 6
        && s.ms > 900_000
        && !s.is_part()
        && matches!(&ext[..], "flac" | "ogg" | "opus" | "wv" | "ape" | "mp3" | "m4a" | "m4b" | "mp4" | "mka" | "mkv");
    // nobody has looked whether the file says how these are read
    let read = version < 7
        && s.flags & (UNREAD | BROKEN | PART) == 0
        && s.title.of(&lib.text).chars().any(|c| matches!(c, '\u{3041}'..='\u{9fff}'));
    // Archive entries can include the same newly readable tracks.
    let expanded = version < 10
        && (ft_media::packed::known(&ext)
            || matches!(
                &ext[..],
                "rwsd"
                    | "brwsd"
                    | "bns"
                    | "hps"
                    | "ads"
                    | "ss2"
                    | "ktss"
                    | "kns"
                    | "mdx"
                    | "ahx"
                    | "hvl"
                    | "sap"
                    | "s98"
                    | "xmi"
                    | "ape"
                    | "mac"
            ));
    // Keep bookmarks and lists. Only these entries need their picture locations re-read.
    let ogg = matches!(&ext[..], "ogg" | "oga" | "opus");
    let ogg_flac = s.kinds & 15 == ft_media::Wrapping::Ogg as u8
        || ogg && s.codec == ft_media::Codec::Flac as u8
        || (ogg || ext == "flac") && s.flags & BROKEN != 0;
    let pictures = version < 12 && (ogg || ext == "flac") || version < 14 && ogg_flac;
    // Do not reopen a whole AAC library when only previously unreadable
    // tracks and DTS cores can acquire a different decoder.
    let mp4 = matches!(&ext[..], "m4a" | "m4b" | "m4r" | "mp4" | "mov" | "alac")
        && (s.flags & (UNREAD | BROKEN) != 0 || s.codec == 0 || s.codec == ft_media::Codec::Dts as u8);
    let codecs = version < 13
        && (mp4
            || ft_media::packed::known(&ext)
            || matches!(
                &ext[..],
                "sdat" | "bcsar" | "bfsar" | "brsar" | "dsf" | "dff" | "dts" | "dtshd" | "3ga" | "3gp" | "3g2"
            ));
    if film || several || read || expanded || pictures || codecs {
        // with another size it is a file that has changed
        s.size = !s.size;
    }
}
/// The same for a film, or a packed file in which no music was found
fn upgrade_film(lib: &mut Library, i: usize, version: u32) {
    let f = &mut lib.films[i];
    let ext = ft_base::files::ext(f.path.of(&lib.text));
    if version < 13 && (ft_media::packed::known(&ext) || matches!(&ext[..], "3ga" | "3gp" | "3g2")) {
        f.size = f.size.map(|n| !n);
    }
}
/// Does item `i` of a list only name things that exist?
fn sound(lib: &Library, list: usize, i: usize) -> bool {
    let text = |s: Str| lib.text.get(s.at()..s.end()).is_some();
    let or_none = |n: u16, len: usize| n == NONE || (n as usize) < len;
    let within = |[at, n]: [u16; 2], len: usize| at as usize + n as usize <= len;
    let (songs, names, dirs) = (lib.songs.len(), lib.names.len(), lib.dirs.len());
    let (albums, artists) = (lib.albums.len(), lib.artists.len());
    let (kinds, genres) = (lib.kinds.len(), lib.genres.len());
    let below = [songs, songs, songs, songs, albums, dirs, songs, albums];
    match list {
        1 => {
            let s = &lib.songs[i];
            text(s.file)
                && text(s.title)
                && [s.artist, s.album_name, s.album_artist].iter().all(|&n| or_none(n, names))
                && ((s.album as usize) < albums && (s.performer as usize) < artists
                    || (s.album, s.performer) == (NONE, NONE))
                && (s.folder as usize) < dirs
                && s.genre.iter().all(|&g| g == ASK || or_none(g, kinds))
        }
        2 => text(lib.names[i].text) && or_none(lib.names[i].artist, artists),
        3 => {
            // folders lie before what is inside them, so that nobody walks in circles
            let d = &lib.dirs[i];
            text(d.path)
                && (d.parent as usize) < i.max(1)
                && within(d.kids, lib.kids.len())
                && crate::piece(&lib.kids, d.kids).iter().all(|&k| k as usize > i)
                && d.here <= d.below
                && within([d.first, d.below], songs)
        }
        4 => {
            let a = &lib.albums[i];
            text(a.name) && or_none(a.performer, artists) && within(a.songs, lib.album_songs.len())
        }
        5 => {
            let a = &lib.artists[i];
            text(a.name) && within(a.songs, lib.artist_songs.len()) && within(a.albums, lib.artist_albums.len())
        }
        6 => text(lib.sides[i].name) && or_none(lib.sides[i].folder, dirs),
        7 => {
            let s = &lib.shelves[i];
            let rows = [lib.by_title.len(), albums, artists, genres].get(s.list as usize).copied().unwrap_or(0);
            s.list == ORDER || (s.row as usize) < rows && (s.shelf as usize) < SHELVES
        }
        8 => text(lib.films[i].path),
        9 => text(lib.kinds[i].text) && or_none(lib.kinds[i].artist, genres),
        10 => {
            let g = &lib.genres[i];
            text(g.name) && within(g.songs, lib.genre_songs.len()) && within(g.albums, lib.genre_albums.len())
        }
        _ => (numbers!(lib, &)[list - PLAIN][i] as usize) < below[list - PLAIN],
    }
}

/// Writes the index file in steps of at most 16 KB to a new file and exchanges the two at the end.
pub struct Store {
    lib: Arc<Library>,
    /// The list being written, and how much of it is (bytes, or numbers)
    list: usize,
    item: usize,
    sums: [u32; LISTS],
    lengths: [u32; LISTS],
    buf: Vec<u8>,
    at: u64,
    stage: Writing,
}
#[derive(PartialEq)]
enum Writing {
    Above,
    Home,
    Lists,
    /// The new file is whole and is read if there is no other; the old one goes, and the new one gets its name.
    Remove,
    Rename,
    Done,
}
impl Store {
    pub fn new(lib: Arc<Library>) -> Store {
        let (mut lengths, mut n) = ([0; LISTS], 0);
        let plain = plain(&lib).map(<[u8]>::len).into_iter().zip(SHAPE).map(|(l, (size, ..))| l / size);
        for length in plain.chain(numbers!(lib, &).map(Vec::len)) {
            lengths[n] = length as u32;
            n += 1;
        }
        Store { lib, list: 0, item: 0, sums: [0; LISTS], lengths, buf: Vec::new(), at: 0, stage: Writing::Above }
    }
    /// One write of at most 16 KB. True when it is done.
    pub fn step(&mut self, files: &dyn Files) -> Res<bool> {
        let (new, file) = (join(HOME, NEW), join(HOME, FILE));
        let done = match self.stage {
            Writing::Above => files.make_dir(ft_base::files::folder(HOME)).map(|()| self.stage = Writing::Home),
            Writing::Home => files.make_dir(HOME).map(|()| self.stage = Writing::Lists),
            Writing::Lists => self.write(files, &new),
            Writing::Remove => {
                self.stage = Writing::Rename;
                match files.remove(&file) {
                    Err(Error::Missing) => Ok(()),
                    e => e,
                }
            }
            Writing::Rename => {
                self.stage = Writing::Done;
                files.rename(&new, &file)
            }
            Writing::Done => Ok(()),
        };
        if done.is_err() && self.stage == Writing::Lists {
            // half a file is of no use, and it takes room
            _ = files.remove(&new);
            self.stage = Writing::Done;
        }
        done.map(|_| self.stage == Writing::Done)
    }
    fn write(&mut self, files: &dyn Files, path: &str) -> Res<()> {
        if self.at == 0 {
            self.buf.try_reserve_exact(WRITE + 1).map_err(|_| Error::NoMemory)?;
        }
        while self.buf.len() < WRITE && self.list < LISTS {
            self.fill();
        }
        let last = self.list == LISTS && self.buf.len() + END <= WRITE;
        if last {
            self.end();
        }
        let n = self.buf.len().min(WRITE);
        match self.at {
            0 => files.write(path, &self.buf[..n])?,
            at => files.write_at(path, at, &self.buf[..n])?,
        }
        self.buf.drain(..n);
        self.at += n as u64;
        if last {
            self.stage = Writing::Remove;
        }
        Ok(())
    }
    /// Takes from the present list as much as there is room for.
    fn fill(&mut self) {
        let (i, had) = (self.list, self.buf.len());
        let room = WRITE - had;
        let more = if i < PLAIN {
            let rest = &plain(&self.lib)[i][self.item..];
            self.buf.extend_from_slice(&rest[..rest.len().min(room)]);
            self.item += rest.len().min(room);
            rest.len() > room
        } else {
            let rest = &numbers!(self.lib, &)[i - PLAIN][self.item..];
            let n = rest.len().min(room.div_ceil(2));
            self.buf.extend(rest[..n].iter().flat_map(|&n| (n as u16).to_le_bytes()));
            self.item += n;
            rest.len() > n
        };
        self.sums[i] = crc32(self.sums[i], &self.buf[had..]);
        if !more {
            (self.list, self.item) = (i + 1, 0);
        }
    }
    fn end(&mut self) {
        let mut w = Wr::new();
        w.u32(MAGIC).u32(VERSION).u64(self.lib.beside);
        for (length, sum) in self.lengths.iter().zip(self.sums) {
            w.u32(*length).u32(sum);
        }
        w.u32(self.lib.with_usf as u32);
        let sum = crc32(0, &w.data);
        w.u32(sum);
        self.buf.extend_from_slice(&w.data);
    }
}

#[test]
fn only_a_known_valid_edition_can_request_a_clean_rescan() {
    use crate::fake::{card, scan};
    use crate::tests::{empty, store};
    let card = card(8, 2);
    let lib = scan(&card, &empty());
    let m = ft_base::Mem::new();
    store(&m, &lib).unwrap();
    let file = join(HOME, FILE);
    let mut data = m.read(&file, 1 << 20).unwrap();
    let start = data.len() - END;
    for tag in [b"FTLF", b"FTLA", b"FTL1", b"FTL?"] {
        data[start..start + 4].copy_from_slice(tag);
        seal(&mut data);
        m.put(&file, data.clone());
        let result = Load::open(&m);
        if *tag == MAGIC.to_le_bytes() {
            assert!(result.is_ok());
        } else if tag == b"FTL?" {
            assert!(matches!(result, Err(Error::Bad(_))));
        } else {
            assert!(matches!(result, Err(Error::Missing)));
        }
        data[start + 8] ^= 1;
        m.put(&file, data.clone());
        assert!(matches!(Load::open(&m), Err(Error::Bad(_))));
    }
}

#[test]
fn one_card_read_per_index_step() {
    use crate::fake::{card, scan};
    use crate::tests::{empty, same, store};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    struct Counted(Box<dyn Source>, Arc<AtomicUsize>);
    impl Source for Counted {
        fn len(&self) -> u64 {
            self.0.len()
        }
        fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
            assert!(buf.len() <= READ);
            self.1.fetch_add(1, Relaxed);
            self.0.read_at(at, buf)
        }
    }
    let mut worst = 0;
    for n in [108, 237, 5000] {
        let want = scan(&card(n, 12), &empty());
        let m = ft_base::Mem::new();
        store(&m, &want).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let src = m.open(&join(HOME, FILE)).unwrap();
        let size = src.len();
        let mut l = Load::from_file(Box::new(Counted(src, reads.clone()))).unwrap();
        let mut last = reads.load(Relaxed);
        let mut most = last;
        loop {
            let done = l.step().unwrap();
            let now = reads.load(Relaxed);
            most = most.max(now - last);
            last = now;
            if let Some(lib) = done {
                assert!(same(&lib, &want));
                break;
            }
        }
        worst = worst.max(most);
        println!("{n} songs, {size} bytes, {last} reads, up to {most} in one step");
    }
    assert!(worst <= 1);
}

/// Makes the checksums of a changed index file right again.
#[cfg(test)]
pub fn seal(file: &mut [u8]) {
    let start = file.len() - END;
    let (lists, end) = file.split_at_mut(start);
    let mut at = 0;
    for (i, (size, ..)) in SHAPE.into_iter().enumerate() {
        let entry = &mut end[16 + 8 * i..][..8];
        let n = size * u32::from_le_bytes(entry[..4].try_into().unwrap()) as usize;
        entry[4..].copy_from_slice(&crc32(0, &lists[at..at + n]).to_le_bytes());
        at += n;
    }
    let sum = crc32(0, &end[..END - 4]);
    end[END - 4..].copy_from_slice(&sum.to_le_bytes());
}

#[test]
fn preflight_cover_upgrade_reopens_only_ogg_flac_and_only_once() {
    use crate::fake::{scan, Card, Tag};
    use crate::tests::{empty, load, store};
    use ft_base::Mem;
    use ft_media::{Codec, Wrapping};

    let card = Card::new(&[
        ("/Music/old.ogg", Tag { title: "Recheck", ..Tag::default() }),
        ("/Music/vorbis.ogg", Tag { title: "Vorbis", ..Tag::default() }),
        ("/Music/plain.flac", Tag { title: "Plain", ..Tag::default() }),
        ("/Music/other.mp3", Tag { title: "Other", ..Tag::default() }),
    ]);
    let mut old = scan(&card, &empty());
    let id = old.by_path("/Music/old.ogg").unwrap();
    let plain = old.by_path("/Music/plain.flac").unwrap();
    let vorbis = old.by_path("/Music/vorbis.ogg").unwrap();
    let songs = &mut Arc::get_mut(&mut old).unwrap().songs;
    songs[id as usize].codec = Codec::Flac as u8;
    songs[id as usize].cover = [29, 3];
    songs[id as usize].kinds = Wrapping::Ogg as u8;
    songs[plain as usize].codec = Codec::Flac as u8;
    songs[vorbis as usize].codec = Codec::Vorbis as u8;
    songs[vorbis as usize].kinds = Wrapping::OggBase64 as u8;
    let m = Mem::new();
    store(&m, &old).unwrap();
    let file = join(HOME, FILE);
    let mut b = m.read(&file, usize::MAX).unwrap();
    let v = b.len() - END + 4;
    b[v..v + 4].copy_from_slice(&13u32.to_le_bytes());
    seal(&mut b);
    m.put(&file, b);
    let saved = Arc::new(load(&m).unwrap());
    card.opened();
    let new = scan(&card, &saved);
    assert_eq!(card.opened(), 1);
    let fixed = new.by_mark(old.mark(id)).unwrap();
    assert_eq!(new.song(fixed).cover.at, 128);
    assert_eq!(new.mark(fixed), old.mark(id));
    store(&m, &new).unwrap();
    let saved = Arc::new(load(&m).unwrap());
    let _ = scan(&card, &saved);
    assert_eq!(card.opened(), 0);
}
