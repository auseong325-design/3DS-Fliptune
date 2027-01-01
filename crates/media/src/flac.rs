// SPDX-License-Identifier: MIT
//! FLAC. Its packets are frames that say where they belong but not how long they are: a frame ends where the next one begins.
use crate::vorbis_comment::{self, Flat, Tags};
use crate::{chapters, id3, Codec, Demux, Info, Packet, Place, Stream, Wrapping};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{room, Error, Res, Source, Window};

/// How much is read at a time while playing
pub(crate) const READ: usize = 32 << 10;
/// The longest frame header
pub(crate) const HEADER: usize = 16;
/// How far behind a damaged place the next good frame is looked for
const LOST: u64 = 4 << 20;

/// The numbers of STREAMINFO.
#[derive(Clone, Debug)]
pub(crate) struct Head {
    pub raw: [u8; 34],
    /// Most frames of sound in one packet, 0 = not known
    pub block: u32,
    pub rate: u32,
    pub channels: u8,
    pub bits: u8,
    /// 0 = not known
    pub total: u64,
}
impl Head {
    pub fn read(b: &[u8]) -> Res<Self> {
        let raw: [u8; 34] = b.get(..34).and_then(|b| b.try_into().ok()).ok_or(Error::Short)?;
        let n = u64::from_be_bytes([raw[10], raw[11], raw[12], raw[13], raw[14], raw[15], raw[16], raw[17]]);
        let h = Head {
            raw,
            block: u16::from_be_bytes([raw[2], raw[3]]) as u32,
            rate: (n >> 44) as u32,
            channels: (n >> 41 & 7) as u8 + 1,
            bits: (n >> 36 & 31) as u8 + 1,
            total: n & 0xF_FFFF_FFFF,
        };
        if h.rate == 0 || h.bits < 4 {
            return Err(Error::Bad("STREAMINFO"));
        }
        Ok(h)
    }
    /// Ogg, Matroska and MP4 have their own framing. Without a declared
    /// maximum there is no first native frame to consult here.
    pub fn in_container(b: &[u8]) -> Res<Self> {
        let mut h = Self::read(b)?;
        if h.block == 0 {
            h.block = 65535;
        }
        h.check_size()?;
        Ok(h)
    }
    fn check_size(&self) -> Res<()> {
        if self.packet_bytes() > 1 << 20 {
            return Err(Error::Unsupported("such large FLAC frames"));
        }
        Ok(())
    }
    /// The size of a frame that is not packed at all. No encoder writes larger ones, whatever STREAMINFO says.
    pub fn packet_bytes(&self) -> u32 {
        // One bit more for the difference of two channels, and the headers of frame and channels
        self.block * self.channels as u32 * (self.bits as u32 + 1) / 8 + HEADER as u32 + 2 + 8 * self.channels as u32
    }
    pub fn stream(&self) -> Stream {
        Stream {
            codec: Codec::Flac,
            rate: self.rate,
            channels: self.channels,
            bits: self.bits,
            extra: self.raw.to_vec(),
            start: 0,
            frames: (self.total > 0).then_some(self.total),
            guess: self.total,
            packet_frames: self.block,
            packet_bytes: self.packet_bytes(),
            pcm: None,
            whole: None,
        }
    }
}

