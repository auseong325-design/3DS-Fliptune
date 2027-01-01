// SPDX-License-Identifier: MIT
//! How songs are kept: records of a fixed size, all their text in one long string. The same bytes lie in memory and in
//! the index file. Numbers of songs, albums, names and folders fit into 16 bits, `NONE` stands for "no such thing".
use alloc::{string::String, vec::Vec};
use core::{mem::size_of_val, slice};
use ft_base::{Error, Res};
use ft_text::READ;

pub const NONE: u16 = u16::MAX;
/// No list becomes larger than this.
pub const MAX_TEXT: usize = 5 << 20;

/// A piece of the text its table belongs to.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Str {
    low: u16,
    high: u16,
    pub len: u16,
}
impl Str {
    pub const EMPTY: Str = Str { low: 0, high: 0, len: 0 };
    pub fn new(at: usize, len: usize) -> Str {
        Str { low: at as u16, high: (at >> 16) as u16, len: len as u16 }
    }
    pub fn at(self) -> usize {
        self.low as usize | (self.high as usize) << 16
    }
    pub fn end(self) -> usize {
        self.at() + self.len as usize
    }
    pub fn inside(self, other: Str) -> bool {
        self.at() >= other.at() && self.end() <= other.end()
    }
    /// The piece `from..to` of this piece.
    pub fn part(self, from: usize, to: usize) -> Str {
        Str::new(self.at() + from, to - from)
    }
    pub fn of(self, text: &str) -> &str {
        text.get(self.at()..self.end()).unwrap_or("")
    }
    /// How this name is read, if its file says so: that stands behind it, between two `READ`.
    pub fn read(self, text: &str) -> &str {
        let read = text.get(self.end()..).and_then(|s| s.strip_prefix(READ)).and_then(|s| s.split_once(READ));
        read.map_or("", |r| r.0)
    }
    /// The name with its reading, as `put_name` wants it
    pub fn whole(self, text: &str) -> &str {
        let read = self.read(text).len();
        let end = self.end() + if read > 0 { read + 2 } else { 0 };
        text.get(self.at()..end).unwrap_or("")
    }
}
/// Puts a name with its reading, if it has one, at the end of `text`. The answer is the name alone.
pub fn put_name(text: &mut String, s: &str) -> Res<Str> {
    let len = s.find(READ).unwrap_or(s.len());
    Ok(put(text, s)?.part(0, len))
}
/// Puts `s` at the end of `text`.
pub fn put(text: &mut String, s: &str) -> Res<Str> {
    if s.len() > u16::MAX as usize || text.len() + s.len() > MAX_TEXT {
        return Err(Error::TooBig);
    }
    if text.capacity() - text.len() < s.len() {
        // a quarter more, not as much again: two libraries and the names of the scan are in memory at once
        let more = s.len() + text.len() / 4;
        text.try_reserve_exact(more).or_else(|_| text.try_reserve_exact(s.len())).map_err(|_| Error::NoMemory)?;
    }
    text.push_str(s);
    Ok(Str::new(text.len() - s.len(), s.len()))
}

