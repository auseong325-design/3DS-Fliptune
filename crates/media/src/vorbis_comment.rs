// SPDX-License-Identifier: MIT
//! `NAME=value` lines, as FLAC and Ogg files carry them, and the pictures hidden in them as base64.
use crate::chapters::{self, Chapters};
use crate::{field, ogg, Info, Place, Stream, Wrapping};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{room, Error, Res, Source, Window};
use ft_text::{charset, Charset};

/// Longer values are cut: nobody can read more on this screen.
pub(crate) const TEXT: usize = 1000;

/// The bytes of a block one after another, wherever they lie.
pub(crate) trait Feed {
    /// How something inside the block has to be read later
    const KIND: Wrapping;
    fn read(&mut self, out: &mut [u8]) -> Res<()>;
    fn skip(&mut self, n: u32) -> Res<()>;
    /// Where in the file the next byte lies
    fn here(&mut self) -> Res<u64>;
}
/// A block in one piece.
pub(crate) struct Flat<'a, S: Source> {
    pub w: &'a mut Window<S>,
    pub at: u64,
    pub end: u64,
}
impl<S: Source> Feed for Flat<'_, S> {
    const KIND: Wrapping = Wrapping::Plain;
    fn read(&mut self, out: &mut [u8]) -> Res<()> {
        let from = self.at;
        self.skip(out.len() as u32)?;
        self.w.copy(from, out)
    }
    fn skip(&mut self, n: u32) -> Res<()> {
        self.at += n as u64;
        if self.at > self.end {
            return Err(Error::Short);
        }
        Ok(())
    }
    fn here(&mut self) -> Res<u64> {
        Ok(self.at)
    }
}

