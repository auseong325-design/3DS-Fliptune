// SPDX-License-Identifier: MIT
//! CHD, the images of MAME: pieces ("hunks") of a few sectors, each packed by itself with whatever made it smallest. The
//! demuxer finds the pieces and hands them on as they are; `codec` unpacks them in the thread that decodes.
//!
//! A packet of `Codec::Disc` begins with eight bytes: how it is packed (`FLAC` to `ZSTD`), is there anything between the
//! sectors (1), frames to leave out at its beginning, frames to take, sectors in the whole piece. Numbers have the lower byte
//! first.
use super::*;
use crate::{flac, Packet, Stream};
use ft_pack::bits::{Bits, Huff};
use ft_pack::In;

pub const SIGN: &[u8; 8] = b"MComprHD";
pub const HEAD: usize = 8;
pub const FLAC: u8 = 0;
pub const PLAIN: u8 = 1;
pub const DEFLATE: u8 = 2;
pub const LZMA: u8 = 3;
pub const ZSTD: u8 = 4;
/// Sector and sub channel
pub const UNIT: usize = 2448;
/// Frames of sound in a sector
const FRAMES: u64 = SECTOR / 4;
const BAD: Error = Error::Bad("CHD");

/// How a piece is packed. `cd`: sound and sub channels are packed one after the other.
#[derive(Clone, Copy, PartialEq)]
struct Method {
    kind: u8,
    cd: bool,
}
pub(crate) struct Chd {
    pub disc: Disc,
    pub sectors: u64,
    version: u32,
    methods: [Option<Method>; 4],
    /// Bytes and number of the pieces
    hunk: u32,
    hunks: u32,
    map: u64,
    packed: bool,
}
impl Chd {
    pub fn read(src: &mut dyn Source) -> Res<Chd> {
        let mut h = [0; 124];
        let n = src.read_at(0, &mut h)?;
        let mut r = Rd::new(&h[..n]);
        if r.take(8)? != SIGN {
            return Err(BAD);
        }
        let (head, version) = (r.u32be()?, r.u32be()?);
        let method = |b: [u8; 4]| match &b {
            b"cdfl" => Some(Method { kind: FLAC, cd: true }),
            b"cdzl" => Some(Method { kind: DEFLATE, cd: true }),
            b"cdlz" => Some(Method { kind: LZMA, cd: true }),
            b"cdzs" => Some(Method { kind: ZSTD, cd: true }),
            b"zlib" => Some(Method { kind: DEFLATE, cd: false }),
            b"lzma" => Some(Method { kind: LZMA, cd: false }),
            b"zstd" => Some(Method { kind: ZSTD, cd: false }),
            _ => None,
        };
        let (mut methods, mut parent) = ([None; 4], false);
        let (bytes, meta, hunk, map, packed);
        match version {
            5 => {
                let four = [r.array()?, r.array()?, r.array()?, r.array::<4>()?];
                (bytes, map, meta) = (r.u64be()?, r.u64be()?, r.u64be()?);
                hunk = r.u32be()?;
                methods = four.map(method);
                packed = four[0] != [0; 4];
                parent = h[104..124].iter().any(|&b| b > 0);
            }
            3 | 4 => {
                let flags = r.u32be()?;
                parent |= flags & 1 != 0;
                if !matches!(r.u32be()?, 0..=2) {
                    return Err(NOTHING);
                }
                r.skip(4)?;
                (bytes, meta) = (r.u64be()?, r.u64be()?);
                r.skip(if version == 3 { 32 } else { 0 })?;
                hunk = r.u32be()?;
                methods[0] = Some(Method { kind: DEFLATE, cd: false });
                (map, packed) = (head as u64, true);
            }
            _ => return Err(Error::Unsupported("CHD version")),
        }
        if !(hunk as usize).is_multiple_of(UNIT) || !(1..=64).contains(&(hunk as usize / UNIT)) {
            return Err(NOTHING); // a hard disk, or a film
        }
        if parent {
            return Err(Error::Unsupported("CHD with a parent"));
        }
        let hunks = u32::try_from(bytes.div_ceil(hunk as u64)).ok().filter(|&n| n < 1 << 22).ok_or(Error::TooBig)?;
        let mut c = Chd { disc: Disc::default(), sectors: 0, version, methods, hunk, hunks, map, packed };
        c.tracks(src, meta)?;
        if c.disc.tracks.is_empty() {
            return Err(NOTHING);
        }
        Ok(c)
    }
    /// The tracks are notes behind the pieces, each with the place of the next one.
    fn tracks(&mut self, src: &mut dyn Source, mut at: u64) -> Res<()> {
        let (mut cuts, mut sector) = (Vec::new(), 0u64);
        for _ in 0..200 {
            if at == 0 {
                break;
            }
            let mut h = [0; 16];
            src.read_full(at, &mut h)?;
            let len = u32::from_be_bytes([0, h[5], h[6], h[7]]);
            let next = u64::from_be_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]]);
            let mut add = |number, audio, frames: u64, gap: u64| {
                let start = sector + gap.min(frames);
                let end = Some(sector + frames);
                cuts.push(Cut { file: 0, number, audio, stride: SECTOR as u16, gap: Some(sector), start, end });
                // each begins at a multiple of four
                sector += frames.next_multiple_of(4);
            };
            match &h[..4] {
                b"CHTR" | b"CHT2" | b"CHGD" => {
                    let b = crate::second::bytes(src, at + 16, len as u64, 4096)?;
                    let s = core::str::from_utf8(b.split(|&c| c == 0).next().unwrap_or(&[])).map_err(|_| BAD)?;
                    let field =
                        |key: &str| s.split_ascii_whitespace().find_map(|w| w.strip_prefix(key)?.strip_prefix(':'));
                    let number = |key| field(key).and_then(|v| v.parse::<u32>().ok());
                    // a gap that is only written down is not in the file
                    let gap = number("PREGAP").filter(|_| field("PGTYPE").is_some_and(|t| t.starts_with('V')));
                    let audio = field("TYPE") == Some("AUDIO");
                    let track = number("TRACK").ok_or(BAD)?.min(100) as u16;
                    add(track, audio, number("FRAMES").ok_or(BAD)? as u64, gap.unwrap_or(0) as u64);
                }
                b"CHCD" => {
                    let b = crate::second::bytes(src, at + 16, len as u64, 4096)?;
                    let mut r = Rd::new(&b);
                    for i in 0..r.u32be()?.min(99) {
                        let kind = r.u32be()?;
                        r.skip(12)?;
                        let frames = r.u32be()? as u64;
                        r.skip(4)?;
                        add(i as u16 + 1, kind == 7, frames, 0);
                    }
                }
                _ => {}
            }
            at = next;
        }
        self.sectors = sector;
        self.disc.cuts(&cuts);
        // what lies between the end of a track and the next multiple of four is not on the disc
        for t in &mut self.disc.tracks {
            let Some(i) = cuts.iter().position(|c| c.number == t.number) else { continue };
            let (c, r) = (cuts[i], &mut t.runs[0]);
            r.len = c.end.map_or(0, |e| e - c.start);
            if let Some(n) = cuts.get(i + 1).filter(|n| n.audio && n.gap.is_some_and(|g| g < n.start)) {
                let gap = n.gap.unwrap_or(0);
                t.runs.push(Run { file: 0, at: gap, len: n.start - gap, stride: SECTOR as u16 });
            }
            t.runs.retain(|r| r.len > 0);
        }
        self.disc.tracks.retain(|t| !t.runs.is_empty());
        Ok(())
    }
}