/// The file has not been opened yet: only its name is known.
pub const UNREAD: u8 = 1;
/// It was opened, but there is no sound in it that can be played.
pub const BROKEN: u8 = 2;
pub const COMPILATION: u8 = 4;
pub const TRACK_GAIN: u8 = 8;
pub const ALBUM_GAIN: u8 = 16;
/// One of several songs in its file, says a cue sheet or, with `PIECE`, the file.
pub const PART: u8 = 32;
pub const PIECE: u8 = 64;
/// Very short, and nothing in it says what it is.
pub const SOUND: u8 = 128;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rec {
    /// Bytes of the file, as the sign that it is still the same one
    pub size: u32,
    pub ms: u32,
    pub rate: u32,
    pub cover: [u32; 2],
    /// Of a `PART`, which has no words of its own: where it begins and ends in the file, in 1/75 s. 0 is the end of the file
    pub lyrics: [u32; 2],
    pub file: Str,
    /// Often a part of `file`
    pub title: Str,
    /// As written in the file; numbers of `Name`
    pub artist: u16,
    pub album_name: u16,
    pub album_artist: u16,
    pub album: u16,
    pub performer: u16,
    pub folder: u16,
    pub track: u16,
    pub year: u16,
    pub kbps: u16,
    pub gain: [i16; 2],
    pub peak: [u16; 2],
    pub disc: u8,
    pub codec: u8,
    pub bits: u8,
    pub channels: u8,
    /// How cover (low half) and lyrics are wrapped
    pub kinds: u8,
    pub flags: u8,
    /// Numbers of the genres as they are written in the file (`Library::kinds`), or `ASK`
    pub genre: [u16; 2],
}
/// The version of the index that this song comes from did not know genres yet: the file is still to be asked.
pub const ASK: u16 = NONE - 1;
/// In `kinds` of a `PART` that is no `PIECE`, where nothing else needs the upper half: the file has the sheet inside.
pub const BY_ITSELF: u8 = 0xF0;
impl Rec {
    pub fn is_part(&self) -> bool {
        self.flags & PART != 0
    }
    /// One of several, and the file says so, not a sheet beside it
    pub fn by_itself(&self) -> bool {
        self.flags & PIECE != 0 || self.is_part() && self.kinds >= BY_ITSELF
    }
}
/// A file with a moving picture. It is in no list of music.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Film {
    pub path: Str,
    /// Bytes of the file, low and high
    pub size: [u16; 2],
}
impl Film {
    pub fn new(path: Str, size: u32) -> Film {
        Film { path, size: [size as u16, (size >> 16) as u16] }
    }
    pub fn size(&self) -> u32 {
        self.size[0] as u32 | (self.size[1] as u32) << 16
    }
}
/// A name that occurs in the files, kept once. Also a spelling of a genre
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Name {
    pub text: Str,
    /// The artist of this name, or the genre
    pub artist: u16,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dir {
    pub path: Str,
    pub parent: u16,
    /// Place in `kids` and how many
    pub kids: [u16; 2],
    /// Songs have their numbers in the order of the folders: the first one, how many here, how many here and further down
    pub first: u16,
    pub here: u16,
    pub below: u16,
    /// Tracks CUE sheets and sibling file names/sizes in folders with references
    pub sheets: [u16; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Alb {
    pub mark: [u32; 2],
    pub ms: u32,
    pub name: Str,
    /// `NONE`: several
    pub performer: u16,
    pub year: u16,
    /// Place in `album_songs` and how many
    pub songs: [u16; 2],
    pub gap: u16,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Art {
    pub mark: [u32; 2],
    pub name: Str,
    pub songs: [u16; 2],
    pub albums: [u16; 2],
    pub gap: u16,
}
/// A list (whole path, `folder` is `NONE`) or a picture (file name) beside the music.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub name: Str,
    pub folder: u16,
}
/// The list of a `Shelf` that is none: its row says how names are sorted here, `order::REVISION` and the number of the order.
pub const ORDER: u8 = 255;
/// A `Head` of one of the sorted lists, or see `ORDER`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shelf {
    pub row: u16,
    pub shelf: u8,
    pub list: u8,
}

/// Records that are nothing but their bytes.
/// # Safety
/// `repr(C)`, integers only, no gaps between them.
pub unsafe trait Plain: Copy + Default {}
macro_rules! plain {
    ($($t:ty: $n:literal),*) => { $(unsafe impl Plain for $t {} const _: () = assert!(size_of::<$t>() == $n);)* };
}
// the sizes are the sums of the fields, so there are no gaps
plain!(u8: 1, u32: 4, Rec: 76, Name: 8, Dir: 22, Alb: 28, Art: 24, Side: 8, Shelf: 4, Film: 10);

pub fn bytes<T: Plain>(v: &[T]) -> &[u8] {
    // SAFETY: Plain
    unsafe { slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}
pub fn bytes_mut<T: Plain>(v: &mut [T]) -> &mut [u8] {
    // SAFETY: Plain, so every byte may take every value
    unsafe { slice::from_raw_parts_mut(v.as_mut_ptr().cast(), size_of_val(v)) }
}
pub fn halves(v: u64) -> [u32; 2] {
    [v as u32, (v >> 32) as u32]
}
pub fn whole(v: [u32; 2]) -> u64 {
    v[0] as u64 | (v[1] as u64) << 32
}

/// Room for exactly `n`, or an error instead of the end of the app.
pub fn room<T>(n: usize) -> Res<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    Ok(v)
}
/// Gives back what a large table has too much. The allocator puts it as high as it can then, and the holes come together.
/// Smaller ones stay: they would not become a piece of memory that can be refused.
pub fn tighten<T>(v: &mut Vec<T>) {
    if core::mem::size_of_val(&v[..]) >= ft_base::upper::HUGE {
        v.shrink_to_fit();
    }
}
pub fn filled<T: Clone>(n: usize, x: T) -> Res<Vec<T>> {
    let mut v = room(n)?;
    v.resize(n, x);
    Ok(v)
}
pub fn push<T>(v: &mut Vec<T>, x: T) -> Res<()> {
    if v.len() == v.capacity() {
        let more = 16 + v.len() / 4;
        v.try_reserve_exact(more).or_else(|_| v.try_reserve_exact(1)).map_err(|_| Error::NoMemory)?;
    }
    v.push(x);
    Ok(())
}