/// What a file says about itself, while it is being collected.
#[derive(Default)]
pub(crate) struct Tags {
    pub info: Info,
    pub loop_start: Option<u32>,
    pub loop_end: Option<u32>,
    pub loop_length: Option<u32>,
    /// The cover found so far is the front one.
    front: bool,
    /// Names as they are written. Which letters they mean shows only when all of them are there.
    names: Vec<(Name, Vec<u8>)>,
    pub chapters: Chapters,
}
#[derive(Clone, Copy, PartialEq)]
enum Name {
    Title,
    Artist,
    Album,
    AlbumArtist,
    TitleSaid,
    ArtistSaid,
    AlbumSaid,
    AlbumArtistSaid,
    Genre,
    Composer,
}
impl Tags {
    /// Takes a picture unless a better one is there. `kind` as FLAC and ID3 count them: 3 is the front cover.
    pub fn picture(&mut self, place: Place, kind: u32) {
        if place.len > 0 && (self.info.cover.len == 0 || kind == 3 && !self.front) {
            self.info.cover = place;
            self.front = kind == 3;
        }
    }
    pub fn add(&mut self, key: &str, value: Vec<u8>) {
        let name = match key {
            "TITLE" => Name::Title,
            "ARTIST" => Name::Artist,
            "ALBUM" => Name::Album,
            "ALBUMARTIST" | "ALBUM ARTIST" | "ALBUM_ARTIST" => Name::AlbumArtist,
            "TITLESORT" => Name::TitleSaid,
            "ARTISTSORT" => Name::ArtistSaid,
            "ALBUMSORT" => Name::AlbumSaid,
            "ALBUMARTISTSORT" => Name::AlbumArtistSaid,
            "GENRE" => Name::Genre,
            "COMPOSER" => Name::Composer,
            _ => return self.number(key, &String::from_utf8_lossy(&value)),
        };
        if self.names.len() < 64 {
            self.names.push((name, value));
        }
    }
    fn number(&mut self, key: &str, value: &str) {
        let i = &mut self.info;
        let byte = |n: u16| n.min(255) as u8;
        match key {
            "LOOPSTART" | "LOOP_START" | "LOOP START" => self.loop_start = value.trim().parse().ok(),
            "LOOPEND" | "LOOP_END" | "LOOP END" => self.loop_end = value.trim().parse().ok(),
            "LOOPLENGTH" | "LOOP_LENGTH" | "LOOP LENGTH" => self.loop_length = value.trim().parse().ok(),
            "DATE" | "YEAR" if i.year == 0 => i.year = field::year(value),
            "TRACKNUMBER" | "TRACK" => {
                let (n, of) = field::pair(value);
                (i.track, i.tracks) = (n, i.tracks.max(of));
            }
            "TRACKTOTAL" | "TOTALTRACKS" => i.tracks = field::number(value),
            "DISCNUMBER" | "DISC" => {
                let (n, of) = field::pair(value);
                (i.disc, i.discs) = (byte(n), i.discs.max(byte(of)));
            }
            "DISCTOTAL" | "TOTALDISCS" => i.discs = byte(field::number(value)),
            "COMPILATION" => i.compilation = field::number(value) != 0,
            _ if self.chapters.field(key, value) => {}
            _ => _ = field::loudness(&mut i.gain, key, value),
        }
    }
    /// `bytes` is the size of the sound in the file.
    pub fn finish(mut self, sound: &Stream, bytes: u64) -> Info {
        let mut set = Charset::Utf8;
        if self.names.iter().any(|n| core::str::from_utf8(&n.1).is_err()) {
            set = charset::guess(&self.names.iter().map(|n| &n.1[..]).collect::<Vec<_>>().join(&b'\n'));
        }
        for (name, value) in &self.names {
            let i = &mut self.info;
            let to = match name {
                Name::Title => &mut i.title,
                Name::Artist => &mut i.artist,
                Name::Album => &mut i.album,
                Name::AlbumArtist => &mut i.album_artist,
                Name::TitleSaid => &mut i.said.title,
                Name::ArtistSaid => &mut i.said.artist,
                Name::AlbumSaid => &mut i.said.album,
                Name::AlbumArtistSaid => &mut i.said.album_artist,
                Name::Genre => &mut i.genre,
                Name::Composer => &mut i.composer,
            };
            let text = match set {
                Charset::Utf8 => String::from_utf8_lossy(value).into_owned(),
                _ => charset::decode(value, set),
            };
            // Several people or genres are several lines with the same name; a second title is only another spelling.
            let one = matches!(name, Name::Title | Name::Album | Name::TitleSaid | Name::AlbumSaid);
            match text.trim() {
                "" => {}
                t if to.is_empty() => to.push_str(t),
                t if !one && to.len() < TEXT => to.extend([if *name == Name::Genre { ";" } else { ", " }, t]),
                _ => {}
            }
        }
        self.info.genre = field::genres(&self.info.genre);
        self.info.sheet = self.info.sheet.or_else(|| self.chapters.sheet());
        let ms = sound.length().saturating_mul(1000) / sound.rate.max(1) as u64;
        Info {
            ms: ms.min(u32::MAX as u64) as u32,
            codec: Some(sound.codec),
            rate: sound.rate,
            channels: sound.channels,
            bits: sound.bits,
            kbps: (bytes.saturating_mul(8) / ms.max(1)).min(65535) as u16,
            ..self.info
        }
    }
}