/// Where a piece lies, and what it is packed with: 0 to 3 are numbers of methods.
#[derive(Clone, Copy, Default)]
struct Hunk {
    at: u64,
    len: u32,
    kind: u8,
}
/// It is not packed.
const RAW: u8 = 4;
/// It is the same as the one whose number is `at`.
const SELF: u8 = 5;

/// Calls `each` with the pieces from the first on, until it says that it has enough.
fn walk(src: &mut dyn Source, c: &Chd, each: &mut dyn FnMut(u32, Hunk) -> bool) -> Res<()> {
    if !c.packed || c.version < 5 {
        let size = if c.packed { 16 } else { 4 };
        let mut w = ft_base::Window::new(src, 8 << 10);
        for i in 0..c.hunks {
            let mut r = Rd::new(w.get(c.map + i as u64 * size, size as usize)?);
            let hunk = if !c.packed {
                Hunk { at: r.u32be()? as u64 * c.hunk as u64, len: c.hunk, kind: RAW }
            } else {
                let at = r.u64be()?;
                r.skip(4)?;
                let (low, high, flags) = (r.u16be()?, r.u8()?, r.u8()?);
                let len = low as u32 | (high as u32) << 16;
                let kind = match flags & 15 {
                    1 => 0,
                    2 => RAW,
                    4 => SELF,
                    _ => u8::MAX,
                };
                Hunk { at, len: if kind == RAW { c.hunk } else { len }, kind }
            };
            if !each(i, hunk) {
                break;
            }
        }
        return Ok(());
    }
    let mut h = [0; 16];
    src.read_full(c.map, &mut h)?;
    let size = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
    let mut at = u64::from_be_bytes([0, 0, h[4], h[5], h[6], h[7], h[8], h[9]]);
    let (wide, own, other) = (h[12] as u32, h[13] as u32, h[14] as u32);
    if [wide, own, other].iter().any(|&n| n > 32) {
        return Err(BAD);
    }
    let mut b = Bits::new(In::new(Box::new(src), c.map + 16, size)?);
    let mut lengths = [0; 16];
    let mut i = 0;
    while i < 16 {
        let mut n = b.get(4)? as u8;
        let mut times = 1;
        if n == 1 {
            n = b.get(4)? as u8;
            if n != 1 {
                times = b.get(4)? as usize + 3;
            }
        }
        lengths.get_mut(i..i + times).ok_or(BAD)?.fill(n);
        i += times;
    }
    if lengths.iter().any(|&n| n > 8) {
        return Err(BAD);
    }
    let code = Huff::new(&lengths, true)?;
    // first the kinds of all pieces, then the numbers that belong to them
    let mut kinds: Vec<u8> = room::zeros(c.hunks as usize)?;
    let (mut last, mut again) = (0, 0);
    for k in &mut kinds {
        if again == 0 {
            match code.read(&mut b)? as u8 {
                7 => again = 3 + code.read(&mut b)? as u32,
                8 => {
                    again = 19 + ((code.read(&mut b)? as u32) << 4);
                    again += code.read(&mut b)? as u32;
                }
                v => (last, again) = (v, 1),
            }
        }
        *k = last;
        again -= 1;
    }
    let mut own_last = 0;
    for (i, &kind) in kinds.iter().enumerate() {
        let hunk = match kind {
            0..=3 => Hunk { at, len: b.long(wide)?, kind },
            RAW => Hunk { at, len: c.hunk, kind },
            SELF | 9 | 10 => {
                own_last = if kind == SELF { b.long(own)? as u64 } else { own_last + (kind == 10) as u64 };
                Hunk { at: own_last, len: 0, kind: SELF }
            }
            _ => {
                if kind == 6 {
                    b.long(other)?;
                }
                Hunk { kind: u8::MAX, ..Hunk::default() }
            }
        };
        if kind <= RAW {
            b.get(16)?;
            at = at.checked_add(hunk.len as u64).ok_or(BAD)?;
        }
        if !each(i as u32, hunk) {
            break;
        }
    }
    Ok(())
}

