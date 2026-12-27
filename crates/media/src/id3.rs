// SPDX-License-Identifier: MIT
//! Tags around the sound: ID3v2 and APEv2 in front, APEv2, Lyrics3 and ID3v1 behind.
//!
//! Many taggers broke the rules, so sizes are checked against what follows them, and bytes that claim to be Latin-1 are
//! collected and judged together at the end: in Korean files they are mostly CP949.
use crate::chapters::{self, Chapters};
use crate::{cue::Sheet, field, Gain, Info, Place, Wrapping};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{room::zeros, Error, Rd, Res, Source, Window};
use ft_text::{charset, Charset};

pub(crate) type Win<'a> = Window<&'a mut dyn Source>;

/// Bytes of a frame that are looked at. Longer texts are cut.
const TEXT: usize = 2048;
/// Longer lyrics are cut.
const LYRICS: u32 = 256 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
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
    Year,
    Track,
    Disc,
    Compilation,
    Length,
}
impl Key {
    /// What stands between several values
    fn between(self) -> &'static str {
        match self {
            Key::Genre => ";",
            _ => ", ",
        }
    }
}
enum Text {
    Known(String),
    /// Written in one of the old character sets, nobody says which
    Old(Vec<u8>),
}
/// Everything the tags of one file say. The first tag that has a field wins.
#[derive(Default)]
pub(crate) struct Tags {
    texts: Vec<(Key, Text)>,
    pub gain: Gain,
    pub cover: Place,
    cover_rank: u8,
    lyrics: Place,
    lyrics_timed: bool,
    by_frame: Place,
    chapters: Chapters,
    sheet: Option<Box<Sheet>>,
}

impl Tags {
    fn has(&self, key: Key) -> bool {
        self.texts.iter().any(|t| t.0 == key)
    }
    fn add(&mut self, key: Key, t: Text) {
        let empty = match &t {
            Text::Known(s) => s.trim().is_empty(),
            Text::Old(b) => b.trim_ascii().is_empty(),
        };
        if !empty && !self.has(key) {
            self.texts.push((key, t));
        }
    }
    /// Bytes without a word about their character set. Ends at the first zero.
    pub fn old(&mut self, key: Key, bytes: &[u8]) {
        let bytes = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
        self.add(key, single(bytes, key.between()));
    }
    /// Nothing more could be learned from the end of the file.
    pub fn complete(&self) -> bool {
        self.has(Key::Title) && self.has(Key::Artist) && self.gain.track.is_some()
    }
    /// The length somebody wrote down, in milliseconds
    pub fn ms(&self) -> Option<u32> {
        self.texts.iter().find_map(|(k, t)| match t {
            Text::Known(s) if *k == Key::Length => s.trim().parse().ok(),
            _ => None,
        })
    }
    pub fn finish(self, info: &mut Info) {
        self.finish_in(info, &mut None);
    }
    pub fn finish_in(self, info: &mut Info, nearby: &mut Option<Charset>) {
        let mut all = Vec::new();
        for (_, t) in &self.texts {
            if let Text::Old(b) = t {
                all.extend_from_slice(b);
                all.push(b'\n');
            }
        }
        let set = charset::guess_in(&all, *nearby);
        // Do not let a lone ambiguous accent or a Unicode field bias the following files.
        if !matches!(set, Charset::Utf8 | Charset::Utf16Le | Charset::Utf16Be)
            && all.iter().filter(|b| !b.is_ascii()).nth(2).is_some()
        {
            *nearby = Some(set);
        }
        for (key, t) in self.texts {
            let s = match t {
                Text::Known(s) => s,
                Text::Old(b) => join(b.split(|&b| b == 0).map(|b| charset::decode(b, set)), key.between()),
            };
            let s = String::from(s.trim());
            match key {
                Key::Title => info.title = s,
                Key::Artist => info.artist = s,
                Key::Album => info.album = s,
                Key::AlbumArtist => info.album_artist = s,
                Key::TitleSaid => info.said.title = s,
                Key::ArtistSaid => info.said.artist = s,
                Key::AlbumSaid => info.said.album = s,
                Key::AlbumArtistSaid => info.said.album_artist = s,
                Key::Genre => info.genre = field::genres(&s),
                Key::Composer => info.composer = s,
                Key::Year => info.year = field::year(&s),
                Key::Track => (info.track, info.tracks) = field::pair(&s),
                Key::Disc => {
                    let (n, of) = field::pair(&s);
                    (info.disc, info.discs) = (n.min(255) as u8, of.min(255) as u8);
                }
                Key::Compilation => info.compilation = field::number(&s) != 0,
                Key::Length => {}
            }
        }
        info.sheet = self.sheet.or_else(|| self.chapters.sheet());
        info.gain = self.gain;
        if self.cover.len > 0 {
            info.cover = self.cover;
        }
        if !self.lyrics_timed
            && self.by_frame.len > 0
            && matches!(info.codec, Some(crate::Codec::Mp3 | crate::Codec::Aac))
        {
            info.lyrics = self.by_frame;
        } else if self.lyrics.len > 0 {
            info.lyrics = self.lyrics;
        }
    }