/// Reads a whole comment block. What came before a damaged place stays in `tags`.
pub(crate) fn read<F: Feed>(f: &mut F, tags: &mut Tags) -> Res<()> {
    let vendor = number(f)?;
    f.skip(vendor)?;
    for _ in 0..number(f)? {
        let mut left = number(f)?;
        let mut key = String::new();
        while left > 0 {
            let mut b = [0];
            f.read(&mut b)?;
            left -= 1;
            if b[0] == b'=' {
                break;
            }
            if key.len() < 40 {
                key.push(b[0].to_ascii_uppercase() as char);
            }
        }
        if left == 0 {
            continue;
        }
        let at = f.here()?;
        let most = if key == "CUESHEET" { chapters::LONGEST } else { TEXT };
        let mut value = room::zeros(most.min(left as usize))?;
        f.read(&mut value)?;
        f.skip(left - value.len() as u32)?;
        match &key[..] {
            "METADATA_BLOCK_PICTURE" => {
                // The kind of the picture is the first number inside: 32 bits, the whole of it in 6 letters.
                let mut head = value.get(..8).map_or([0; 8], |v| v.try_into().unwrap_or([0; 8]));
                let kind = if decode(&mut head).is_ok() {
                    u32::from_be_bytes([head[0], head[1], head[2], head[3]])
                } else {
                    0
                };
                tags.picture(Place { at, len: left, kind: Wrapping::OggBase64 }, kind);
            }
            "COVERART" => tags.picture(Place { at, len: left, kind: Wrapping::OggBase64 }, 0),
            "CUESHEET" => tags.info.sheet = chapters::text(&value).or(tags.info.sheet.take()),
            "LYRICS" | "UNSYNCEDLYRICS" => tags.info.lyrics = Place { at, len: left, kind: F::KIND },
            _ => {
                // Not half a letter at the end
                if let Some(e) = core::str::from_utf8(&value).err().filter(|e| e.error_len().is_none()) {
                    value.truncate(e.valid_up_to());
                }
                tags.add(&key, value)
            }
        }
    }
    Ok(())
}
fn number<F: Feed>(f: &mut F) -> Res<u32> {
    let mut b = [0; 4];
    f.read(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

/// Finds the picture inside a FLAC picture block that begins at `at`: its kind, its place and its length.
pub(crate) fn picture_block(at: u64, mut copy: impl FnMut(u64, &mut [u8]) -> Res<()>) -> Res<(u32, u64, u32)> {
    let mut number = |at: u64| {
        let mut b = [0; 4];
        copy(at, &mut b).map(|_| u32::from_be_bytes(b))
    };
    let kind = number(at)?;
    // Behind the kind: type and description, each with its length, then four numbers about the picture.
    let text = at + 8 + number(at + 4)? as u64;
    let data = text + 4 + number(text)? as u64 + 16;
    Ok((kind, data + 4, number(data)?))
}

/// The picture at a place of kind `OggBase64`: a FLAC picture block, or as old files have it, the bare picture.
pub fn picture(src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let mut s = Base64::new(ogg::unpaged(src, place)?)?;
    let mut head = [0; 2];
    s.read_full(0, &mut head)?;
    let (mut at, mut len) = (0, s.len());
    if !matches!(&head, b"\xFF\xD8" | b"\x89P") {
        let (_, data, n) = picture_block(0, |at, b| s.read_full(at, b))?;
        (at, len) = (data, n as u64);
        if at + len > s.len() {
            return Err(Error::Short);
        }
    }
    Ok(Box::new(crate::Part { src: s, at, len }))
}

/// Turns base64 letters into bytes, in place, and packs them at the front. The length is a multiple of 4.
fn decode(text: &mut [u8]) -> Res<()> {
    for i in 0..text.len() / 4 {
        let mut n = 0u32;
        for &c in &text[i * 4..i * 4 + 4] {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' => 0,
                _ => return Err(Error::Bad("base64")),
            };
            n = n << 6 | v as u32;
        }
        text[i * 3..i * 3 + 3].copy_from_slice(&n.to_be_bytes()[1..]);
    }
    Ok(())
}
/// The bytes behind base64 text, readable from any place.
struct Base64<S: Source> {
    src: S,
    len: u64,
    /// A decoded piece and where it begins
    buf: Vec<u8>,
    at: u64,
}
/// Bytes decoded at a time, a multiple of 3: 16 KB of text
const PIECE: u64 = 12 << 10;
impl<S: Source> Base64<S> {
    fn new(mut src: S) -> Res<Self> {
        let blocks = src.len() / 4;
        let mut end = [0; 2];
        if blocks > 0 {
            src.read_full(blocks * 4 - 2, &mut end)?;
        }
        let pad = end.iter().filter(|&&c| c == b'=').count() as u64;
        Ok(Base64 { src, len: blocks * 3 - pad.min(blocks * 3), buf: Vec::new(), at: 0 })
    }
}
impl<S: Source> Source for Base64<S> {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        let mut done = 0;
        while done < out.len() && at + (done as u64) < self.len {
            let at = at + done as u64;
            if at < self.at || at >= self.at + self.buf.len() as u64 {
                self.at = at / PIECE * PIECE;
                let n = (self.len - self.at).min(PIECE) as usize;
                self.buf.clear();
                self.buf.try_reserve(PIECE as usize / 3 * 4).map_err(|_| Error::NoMemory)?;
                self.buf.resize(n.div_ceil(3) * 4, 0);
                let ok = self.src.read_full(self.at / 3 * 4, &mut self.buf).and_then(|_| decode(&mut self.buf));
                self.buf.truncate(if ok.is_ok() { n } else { 0 });
                ok?;
            }
            let from = (at - self.at) as usize;
            let n = (self.buf.len() - from).min(out.len() - done);
            out[done..done + n].copy_from_slice(&self.buf[from..from + n]);
            done += n;
        }
        Ok(done)
    }
}