/// What the header of a frame says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    /// Bytes of the header
    pub len: usize,
    /// Frames of sound
    pub block: u32,
    /// Counted in frames of sound when `by_sound`, otherwise in packets
    pub number: u64,
    pub by_sound: bool,
}
impl Frame {
    /// Reads the header at the beginning of `b`, if that is one and fits the stream.
    pub fn read(b: &[u8], of: &Head) -> Option<Frame> {
        if b.len() < 6 || b[0] != 0xFF || b[1] & 0xFE != 0xF8 || b[3] & 1 != 0 {
            return None;
        }
        // The number is written like a letter in UTF-8, with up to 7 bytes.
        let more = match b[4].leading_ones() {
            0 => 0,
            n @ 2..=7 => n as usize - 1,
            _ => return None,
        };
        let mut number = b[4] as u64 & (0x7F >> (more + (more > 0) as usize));
        let mut at = 5;
        for &c in b.get(at..at + more)? {
            if c & 0xC0 != 0x80 {
                return None;
            }
            number = number << 6 | (c & 0x3F) as u64;
        }
        at += more;
        let mut tail = |n: usize| {
            let v = b.get(at..at + n)?.iter().fold(0, |v, &c| v << 8 | c as u32);
            at += n;
            Some(v)
        };
        let block = match b[2] >> 4 {
            0 => return None,
            1 => 192,
            n @ 2..=5 => 576 << (n - 2),
            6 => tail(1)? + 1,
            7 => tail(2)? + 1,
            n => 256 << (n - 8),
        };
        let rate = match b[2] & 15 {
            0 => of.rate,
            12 => tail(1)? * 1000,
            13 => tail(2)?,
            14 => tail(2)? * 10,
            15 => return None,
            n => [88200, 176400, 192000, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000][n as usize - 1],
        };
        let channels = match b[3] >> 4 {
            n @ 0..=7 => n + 1,
            8..=10 => 2,
            _ => return None,
        };
        let bits = [of.bits, 8, 12, 0, 16, 20, 24, 32][(b[3] >> 1 & 7) as usize];
        let fits = rate == of.rate && channels == of.channels && bits == of.bits && block <= of.block;
        let fits = fits && crc8(&b[..at]) == *b.get(at)?;
        fits.then_some(Frame { len: at + 1, block, number, by_sound: b[1] & 1 != 0 })
    }
}