    /// One frame, or the beginning of a long one. Of a picture better than those before, it tells where in the frame it begins.
    fn frame(&mut self, id: &[u8], body: &[u8], place: Place) -> Option<u32> {
        let key = match id {
            b"TIT2" | b"TT2" => Key::Title,
            b"TPE1" | b"TP1" => Key::Artist,
            b"TALB" | b"TAL" => Key::Album,
            b"TPE2" | b"TP2" => Key::AlbumArtist,
            b"TSOT" | b"TST" => Key::TitleSaid,
            b"TSOP" | b"TSP" => Key::ArtistSaid,
            b"TSOA" | b"TSA" => Key::AlbumSaid,
            b"TSO2" | b"TS2" => Key::AlbumArtistSaid,
            b"TCON" | b"TCO" => Key::Genre,
            b"TCOM" | b"TCM" => Key::Composer,
            b"TDRC" | b"TYER" | b"TYE" | b"TDRL" => Key::Year,
            b"TRCK" | b"TRK" => Key::Track,
            b"TPOS" | b"TPA" => Key::Disc,
            b"TCMP" | b"TCP" => Key::Compilation,
            b"TLEN" | b"TLE" => Key::Length,
            b"USLT" | b"ULT" | b"SYLT" | b"SLT" => {
                let timed = id[0] == b'S';
                let place = Place { kind: Wrapping::Id3Text, ..place };
                let fits = if timed { body.get(4) == Some(&2) } else { body.len() > 5 };
                if timed && body.get(4) == Some(&1) && self.by_frame.len == 0 {
                    self.by_frame = place;
                } else if fits && (self.lyrics.len == 0 || timed && !self.lyrics_timed) {
                    self.lyrics = place;
                    self.lyrics_timed = timed;
                }
                return None;
            }
            b"APIC" | b"PIC" => return self.picture(id.len() == 3, body),
            _ => {
                match id {
                    b"TXXX" | b"TXX" => self.named(body),
                    b"RVA2" => self.volume(body),
                    b"CHAP" => _ = self.chapter(body),
                    _ => {}
                }
                return None;
            }
        };
        self.add(key, text(body, key.between()));
        None
    }
    /// Its own name, zero, four numbers of which the first is the beginning in milliseconds, then frames as in the tag
    fn chapter(&mut self, body: &[u8]) -> Option<()> {
        let (_, rest) = divide(0, body);
        let (at, mut rest) = (plain(rest.get(..4)?), rest.get(16..)?);
        let mut title = String::new();
        while let Some(head) = rest.get(..10) {
            // both ways to write a size say the same for the short ones
            let len = plain(&head[4..8]) as usize;
            let text = &rest[10..rest.len().min(10 + len)];
            if &head[..4] == b"TIT2" {
                title = match self::text(text, " ") {
                    Text::Known(s) => s,
                    Text::Old(b) => charset::decode(&b, charset::guess(&b)),
                };
                break;
            }
            rest = rest.get(10 + len..)?;
        }
        self.chapters.add(at as u64, 1000, &title);
        Some(())
    }
    /// A text with a name: `REPLAYGAIN_TRACK_GAIN`, zero, `-3.2 dB`
    fn named(&mut self, body: &[u8]) {
        let Some((&set, rest)) = body.split_first() else { return };
        let (name, value) = divide(set, rest);
        let word = |b| match values(set, b, ", ") {
            Text::Known(s) => s,
            Text::Old(b) => String::from_utf8_lossy(&b).into_owned(),
        };
        let name = word(name);
        field::loudness(&mut self.gain, &name, &word(value));
        if ["ALBUM ARTIST", "ALBUMARTIST"].iter().any(|n| name.eq_ignore_ascii_case(n)) {
            self.add(Key::AlbumArtist, values(set, value, ", "));
        }
    }
    /// RVA2: for whom, then for each speaker its number, 1/512 dB, and a peak of any width.
    fn volume(&mut self, body: &[u8]) {
        let end = body.iter().position(|&b| b == 0).unwrap_or(body.len());
        let album = body[..end].eq_ignore_ascii_case(b"album");
        let mut r = Rd::new(&body[(end + 1).min(body.len())..]);
        while let (Ok(speaker), Ok(gain), Ok(bits)) = (r.u8(), r.i16be(), r.u8()) {
            let Ok(peak) = r.take((bits as usize).div_ceil(8)) else { return };
            if speaker != 1 {
                continue;
            }
            let gain = Some((gain as i32 * 100 / 512) as i16);
            let peak = match bits {
                1..=32 => (peak.iter().fold(0u64, |v, &b| v << 8 | b as u64) << 15 >> (bits - 1)).min(65535) as u16,
                _ => 0,
            };
            let g = &mut self.gain;
            let (to, top) = if album { (&mut g.album, &mut g.album_peak) } else { (&mut g.track, &mut g.track_peak) };
            if to.is_none() {
                (*to, *top) = (gain, peak);
            }
            return;
        }
    }
    fn picture(&mut self, short: bool, body: &[u8]) -> Option<u32> {
        let head = if short { 5 } else { body.iter().skip(1).position(|&b| b == 0)? + 3 };
        let (head, desc) = body.split_at_checked(head)?;
        let rank = match head[head.len() - 1] {
            3 => 3,
            1 | 2 => 1, // icons
            _ => 2,
        };
        if rank <= self.cover_rank || head[1..].starts_with(b"-->") {
            return None;
        }
        // Descriptions end in one zero or two, not always as many as they should: the picture itself shows where it begins.
        let known = |b: &[u8]| b.starts_with(&[0xFF, 0xD8, 0xFF]) || b == b"\x89PNG";
        let skip = desc.windows(4).position(known).unwrap_or(desc.len() - divide(head[0], desc).1.len());
        if skip == desc.len() {
            return None;
        }
        self.cover_rank = rank;
        Some((head.len() + skip) as u32)
    }
    fn ape(&mut self, key: &[u8], value: &[u8], place: Place) {
        let is = |k: &str| key.eq_ignore_ascii_case(k.as_bytes());
        for (name, k) in [
            ("Title", Key::Title),
            ("Artist", Key::Artist),
            ("Album", Key::Album),
            ("Album Artist", Key::AlbumArtist),
            ("AlbumArtist", Key::AlbumArtist),
            ("TitleSort", Key::TitleSaid),
            ("ArtistSort", Key::ArtistSaid),
            ("AlbumSort", Key::AlbumSaid),
            ("AlbumArtistSort", Key::AlbumArtistSaid),
            ("Genre", Key::Genre),
            ("Composer", Key::Composer),
            ("Year", Key::Year),
            ("Track", Key::Track),
            ("Disc", Key::Disc),
            ("Compilation", Key::Compilation),
        ] {
            if is(name) {
                return self.add(k, values(3, value, k.between()));
            }
        }
        if is("Cover Art (Front)") && self.cover_rank < 3 {
            // a file name, zero, the picture
            let skip = value.iter().position(|&b| b == 0).map_or(0, |n| n as u32 + 1);
            if skip < place.len {
                self.cover = Place { at: place.at + skip as u64, len: place.len - skip, ..place };
                self.cover_rank = 3;
            }
        } else if is("Lyrics") && self.lyrics.len == 0 {
            self.lyrics = place;
        } else if let (Ok(k), Ok(v)) = (core::str::from_utf8(key), core::str::from_utf8(value)) {
            field::loudness(&mut self.gain, k, v);
        }
    }
}

