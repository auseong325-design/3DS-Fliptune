// SPDX-License-Identifier: MIT
//! Ogg: pages with a check sum, packets that may reach over several of them. Opus, Vorbis and FLAC inside.
//!
//! A page tells the position ("granule") at which the last packet that ends on it ends. Everything here hangs on that number:
//! the length, jumping, and finding the way again after damage.
//! Several streams at the same time: the first one with sound counts. Several one after another ("chained", as recorded from
//! a radio station): they are one song as long as the format stays the same.
use crate::flac::{self, approach};
use crate::vorbis_comment::{self, Feed, Tags};
use crate::{Codec, Demux, Info, Packet, Place, Stream, Wrapping};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{room::zeros, Error, Res, Source, Window};

/// The largest page: header, 255 laces, 255 times 255 bytes
const PAGE: usize = 27 + 255 + 255 * 255;
/// The longest piece without a good page that is stepped over
const LOST: u64 = 4 << 20;
/// Opus needs 80 ms until it sounds as if it had never been interrupted (RFC 7845, 4.6).
pub(crate) const OPUS_WARM: u64 = 3840;

/// The first table is for one byte, the others for one that has 1, 2 or 3 behind it.
const fn crc_table() -> [[u32; 256]; 4] {
    let mut t = [[0; 256]; 4];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 32 {
            c = if c >> 31 != 0 { c << 1 ^ 0x04C1_1DB7 } else { c << 1 };
            k += 1;
            if k % 8 == 0 {
                t[k / 8 - 1][i] = c;
            }
        }
        i += 1;
    }
    t
}
static CRC: [[u32; 256]; 4] = crc_table();
/// Four bytes at a time: the pages at both ends of a file are checked when it is opened, up to 130 KB at once.
fn crc(seed: u32, b: &[u8]) -> u32 {
    let (quads, tail) = b.as_chunks::<4>();
    let c = quads.iter().fold(seed, |c, q| {
        let c = c ^ u32::from_be_bytes(*q);
        let at = |table: usize, shift: u32| CRC[table][(c >> shift & 0xFF) as usize];
        at(3, 24) ^ at(2, 16) ^ at(1, 8) ^ at(0, 0)
    });
    tail.iter().fold(c, |c, &b| c << 8 ^ CRC[0][(c >> 24) as usize ^ b as usize])
}