const fn crc_table(poly: u16, top: u16) -> [u16; 256] {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << (if top == 0x8000 { 8 } else { 0 });
        let mut k = 0;
        while k < 8 {
            c = if c & top != 0 { c << 1 ^ poly } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}
static CRC8: [u16; 256] = crc_table(0x07, 0x80);
static CRC16: [u16; 256] = crc_table(0x8005, 0x8000);
fn crc8(b: &[u8]) -> u8 {
    b.iter().fold(0, |c, &b| CRC8[(c ^ b) as usize] as u8)
}
/// Over a whole frame with its last two bytes it is 0.
pub(crate) fn crc16(seed: u16, b: &[u8]) -> u16 {
    b.iter().fold(seed, |c, &b| c << 8 ^ CRC16[(c >> 8 ^ b as u16) as usize])
}

/// Finds a place not far before position `to`. `lo` and `hi` are places in the file with their positions, `near` is how close
/// to come in bytes and in frames, and `look` finds the first thing between two places that knows its position. Where nothing
/// is found in `hole` bytes the file is damaged, and reading all of that would take too long.
pub(crate) fn approach(
    mut lo: (u64, u64),
    mut hi: (u64, u64),
    to: u64,
    near: (u64, u64),
    hole: u64,
    mut look: impl FnMut(u64, u64) -> Res<Option<(u64, u64)>>,
) -> Res<(u64, u64)> {
    let mut round = 0;
    while to.saturating_sub(lo.1) > near.1 && hi.0 > lo.0 + near.0 {
        let (len, wide) = (hi.0 - lo.0, hi.1.saturating_sub(lo.1));
        // By proportion, but every other time simply in the middle, so that lopsided files do not take for ever
        let step = if round % 2 == 1 || wide == 0 {
            len / 2
        } else {
            let part = (to - near.1 / 2).saturating_sub(lo.1).min(wide) as f32 / wide as f32;
            (len as f32 * (part * 0.98).max(0.01)) as u64
        };
        let mid = lo.0 + step;
        round += 1;
        let (mut from, mut found) = (mid, None);
        for _ in 0..3 {
            let end = hi.0.min(from + hole);
            found = look(from, end)?;
            if found.is_some() || end == hi.0 {
                break;
            }
            from = end + (hi.0 - end) / 2;
        }
        match found {
            Some(p) if p.1 <= to => lo = p,
            Some(p) => hi = (from, p.1),
            None => hi.0 = mid,
        }
    }
    Ok(lo)
}

/// The next header in `b` from `i` on. A header may reach over the end of `b` unless that is the `last` piece.
fn header(b: &[u8], mut i: usize, last: bool, of: &Head) -> Option<(usize, Frame)> {
    let end = if last { b.len() } else { b.len().saturating_sub(HEADER) };
    while i < end {
        i += b[i..end].iter().position(|&c| c == 0xFF)?;
        if let Some(f) = Frame::read(&b[i..], of) {
            return Some((i, f));
        }
        i += 1;
    }
    None
}

/// What stands before the first frame.
struct Meta {
    head: Head,
    /// Where the first frame begins
    first: u64,
    /// Places in the file and their positions, at most about a thousand
    points: Vec<(u64, u64)>,
}
fn meta<S: Source>(w: &mut Window<S>, tags: &mut Tags) -> Res<Meta> {
    let mut at = 0;
    // Some programs put ID3 in front.
    while w.get(at, 4)? != b"fLaC" {
        match id3::len(w.peek(at, 32)?) {
            0 => return Err(Error::Bad("not FLAC")),
            n => at += n as u64,
        }
    }
    at += 4;
    let mut head = None;
    let mut table = (0, 0);
    loop {
        let b = w.get(at, 4)?;
        let (kind, end) = (b[0], at + 4 + u32::from_be_bytes([0, b[1], b[2], b[3]]) as u64);
        at += 4;
        match kind & 0x7F {
            0 if head.is_none() => head = Some(Head::read(w.get(at, 34)?)?),
            3 => table = (at, (end - at) / 18),
            // a sheet in the words has names too
            5 if end - at <= chapters::LONGEST as u64 && tags.info.sheet.is_none() => {
                let mut b = room::zeros((end - at) as usize)?;
                match w.copy(at, &mut b) {
                    Ok(()) => tags.info.sheet = chapters::flac(&b, head.as_ref().map_or(44_100, |h| h.rate)),
                    Err(e @ Error::Io(_)) => return Err(e),
                    _ => {}
                }
            }
            // Damaged words are no reason not to play.
            4 => {
                if let Err(e @ Error::Io(_)) = vorbis_comment::read(&mut Flat { w, at, end }, tags) {
                    return Err(e);
                }
            }
            6 => match vorbis_comment::checked_block(at, end.min(w.len()), |at, b| w.copy(at, b)) {
                Ok((kind, at, len)) => {
                    tags.picture(Place { at, len, kind: Wrapping::Plain }, kind);
                }
                Err(e @ Error::Io(_)) => return Err(e),
                _ => {}
            },
            _ => {}
        }
        at = end;
        if kind & 0x80 != 0 {
            break;
        }
    }
    let mut points = Vec::new();
    for i in (0..table.1).step_by(table.1 as usize / 1000 + 1) {
        let Ok(b) = w.get(table.0 + i * 18, 16) else { break };
        let (sound, place) = b.split_at(8);
        let [sound, place] = [sound, place].map(|b| b.iter().fold(0, |n, &b| n << 8 | b as u64));
        // The rest of a table with free lines
        if sound == u64::MAX || points.last().is_some_and(|&(_, s)| s >= sound) {
            break;
        }
        points.push((at.saturating_add(place), sound));
    }
    Ok(Meta { head: head.ok_or(Error::Bad("no STREAMINFO"))?, first: at, points })
}

struct Flac<S: Source> {
    w: Window<S>,
    head: Head,
    stream: Stream,
    first: u64,
    points: Vec<(u64, u64)>,
    /// Frames of sound in every packet but the last, for streams that count packets
    every: u32,
    /// The number of the first frame, not 0 when the file is a piece of a longer one
    base: u64,
    /// Where the next frame should lie in the file and in the song
    place: u64,
    at: u64,
}

impl<S: Source> Flac<S> {
    fn new(mut src: S, tags: &mut Tags) -> Res<Self> {
        let mut w = Window::new(&mut src, 8192);
        let Meta { mut head, first, points } = meta(&mut w, tags)?;
        let written = core::mem::replace(&mut head.block, 65535);
        let begin = Frame::read(w.peek(first, HEADER)?, &head);
        head.block = written.max(begin.map_or(0, |f| f.block));
        if written == 0 && begin.is_none_or(|f| f.by_sound) {
            // The first one says nothing about the others. The usual encoders stay below this.
            head.block = head.block.max(16384);
        }
        head.check_size()?;
        let fixed = written > 0 && head.raw[..2] == head.raw[2..4];
        let every = begin.filter(|_| !fixed).map_or(written, |f| f.block);
        let w = Window::new(src, READ + head.packet_bytes() as usize);
        let mut s = Flac { w, stream: head.stream(), head, first, points, every, base: 0, place: first, at: 0 };
        s.base = begin.map_or(0, |f| s.position(&f));
        if s.base > 0 {
            // The number of all frames and the table belong to the whole.
            s.points.clear();
            s.head.total = 0;
        }
        if s.here()?.is_none() {
            return Err(Error::Bad("no sound"));
        }
        if s.head.total == 0 {
            s.stream.frames = None;
            s.stream.guess = s.end()?;
        }
        Ok(s)
    }

    /// Where the frame belongs in the song. Before its beginning becomes a very large number.
    fn position(&self, f: &Frame) -> u64 {
        let n = if f.by_sound { f.number } else { f.number * self.every as u64 };
        n.wrapping_sub(self.base)
    }

    /// The length of the frame at `place`, and whether that is certain: the next one has the number it should have, or the
    /// sum at the end is right.
    fn measure(&mut self, place: u64, f: &Frame) -> Res<(usize, bool)> {
        let limit = self.head.packet_bytes() as usize;
        let next = f.number + if f.by_sound { f.block as u64 } else { 1 };
        let (mut want, mut i, mut crc, mut summed, mut later) = (0, f.len, 0, 0, None);
        loop {
            want = (want + 4096).min(limit + HEADER);
            let b = self.w.peek(place, want)?;
            let last = b.len() < want || want == limit + HEADER;
            while let Some((at, n)) = header(b, i, last, &self.head).filter(|h| h.0 <= limit) {
                if n.by_sound == f.by_sound && n.number == next {
                    return Ok((at, true));
                }
                crc = crc16(crc, &b[summed..at]);
                summed = at;
                if crc == 0 {
                    return Ok((at, true));
                }
                // Perhaps the frame between is damaged. Decoders do not mind something behind the end.
                if later.is_none() && n.number > next {
                    later = Some(at);
                }
                i = at + 1;
            }
            if last {
                let end = b.len().min(limit);
                let whole = summed <= end && crc16(crc, &b[summed..end]) == 0;
                return Ok(if whole { (end, true) } else { (later.unwrap_or(end), false) });
            }
            i = i.max(b.len() - HEADER);
        }
    }

    /// The first frame from `place` on that is certainly one and belongs at `least` or later. Looks no further than `to`.
    fn find(&mut self, mut place: u64, to: u64, least: u64) -> Res<Option<(u64, Frame)>> {
        const PIECE: usize = 4096;
        let mut doubts = 0;
        while place < to {
            let b = self.w.peek(place, PIECE)?;
            let last = b.len() < PIECE;
            let Some((i, f)) = header(b, 0, last, &self.head) else {
                if last {
                    break;
                }
                place += (PIECE - HEADER) as u64;
                continue;
            };
            place += i as u64;
            let at = self.position(&f);
            if at >= least && at < if self.head.total > 0 { self.head.total } else { 1 << 40 } {
                if self.measure(place, &f)?.1 {
                    return Ok(Some((place, f)));
                }
                doubts += 1;
                if doubts > 64 {
                    break; // each of them may have cost a whole frame
                }
            }
            place += 1;
        }
        Ok(None)
    }

    /// The next frame: the one where it should be, otherwise the first good one behind.
    fn here(&mut self) -> Res<Option<Frame>> {
        if self.head.total > 0 && self.at >= self.head.total {
            return Ok(None);
        }
        let f = Frame::read(self.w.peek(self.place, HEADER)?, &self.head);
        if f.is_some_and(|f| self.position(&f) == self.at) {
            return Ok(f);
        }
        let found = self.find(self.place, self.place.saturating_add(LOST), self.at)?;
        if let Some((place, f)) = &found {
            (self.place, self.at) = (*place, self.position(f));
        }
        Ok(found.map(|f| f.1))
    }
    fn step(&mut self, f: &Frame, len: usize) {
        self.place += len as u64;
        self.at += f.block as u64;
    }

    /// Where the last frame in the file ends, for files that do not say how long they are.
    fn end(&mut self) -> Res<u64> {
        let before = (self.place, self.at);
        let near = self.w.len().saturating_sub(2 * self.head.packet_bytes() as u64);
        if let Some((place, f)) = self.find(near.max(self.first), u64::MAX, 0)? {
            (self.place, self.at) = (place, self.position(&f));
        }
        while let Some(f) = self.here()? {
            let (len, _) = self.measure(self.place, &f)?;
            self.step(&f, len);
        }
        let end = self.at;
        (self.place, self.at) = before;
        Ok(end)
    }
}

impl<S: Source> Demux for Flac<S> {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let Some(f) = self.here()? else { return Ok(None) };
        let (len, _) = self.measure(self.place, &f)?;
        out.get_mut(..len).ok_or(Error::TooBig)?.copy_from_slice(self.w.get(self.place, len)?);
        let at = self.at;
        self.step(&f, len);
        Ok(Some(Packet { len, at, frames: f.block, warm_up: false }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let end = self.stream.length();
        let mut lo = (self.first, 0);
        let mut hi = (self.w.len(), end);
        if to >= end {
            (self.place, self.at) = (hi.0, end);
            return Ok(end);
        }
        let i = self.points.partition_point(|p| p.1 <= to);
        if let Some(&p) = self.points[..i].last().filter(|p| p.0 < hi.0) {
            // Tables lie.
            if Frame::read(self.w.peek(p.0, HEADER)?, &self.head).is_some_and(|f| self.position(&f) == p.1) {
                lo = p;
                hi = self.points.get(i).copied().filter(|p| (lo.0..hi.0).contains(&p.0)).unwrap_or(hi);
            }
        }
        // The last few frames on foot
        let near = (READ as u64, 8 * self.head.block as u64);
        let hole = (2 * self.head.packet_bytes() as u64).max(64 << 10);
        (self.place, self.at) = approach(lo, hi, to, near, hole, |mid, end| {
            Ok(self.find(mid, end, 0)?.map(|(place, f)| (place, self.position(&f))))
        })?;
        while let Some(f) = self.here()? {
            if self.at + f.block as u64 > to {
                break;
            }
            let (len, _) = self.measure(self.place, &f)?;
            self.step(&f, len);
        }
        Ok(self.at.min(to))
    }
}

pub fn open(src: Box<dyn Source>, _name: &str) -> Res<Box<dyn Demux>> {
    Ok(Box::new(Flac::new(src, &mut Tags::default())?))
}
pub fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    let mut tags = Tags::default();
    let mut w = Window::new(&mut *src, 8192);
    let prefixed = w.get(0, 3)? == b"ID3";
    let m = meta(&mut w, &mut tags)?;
    let bytes = w.len().saturating_sub(m.first);
    let mut stream = m.head.stream();
    if stream.frames.is_none() {
        tags = Tags::default();
        stream = Flac::new(&mut *src, &mut tags)?.stream;
    }
    if prefixed && tags.info.cover.len == 0 {
        let mut id = id3::Tags::default();
        let mut w = Window::new(src, 8192);
        if id3::front(&mut w, 0, Some(&mut id)).is_ok() {
            tags.info.cover = id.cover;
        }
    }
    Ok(tags.finish(&stream, bytes))
}

#[test]
fn flac_size_bound_applies_after_resolving_unknown_block_size() {
    let mut data = [0u8; 34];
    for (block, channels, allowed) in [(0u16, 2u64, true), (4096, 8, true), (0, 8, false), (32639, 8, false)] {
        data[2..4].copy_from_slice(&block.to_be_bytes());
        let header = (96000u64 << 44) | ((channels - 1) << 41) | (31 << 36);
        data[10..18].copy_from_slice(&header.to_be_bytes());
        assert_eq!(Head::in_container(&data).is_ok(), allowed);
    }
}