fn join(parts: impl Iterator<Item = String>, between: &str) -> String {
    let mut out = String::new();
    for p in parts {
        let p = p.trim();
        if !p.is_empty() {
            if !out.is_empty() {
                out.push_str(between);
            }
            out.push_str(p);
        }
    }
    out
}
/// Bytes that may be in any old set
fn single(b: &[u8], between: &str) -> Text {
    match core::str::from_utf8(b) {
        Ok(s) if s.is_ascii() => Text::Known(join(s.split('\0').map(String::from), between)),
        _ => Text::Old(b.to_vec()),
    }
}
/// A text with its character set in front.
fn text(body: &[u8], between: &str) -> Text {
    match body.split_first() {
        Some((&set @ 0..=3, rest)) => values(set, rest, between),
        // no character set at all, the text begins at once
        _ => single(body, between),
    }
}
/// All values of a text field, joined. Sets as ID3v2 counts them: Latin-1, UTF-16 with a mark, UTF-16BE, UTF-8.
fn values(set: u8, b: &[u8], between: &str) -> Text {
    let marked = b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]);
    if set == 1 || set == 2 || marked {
        let s = utf16(b, set == 2);
        return hidden(&s).unwrap_or_else(|| Text::Known(join(s.split('\0').map(String::from), between)));
    }
    match core::str::from_utf8(b) {
        Ok(s) if set == 3 => hidden(s).unwrap_or_else(|| {
            Text::Known(join(s.trim_start_matches('\u{FEFF}').split('\0').map(String::from), between))
        }),
        _ => single(b, between),
    }
}
fn utf16(b: &[u8], mut big: bool) -> String {
    // Without a mark the first letter shows the order: most texts begin with a letter below U+0100.
    big |= b.len() >= 2 && b[0] == 0 && b[1] != 0;
    let mut units = Vec::with_capacity(b.len() / 2);
    for &c in b.as_chunks().0 {
        match c {
            [0xFF, 0xFE] => big = false,
            [0xFE, 0xFF] => big = true,
            _ => units.push(if big { u16::from_be_bytes(c) } else { u16::from_le_bytes(c) }),
        }
    }
    String::from_utf16_lossy(&units)
}
/// Korean bytes that a careless program took for Latin-1 and then stored as Unicode: `¾Æ` was `아`. In real Latin-1 text the
/// letters above 0x7F do not come only in such pairs.
fn hidden(s: &str) -> Option<Text> {
    let b: Vec<u8> = s.chars().map(|c| u8::try_from(c as u32).ok()).collect::<Option<_>>()?;
    let (mut i, mut hangul) = (0, false);
    while i < b.len() {
        if b[i] >= 0x80 {
            if !(0xA1..=0xC8).contains(&b[i]) || !(0xA1..=0xFE).contains(b.get(i + 1)?) {
                return None;
            }
            hangul |= b[i] >= 0xB0;
            i += 1;
        }
        i += 1;
    }
    hangul.then_some(Text::Old(b))
}
/// Splits behind the first zero of this character set.
fn divide(set: u8, b: &[u8]) -> (&[u8], &[u8]) {
    let wide = set == 1 || set == 2;
    let n = if wide {
        b.as_chunks::<2>().0.iter().position(|c| c == &[0, 0]).map(|n| n * 2)
    } else {
        b.iter().position(|&b| b == 0)
    };
    let n = n.unwrap_or(b.len());
    (&b[..n], &b[(n + 1 + wide as usize).min(b.len())..])
}

fn plain(b: &[u8]) -> u32 {
    b.iter().fold(0, |v, &b| v << 8 | b as u32)
}
/// Seven bits in each byte. Bytes that use the eighth were written by somebody who did not know.
fn syncsafe(b: &[u8]) -> u32 {
    if b.iter().any(|&b| b >= 0x80) {
        return plain(b);
    }
    b.iter().fold(0, |v, &b| v << 7 | b as u32)
}
/// Takes out the zeros that hide false frame starts.
fn squeeze(b: &mut Vec<u8>) {
    let mut ff = false;
    b.retain(|&x| {
        let stuffed = ff && x == 0;
        ff = x == 0xFF;
        !stuffed
    });
}
/// Do the bytes keep the promise that no 0xFF is followed by 0xE0 or more?
fn hides(b: &[u8]) -> bool {
    !b.windows(2).any(|p| p[0] == 0xFF && p[1] >= 0xE0)
}
/// Where in the file `n` bytes of a tag from `from` on end, the zeros put in between not counted.
fn stretch(w: &mut Win, from: u64, end: u64, n: u32) -> Res<u64> {
    let (mut at, mut left, mut ff) = (from, n, false);
    while at < end {
        let b = w.peek(at, (end - at).min(1024) as usize)?;
        if b.is_empty() {
            break;
        }
        for &x in b {
            if !(ff && x == 0) {
                if left == 0 {
                    return Ok(at);
                }
                left -= 1;
            }
            ff = x == 0xFF;
            at += 1;
        }
    }
    Ok(at)
}

/// Goes over all tags from `at` on, reads them if somebody wants to know, and tells where they end.
pub(crate) fn front(w: &mut Win, mut at: u64, mut tags: Option<&mut Tags>) -> Res<u64> {
    let all = w.len();
    for _ in 0..64 {
        let b = w.peek(at, 32)?;
        let size = len(b) as u64;
        if size == 0 || b[0] == b'T' {
            break;
        }
        if let Some(t) = &mut tags {
            let end = (at + size).min(all);
            let b: [u8; 32] = core::array::from_fn(|i| b.get(i).copied().unwrap_or(0));
            match b[0] {
                b'I' => read(w, b[3], b[5], at + 10, end, t)?,
                _ => ape(w, at + 32, end, plain_le(&b[16..20]), t)?,
            }
        }
        if at + size > all {
            // The size is wrong: the sound begins somewhere behind this header.
            return Ok(at + 10);
        }
        at += size;
    }
    Ok(at)
}

/// The length of the tag that begins with these bytes, 0 if none does.
pub(crate) fn len(b: &[u8]) -> u32 {
    if b.len() >= 10 && b.starts_with(b"ID3") && b[3] < 0xFF && b[4] < 0xFF {
        let foot = if b[3] >= 4 && b[5] & 0x10 != 0 { 10 } else { 0 };
        return syncsafe(&b[6..10]).saturating_add(10 + foot);
    }
    if b.len() >= 32 && b.starts_with(b"APETAGEX") {
        return plain_le(&b[12..16]).saturating_add(32);
    }
    if b.starts_with(b"TAG") {
        128
    } else {
        0
    }
}

