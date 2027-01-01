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
    /// Rank, not just presence: tiny file icons should never win over album artwork.
    cover_rank: u8,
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
        let rank = match kind {
            3 => 6,
            0 => 5,
            4 => 4,
            5 | 6 => 3,
            1 | 2 => 1,
            _ => 2,
        };
        if place.len > 0 && (self.info.cover.len == 0 || rank > self.cover_rank) {
            self.info.cover = place;
            self.cover_rank = rank;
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
            "METADATA_BLOCK_PICTURE" | "COVERART" => {
                if let Some(kind) = encoded_kind(&mut value, left, key == "COVERART") {
                    tags.picture(Place { at, len: left, kind: Wrapping::OggBase64 }, kind);
                }
            }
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

/// Read in increasing order so Ogg can use the same bounds as a flat FLAC
/// block without buffering a packet. On success the next byte is the image.
pub(crate) fn picture_header(
    at: u64,
    end: u64,
    mut copy: impl FnMut(u64, &mut [u8]) -> Res<()>,
) -> Res<(u32, u64, u32)> {
    let mut take = |offset: u64, b: &mut [u8]| {
        if offset.checked_add(b.len() as u64).is_some_and(|n| n <= end) {
            copy(offset, b)
        } else {
            Err(Error::Bad("picture bounds"))
        }
    };
    let mut word = [0; 4];
    take(at, &mut word)?;
    let kind = u32::from_be_bytes(word);
    take(at + 4, &mut word)?;
    let mime = u32::from_be_bytes(word) as u64;
    if mime >= 3 {
        take(at + 8, &mut word[..3])?;
        if &word[..3] == b"-->" {
            return Err(Error::Bad("linked picture"));
        }
    }
    let bounds = Error::Bad("picture bounds");
    let text = (at + 8).checked_add(mime).ok_or(bounds)?;
    take(text, &mut word)?;
    let size = (text + 4).checked_add(u32::from_be_bytes(word) as u64 + 16).ok_or(Error::Bad("picture bounds"))?;
    take(size, &mut word)?;
    let len = u32::from_be_bytes(word);
    if len < 8 || len as u64 > end - (size + 4) {
        return Err(Error::Bad("picture length"));
    }
    Ok((kind, size + 4, len))
}

/// Only inspect a small header while indexing. A bad front or a URL must not hide a real back cover.
pub(crate) fn looks_like_art(b: &[u8]) -> bool {
    [
        b"\xff\xd8\xff" as &[u8],
        b"\x89PNG",
        b"GIF8",
        b"BM",
        b"RIFF",
        b"II*\0",
        b"MM\0*",
        b"qoif",
        b"\0\0\x01\0",
        b"8BPS",
        b"DDS ",
    ]
    .iter()
    .any(|m| b.starts_with(m))
        || b.get(4..8) == Some(b"ftyp")
}
pub(crate) fn checked_block(
    at: u64,
    end: u64,
    mut copy: impl FnMut(u64, &mut [u8]) -> Res<()>,
) -> Res<(u32, u64, u32)> {
    let (kind, data, len) = picture_header(at, end, &mut copy)?;
    let mut head = [0; 8];
    copy(data, &mut head)?;
    looks_like_art(&head).then_some((kind, data, len)).ok_or(Error::Bad("picture signature"))
}
fn encoded_kind(value: &mut Vec<u8>, total: u32, bare: bool) -> Option<u32> {
    let complete = total as usize == value.len();
    value.retain(|b| !b.is_ascii_whitespace());
    let mut n = value.len();
    if complete {
        let rem = n % 4;
        if rem == 1 {
            return None;
        }
        let pad = (4 - rem) % 4;
        value.try_reserve(pad).ok()?;
        value.resize(n + pad, b'=');
        n = value.len();
    }
    n &= !3;
    if n < 12 {
        return None;
    }
    let pad = value[n - 2..n].iter().filter(|&&b| b == b'=').count();
    let bytes = n / 4 * 3 - pad;
    decode(&mut value[..n]).ok()?;
    let head = &value[..bytes];
    if bare {
        return looks_like_art(head).then_some(0);
    }
    if head.get(8..11) == Some(b"-->") {
        return None;
    }
    let end = if complete { bytes as u64 } else { total as u64 * 3 / 4 };
    match checked_block(0, end, |at, out| {
        let part = head.get(at as usize..).and_then(|p| p.get(..out.len())).ok_or(Error::Short)?;
        out.copy_from_slice(part);
        Ok(())
    }) {
        Ok((kind, _, _)) => Some(kind),
        // Long descriptions can carry the signature beyond this preview. Check again on demand.
        Err(Error::Short) if !complete => Some(u32::from_be_bytes(head[..4].try_into().ok()?)),
        _ => None,
    }
}

/// The picture at a place of kind `OggBase64`: a FLAC picture block, or as old files have it, the bare picture.
pub fn picture(src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let mut s = Base64::new(Letters::new(ogg::unpaged(src, place)?)?)?;
    let mut head = [0; 8];
    s.read_full(0, &mut head)?;
    let (mut at, mut len) = (0, s.len());
    if !looks_like_art(&head) {
        let (_, data, n) = checked_block(0, s.len(), |at, b| s.read_full(at, b))?;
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
/// Some taggers wrap the field every 76 characters. Record one offset per 16 KiB of
/// non-space input only on that path. Never hold the encoded field or decoded image in RAM.
struct Letters<S> {
    src: S,
    start: Vec<u32>,
    len: u64,
}
const STRIDE: u64 = 16384;
impl<S: Source> Letters<S> {
    fn new(mut src: S) -> Res<Self> {
        let mut len = src.len();
        let mut start = Vec::new();
        if len > 64 << 20 {
            return Err(Error::TooBig);
        }
        let mut sample = [0u8; 256];
        let n = len.min(sample.len() as u64) as usize;
        src.read_full(0, &mut sample[..n])?;
        let mut wrapped = len % 4 == 1 || sample[..n].iter().any(u8::is_ascii_whitespace);
        if !wrapped && len > n as u64 {
            let mut tail = [0; 256];
            src.read_full(len - tail.len() as u64, &mut tail)?;
            wrapped = tail.iter().any(u8::is_ascii_whitespace);
            if !wrapped && len > (sample.len() + tail.len()) as u64 {
                // Checking the ends alone misses separators inserted in the
                // middle of a field. Ordinary FLAC blocks carry an exact
                // payload length. Only scan when it cannot account for the
                // field, including old bare COVERART without a length.
                let pad = tail.iter().rev().take(2).take_while(|&&c| c == b'=').count() as u64;
                let bytes = (len - pad) * 3 / 4;
                decode(&mut sample)?;
                let head = &sample[..sample.len() / 4 * 3];
                wrapped = looks_like_art(head)
                    || !picture_header(0, bytes, |at, out| {
                        let part = head.get(at as usize..).and_then(|p| p.get(..out.len())).ok_or(Error::Short)?;
                        out.copy_from_slice(part);
                        Ok(())
                    })
                    .is_ok_and(|(_, at, n)| at + n as u64 == bytes);
            }
        }
        if wrapped {
            let mut text = room::zeros(len.min(STRIDE) as usize)?;
            start.try_reserve_exact(len.div_ceil(STRIDE) as usize).map_err(|_| Error::NoMemory)?;
            let (mut logical, mut pos) = (0u64, 0u64);
            while pos < len {
                let n = (len - pos).min(STRIDE) as usize;
                src.read_full(pos, &mut text[..n])?;
                for (i, b) in text[..n].iter().enumerate() {
                    if b.is_ascii_whitespace() {
                        continue;
                    }
                    if logical % STRIDE == 0 {
                        start.push((pos + i as u64) as u32);
                    }
                    logical += 1;
                }
                pos += n as u64;
            }
            if logical == len {
                // Keep direct reads for an unwrapped bare image.
                start = Vec::new();
            }
            len = logical;
        }
        Ok(Self { src, start, len })
    }
}
impl<S: Source> Source for Letters<S> {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        if at >= self.len || out.is_empty() {
            return Ok(0);
        }
        if self.start.is_empty() {
            return self.src.read_at(at, out);
        }
        let mut pos = self.start[(at / STRIDE) as usize] as u64;
        let mut skip = at % STRIDE;
        let mut done = 0;
        let mut block = [0; 1024];
        while pos < self.src.len() && done < out.len() {
            let n = self.src.read_at(pos, &mut block)?;
            if n == 0 {
                return Err(Error::Short);
            }
            pos += n as u64;
            for &b in &block[..n] {
                if b.is_ascii_whitespace() {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                out[done] = b;
                done += 1;
                if done == out.len() {
                    break;
                }
            }
        }
        Ok(done)
    }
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
        let n = src.len();
        if n < 2 || n % 4 == 1 {
            return Err(Error::Short);
        }
        let mut end = [0; 2];
        src.read_full(n - 2, &mut end)?;
        let pad = end.iter().rev().take_while(|&&c| c == b'=').count() as u64;
        let len = (n - pad) * 3 / 4;
        Ok(Base64 { src, len, buf: Vec::new(), at: 0 })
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
                self.buf.resize(n.div_ceil(3) * 4, b'=');
                let start = self.at / 3 * 4;
                let used = (self.src.len() - start).min(self.buf.len() as u64) as usize;
                let ok = self.src.read_full(start, &mut self.buf[..used]).and_then(|_| decode(&mut self.buf));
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

#[cfg(test)]
mod picture_tests {
    use super::*;

    fn fake_front() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(3u32.to_be_bytes());
        b.extend(9u32.to_be_bytes());
        b.extend(b"image/png");
        b.extend(2u32.to_be_bytes());
        b.extend(b"()");
        b.extend([0; 16]);
        b.extend(8u32.to_be_bytes());
        b.extend(b"\x89PNG\r\n\x1a\n");
        b
    }
    #[test]
    fn bounded_picture_cannot_read_the_next_metadata_block_or_accept_a_link() {
        let mut b = fake_front();
        let size = b.len() as u64;
        let test = |b: &[u8], end| {
            checked_block(0, end, |at, dst| {
                assert!(at + dst.len() as u64 <= end);
                let mut file = b;
                file.read_full(at, dst)
            })
        };
        assert_eq!(test(&b, size).unwrap(), (3, size - 8, 8));
        assert!(test(&b, size - 1).is_err());
        b[8..11].copy_from_slice(b"-->");
        assert!(test(&b, size).is_err());
        b[4..8].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(test(&b, size).is_err());
    }
    #[test]
    fn old_style_picture_with_line_breaks_and_no_padding() {
        let mut field = Vec::from(&b" iVBO\r\nRw0KGgo\t"[..]);
        let len = field.len() as u32;
        assert_eq!(encoded_kind(&mut field, len, true), Some(0));
        let mut bad = Vec::from(&b"AAAAAAA=!#*?"[..]);
        assert_eq!(encoded_kind(&mut bad, 12, true), None);
        let field = Vec::from(&b"iVBO\nRw0KGgo"[..]);
        let mut picture = Base64::new(Letters::new(field.as_slice()).unwrap()).unwrap();
        let mut b = [0u8; 8];
        assert_eq!(picture.len(), 8);
        picture.read_full(0, &mut b).unwrap();
        assert_eq!(b, *b"\x89PNG\r\n\x1a\n");
    }
    #[test]
    fn headers_are_forward_only_and_never_run_into_the_next_tag() {
        let bytes = fake_front();
        let mut last = 0;
        let end = bytes.len() as u64;
        let mut read = |offset, out: &mut [u8]| {
            assert!(offset >= last);
            last = offset + out.len() as u64;
            let mut file = bytes.as_slice();
            file.read_full(offset, out)
        };
        assert_eq!(picture_header(0, end, &mut read).unwrap(), (3, end - 8, 8));
        assert_eq!(last, end - 8);
        for n in 0..end {
            assert!(picture_header(0, n, |at, dst| {
                assert!(at + dst.len() as u64 <= n);
                let mut src = bytes.as_slice();
                src.read_full(at, dst)
            })
            .is_err());
        }
        // Malformed description size, including at the end of a virtual source.
        let mut bad = bytes;
        bad[17..21].copy_from_slice(&u32::MAX.to_be_bytes());
        for base in [0, u64::MAX - end] {
            assert!(picture_header(base, base + end, |at, dst| {
                let mut src = bad.as_slice();
                src.read_full(at - base, dst)
            })
            .is_err());
        }
    }
    #[test]
    fn a_separator_in_the_middle_alone_is_seen_during_random_reads() {
        for line in [&b"\n"[..], b"\r\n", b"\r\n\r\n"] {
            let mut field = b"QUJD".repeat(400);
            field.splice(787..787, line.iter().copied());
            let mut image = Base64::new(Letters::new(field.as_slice()).unwrap()).unwrap();
            assert_eq!(image.len(), 1200);
            for at in [1176, 582, 0, 588] {
                let mut bytes = [0; 24];
                image.read_full(at, &mut bytes).unwrap();
                assert_eq!(&bytes[..], b"ABCABCABCABCABCABCABCABC");
            }
        }
    }
    #[test]
    fn long_wrapped_fields_seek_both_ways_across_the_sparse_index() {
        let mut text = Vec::new();
        for n in 0..12500 {
            if n % 19 == 0 {
                text.extend(b"\r\n");
            }
            text.extend(b"QUJD");
        }
        let mut file = Base64::new(Letters::new(text.as_slice()).unwrap()).unwrap();
        assert_eq!(file.len(), 37500);
        for at in [12286, 24572, 31511, 8, 37000, 16380, 0] {
            let mut b = [0; 42];
            file.read_full(at, &mut b).unwrap();
            for (i, v) in b.into_iter().enumerate() {
                assert_eq!(v, b"ABC"[(i + at as usize) % 3]);
            }
        }
        let short = &b"ABCDA"[..];
        assert!(Base64::new(Letters::new(short).unwrap()).is_err());
    }
}