pub(super) fn open(mut src: Box<dyn Source>, song: usize) -> Res<Box<dyn Demux>> {
    let c = Chd::read(&mut *src)?;
    let runs = c.disc.tracks.get(song).ok_or(Error::Missing)?.runs.clone();
    let per = (c.hunk as usize / UNIT) as u64;
    let end = runs.iter().map(|r| r.at + r.len).max().unwrap_or(0);
    let first = runs[0].at / per;
    if end > c.hunks as u64 * per {
        return Err(Error::Short);
    }
    let mut map: Vec<Hunk> = room::zeros((end.div_ceil(per) - first) as usize)?;
    let mut old = false;
    walk(&mut *src, &c, &mut |i, h| {
        if let Some(m) = (i as u64).checked_sub(first).and_then(|i| map.get_mut(i as usize)) {
            *m = h;
            old |= h.kind == SELF;
        }
        (i as u64) + 1 < end.div_ceil(per)
    })?;
    if old {
        // pieces that are the same as others, which most often lie before them
        let mut wanted: Vec<(u64, u32)> = Vec::new();
        for (i, m) in map.iter().enumerate().filter(|m| m.1.kind == SELF) {
            wanted.try_reserve(1).map_err(|_| Error::NoMemory)?;
            wanted.push((m.at, i as u32));
        }
        wanted.sort_unstable();
        let mut next = wanted.iter().peekable();
        walk(&mut *src, &c, &mut |i, h| {
            while let Some(w) = next.next_if(|w| w.0 <= i as u64) {
                map[w.1 as usize] = if h.kind == SELF { Hunk { kind: u8::MAX, ..h } } else { h };
            }
            next.peek().is_some()
        })?;
    }
    let sectors: u64 = runs.iter().map(|r| r.len).sum();
    // MAME packs with FLAC in blocks of so many frames or fewer
    let block = ((per * FRAMES) as u32).min(2352);
    let mut s = crate::second::stream(
        Codec::Disc,
        44_100,
        2,
        16,
        Some(sectors * FRAMES),
        (per * FRAMES) as u32,
        c.hunk + HEAD as u32,
    )?;
    s.extra.extend_from_slice(&block.to_le_bytes());
    let head = flac::Head { raw: [0; 34], block, rate: 44_100, channels: 2, bits: 16, total: 0 };
    let (methods, size) = (c.methods, c.hunk);
    Ok(Box::new(Track { src, s, runs, map, first, per, methods, size, head, held: None, buf: Vec::new(), here: 0 }))
}