/// The frames of one ID3v2 tag.
fn read(w: &mut Win, version: u8, flags: u8, mut at: u64, end: u64, tags: &mut Tags) -> Res<()> {
    // 0x40 in 2.2: packed in a way that never got written down
    if !(2..=4).contains(&version) || version == 2 && flags & 0x40 != 0 {
        return Ok(());
    }
    if flags & 0x40 != 0 {
        let b = w.peek(at, 4)?;
        at += if version == 4 { syncsafe(b) } else { plain(b).saturating_add(4) } as u64;
    }
    let unsync = flags & 0x80 != 0;
    // Up to 2.3 the zeros go into the tag as a whole and sizes do not count them; in 2.4 into each frame, and they do.
    let mut whole = unsync && version < 4;
    let head = if version == 2 { 6 } else { 10 };
    let mut b = Vec::new();
    for _ in 0..4096 {
        if at + head as u64 >= end {
            break;
        }
        b.clear();
        b.extend_from_slice(w.peek(at, (end - at).min((head + TEXT) as u64) as usize)?);
        whole &= hides(&b);
        if whole {
            squeeze(&mut b);
        }
        if b.len() < head || !b[..3].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            break;
        }
        let mut id = [b[0], b[1], b[2], b[3]];
        // iTunes put short names into long fields
        let short = version == 2 || matches!(id[3], 0 | b' ');
        id[3] *= !short as u8;
        let marks = if version == 2 { 0 } else { b[9] };
        let set = |bit: u8| (marks & bit != 0) as usize;
        // the size, what stands before the contents, and whether these are packed or locked
        let (len, skip, packed) = match version {
            2 => (plain(&b[3..6]), 0, false),
            3 => (plain(&b[4..8]), set(0x20), marks & 0xC0 != 0),
            _ => (size4(w, at + 10, end, &b[4..8])?, set(0x40) + set(1) * 4, marks & 0x0C != 0),
        };
        // where the contents begin and end in the file
        let (from, to) = if whole {
            let from = stretch(w, at, end, (head + skip) as u32)?;
            (from, stretch(w, at, end, len.saturating_add(head as u32))?)
        } else {
            (at + (head + skip) as u64, at + head as u64 + len as u64)
        };
        if to > end || to <= at {
            break;
        }
        at = to;
        if packed || from >= to {
            continue;
        }
        b.truncate(head.saturating_add(len as usize));
        b.drain(..(head + skip).min(b.len()));
        let alone = version == 4 && (unsync || marks & 2 != 0) && hides(&b);
        if alone {
            squeeze(&mut b);
        }
        let kind = if whole || alone { Wrapping::Unsync } else { Wrapping::Plain };
        let place = |at: u64| Place { at, len: (to - at) as u32, kind };
        if let Some(n) = tags.frame(&id[..4 - short as usize], &b, place(from)) {
            tags.cover = place(if whole || alone { stretch(w, from, to, n)? } else { from + n as u64 });
        }
    }
    Ok(())
}
/// Sizes in ID3v2.4 have seven bits in each byte, except in tags by old versions of iTunes. What follows tells.
fn size4(w: &mut Win, from: u64, end: u64, b: &[u8]) -> Res<u32> {
    let (a, b) = (syncsafe(b), plain(b));
    if a == b {
        return Ok(a);
    }
    let mut fits = |n: u32| -> Res<bool> {
        let at = from + n as u64;
        if at >= end {
            return Ok(at == end);
        }
        let id = w.peek(at, (end - at).min(4) as usize)?;
        Ok(id.iter().all(|&c| c == 0) || id.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
    };
    Ok(if !fits(a)? && fits(b)? { b } else { a })
}

fn plain_le(b: &[u8]) -> u32 {
    b.iter().rev().fold(0, |v, &b| v << 8 | b as u32)
}
/// The items of an APEv2 tag.
fn ape(w: &mut Win, mut at: u64, end: u64, count: u32, tags: &mut Tags) -> Res<()> {
    for _ in 0..count.min(256) {
        let b = w.peek(at, end.saturating_sub(at).min(TEXT as u64) as usize)?;
        if b.len() < 11 {
            break;
        }
        let len = plain_le(&b[..4]);
        let Some(n) = b[8..].iter().position(|&c| c == 0) else { break };
        let from = at + 9 + n as u64;
        if from + len as u64 > end {
            break;
        }
        let value = &b[9 + n..];
        let value = &value[..value.len().min(len as usize)];
        if b[8..8 + n].eq_ignore_ascii_case(b"cuesheet") && len as usize <= chapters::LONGEST {
            let mut b = zeros(len as usize)?;
            w.copy(from, &mut b)?;
            tags.sheet = chapters::text(&b);
        } else {
            tags.ape(&b[8..8 + n], value, Place { at: from, len, kind: Wrapping::Plain });
        }
        at = from + len as u64;
    }
    Ok(())
}

/// Goes over the tags behind the sound from the last one to the first, and tells where the sound ends.
pub(crate) fn back(w: &mut Win, mut tags: Option<&mut Tags>) -> Res<u64> {
    let mut end = w.len();
    let mut v1 = [0; 128];
    // more than one step back needs, so that all of them fall into one read
    w.peek(end.saturating_sub(8192), 8192)?;
    for _ in 0..16 {
        let n = end.min(5120);
        let tail = w.peek(end - n, n as usize)?.to_vec();
        let last = |n: usize| tail.len().checked_sub(n).map_or(&[][..], |at| &tail[at..]);
        let size = if last(32).starts_with(b"APETAGEX") {
            let b = last(32);
            let (size, count) = (plain_le(&b[12..16]) as u64, plain_le(&b[16..20]));
            if let (Some(t), 32..) = (&mut tags, size) {
                ape(w, end.saturating_sub(size), end - 32, count, t)?;
            }
            size + if b[23] & 0x80 != 0 { 32 } else { 0 }
        } else if tail.ends_with(b"LYRICS200") && tail.len() >= 15 {
            last(15)[..6].iter().fold(0, |v, &c| v * 10 + c.wrapping_sub(b'0').min(9) as u64) + 15
        } else if tail.ends_with(b"LYRICSEND") {
            tail.windows(11).rposition(|c| c == b"LYRICSBEGIN").map_or(0, |at| (tail.len() - at) as u64)
        } else if last(10).starts_with(b"3DI") {
            syncsafe(last(4)) as u64 + 20
        } else if last(128).starts_with(b"TAG") {
            v1.copy_from_slice(last(128));
            if last(128 + 227).starts_with(b"TAG+") {
                128 + 227
            } else {
                128
            }
        } else {
            break;
        };
        if size == 0 || size > end {
            break;
        }
        end -= size;
    }
    // the poorest of all tags comes last
    if let (Some(t), b"TAG") = (tags, &v1[..3]) {
        for (key, at) in [(Key::Title, 3), (Key::Artist, 33), (Key::Album, 63)] {
            // If the end of the field cut a letter of two bytes in half, `decode` leaves it out.
            t.old(key, &v1[at..at + 30]);
        }
        t.old(Key::Year, &v1[93..97]);
        if v1[125] == 0 && v1[126] != 0 {
            t.add(Key::Track, Text::Known(alloc::format!("{}", v1[126])));
        }
        // Zero would be the blues, but most often it is a field that nobody has filled in.
        if let Some(name) = field::genre_name(v1[127]).filter(|_| v1[127] > 0) {
            t.add(Key::Genre, Text::Known(name.into()));
        }
    }
    Ok(end)
}

/// A piece of an unsynchronised tag, with the zeros taken out as it is read.
struct Unsync {
    src: Box<dyn Source>,
    place: Place,
    len: u64,
    /// Where in the file every `EVERY`th byte lies, and whether an 0xFF is just before it
    marks: Vec<(u32, bool)>,
}
const EVERY: u64 = 4096;
pub(crate) fn unsync(mut src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let (mut len, mut ff, mut marks) = (0, false, Vec::new());
    marks.try_reserve_exact(place.len as usize / EVERY as usize + 1).map_err(|_| Error::NoMemory)?;
    let mut buf = alloc::vec![0; 16 << 10];
    let mut done = 0;
    while done < place.len {
        let n = buf.len().min((place.len - done) as usize);
        src.read_full(place.at + done as u64, &mut buf[..n])?;
        for (i, &x) in buf[..n].iter().enumerate() {
            if ff && x >= 0xE0 {
                // This cannot be in such a tag: it only claims to be one.
                return crate::at_place(src, Place { kind: Wrapping::Plain, ..place });
            }
            if !(ff && x == 0) {
                if len % EVERY == 0 {
                    marks.push((done + i as u32, ff));
                }
                len += 1;
            }
            ff = x == 0xFF;
        }
        done += n as u32;
    }
    Ok(Box::new(Unsync { src, place, len, marks }))
}
impl Source for Unsync {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let Some(&(mut from, mut ff)) = self.marks.get((at / EVERY) as usize).filter(|_| at < self.len) else {
            return Ok(0);
        };
        let (mut skip, mut n) = (at % EVERY, 0);
        let mut part = [0; 512];
        while n < buf.len() && from < self.place.len {
            let k = part.len().min((self.place.len - from) as usize);
            self.src.read_full(self.place.at + from as u64, &mut part[..k])?;
            for &x in &part[..k] {
                if !(ff && x == 0) {
                    if skip > 0 {
                        skip -= 1;
                    } else if n < buf.len() {
                        buf[n] = x;
                        n += 1;
                    }
                }
                ff = x == 0xFF;
            }
            from += k as u32;
        }
        Ok(n)
    }
}