#[derive(Clone, Copy)]
struct Page {
    /// Where it begins, where its data begin, where it ends
    at: u64,
    data: u64,
    end: u64,
    serial: u32,
    number: u32,
    granule: Option<i64>,
    flags: u8,
    /// The lengths of the pieces; a packet goes on as long as they are 255
    laces: [u8; 255],
    count: usize,
}
const CONTINUED: u8 = 1;
const FIRST: u8 = 2;
const LAST: u8 = 4;
impl Page {
    /// Reads the header at the beginning of `b`.
    fn read(b: &[u8], at: u64) -> Option<Page> {
        if b.len() < 27 || !b.starts_with(b"OggS\0") {
            return None;
        }
        let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let count = b[26] as usize;
        let mut laces = [0; 255];
        laces[..count].copy_from_slice(b.get(27..27 + count)?);
        let data = at + 27 + count as u64;
        Some(Page {
            at,
            data,
            end: data + laces.iter().map(|&l| l as u64).sum::<u64>(),
            serial: word(14),
            number: word(18),
            granule: Some((word(10) as i64) << 32 | word(6) as i64).filter(|g| *g >= 0),
            flags: b[5],
            laces,
            count,
        })
    }
    fn is(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

/// Walks through the packets of one stream.
struct Packets<S: Source> {
    w: Window<S>,
    /// Compare the check sums. Needs a window for a whole page.
    check: bool,
    serial: u32,
    /// Where the stream ends in the file
    end: u64,
    page: Page,
    /// The next lace of the page
    lace: usize,
    /// The piece of the present packet that lies on this page, and whether the packet goes on behind it
    at: u64,
    left: u32,
    more: bool,
    /// Something was missing before the present page.
    lost: bool,
}
impl<S: Source> Packets<S> {
    fn new(src: S, check: bool) -> Self {
        let w = Window::new(src, if check { PAGE } else { 8192 });
        let page =
            Page { at: 0, data: 0, end: 0, serial: 0, number: 0, granule: None, flags: 0, laces: [0; 255], count: 0 };
        let end = w.len();
        Packets { w, check, serial: 0, end, page, lace: 0, at: 0, left: 0, more: false, lost: false }
    }
    /// The page that begins exactly there.
    fn page_at(&mut self, at: u64) -> Res<Option<Page>> {
        let Some(p) = Page::read(self.w.peek(at, 27 + 255)?, at) else { return Ok(None) };
        if self.check {
            let b = self.w.peek(at, (p.end - at) as usize)?;
            let sum = b.len() as u64 == p.end - at && {
                let c = crc(crc(crc(0, &b[..22]), &[0; 4]), &b[26..]);
                c.to_le_bytes() == b[22..26]
            };
            return Ok(sum.then_some(p));
        }
        Ok(Some(p))
    }
    /// The first page between `at` and `to`.
    fn find(&mut self, mut at: u64, to: u64) -> Res<Option<Page>> {
        const PIECE: usize = 4096;
        let mut doubts = 0;
        while at < to {
            let b = self.w.peek(at, PIECE)?;
            let last = b.len() < PIECE;
            let Some(i) = b.windows(4).position(|w| w == b"OggS") else {
                if last {
                    break;
                }
                at += PIECE as u64 - 3;
                continue;
            };
            at += i as u64;
            if let Some(p) = self.page_at(at)? {
                return Ok((at < to).then_some(p));
            }
            at += 1;
            doubts += 1;
            if doubts > 64 {
                break; // each of them may have cost a whole page
            }
        }
        Ok(None)
    }
    /// Goes to a page, in front of one of its pieces.
    fn go(&mut self, page: Page, lace: usize) {
        self.at = page.data + page.laces[..lace].iter().map(|&l| l as u64).sum::<u64>();
        (self.page, self.lace, self.left, self.more, self.lost) = (page, lace, 0, false, false);
    }
    /// Turns to the next page of this stream. False at the end.
    fn turn(&mut self) -> Res<bool> {
        let mut at = self.page.end;
        let mut hole = false;
        while at < self.end {
            let p = match self.page_at(at)? {
                Some(p) => p,
                None => {
                    hole = true;
                    match self.find(at, self.end.min(at + LOST))? {
                        Some(p) => p,
                        None => return Ok(false),
                    }
                }
            };
            at = p.end;
            if p.serial == self.serial {
                if p.is(FIRST) {
                    return Ok(false);
                }
                let lost = hole || p.number != self.page.number.wrapping_add(1);
                self.go(p, 0);
                self.lost = lost;
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Takes the next piece of the page.
    fn piece(&mut self) {
        self.at += self.left as u64;
        self.left = 0;
        self.more = true;
        while self.more && self.lace < self.page.count {
            let n = self.page.laces[self.lace];
            self.lace += 1;
            self.left += n as u32;
            self.more = n == 255;
        }
    }
    /// The next whole packet, as much of it as fits into `out`. Returns its real length, and whether something is missing
    /// before it. `None` at the end.
    fn packet(&mut self, out: &mut [u8]) -> Res<Option<(usize, bool)>> {
        let (mut have, mut lost) = (0, false);
        loop {
            if self.lace == self.page.count {
                if !self.turn()? {
                    return Ok(None);
                }
                lost |= self.lost;
                if have > 0 && (self.lost || !self.page.is(CONTINUED)) {
                    (have, lost) = (0, true);
                }
            }
            let beginning = have == 0 && !(self.lace == 0 && self.page.is(CONTINUED));
            self.piece();
            if !beginning && have == 0 {
                // The rest of a packet whose beginning is missing
                continue;
            }
            let n = (self.left as usize).min(out.len().saturating_sub(have));
            if n > 0 {
                let b = self.w.get(self.at, n)?;
                out[have..have + n].copy_from_slice(b);
            }
            have += self.left as usize;
            if !self.more {
                return Ok(Some((have, lost)));
            }
        }
    }
    /// The first bytes of the packets that begin and end on the rest of this page.
    fn rest(&mut self, mut each: impl FnMut(&[u8])) -> Res<()> {
        let (mut at, mut from) = (self.at + self.left as u64, self.lace);
        while let Some(n) = self.page.laces[from..self.page.count].iter().position(|&l| l < 255) {
            let len: usize = self.page.laces[from..=from + n].iter().map(|&l| l as usize).sum();
            each(self.w.peek(at, len.min(flac::HEADER))?);
            at += len as u64;
            from += n + 1;
        }
        Ok(())
    }
    /// The position of the page, if the present packet is the last that ends on it.
    fn granule(&self) -> Option<i64> {
        self.page.granule.filter(|_| self.page.laces[self.lace..self.page.count].iter().all(|&l| l == 255))
    }

    /// Steps to the next packet, to be read as a `Feed`.
    fn begin(&mut self) -> Res<()> {
        while self.more || self.lace == self.page.count {
            self.follow()?;
        }
        self.piece();
        Ok(())
    }
    fn follow(&mut self) -> Res<()> {
        if !self.turn()? || self.lost {
            return Err(Error::Short);
        }
        if self.page.is(CONTINUED) {
            self.piece();
        }
        Ok(())
    }
}
impl<S: Source> Feed for Packets<S> {
    const KIND: Wrapping = Wrapping::Ogg;
    fn read(&mut self, out: &mut [u8]) -> Res<()> {
        let mut done = 0;
        while done < out.len() {
            let at = self.here()?;
            let n = (self.left as usize).min(out.len() - done);
            self.w.copy(at, &mut out[done..done + n])?;
            done += n;
            self.skip(n as u32)?;
        }
        Ok(())
    }
    fn skip(&mut self, mut n: u32) -> Res<()> {
        while n > self.left {
            n -= self.left;
            if !self.more {
                return Err(Error::Short);
            }
            self.left = 0;
            self.follow()?;
        }
        self.at += n as u64;
        self.left -= n;
        Ok(())
    }
    fn here(&mut self) -> Res<u64> {
        while self.left == 0 {
            if !self.more {
                return Err(Error::Short);
            }
            self.follow()?;
        }
        Ok(self.at)
    }
}

/// How long the packets of a codec are, in frames of sound.
#[derive(Clone)]
pub(crate) enum Kind {
    Opus,
    Speex(u32),
    Vorbis {
        sizes: [u32; 2],
        /// For every mode a bit: long or short
        long: u64,
        /// Bits of the number of the mode in a packet
        bits: u32,
    },
    Flac(flac::Head),
}
impl Kind {
    /// `b` is the beginning of the packet. `before` is for Vorbis: the size of the block before, 0 when there is none; the
    /// first block becomes no sound at all. `None`: this is not sound.
    pub fn frames(&self, b: &[u8], before: &mut u32) -> Option<u32> {
        match self {
            Kind::Opus => opus_frames(b),
            Kind::Speex(n) => (!b.is_empty()).then_some(*n),
            Kind::Vorbis { sizes, long, bits } => {
                let b = *b.first()? as u32;
                if b & 1 != 0 {
                    return None;
                }
                let size = sizes[(long >> (b >> 1 & ((1 << bits) - 1)) & 1) as usize];
                let n = if *before == 0 { 0 } else { (*before + size) / 4 };
                *before = size;
                Some(n)
            }
            Kind::Flac(h) => flac::Frame::read(b, h).map(|f| f.block),
        }
    }
}
/// RFC 6716, 3.1. Also used for Opus in MP4.
pub(crate) fn opus_frames(b: &[u8]) -> Option<u32> {
    let one = match b.first()? >> 3 {
        n @ 0..=11 => [480, 960, 1920, 2880][n as usize & 3],
        n @ 12..=15 => [480, 960][n as usize & 1],
        n => 120 << (n & 3),
    };
    let count = match b[0] & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => *b.get(1)? as u32 & 63,
    };
    Some(one * count).filter(|n| (1..=5760).contains(n))
}
/// The block sizes of the modes stand at the very end of the setup header; everything before would have to be decoded to get
/// there from the front. So this reads backwards: a mode is one bit, 32 zeros and a number below 64, and before the first of
/// them stands how many there are.
fn vorbis_modes(setup: &[u8]) -> Option<(u64, u32)> {
    let get =
        |at: usize, n: usize| (0..n).fold(0u32, |v, i| v | (setup[(at + i) / 8] as u32 >> ((at + i) % 8) & 1) << i);
    let last = setup.iter().rposition(|&b| b != 0)?;
    let end = last * 8 + 7 - setup[last].leading_zeros() as usize;
    let (mut found, mut count) = (None, 0);
    while end >= 41 * (count + 1) + 6 && count < 64 {
        let at = end - 41 * (count + 1);
        if get(at + 1, 32) != 0 || get(at + 33, 8) > 63 {
            break;
        }
        count += 1;
        if get(at - 6, 6) as usize + 1 == count {
            let long = (0..count).fold(0, |v, i| v | (get(at + 41 * i, 1) as u64) << i);
            found = Some((long, usize::BITS - (count - 1).leading_zeros()));
        }
    }
    found
}

/// The first and the third header packet of Vorbis. Also used for Matroska.
pub(crate) fn vorbis(id: &[u8], setup: &[u8], stream: &mut Stream) -> Res<Kind> {
    if id.len() < 30 || !id.starts_with(b"\x01vorbis") {
        return Err(Error::Bad("Vorbis header"));
    }
    stream.codec = Codec::Vorbis;
    stream.channels = id[11];
    stream.rate = u32::from_le_bytes([id[12], id[13], id[14], id[15]]);
    let sizes = [1 << (id[28] & 15), 1 << (id[28] >> 4)];
    if stream.rate == 0 || stream.channels == 0 || sizes[0] < 64 || sizes[0] > sizes[1] || sizes[1] > 8192 {
        return Err(Error::Bad("Vorbis header"));
    }
    (stream.packet_frames, stream.packet_bytes) = (sizes[1] / 2, 61440);
    if !setup.starts_with(b"\x05vorbis") {
        return Err(Error::Bad("Vorbis setup"));
    }
    let (long, bits) = vorbis_modes(setup).ok_or(Error::Bad("Vorbis modes"))?;
    // Decoders want the comments too, but do not read them, and there may be megabytes of cover inside.
    stream.extra.try_reserve_exact(id.len() + setup.len() + 64).map_err(|_| Error::NoMemory)?;
    for part in [id, b"\x03vorbis\0\0\0\0\0\0\0\0\x01", setup] {
        stream.extra.extend_from_slice(&(part.len() as u32).to_le_bytes());
        stream.extra.extend_from_slice(part);
    }
    Ok(Kind::Vorbis { sizes, long, bits })
}

/// What the header packets say.
struct Head {
    kind: Kind,
    stream: Stream,
    /// Every stream that runs at the same time
    group: Vec<u32>,
}
/// Reads the headers of the streams that begin at `at`. Afterwards the next packet is the first one with sound.
fn head<S: Source>(p: &mut Packets<S>, mut at: u64, tags: &mut Tags) -> Res<Head> {
    let mut group = Vec::new();
    let mut ours = None;
    while let Some(page) = p.page_at(at)?.filter(|p| p.is(FIRST) && group.len() < 32) {
        let b = p.w.peek(page.data, 7)?;
        if ours.is_none()
            && (b == b"Speex  " || b.starts_with(b"OpusHea") || b == b"\x01vorbis" || b == b"\x7FFLAC\x01\0")
        {
            ours = Some(page);
        }
        group.push(page.serial);
        at = page.end;
    }
    if group.is_empty() {
        return Err(Error::Bad("not Ogg"));
    }
    let page = ours.ok_or(Error::Unsupported("what is in this Ogg file"))?;
    p.serial = page.serial;
    p.go(page, 0);
    p.begin()?;
    let mut id = zeros(p.left as usize)?;
    p.read(&mut id)?;
    p.begin()?;
    let mut stream = Stream {
        codec: Codec::Opus,
        rate: 48000,
        channels: 0,
        bits: 0,
        extra: Vec::new(),
        start: 0,
        frames: None,
        guess: 0,
        packet_frames: 5760,
        packet_bytes: 61440,
        pcm: None,
        whole: None,
    };
    let kind = match *id.first().ok_or(Error::Bad("empty Ogg header"))? {
        b'S' if id.len() >= 80 && id.starts_with(b"Speex   ") => {
            let mut r = ft_base::Rd::new(&id[36..]);
            let rate = r.u32le()?;
            let mode = r.u32le()?;
            r.skip(4)?;
            let ch = r.u32le()?;
            r.skip(4)?;
            let frames = r.u32le()?;
            r.skip(4)?;
            let count = r.u32le()?;
            let extra = r.u32le()?;
            if mode > 2
                || rate != 8000 << mode
                || frames != 160 << mode
                || !(1..=2).contains(&ch)
                || !(1..=64).contains(&count)
                || extra > 16
            {
                return Err(Error::Bad("Speex header"));
            }
            stream.codec = Codec::Speex;
            stream.channels = ch as u8;
            stream.rate = rate;
            stream.packet_frames = frames * count;
            stream.extra = id;
            _ = vorbis_comment::read(p, tags);
            for _ in 0..extra {
                p.begin()?
            }
            Kind::Speex(stream.packet_frames)
        }
        b'O' if id.len() >= 19 => {
            stream.channels = id[9];
            stream.start = u16::from_le_bytes([id[10], id[11]]) as u32;
            stream.extra = id;
            p.skip(8)?;
            _ = vorbis_comment::read(p, tags);
            Kind::Opus
        }
        1 if id.len() >= 30 => {
            p.skip(7)?;
            _ = vorbis_comment::read(p, tags);
            p.begin()?;
            let mut setup = Vec::new();
            loop {
                let n = p.left as usize;
                if setup.len() + n > 128 << 10 {
                    return Err(Error::TooBig);
                }
                setup.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
                setup.resize(setup.len() + n, 0);
                let from = setup.len() - n;
                p.read(&mut setup[from..])?;
                if !p.more {
                    break;
                }
                p.follow()?;
            }
            vorbis(&id, &setup, &mut stream)?
        }
        0x7F if id.len() >= 51 && id[9..13] == *b"fLaC" => {
            let h = flac::Head::in_container(&id[17..])?;
            stream = Stream { frames: None, ..h.stream() };
            loop {
                // Headers go on until the last one says so.
                let mut b = [0; 4];
                p.read(&mut b)?;
                match b[0] & 0x7F {
                    4 => _ = vorbis_comment::read(p, tags),
                    6 => {
                        let length = u32::from_be_bytes([0, b[1], b[2], b[3]]);
                        // An invalid picture is local to this packet. Let the next
                        // tag, or the audio after the last header, remain usable.
                        if let Err(e @ Error::Io(_)) = picture(p, length, tags) {
                            return Err(e);
                        }
                    }
                    _ => {}
                }
                if b[0] & 0x80 != 0 {
                    break;
                }
                p.begin()?;
            }
            Kind::Flac(h)
        }
        _ => return Err(Error::Bad("Ogg header")),
    };
    if stream.channels == 0 {
        return Err(Error::Bad("no channels"));
    }
    // To the end of the last header
    while p.more {
        p.follow()?;
    }
    Ok(Head { kind, stream, group })
}
/// A FLAC picture block inside the pages.
fn picture<S: Source>(p: &mut Packets<S>, length: u32, tags: &mut Tags) -> Res<()> {
    let mut cursor = 0;
    let (kind, _, len) = vorbis_comment::picture_header(0, length as u64, |offset, out| {
        p.skip(offset.checked_sub(cursor).ok_or(Error::Short)? as u32)?;
        p.read(out)?;
        cursor = offset + out.len() as u64;
        Ok(())
    })?;
    let at = p.here()?;
    let mut signature = [0; 8];
    p.read(&mut signature)?;
    if vorbis_comment::looks_like_art(&signature) {
        // Check the packet really has the advertised bytes before ranking it.
        p.skip(len - 8)?;
        tags.picture(Place { at, len, kind: Wrapping::Ogg }, kind);
    }
    Ok(())
}

/// One stream of a chain. Positions are decoded positions of the whole song.
#[derive(Clone)]
struct Link {
    serial: u32,
    /// Where the sound begins: page and lace
    page: Page,
    lace: usize,
    /// Where the next stream begins in the file
    end: u64,
    /// The first packet, the first real frame (which is the end of the stream before), the end
    base: i64,
    from: i64,
    to: i64,
    /// Added to a granule position this gives the decoded position.
    shift: i64,
}
/// A place between two packets.
#[derive(Clone)]
struct Spot {
    page: Page,
    lace: usize,
    at: i64,
    /// `at` is certain.
    known: bool,
    /// Size of the block before (Vorbis)
    before: u32,
}

struct Ogg<S: Source> {
    p: Packets<S>,
    kind: Kind,
    stream: Stream,
    links: Vec<Link>,
    /// The present one
    link: usize,
    /// Decoded position of the next packet, and the rest as in `Spot`
    at: i64,
    known: bool,
    before: u32,
    /// Packets that end before this position only prepare the decoder.
    warm: i64,
}
impl<S: Source> Ogg<S> {
    fn new(mut src: S, tags: &mut Tags) -> Res<Self> {
        let mut p = Packets::new(&mut src, false);
        let Head { kind, stream, group } = head(&mut p, 0, tags)?;
        let (page, lace, serial) = (p.page, p.lace, p.serial);
        let mut p = Packets::new(src, true);
        p.serial = serial;
        p.go(page, lace);
        let first = stream.start;
        let mut s = Ogg { p, kind, stream, links: Vec::new(), link: 0, at: 0, known: true, before: 0, warm: 0 };
        if s.add(&group, first)? {
            s.chain()?;
        }
        let (from, to) = (s.links[0].from, s.links.last().map_or(i64::MAX, |l| l.to));
        s.stream.start = from as u32;
        if to < i64::MAX {
            s.stream.guess = (to - from) as u64;
            s.stream.frames = Some(s.stream.guess);
        }
        if s.links.len() == 1 && matches!(s.stream.codec, Codec::Vorbis | Codec::Opus) {
            if let Some(from) = tags.loop_start {
                let to = tags
                    .loop_end
                    .or_else(|| from.checked_add(tags.loop_length?))
                    .unwrap_or(s.stream.length().min(u32::MAX as u64) as u32);
                crate::stream::compressed::mark(&mut s.stream, from, to)
            }
        }
        s.enter(0);
        Ok(s)
    }

    /// Measures the stream whose first packet of sound comes next and adds it to the song. `skip`: so many frames at its
    /// beginning are not real. True when another stream follows.
    fn add(&mut self, group: &[u32], skip: u32) -> Res<bool> {
        let file = self.p.w.len();
        let (page, lace) = (self.p.page, self.p.lace);
        let begin = if lace == page.count { page.end } else { page.at };
        let (mut granule, last) = self.tail(begin, file, group)?;
        let chained = last.is_some_and(|s| !group.contains(&s));
        self.p.end = file;
        if chained {
            let (mut lo, mut hi) = (page.end, file);
            while hi > lo + PAGE as u64 {
                let mid = lo + (hi - lo) / 2;
                match self.p.find(mid, hi)? {
                    Some(p) if group.contains(&p.serial) => lo = p.end,
                    _ => hi = mid,
                }
            }
            while let Some(p) = self.p.find(lo, file)?.filter(|p| group.contains(&p.serial)) {
                lo = p.end;
            }
            self.p.end = lo;
            granule = self.tail(begin, lo, group)?.0;
        }
        // The first page that tells its position also tells at which position the first packet stands.
        self.p.go(page, lace);
        let (mut sum, mut before, mut zero) = (0, 0, 0);
        let mut b = [0; flac::HEADER];
        while let Some((n, _)) = self.p.packet(&mut b)? {
            sum += self.kind.frames(&b[..n.min(b.len())], &mut before).unwrap_or(0) as i64;
            if let Some(g) = self.p.granule() {
                // Less than expected on the last page means that the end is cut off.
                zero = if self.p.page.is(LAST) { (g - sum).max(0) } else { g - sum };
                break;
            }
        }
        // Vorbis may begin before 0. What lies there is not meant to be heard.
        let skip = if matches!(self.kind, Kind::Vorbis { .. }) { (-zero).max(0) } else { skip as i64 };
        let from = self.links.last().map_or(skip, |l| l.to);
        let base = from - skip;
        let shift = base.checked_sub(zero).ok_or(Error::Bad("Ogg position"))?;
        let to = granule.map_or(i64::MAX, |g| g.saturating_add(shift).max(from));
        self.links.push(Link { serial: self.p.serial, page, lace, end: self.p.end, base, from, to, shift });
        Ok(chained && to < i64::MAX)
    }
    /// Adds the streams behind the first one, as long as they fit.
    fn chain(&mut self) -> Res<()> {
        while self.links.len() < 64 {
            let end = self.p.end;
            self.p.end = self.p.w.len();
            let Ok(next) = head(&mut self.p, end, &mut Tags::default()) else { break };
            let (a, b) = (&self.stream, &next.stream);
            let same = match a.codec {
                // The frames to skip and the rate before encoding may differ.
                Codec::Opus => a.extra[..10] == b.extra[..10] && a.extra[16..] == b.extra[16..],
                Codec::Flac => a.bits == b.bits && a.packet_frames >= b.packet_frames,
                _ => a.extra == b.extra,
            };
            if !same || (a.codec, a.rate, a.channels) != (b.codec, b.rate, b.channels) {
                break;
            }
            if !self.add(&next.group, next.stream.start)? {
                break;
            }
        }
        Ok(())
    }
    /// The last granule position of our stream between two places, and the serial number of the last page of all.
    fn tail(&mut self, from: u64, to: u64, group: &[u32]) -> Res<(Option<i64>, Option<u32>)> {
        let (mut granule, mut last) = (None, None);
        for back in [1, 8, 64] {
            let mut at = from.max(to.saturating_sub(back * PAGE as u64));
            let whole = at == from;
            while let Some(p) = self.p.find(at, to)? {
                at = p.end;
                last = Some(p.serial);
                granule = p.granule.filter(|_| p.serial == self.p.serial).or(granule);
            }
            if whole || granule.is_some() || last.is_some_and(|s| !group.contains(&s)) {
                break;
            }
        }
        Ok((granule, last))
    }

    /// Goes to the beginning of a stream.
    fn enter(&mut self, link: usize) {
        let l = &self.links[link];
        (self.p.serial, self.p.end) = (l.serial, l.end);
        self.p.go(l.page, l.lace);
        (self.link, self.at, self.known, self.before) = (link, l.base, true, 0);
    }
    /// The next packet of the present stream: its length, its position, its frames.
    fn step(&mut self, out: &mut [u8]) -> Res<Option<(usize, i64, u32)>> {
        let shift = self.links[self.link].shift;
        while let Some((len, lost)) = self.p.packet(out)? {
            if lost {
                (self.known, self.before) = (false, 0);
            }
            let Some(n) = self.kind.frames(&out[..len.min(out.len())], &mut self.before) else { continue };
            if let Some(g) = self.p.page.granule.filter(|_| !self.known) {
                // Backwards from the end of the page
                let (mut sum, mut before) = (n as i64, self.before);
                let kind = &self.kind;
                self.p.rest(|b| sum += kind.frames(b, &mut before).unwrap_or(0) as i64)?;
                self.at = self.at.max(g.saturating_add(shift).saturating_sub(sum));
                self.known = true;
            }
            let at = self.at;
            // A stale page timestamp must not replay already returned samples.
            // Link::to handles a legitimate cut in the last packet independently.
            let end = at.saturating_add(n as i64);
            self.at = self.p.granule().map_or(end, |g| g.saturating_add(shift).max(end));
            return Ok(Some((len, at, n)));
        }
        Ok(None)
    }
    fn spot(&self) -> Spot {
        Spot { page: self.p.page, lace: self.p.lace, at: self.at, known: self.known, before: self.before }
    }
    fn go(&mut self, s: Spot) {
        self.p.go(s.page, s.lace);
        (self.at, self.known, self.before) = (s.at, s.known, s.before);
    }

    /// The next page of our stream with a position to rely on, and that position within the stream.
    fn landmark(&mut self, l: &Link, mut at: u64, to: u64) -> Res<Option<(Page, u64)>> {
        while let Some(p) = self.p.find(at, to)? {
            at = p.end;
            // A packet that begins and ends on this page has to be there: Vorbis needs it to understand the next one.
            if matches!(self.kind, Kind::Speex(_)) && p.at <= l.page.at {
                continue;
            }
            let ends = p.laces[..p.count].iter().filter(|&&l| l < 255).count();
            let Some(g) = p.granule.filter(|_| p.serial == l.serial && ends > p.is(CONTINUED) as usize) else {
                continue;
            };
            return Ok(Some((p, g.saturating_add(l.shift).saturating_sub(l.base).max(0) as u64)));
        }
        Ok(None)
    }
    /// The last page of a stream that ends at `need` or before.
    fn page_before(&mut self, l: &Link, need: u64) -> Res<Option<Page>> {
        let near = (PAGE as u64, self.stream.rate as u64);
        let (lo, hi) = ((l.page.at, 0), (l.end, l.to.saturating_sub(l.base) as u64));
        let (mut at, _) = approach(lo, hi, need, near, 4 * PAGE as u64, |mid, end| {
            Ok(self.landmark(l, mid, end)?.map(|(p, at)| (p.at, at)))
        })?;
        let mut best = None;
        while let Some((p, _)) = self.landmark(l, at, l.end.min(at + LOST))?.filter(|&(_, at)| at <= need) {
            (best, at) = (Some(p), p.end);
        }
        Ok(best)
    }
}

impl<S: Source> Demux for Ogg<S> {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        loop {
            let Some((len, at, n)) = self.step(out)? else {
                if self.link + 1 == self.links.len() {
                    return Ok(None);
                }
                self.enter(self.link + 1);
                continue;
            };
            let l = &self.links[self.link];
            // Behind the end, or beyond the limits
            if at >= l.to || len > out.len() || n > self.stream.packet_frames {
                continue;
            }
            let end = at.saturating_add(n as i64);
            // The first block of Vorbis, the way to a jump, and what a following stream has in front of its real sound
            let warm_up = n == 0 || end <= self.warm || self.link > 0 && end <= l.from;
            return Ok(Some(Packet { len, at: at.max(0) as u64, frames: n, warm_up }));
        }
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let to = to.min(i64::MAX as u64) as i64;
        self.enter(self.links.iter().rposition(|l| l.from <= to).unwrap_or(0));
        self.warm = to;
        let l = self.links[self.link].clone();
        if to >= l.to {
            self.p.end = 0;
            self.p.lace = self.p.page.count;
            return Ok(l.to as u64);
        }
        // Frames in front of the target that the decoder needs, and those that make certain that they are found
        let (warm, back) = match self.kind {
            Kind::Opus => (OPUS_WARM as i64, OPUS_WARM as i64),
            Kind::Vorbis { sizes, .. } => (0, sizes[1] as i64),
            Kind::Flac(_) => (0, 0),
            Kind::Speex(_) => (8000, 8000),
        };
        if to - back > l.base {
            if let Some(page) = self.page_before(&l, (to - back).saturating_sub(l.base) as u64)? {
                self.go(Spot { page, lace: 0, at: l.base, known: false, before: 0 });
            } else {
                self.enter(self.link);
            }
        }
        let mut b = [0; flac::HEADER];
        let mut last = self.spot();
        loop {
            let here = self.spot();
            match self.step(&mut b)? {
                Some((_, at, n)) if at.saturating_add(n as i64) > to - warm => {
                    // Vorbis: one block alone is no sound.
                    self.go(if back > warm { last } else { Spot { at, known: true, ..here } });
                    return Ok(self.at.clamp(0, to) as u64);
                }
                Some(_) => last = here,
                None => return Ok(self.at.clamp(0, to) as u64),
            }
        }
    }
}

pub fn open(src: Box<dyn Source>, _name: &str) -> Res<Box<dyn Demux>> {
    Ok(crate::stream::compressed::apply(Box::new(Ogg::new(src, &mut Tags::default())?)))
}
pub fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    let mut tags = Tags::default();
    let o = Ogg::new(src, &mut tags)?;
    let bytes = o.links.iter().map(|l| l.end - l.page.at).sum();
    Ok(tags.finish(&o.stream, bytes))
}

/// Something that lies inside the pages, without the headers of the pages.
pub(crate) struct Unpaged {
    src: Box<dyn Source>,
    len: u64,
    /// Pieces: position in the contents, place in the file
    runs: Vec<(u64, u64)>,
    /// Where the last piece ends in the contents, and where the page behind it begins in the file
    known: u64,
    next: u64,
    serial: u32,
}
pub(crate) fn unpaged(mut src: Box<dyn Source>, place: Place) -> Res<Unpaged> {
    // The page that holds the beginning starts at most one page before it.
    let from = place.at.saturating_sub(PAGE as u64);
    let mut b = alloc::vec![0; (place.at - from) as usize + 282];
    let n = src.read_at(from, &mut b)?;
    b.truncate(n);
    let page = (0..b.len())
        .rev()
        .filter(|&i| b[i] == b'O')
        .find_map(|i| Page::read(&b[i..], from + i as u64).filter(|p| (p.data..p.end).contains(&place.at)));
    // A FLAC file has no pages.
    let end = page.map_or(place.at + place.len as u64, |p| p.end);
    let serial = page.map_or(0, |p| p.serial);
    let runs = alloc::vec![(0, place.at)];
    Ok(Unpaged { src, len: place.len as u64, runs, known: end - place.at, next: end, serial })
}
impl Source for Unpaged {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        let mut done = 0;
        while done < out.len() && at + (done as u64) < self.len {
            let at = at + done as u64;
            while self.known <= at {
                let mut b = [0; 27 + 255];
                let n = self.src.read_at(self.next, &mut b)?;
                let p = Page::read(&b[..n], self.next).ok_or(Error::Short)?;
                self.next = p.end;
                if p.serial == self.serial {
                    self.runs.push((self.known, p.data));
                    self.known += p.end - p.data;
                }
                if self.runs.len() > 1 << 16 {
                    return Err(Error::TooBig);
                }
            }
            let i = self.runs.partition_point(|r| r.0 <= at) - 1;
            let (begin, place) = self.runs[i];
            let end = self.runs.get(i + 1).map_or(self.known, |r| r.0).min(self.len);
            let n = (end - at).min((out.len() - done) as u64) as usize;
            match self.src.read_at(place + at - begin, &mut out[done..done + n])? {
                0 => return Err(Error::Short),
                n => done += n,
            }
        }
        Ok(done)
    }
}