struct Track {
    src: Box<dyn Source>,
    s: Stream,
    runs: Vec<Run>,
    /// The pieces from number `first` on
    map: Vec<Hunk>,
    first: u64,
    /// Sectors in a piece
    per: u64,
    methods: [Option<Method>; 4],
    size: u32,
    head: flac::Head,
    /// The piece in `buf`, if that is one with several packets
    held: Option<u64>,
    buf: Vec<u8>,
    here: u64,
}
impl Track {
    /// The packet of FLAC in `buf` in which this frame lies: where it is, and the frame that it begins with
    fn frame(&self, want: u32) -> Res<(usize, usize, u32)> {
        let (b, all) = (&self.buf[..], (self.per * FRAMES) as u32);
        let (mut at, mut done) = (0, 0);
        while done < all {
            let f = flac::Frame::read(&b[at..], &self.head).ok_or(Error::Bad("FLAC in CHD"))?;
            // the last one: what lies behind it is not looked at by the decoder
            let mut end = b.len();
            if done + f.block < all {
                let (mut to, mut sum) = (at + f.len, flac::crc16(0, &b[at..at + f.len]));
                end = loop {
                    let c = *b.get(to).ok_or(Error::Bad("FLAC in CHD"))?;
                    (sum, to) = (flac::crc16(sum, &[c]), to + 1);
                    if sum == 0 && flac::Frame::read(&b[to..], &self.head).is_some() {
                        break to;
                    }
                };
            }
            if want < done + f.block {
                return Ok((at, end, done));
            }
            (at, done) = (end, done + f.block);
        }
        Err(BAD)
    }
}
impl Demux for Track {
    fn stream(&self) -> &Stream {
        &self.s
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let (mut sector, inside) = (self.here / FRAMES, self.here % FRAMES);
        let mut place = None;
        for r in &self.runs {
            if sector < r.len {
                place = Some((r.at + sector, r.len - sector));
                break;
            }
            sector -= r.len;
        }
        let Some((sector, left)) = place else { return Ok(None) };
        let number = sector / self.per;
        let hunk = *self.map.get((number - self.first) as usize).ok_or(BAD)?;
        let mut skip = (sector % self.per * FRAMES + inside) as u32;
        let mut take = (left * FRAMES - inside).min(self.per * FRAMES - skip as u64) as u32;
        let method = match hunk.kind {
            RAW => Method { kind: PLAIN, cd: false },
            k => self.methods.get(k as usize).copied().flatten().ok_or(Error::Unsupported("CHD method"))?,
        };
        if hunk.len > self.size {
            return Err(BAD);
        }
        if self.held != Some(number) {
            self.held = None;
            self.buf.clear();
            self.buf.try_reserve(hunk.len as usize).map_err(|_| Error::NoMemory)?;
            self.buf.resize(hunk.len as usize, 0);
            self.src.read_full(hunk.at, &mut self.buf)?;
            self.held = Some(number);
        }
        let mut body = 0..self.buf.len();
        if method.kind == FLAC {
            let (from, to, first) = self.frame(skip)?;
            // it ends where the next one begins, or with the piece
            let block = flac::Frame::read(&self.buf[from..], &self.head).map_or(0, |f| f.block);
            (body, skip) = (from..to, skip - first);
            take = take.min(block - skip);
        } else if method.cd {
            // a bit for each sector, whether its sums are left out, then how long the packed sectors are
            let bits = (self.per as usize).div_ceil(8);
            let n = if self.size < 65_536 { 2 } else { 3 };
            let len = self.buf.get(bits..bits + n).ok_or(BAD)?.iter().fold(0, |v, &b| v << 8 | b as usize);
            body = bits + n..(bits + n).checked_add(len).filter(|&e| e <= self.buf.len()).ok_or(BAD)?;
        }
        let body = &self.buf[body];
        let to = out.get_mut(..HEAD + body.len()).ok_or(Error::TooBig)?;
        to[..2].copy_from_slice(&[method.kind, !method.cd as u8]);
        to[2..4].copy_from_slice(&(skip as u16).to_le_bytes());
        to[4..6].copy_from_slice(&(take as u16).to_le_bytes());
        to[6..8].copy_from_slice(&(self.per as u16).to_le_bytes());
        to[HEAD..].copy_from_slice(body);
        let at = self.here;
        self.here += take as u64;
        Ok(Some(Packet { len: HEAD + body.len(), at, frames: take, warm_up: false }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.here = to.min(self.s.length());
        Ok(self.here)
    }
}