/// USLT as text, SYLT as LRC. Both begin with the character set and a language.
/// SYLT then gives the time unit (1 for MPEG frames, 2 for milliseconds) and kind.
/// A USLT description never starts with such a control character.
pub(crate) fn lyrics(mut src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let mut b = zeros(place.len.min(LYRICS) as usize)?;
    src.read_full(place.at, &mut b)?;
    // The mark of UTF-16 is itself one of the pairs that get a zero put in between.
    if b.windows(3).take(64).any(|c| c == [0xFF, 0, 0xFE]) {
        squeeze(&mut b);
    }
    if b.len() < 5 {
        return Err(Error::Short);
    }
    let (head, rest) = b.split_at(4);
    let timed = matches!(rest[0], 1 | 2) && rest.get(1).is_some_and(|&k| k <= 8);
    let frame = if timed && rest[0] == 1 { Some(crate::frames::time_base(&mut *src)?) } else { None };
    let set = head[0];
    let mut rest = divide(set, &rest[if timed { 2 } else { 0 }..]).1;
    // pieces of text, and the time that stands behind each
    let mut pieces = Vec::new();
    loop {
        let (s, behind) = divide(set, rest);
        if !timed {
            pieces.push((s, 0));
            break;
        }
        let Some((time, next)) = behind.split_at_checked(4) else { break };
        let t = plain(time);
        let ms = frame.map_or(t, |h| (t as u64 * h.frames as u64 * 1000 / h.rate as u64).min(u32::MAX as u64) as u32);
        pieces.push((s, ms));
        rest = next;
    }
    let wide = set == 1 || set == 2;
    // All lines together tell more about an old character set than each for itself.
    let all = pieces.iter().map(|p| p.0).collect::<Vec<_>>().join(&b'\n');
    let old = if wide || set == 3 && core::str::from_utf8(&all).is_ok() { Charset::Utf8 } else { charset::guess(&all) };
    let word = |b| if wide { utf16(b, set == 2) } else { charset::decode(b, old) };
    let mut pieces: Vec<_> = pieces.into_iter().map(|(b, ms)| (word(b), ms)).collect();
    if old == Charset::Utf8 {
        // Korean bytes that were taken for Latin-1: then every line is that way.
        let korean = |s: &str| match hidden(s) {
            Some(Text::Old(b)) => Some(charset::decode(&b, Charset::Cp949)),
            _ => s.is_ascii().then(|| s.into()),
        };
        if let Some(better) = pieces.iter().map(|(s, ms)| Some((korean(s)?, *ms))).collect() {
            pieces = better;
        }
    }
    let out = if timed { lrc(&pieces) } else { pieces.into_iter().map(|p| p.0).collect() };
    Ok(Box::new(Arc::new(out.into_bytes())))
}
/// Each piece is a line, or a syllable: then a line break stands before the first of each line.
fn lrc(pieces: &[(String, u32)]) -> String {
    let syllables = pieces.iter().any(|p| p.0.starts_with(['\n', '\r']));
    let mut out = String::new();
    for (i, (s, ms)) in pieces.iter().enumerate() {
        let line = s.trim_matches(['\n', '\r']);
        if i == 0 || !syllables || line.len() < s.len() {
            if i > 0 {
                out.push('\n');
            }
            let (fraction, width) = if ms.is_multiple_of(10) { (ms / 10 % 100, 2) } else { (ms % 1000, 3) };
            out.push_str(&alloc::format!("[{:02}:{:02}.{fraction:0width$}]", ms / 60_000, ms / 1000 % 60));
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::{damaged, seven, Counted, Row};
    use crate::{at_place, probe, Codec, Stream};

    #[derive(Clone, Copy, Default)]
    struct How {
        version: u8,
        /// Zeros behind each 0xFF that needs one, over the whole tag (2.2, 2.3) or in each frame (2.4)
        unsync: bool,
        /// Sizes of 2.4 as old iTunes wrote them
        plain: bool,
        /// Something between header and frames
        extended: bool,
    }
    fn stuff(b: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for (i, &x) in b.iter().enumerate() {
            out.push(x);
            if x == 0xFF && b.get(i + 1).is_none_or(|&n| n == 0 || n >= 0xE0) {
                out.push(0);
            }
        }
        out
    }
    /// A tag of these frames, then a few MP3 frames.
    fn file(how: How, frames: &[(&str, Vec<u8>)]) -> Counted {
        let mut b = Vec::new();
        if how.extended {
            b.extend(if how.version == 4 {
                [0, 0, 0, 6, 1, 0].to_vec()
            } else {
                [0, 0, 0, 6, 0, 0, 0, 0, 0, 0].to_vec()
            });
        }
        for (id, body) in frames {
            let inside = how.unsync && how.version == 4;
            let body = if inside { stuff(body) } else { body.clone() };
            b.extend(id.as_bytes());
            let n = body.len();
            match how.version {
                2 => b.extend(&(n as u32).to_be_bytes()[1..]),
                4 if !how.plain => b.extend(seven(n)),
                _ => b.extend((n as u32).to_be_bytes()),
            }
            if how.version > 2 {
                b.extend([0, inside as u8 * 2]);
            }
            b.extend(body);
        }
        b.extend([0; 40]);
        if how.unsync && how.version < 4 {
            b = stuff(&b);
        }
        let marks = (how.unsync as u8) << 7 | (how.extended as u8) << 6;
        let mut all = [&b"ID3"[..], &[how.version, 0, marks], &seven(b.len()), &b].concat();
        let mut row = Row::new();
        for _ in 0..5 {
            row.frame(9, 0);
        }
        all.extend(&row.data);
        Counted::new(all)
    }
    fn text(set: u8, s: &str) -> Vec<u8> {
        let mut b = alloc::vec![set];
        match set {
            1 => b.extend([0xFFu8, 0xFE].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes))),
            2 => b.extend(s.encode_utf16().flat_map(u16::to_be_bytes)),
            _ => b.extend(s.as_bytes()),
        }
        b
    }
    fn info(f: &Counted) -> Info {
        probe(&mut f.clone(), "a.mp3").unwrap()
    }
    fn contents(f: &Counted, p: Place) -> Vec<u8> {
        let mut s = at_place(Box::new(f.clone()), p).unwrap();
        let mut b = alloc::vec![0; s.len() as usize];
        s.read_full(0, &mut b).unwrap();
        b
    }
    const PLAIN: How = How { version: 3, unsync: false, plain: false, extended: false };

    #[test]
    fn how_names_are_read() {
        let four = |i: &Info| {
            let s = &i.said;
            [&s.title, &s.artist, &s.album, &s.album_artist].map(|s| s.clone())
        };
        let all = ["なつ", "Utada, Hikaru", "はる", "あき"];
        for (version, ids) in [(3, ["TSOT", "TSOP", "TSOA", "TSO2"]), (2, ["TST", "TSP", "TSA", "TS2"])] {
            let frames: Vec<_> = ids.iter().zip(all).map(|(&id, s)| (id, text(1, s))).collect();
            assert_eq!(four(&info(&file(How { version, ..PLAIN }, &frames))), all, "{version}");
        }
        let mut tags = crate::vorbis_comment::Tags::default();
        for (kind, s) in [b"sonm", b"soar", b"soal", b"soaa"].into_iter().zip(all) {
            tags.add(crate::mp4::name(kind), s.as_bytes().to_vec());
        }
        let sound = Stream {
            codec: Codec::Alac,
            rate: 44_100,
            channels: 2,
            bits: 16,
            extra: Vec::new(),
            start: 0,
            frames: None,
            guess: 0,
            packet_frames: 1,
            packet_bytes: 1,
            pcm: None,
            whole: None,
        };
        let mut i = tags.finish(&sound, 0);
        assert_eq!((four(&i), &i.title[..], &i.artist[..]), (all.map(String::from), "", ""));
        i.said = Default::default();
        for (key, s) in ["TITLESORT", "WM/ArtistSortOrder", "AlbumSort", "ALBUMARTISTSORT"].into_iter().zip(all) {
            crate::apev2::field_value(&mut i, key, s);
        }
        assert_eq!(four(&i), all);
    }

    #[test]
    fn folder_hint_only_from_old_fields() {
        let mut hint = None;
        let mut song = file(PLAIN, &[("TIT2", b"\0\xd2\xe8\xf5\xe8\xe9 \xf1\xe0\xe4".to_vec())]);
        let i = crate::probe_in(&mut song, "a.mp3", &mut hint).unwrap();
        assert_eq!(i.title, "Тихий сад");
        assert_eq!(hint, Some(Charset::Cp1251));
        let mut next = file(PLAIN, &[("TIT2", text(3, "꽃잎"))]);
        assert_eq!(crate::probe_in(&mut next, "b.mp3", &mut hint).unwrap().title, "꽃잎");
        assert_eq!(hint, Some(Charset::Cp1251));
    }

    #[test]
    fn every_version_says_the_same() {
        let title = "봄날 ÿþ ａ";
        let picture =
            [&[0xFF, 0xD8, 0xFF, 0xE0, 0, 16][..], &[0xFF, 0, 0xFF, 0xD9, 1, 0xFF], &[7; 9000], &[0xFF]].concat();
        for version in 2..=4 {
            for set in 1..=3u8 {
                for bits in 0..8 {
                    let how = How {
                        version,
                        unsync: bits & 1 != 0,
                        plain: bits & 2 != 0 && version == 4,
                        extended: bits & 4 != 0 && version > 2,
                    };
                    let name = |short: &'static str, long: &'static str| if version == 2 { short } else { long };
                    let mut apic = text(0, if version == 2 { "PNG" } else { "image/png\0" });
                    apic[0] = set;
                    apic.push(3);
                    apic.extend(&text(set, "x\0")[1..]);
                    let small = [&apic[..], b"\xFF\xD8\xFF small"].concat();
                    let mut icon = small.clone();
                    let at = icon.iter().rposition(|&b| b == 3).unwrap();
                    icon[at] = 1;
                    apic.extend(&picture);
                    let f = file(
                        how,
                        &[
                            (name("PIC", "APIC"), icon),
                            (name("TT2", "TIT2"), text(set, title)),
                            (name("PIC", "APIC"), apic),
                            (name("TP1", "TPE1"), text(set, "One\0Two\0")),
                            (name("PIC", "APIC"), small),
                            (name("TCO", "TCON"), text(set, "(17)")),
                            (name("TRK", "TRCK"), text(set, "3/12")),
                            (name("TPA", "TPOS"), text(set, "1/2\0")),
                            (name("TYE", if version == 4 { "TDRC" } else { "TYER" }), text(set, "2017-02-13")),
                            (name("TCP", "TCMP"), text(set, "1")),
                            (name("TAL", "TALB"), text(set, "Ａalbum")),
                            (name("TXX", "TXXX"), text(set, "REPLAYGAIN_TRACK_GAIN\0-7.03 dB")),
                            (name("TCM", "TCOM"), text(set, "")),
                        ],
                    );
                    let i = info(&f);
                    let why = (version, set, bits);
                    assert_eq!((&i.title[..], &i.artist[..], &i.album[..]), (title, "One, Two", "Ａalbum"), "{why:?}");
                    assert_eq!((&i.genre[..], i.track, i.tracks, i.disc, i.discs), ("Rock", 3, 12, 1, 2), "{why:?}");
                    assert_eq!((i.year, i.compilation, i.gain.track, &i.composer[..]), (2017, true, Some(-703), ""));
                    assert!(contents(&f, i.cover) == picture, "{why:?} {:?}", i.cover);
                    assert_eq!(f.open().unwrap().stream().guess, 5 * 1152);
                }
            }
        }
    }
    #[test]
    fn a_long_hidden_picture_from_any_place() {
        let mut r = ft_base::Rng::new(6);
        let mut picture = b"\xFF\xD8\xFF".to_vec();
        picture.extend((0..70_000).map(|_| [0xFF, 0, 0xE0, 1][r.below(4) as usize]));
        let body = [&b"\0image/jpeg\0\x03\0"[..], &picture].concat();
        let f = file(How { unsync: true, ..PLAIN }, &[("APIC", body), ("TIT2", text(3, "behind"))]);
        let i = info(&f);
        assert_eq!((&i.title[..], i.cover.kind), ("behind", Wrapping::Unsync));
        let mut s = at_place(Box::new(f.clone()), i.cover).unwrap();
        assert_eq!(s.len(), picture.len() as u64);
        for _ in 0..500 {
            let (at, mut b) = (r.below(71_000) as usize, alloc::vec![0; r.below(3000) as usize]);
            let n = s.read_at(at as u64, &mut b).unwrap();
            let want = &picture[at.min(picture.len())..(at + b.len()).min(picture.len())];
            assert_eq!(&b[..n], want);
        }
        // says that it hides zeros, but does not
        let f = Counted::new([&b"ID3\x04\0\x80\0\0\0\x22APIC\0\0\0\x18\0\0\0image/jpeg\0\x03\0\xFF\xD8\xFF\0\xFF\xE0\xFF\0\xFF\xD9"[..], &file(PLAIN, &[]).data].concat());
        assert_eq!(contents(&f, info(&f).cover), b"\xFF\xD8\xFF\0\xFF\xE0\xFF\0\xFF\xD9");
    }
    #[test]
    fn words() {
        let f = file(PLAIN, &[("USLT", [&text(3, "")[..], b"kor", b"about\0", "가사\n둘".as_bytes()].concat())]);
        assert_eq!(contents(&f, info(&f).lyrics), "가사\n둘".as_bytes());
        for unsync in [false, true] {
            let body = [&[1][..], b"kor", &text(1, "\0")[1..], &text(1, "눈")[1..]].concat();
            let f = file(How { unsync, ..PLAIN }, &[("USLT", body)]);
            assert_eq!(contents(&f, info(&f).lyrics), "눈".as_bytes());
        }
        // in old letters, with the zero at the end that some writers put there
        for old in [&b"\xBA\xBD\xB3\xAF\n\xB0\xA1\xBB\xE7"[..], b"\xBA\xBD\xB3\xAF\n\xB0\xA1\xBB\xE7\0"] {
            let f = file(PLAIN, &[("USLT", [&b"\0kor\0"[..], old].concat())]);
            assert_eq!(contents(&f, info(&f).lyrics), "봄날\n가사".as_bytes());
        }
        let old = [&b"\0kor\x02\x01\0"[..], b"\xBA\xBD\0\0\0\0\0", b"\xB3\xAF\0\0\0\x03\xE8"].concat();
        let f = file(PLAIN, &[("SYLT", old)]);
        assert_eq!(contents(&f, info(&f).lyrics), "[00:00.00]봄\n[00:01.00]날".as_bytes());
        // taken for Latin-1 and stored as Unicode
        let wrong: String = b"\xBA\xBD\xB3\xAF\n(la) \xB0\xA1\xBB\xE7".iter().map(|&b| b as char).collect();
        for set in [1, 3] {
            let body = [&[set][..], b"kor", &text(set, "\0")[1..], &text(set, &wrong)[1..]].concat();
            let f = file(PLAIN, &[("USLT", body)]);
            assert_eq!(contents(&f, info(&f).lyrics), "봄날\n(la) 가사".as_bytes());
        }
        // with times: lines, and syllables; preferred over text without
        let line = |s: &str, ms: u32| [s.as_bytes(), &[0], &ms.to_be_bytes()].concat();
        let lines = [b"\x03eng\x02\x01\0".to_vec(), line("one", 1500), line("둘", 61_230)].concat();
        let f = file(PLAIN, &[("USLT", b"\x03eng\0plain".to_vec()), ("SYLT", lines)]);
        assert_eq!(contents(&f, info(&f).lyrics), "[00:01.50]one\n[01:01.23]둘".as_bytes());
        let parts = [b"\x03eng\x02\x01\0".to_vec(), line("su", 0), line("per", 100), line("\nman", 3_600_000)].concat();
        let f = file(PLAIN, &[("SYLT", parts)]);
        assert_eq!(contents(&f, info(&f).lyrics), "[00:00.00]super\n[60:00.00]man".as_bytes());
    }
    #[test]
    fn lyrics_in_mpeg_frames_keep_their_time() {
        for (unit, stamp, ms) in [(1, 441u32, 11_520), (1, 1, 26), (2, 1234, 1234)] {
            let sylt = [&b"\x03eng"[..], &[unit, 1, 0], b"one\0", &stamp.to_be_bytes()].concat();
            let f = file(PLAIN, &[("USLT", b"\x03eng\0plain".to_vec()), ("SYLT", sylt)]);
            let words = contents(&f, info(&f).lyrics);
            let lines = ft_text::lyrics::parse(&words, ft_text::lyrics::Kind::Lrc).lines;
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].ms, Some(ms));
            assert_eq!(lines[0].text, "one");
        }
    }
    #[test]
    fn words_as_they_are() {
        // UTF-8 that would also be a letter of an old set, and text that ends in zeros
        for word in ["Motörhead", "Hör zu\nfür", "Ñu", "É", "Ő", "Łódź", "Zoë"] {
            let f = file(PLAIN, &[("USLT", [b"\x03eng\0", word.as_bytes()].concat())]);
            assert_eq!(String::from_utf8(contents(&f, info(&f).lyrics)).unwrap(), word);
            let body = [&b"\x01eng"[..], &text(1, "\0")[1..], &text(1, word)[1..], &[0; 4]].concat();
            let f = file(PLAIN, &[("USLT", body)]);
            assert_eq!(String::from_utf8(contents(&f, info(&f).lyrics)).unwrap(), word);
        }
        // every letter of Europe by itself, said to be UTF-8
        for c in 'À'..='ž' {
            for word in [alloc::format!("{c}"), alloc::format!("a{c}b")] {
                let f = file(PLAIN, &[("USLT", [b"\x03eng\0", word.as_bytes()].concat())]);
                assert_eq!(String::from_utf8(contents(&f, info(&f).lyrics)).unwrap(), word);
            }
        }
    }
    #[test]
    fn the_last_letter_of_30() {
        for (old, name) in [
            (&b"La chanson de monsieur Andr\xE9 \xE9"[..], "La chanson de monsieur André é"),
            (b"Les amis de la chanson fran\xE7\xE9e", "Les amis de la chanson françée"),
            (b"Une chanson pour la petite Zo\xE9", "Une chanson pour la petite Zoé"),
        ] {
            assert_eq!(old.len(), 30);
            let mut v1 = [&b"TAG"[..], &[0; 125]].concat();
            v1[3..33].copy_from_slice(old);
            assert_eq!(info(&Counted::new([&file(PLAIN, &[]).data[..], &v1].concat())).title, name);
        }
    }
    #[test]
    fn loudness() {
        let rva = |name: &[u8], gain: i16, bits: u8, peak: &[u8]| {
            [name, &[0, 5, 0, 1, 0, 1], &gain.to_be_bytes(), &[bits], peak].concat()
        };
        let f = file(
            How { version: 4, ..PLAIN },
            &[("RVA2", rva(b"track", -3072, 16, &[0x40, 0])), ("RVA2", rva(b"ALBUM", 512, 0, &[]))],
        );
        let g = info(&f).gain;
        assert_eq!((g.track, g.album, g.track_peak, g.album_peak), (Some(-600), Some(100), 16384, 0));
        let f =
            file(PLAIN, &[("TXXX", text(3, "replaygain_album_peak\0 0.5")), ("TXXX", text(3, "ALBUM ARTIST\0Many"))]);
        assert_eq!((info(&f).gain.album_peak, &info(&f).album_artist[..]), (16384, "Many"));
    }
    #[test]
    fn behind_the_sound() {
        let item = |key: &str, value: &str| {
            [&(value.len() as u32).to_le_bytes()[..], &[0; 4], key.as_bytes(), &[0], value.as_bytes()].concat()
        };
        let items = [
            item("TITLE", "에이프"),
            item("Artist", "Who"),
            item("Track", "7/8"),
            item("REPLAYGAIN_TRACK_GAIN", "+1.50 dB"),
            item("Cover Art (Front)", "a.jpg\0\u{1}\u{2}"),
        ];
        let size = (items.concat().len() as u32 + 32).to_le_bytes();
        let foot = |bits: u8| [&b"APETAGEX\xD0\x07\0\0"[..], &size, &[5, 0, 0, 0, 0, 0, 0, bits], &[0; 8]].concat();
        let ape = [foot(0xA0), items.concat(), foot(0x80)].concat();
        let mut v1 = [&b"TAG"[..], &[0; 125]].concat();
        v1[3..13].copy_from_slice(b"Not wanted");
        v1[63..68].copy_from_slice(b"Album");
        v1[93..97].copy_from_slice(b"1998");
        (v1[126], v1[127]) = (9, 13);
        let lyrics = b"LYRICSBEGINla la laLYRICSEND";
        let sound = file(PLAIN, &[("TPE1", text(3, "First"))]);
        let f = Counted::new([&sound.data[..], lyrics, &ape, &v1].concat());
        let i = info(&f);
        assert_eq!((&i.title[..], &i.artist[..], &i.album[..], &i.genre[..]), ("에이프", "First", "Album", "Pop"));
        assert_eq!((i.track, i.tracks, i.year, i.gain.track), (7, 8, 1998, Some(150)));
        assert_eq!(contents(&f, i.cover), [1, 2]);
        assert_eq!(f.open().unwrap().stream().guess, 5 * 1152);
        // the whole of what is wanted stands in front: the end is not read
        let f = file(
            PLAIN,
            &[
                ("TIT2", text(3, "a")),
                ("TPE1", text(3, "b")),
                ("TXXX", text(3, "REPLAYGAIN_TRACK_GAIN\0+0")),
                ("PRIV", alloc::vec![0; 30_000]),
            ],
        );
        info(&f);
        assert_eq!(f.cost().0, 2);
    }
    #[test]
    fn tags_that_swallow_the_sound() {
        // Behind 14 bytes that look like the end of Lyrics3, an APE tag claims all the rest.
        let sound = file(PLAIN, &[]).data;
        let size = (sound.len() as u32 + 32).to_le_bytes();
        let foot = [&b"APETAGEX\xD0\x07\0\0"[..], &size, &[0; 16]].concat();
        for junk in [&b"LYRICS200"[..], b"12345LYRICS200", b"000000LYRICS200"] {
            let f = Counted::new([junk, &sound, &foot].concat());
            info(&f);
            f.open().unwrap();
        }
    }
    #[test]
    fn wrong_sizes() {
        // the size of the tag: too large for the file, too small
        for size in [seven(5_000_000), seven(12), [0; 4], [0x80, 0, 0, 0xFF]] {
            let mut d = file(PLAIN, &[("TIT2", text(3, "Title")), ("TPE1", text(3, "Artist"))]).data.to_vec();
            d[6..10].copy_from_slice(&size);
            let f = Counted::new(d);
            assert_eq!(f.open().unwrap().stream().guess, 5 * 1152, "{size:?}");
            info(&f);
        }
        // a frame that claims more than the tag has ends the tag, not the program
        let mut d = file(PLAIN, &[("TIT2", text(3, "Title")), ("TPE1", text(3, "Artist"))]).data.to_vec();
        d[10 + 16 + 4..10 + 16 + 8].fill(0xFF);
        let i = info(&Counted::new(d));
        assert_eq!((&i.title[..], &i.artist[..]), ("Title", ""));
        // short names in the long fields of 2.3
        let f = file(PLAIN, &[("TT2\0", text(3, "Title")), ("TP1 ", text(3, "Artist"))]);
        assert_eq!((&info(&f).title[..], &info(&f).artist[..]), ("Title", "Artist"));
    }
    #[test]
    fn damaged_tags() {
        let lines = [&b"\x01eng\x02\x01\xFF\xFE\0\0"[..], b"\xFF\xFEa\0\0\0\0\0\0\x01", b"b\0\0\0\0\0\x01\0"].concat();
        let ape = [&b"\x02\0\0\0\0\0\0\0Track\x001/2APETAGEX\xD0\x07\0\0\x30\0\0\0\x01"[..], &[0; 11]].concat();
        let mut files = Vec::new();
        for (version, unsync) in [(2, false), (3, true), (4, false), (4, true)] {
            let how = How { version, unsync, plain: false, extended: version > 2 };
            let name = |short: &'static str, long: &'static str| if version == 2 { short } else { long };
            let frames = [
                (name("TT2", "TIT2"), text(1, "봄\0날")),
                (name("TP1", "TPE1"), b"\0\xBA\xBD\xB3\xAF".to_vec()),
                (name("TXX", "TXXX"), text(3, "REPLAYGAIN_TRACK_GAIN\0-7 dB")),
                (name("RVA", "RVA2"), b"track\0\x01\xF4\0\x10\x40\0".to_vec()),
                (name("PIC", "APIC"), b"\0PNG\x03x\0\xFF\xD8\xFF\0\xE0".to_vec()),
                (name("ULT", "USLT"), text(3, "engx\0words")),
                (name("SLT", "SYLT"), lines.clone()),
            ];
            files.push([&file(how, &frames).data[..], &ape].concat());
        }
        damaged(&files, "", 5, 20_000);
    }
    #[test]
    fn old_korean_letters() {
        // 봄날, 방탄소년단
        let (song, who) = (b"\xBA\xBD\xB3\xAF", b"\xB9\xE6\xC5\xBA\xBC\xD2\xB3\xE2\xB4\xDC");

        // said to be Latin-1, the usual case; even the character set is missing
        let f = file(PLAIN, &[("TIT2", [&[0], &song[..]].concat()), ("TPE1", who.to_vec())]);
        assert_eq!((&info(&f).title[..], &info(&f).artist[..]), ("봄날", "방탄소년단"));
        // said to be UTF-8; turned from Latin-1 into Unicode by a program that did not know better
        let wide: String = who.iter().map(|&b| b as char).collect();
        for set in [1, 3] {
            let f = file(PLAIN, &[("TIT2", [&[3], &song[..]].concat()), ("TPE1", text(set, &wide))]);
            assert_eq!((&info(&f).title[..], &info(&f).artist[..]), ("봄날", "방탄소년단"));
        }
        // names of western people stay as they are
        for name in ["Café del Mar", "Björk", "Zoé", "Mötley Crüe", "Señor Coconut", "Çelik"] {
            for set in [1, 3] {
                assert_eq!(info(&file(PLAIN, &[("TPE1", text(set, name))])).artist, name);
            }
        }
        // ID3v1 cuts after 30 bytes, here in the middle of a letter
        let mut v1 = [&b"TAG"[..], &[0; 125]].concat();
        v1[3] = b'a';
        v1[4..33].copy_from_slice(&who.repeat(3)[..29]);
        v1[33..37].copy_from_slice(song);
        let f = Counted::new([&file(PLAIN, &[]).data[..], &v1].concat());
        assert_eq!((&info(&f).title[..], &info(&f).artist[..]), ("a방탄소년단방탄소년단방탄소년", "봄날"));
    }
}
