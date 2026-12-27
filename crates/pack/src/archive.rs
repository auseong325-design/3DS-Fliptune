// SPDX-License-Identifier: MIT
//! Files with files in them. Only their lists are read: where each member lies, or which part it is of what a packed block
//! becomes.
use crate::{bzip2::Bzip2, lzh, lzma::Lzma, rar, seven, zstd::Zstd, In, Inflate, Plain, Unpack};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{room, why, Error, Res, Source, Window};

pub(crate) type Look<'a> = Window<&'a mut dyn Source>;
const BAD: Error = Error::Bad("archive");
pub(crate) const LOCKED: Error = Error::Unsupported(why::LOCKED);
const MEMBERS: usize = 5_000;
const NAMES: usize = 1 << 20;
/// All of a `.tar.gz` has to be unpacked to find out what is in it. Of a larger one only the beginning is looked at.
const WHOLE: u64 = 16 << 20;
const PART: u64 = 1 << 20;
/// For less than this nobody looks for a better place to begin.
const NEAR: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// As it is, at this place
    Stored { at: u64 },
    /// DEFLATE, for itself: place and length
    Deflated { at: u64, len: u64 },
    /// In what this block becomes, behind so many bytes
    Block { block: u16, skip: u64 },
    /// Nobody here can unpack it.
    No(&'static str),
}
#[derive(Clone, Debug)]
pub struct Member {
    /// UTF-8, or whatever the old program wrote; `/` between folders
    pub name: Vec<u8>,
    pub size: u64,
    pub how: How,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum Coder {
    Copy,
    Deflate,
    Lzma {
        props: u8,
        window: u32,
    },
    Two {
        window: u8,
    },
    /// LZMA with a small head of its own, in ZIP
    Zipped,
    Zstd,
    Gzip,
    Bzip2,
}
/// How a block is packed, and what it becomes
#[derive(Debug)]
pub(crate) enum Block {
    One {
        at: u64,
        len: u64,
        size: u64,
        coder: Coder,
        /// Each byte is the difference to the one so many places before. 0: it is not
        delta: u8,
    },
    Lzh {
        at: u64,
        len: u64,
        size: u64,
        method: u8,
    },
    Rar(rar::Solid),
}
#[derive(Default, Debug)]
pub struct Archive {
    pub members: Vec<Member>,
    pub(crate) blocks: Vec<Block>,
    names: usize,
    zipped: bool,
}
impl Archive {
    /// `None`: this is no archive. `ext` is the ending of its name, for the kinds that have no sign.
    pub fn read(src: &mut dyn Source, ext: &str) -> Res<Option<Archive>> {
        let mut w = Window::new(src, 8192);
        let mut a = Archive::default();
        let head = w.peek(0, 512)?;
        match head {
            [b'P', b'K', 3 | 5, ..] => a.zip(&mut w)?,
            [b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C, ..] => seven::read(&mut a, &mut w)?,
            [b'R', b'a', b'r', b'!', 0x1A, 7, ..] => rar::read(&mut a, &mut w)?,
            [_, _, b'-', b'l', b'h', _, b'-', ..] => lzh::read(&mut a, &mut w)?,
            [0x1F, 0x8B, 8, ..] if ext != "vgz" => a.gzip(&mut w)?,
            [0xFD, b'7', b'z', b'X', b'Z', 0, ..] => a.xz(&mut w)?,
            // nobody says how much it becomes
            [b'B', b'Z', b'h', b'1'..=b'9', 0x31 | 0x17, ..] => a.whole(&mut w, 0, None, Coder::Bzip2)?,
            _ if head.get(257..262) == Some(b"ustar") || ext == "tar" => {
                let len = w.len();
                a.tar(len, &mut |at, b| w.copy(at, b), &|at| How::Stored { at })?
            }
            _ if ext == "iso" => a.iso(&mut w)?,
            _ => return Ok(None),
        }
        Ok(Some(a))
    }
    pub(crate) fn add(&mut self, name: Vec<u8>, size: u64, how: How) -> Res<()> {
        self.names += name.len();
        if self.members.len() >= MEMBERS || self.names > NAMES {
            return Err(Error::TooBig);
        }
        self.members.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.members.push(Member { name, size, how });
        Ok(())
    }
    pub(crate) fn block(&mut self, b: Block) -> Res<u16> {
        self.blocks.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.blocks.push(b);
        Ok(self.blocks.len() as u16 - 1)
    }
    /// What lies in a block as it is
    pub(crate) fn plain(&self, block: u16, skip: u64) -> How {
        match self.blocks.get(block as usize) {
            Some(Block::One { at, coder: Coder::Copy, delta: 0, .. }) => How::Stored { at: at + skip },
            _ => How::Block { block, skip },
        }
    }
    /// Unpacks a block for somebody who wants to see it from byte `to` on, and says how much of it lies before what comes: it
    /// may have to begin at the front. `src` is the file.
    pub fn unpack<'a>(&self, block: u16, mut src: Box<dyn Source + 'a>, to: u64) -> Res<(u64, Box<dyn Unpack + 'a>)> {
        match self.blocks.get(block as usize).ok_or(BAD)? {
            Block::One { at, len, size, coder, delta } => {
                let at = if self.zipped { behind_head(&mut *src, *at)? } else { *at };
                let (begin, at, len) = match coder {
                    Coder::Two { .. } if to >= NEAR && *delta == 0 => {
                        let (begin, from) = Lzma::enter(&mut *src, at, *len, to)?;
                        (begin, from, (at + len).saturating_sub(from))
                    }
                    _ => (0, at, *len),
                };
                let size = size.saturating_sub(begin);
                let mut input = In::new(src, at, len)?;
                let u: Box<dyn Unpack + 'a> = match *coder {
                    Coder::Copy => Box::new(Plain(input)),
                    Coder::Deflate => Box::new(Inflate::new(input)?),
                    Coder::Gzip => {
                        gzip_head(&mut input)?;
                        Box::new(Inflate::new(input)?)
                    }
                    Coder::Lzma { props, window } => Box::new(Lzma::new(input, props, window, Some(size))?),
                    Coder::Two { window } => Box::new(Lzma::two(input, window, Some(size))?),
                    Coder::Zipped => {
                        let mut h = [0; 9];
                        input.full(&mut h)?;
                        let window = u32::from_le_bytes([h[5], h[6], h[7], h[8]]);
                        Box::new(Lzma::new(input, h[4], window, Some(size))?)
                    }
                    Coder::Zstd => Box::new(Zstd::new(input, 8 << 20)?),
                    Coder::Bzip2 => Box::new(Bzip2::new(input)),
                };
                let u = if *delta > 0 { Box::new(Delta { u, before: [0; 256], n: *delta as usize, at: 0 }) } else { u };
                Ok((begin, u))
            }
            Block::Lzh { at, len, size, method } => {
                Ok((0, Box::new(lzh::Lzh::new(In::new(src, *at, *len)?, *method, *size)?)))
            }
            Block::Rar(s) => Ok((0, s.unpack(src)?)),
        }
    }

    fn zip(&mut self, w: &mut Look) -> Res<()> {
        // the end of the list is at the end of the file, before a remark
        let mut at = w.len().checked_sub(22).ok_or(Error::Short)?;
        if w.get(at, 4)? != b"PK\x05\x06" {
            let from = at.saturating_sub(65_535);
            let mut tail = room::zeros((at - from) as usize + 3)?;
            w.copy(from, &mut tail)?;
            at = from + tail.windows(4).rposition(|b| b == b"PK\x05\x06").ok_or(BAD)? as u64;
        }
        self.zipped = true;
        let b = w.get(at, 22)?;
        let (mut n, mut size, mut first) = (le(&b[10..12]), le(&b[12..16]), le(&b[16..20]));
        // where the numbers may be too large, another end with longer ones stands in front, and a sign that says where it is
        const FULL: u64 = u32::MAX as u64;
        if let Some(sign) = at.checked_sub(20).filter(|_| n == 0xFFFF || size == FULL || first == FULL) {
            let b = w.get(sign, 20)?;
            if &b[..4] == b"PK\x06\x07" {
                let place = le(&b[8..16]);
                for place in [place, sign.saturating_sub(56)] {
                    let b = w.peek(place, 56)?;
                    if b.len() == 56 && &b[..4] == b"PK\x06\x06" {
                        (n, size, first, at) = (le(&b[32..40]), le(&b[40..48]), le(&b[48..56]), place);
                        break;
                    }
                }
            }
        }
        // something may stand in front of the archive that its places do not count
        let begin = at.checked_sub(size).ok_or(BAD)?;
        let before = begin.checked_sub(first).ok_or(BAD)?;
        let mut at = begin;
        for _ in 0..n {
            let b = w.get(at, 46)?;
            if &b[..4] != b"PK\x01\x02" {
                return Err(BAD);
            }
            let (flags, method) = (le(&b[8..10]), le(&b[10..12]));
            let mut numbers = [le(&b[24..28]), le(&b[20..24]), le(&b[42..46])];
            let (len, extra, more) = (le(&b[28..30]), le(&b[30..32]), le(&b[32..34]));
            let mut name = room::zeros(len as usize)?;
            w.copy(at + 46, &mut name)?;
            if numbers.contains(&FULL) {
                // those that are too large stand in a further field, one after the other
                let mut fields = room::zeros(extra as usize)?;
                w.copy(at + 46 + len, &mut fields)?;
                let mut left = &fields[..];
                while let [a, b, c, d, rest @ ..] = left {
                    let (field, behind) = rest.split_at(rest.len().min(le(&[*c, *d]) as usize));
                    left = behind;
                    if (*a, *b) == (1, 0) {
                        let large = numbers.iter_mut().filter(|n| **n == FULL);
                        large.zip(field.chunks_exact(8)).for_each(|(n, f)| *n = le(f));
                    }
                }
            }
            let [size, packed, place] = numbers;
            let place = place.checked_add(before).ok_or(BAD)?;
            at += 46 + len + extra + more;
            if name.ends_with(b"/") {
                continue;
            }
            name.iter_mut().filter(|c| **c == b'\\' && flags & 0x800 != 0).for_each(|c| *c = b'/');
            let how = if flags & 1 != 0 { How::No(why::LOCKED) } else { How::Deflated { at: place, len: packed } };
            let how = match (how, method) {
                (How::Deflated { at, .. }, 0) => How::Stored { at },
                (How::Deflated { at, len }, 12 | 14 | 93) => {
                    let coder = match method {
                        12 => Coder::Bzip2,
                        14 => Coder::Zipped,
                        _ => Coder::Zstd,
                    };
                    How::Block { block: self.block(Block::One { at, len, size, coder, delta: 0 })?, skip: 0 }
                }
                (how, 8) => how,
                (How::No(why), _) => How::No(why),
                _ => How::No(why::RARE),
            };
            self.add(name, size, how)?;
        }
        Ok(())
    }
    /// The heads in front of the members of a ZIP say how long they are themselves. They are read when one is opened, for in
    /// the list each would cost a look at another place of the file.
    pub fn place(&self, src: &mut dyn Source, how: How) -> Res<How> {
        Ok(match how {
            How::Stored { at } if self.zipped => How::Stored { at: behind_head(src, at)? },
            How::Deflated { at, len } if self.zipped => How::Deflated { at: behind_head(src, at)?, len },
            how => how,
        })
    }
    fn tar(&mut self, len: u64, copy: &mut dyn FnMut(u64, &mut [u8]) -> Res<()>, how: &dyn Fn(u64) -> How) -> Res<()> {
        let mut at = 0;
        let mut long: Vec<u8> = Vec::new();
        while at + 512 <= len {
            let mut h = [0; 512];
            copy(at, &mut h)?;
            if h[0] == 0 {
                break;
            }
            let number = |b: &[u8]| {
                let digits = b.iter().skip_while(|c| **c == b' ').take_while(|c| (b'0'..=b'7').contains(*c));
                digits.fold(0u64, |n, c| n.wrapping_mul(8) + (c - b'0') as u64)
            };
            let sum =
                h.iter().enumerate().map(|(i, &c)| if (148..156).contains(&i) { 32 } else { c as u64 }).sum::<u64>();
            if sum != number(&h[148..156]) {
                return Err(BAD);
            }
            let size = number(&h[124..136]);
            at += 512;
            let field = |b: &[u8]| b.split(|c| *c == 0).next().unwrap_or(&[]).to_vec();
            match h[156] {
                // the name of the next one, too long for its own head: by GNU, and as a line `27 path=...`
                kind @ (b'L' | b'x') if size <= 8192 => {
                    let mut b = room::zeros(size as usize)?;
                    copy(at, &mut b)?;
                    long = match kind {
                        b'L' => field(&b),
                        _ => {
                            let path = b.windows(6).position(|w| w == b" path=").map(|i| &b[i + 6..]);
                            path.and_then(|p| p.split(|c| *c == b'\n').next()).unwrap_or(&[]).to_vec()
                        }
                    };
                }
                b'0' | 0 | b'7' => {
                    let mut name = core::mem::take(&mut long);
                    if name.is_empty() {
                        name = if &h[257..263] == b"ustar\0" { field(&h[345..500]) } else { Vec::new() };
                        if !name.is_empty() {
                            name.push(b'/');
                        }
                        name.extend(field(&h[..100]));
                    }
                    self.add(name, size, how(at))?;
                    if at + size > len {
                        return Err(Error::Short);
                    }
                }
                _ => long.clear(),
            }
            at = at.checked_add(size.div_ceil(512) * 512).ok_or(BAD)?;
        }
        Ok(())
    }
    fn gzip(&mut self, w: &mut Look) -> Res<()> {
        let end = w.len().checked_sub(4).ok_or(Error::Short)?;
        let size = le(w.get(end, 4)?);
        self.whole(w, 0, Some(size), Coder::Gzip)
    }
    fn xz(&mut self, w: &mut Look) -> Res<()> {
        // the head of the first block: its length, which other fields there are, one filter that has to be LZMA2
        let b = w.get(12, 32)?;
        let (len, flags) = ((b[0] as u64 + 1) * 4, b[1]);
        let mut p = 2;
        for _ in 0..(flags >> 6).count_ones() {
            p += b.get(p..).ok_or(BAD)?.iter().position(|b| b & 0x80 == 0).ok_or(BAD)? + 1;
        }
        let [0x21, 1, window, ..] = b[p..] else { return Err(Error::Unsupported(why::RARE)) };
        // the list at the end says how much each block becomes
        let end = w.len().checked_sub(12).ok_or(Error::Short)?;
        let size = (le(&w.get(end, 12)?[4..8]) + 1) * 4;
        let list = w.peek(end.checked_sub(size).ok_or(BAD)?, 40)?;
        let mut left = list.iter().skip(1);
        // seven bits in each byte, the lowest first
        let mut number = || {
            let mut n = 0;
            for (i, b) in left.by_ref().enumerate().take(9) {
                n |= (*b as u64 & 0x7F) << (7 * i);
                if b & 0x80 == 0 {
                    break;
                }
            }
            n
        };
        let (blocks, _, size) = (number(), number(), number());
        if blocks != 1 {
            return Err(Error::Unsupported(why::RARE));
        }
        self.whole(w, 12 + len, Some(size), Coder::Two { window })
    }
    /// One stream: a `tar`, or just one file. `size`: what it becomes, if that is written anywhere
    fn whole(&mut self, w: &mut Look, at: u64, size: Option<u64>, coder: Coder) -> Res<()> {
        let len = w.len() - at;
        self.block(Block::One { at, len, size: size.unwrap_or(WHOLE), coder, delta: 0 })?;
        let most = if size.is_some_and(|s| s > WHOLE) { PART } else { WHOLE } as usize;
        let (mut all, mut cut, mut begin) = (Vec::<u8>::new(), false, at);
        {
            let part = Lent { w };
            let mut u: Box<dyn Unpack + '_> = match coder {
                Coder::Gzip => {
                    let mut input = In::new(Box::new(part), at, len)?;
                    gzip_head(&mut input)?;
                    begin = input.place();
                    Box::new(Inflate::new(input)?)
                }
                Coder::Two { window } => Box::new(Lzma::two(In::new(Box::new(part), at, len)?, window, None)?),
                Coder::Bzip2 => Box::new(Bzip2::new(In::new(Box::new(part), at, len)?)),
                _ => return Err(BAD),
            };
            let mut b = [0; 1024];
            loop {
                let n = u.read(&mut b)?;
                if n == 0 {
                    break;
                }
                if all.len() + n > most {
                    cut = true;
                    break;
                }
                all.try_reserve(n).map_err(|_| Error::NoMemory)?;
                all.extend_from_slice(&b[..n]);
                // one file is not looked through
                if let Some(size) = size.filter(|_| all.len() >= 512 && all[257..262] != *b"ustar") {
                    let how = match coder {
                        Coder::Gzip => How::Deflated { at: begin, len: at + len - begin },
                        _ => How::Block { block: 0, skip: 0 },
                    };
                    return self.add(Vec::new(), size, how);
                }
            }
        }
        if all.get(257..262) != Some(b"ustar") {
            let how = if cut { How::No(why::LARGE) } else { How::Block { block: 0, skip: 0 } };
            return self.add(Vec::new(), all.len() as u64, how);
        }
        let mut copy = |at: u64, b: &mut [u8]| (&all[..]).read_full(at, b);
        if !cut {
            return self.tar(all.len() as u64, &mut copy, &|skip| How::Block { block: 0, skip });
        }
        match self.tar(all.len() as u64, &mut copy, &|_| How::No(why::LARGE)) {
            Err(Error::Short) => Ok(()),
            done => done,
        }
    }
    fn iso(&mut self, w: &mut Look) -> Res<()> {
        const SECTOR: u64 = 2048;
        let mut root = None;
        for i in 16..32 {
            let b = w.get(i * SECTOR, 190)?;
            if &b[1..6] != b"CD001" || b[0] == 255 {
                break;
            }
            // the second list has the whole names in two bytes each
            let wide = b[0] == 2 && b[88..90] == *b"%/";
            if b[0] == 1 && root.is_none() || wide {
                root = Some((le(&b[158..162]), le(&b[166..170]), wide));
            }
        }
        let (at, len, wide) = root.ok_or(BAD)?;
        let mut todo = alloc::vec![(at, len, Vec::new())];
        let mut seen = 0;
        while let Some((sector, len, path)) = todo.pop() {
            seen += 1;
            if seen > 1000 || len > 4 << 20 {
                return Err(Error::TooBig);
            }
            let (mut at, end) = (sector * SECTOR, sector * SECTOR + len);
            while at < end {
                let n = w.get(at, 1)?[0] as usize;
                if n < 34 {
                    // no entry lies across two sectors
                    at = (at / SECTOR + 1) * SECTOR;
                    continue;
                }
                let b = w.get(at, n)?;
                at += n as u64;
                let name = b.get(33..33 + b[32] as usize).ok_or(BAD)?;
                if matches!(name, [0] | [1]) {
                    continue;
                }
                let (first, size, dir, more) = (le(&b[2..6]), le(&b[10..14]), b[25] & 2 != 0, b[25] & 0x80 != 0);
                let mut full = path.clone();
                if !full.is_empty() {
                    full.push(b'/');
                }
                if wide {
                    let units = name.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]));
                    full.extend(
                        char::decode_utf16(units)
                            .map(|c| c.unwrap_or('\u{FFFD}'))
                            .collect::<alloc::string::String>()
                            .bytes(),
                    );
                } else {
                    full.extend_from_slice(name);
                }
                // `NAME.EXT;1`
                if let Some(i) = full.iter().rposition(|&c| c == b';').filter(|_| !dir) {
                    full.truncate(i);
                }
                if dir {
                    todo.push((first, size, full));
                } else {
                    let how = if more { How::No("a file in pieces") } else { How::Stored { at: first * SECTOR } };
                    self.add(full, size, how)?;
                }
            }
        }
        Ok(())
    }
}
/// The window of a list, lent to somebody who wants a source
struct Lent<'a, 'b> {
    w: &'a mut Look<'b>,
}
impl Source for Lent<'_, '_> {
    fn len(&self) -> u64 {
        self.w.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = buf.len().min(self.w.len().saturating_sub(at) as usize);
        self.w.copy(at, &mut buf[..n])?;
        Ok(n)
    }
}
fn behind_head(src: &mut dyn Source, at: u64) -> Res<u64> {
    let mut b = [0; 30];
    src.read_full(at, &mut b)?;
    if &b[..4] != b"PK\x03\x04" {
        return Err(BAD);
    }
    Ok(at + 30 + le(&b[26..28]) + le(&b[28..30]))
}
pub(crate) fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, &b| n << 8 | b as u64)
}
fn gzip_head(i: &mut In) -> Res<()> {
    let mut h = [0; 10];
    i.full(&mut h)?;
    if h[..3] != [0x1F, 0x8B, 8] {
        return Err(BAD);
    }
    if h[3] & 4 != 0 {
        for _ in 0..i.byte()? as usize | (i.byte()? as usize) << 8 {
            i.byte()?;
        }
    }
    for bit in [8, 16] {
        while h[3] & bit != 0 && i.byte()? != 0 {}
    }
    if h[3] & 2 != 0 {
        i.full(&mut h[..2])?;
    }
    Ok(())
}
struct Delta<'a> {
    u: Box<dyn Unpack + 'a>,
    before: [u8; 256],
    n: usize,
    at: usize,
}
impl Unpack for Delta<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        let n = self.u.read(out)?;
        for b in &mut out[..n] {
            *b = b.wrapping_add(self.before[self.at]);
            self.before[self.at] = *b;
            self.at = (self.at + 1) % self.n;
        }
        Ok(n)
    }
    fn expect(&mut self, n: u64) -> Res<()> {
        self.u.expect(n)
    }
}

/// `python3 tools/archives.py` has made the archives and says what is in them.
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn list(at: &Path) -> Vec<(u64, u32, String)> {
        let of = |l: &str| {
            let mut f = l.splitn(3, '\t');
            let mut next = || f.next().unwrap();
            (next().parse().unwrap(), u32::from_str_radix(next(), 16).unwrap(), next().into())
        };
        std::fs::read_to_string(at).unwrap().lines().map(of).collect()
    }
    fn contents(b: &[u8], a: &Archive, m: &Member) -> Res<Vec<u8>> {
        let whole = || -> Box<dyn Source> { Box::new(std::sync::Arc::new(b.to_vec())) };
        let mut out = room::zeros(usize::try_from(m.size).unwrap().min(1 << 25))?;
        match a.place(&mut &b[..], m.how)? {
            How::Stored { at } => (&b[..]).read_full(at, &mut out)?,
            How::Deflated { at, len } => Inflate::new(In::new(whole(), at, len)?)?.fill(&mut out)?,
            How::Block { block, skip } => {
                let (from, mut u) = a.unpack(block, whole(), skip)?;
                let mut left = skip - from;
                while left > 0 {
                    let mut b = [0; 777];
                    let n = left.min(777) as usize;
                    u.fill(&mut b[..n])?;
                    left -= n as u64;
                }
                u.fill(&mut out)?;
            }
            How::No(why) => return Err(Error::Unsupported(why)),
        }
        Ok(out)
    }
    fn all(b: &[u8], ext: &str) -> Res<Vec<(u64, u32, String)>> {
        let a = Archive::read(&mut &b[..], ext)?.ok_or(BAD)?;
        let of = |m: &Member| {
            let c = contents(b, &a, m)?;
            Ok((m.size, ft_base::crc32(0, &c), String::from_utf8_lossy(&m.name).into_owned()))
        };
        a.members.iter().filter(|m| m.size > 0).map(of).collect()
    }
    fn folder() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/archives")
    }
    #[test]
    fn made_by_everybody() {
        let mut want = list(&folder().join("all.txt"));
        want.sort();
        for name in [
            "stored.zip",
            "deflated.zip",
            "lzma.zip",
            "lzma2.7z",
            "lzma.7z",
            "delta.7z",
            "copy.7z",
            "deflate.7z",
            "bzip2.7z",
            "bzip2.zip",
            "wide.zip",
            "gnu.tar",
            "a.tar.gz",
            "a.tar.xz",
            "a.tar.bz2",
            "a.iso",
        ] {
            let b = std::fs::read(folder().join(name)).unwrap();
            let mut got = all(&b, name.rsplit('.').next().unwrap()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            got.sort();
            assert_eq!(got, want, "{name}");
        }
        let read = |name: &str| std::fs::read(folder().join(name)).unwrap();
        let one = all(&read("one.gz"), "gz").unwrap();
        assert_eq!((one.len(), one[0].0), (1, 9000));
        for (name, why) in [("ppmd.7z", why::RARE), ("locked.7z", why::LOCKED), ("hidden.7z", why::LOCKED)] {
            assert_eq!(all(&read(name), "7z"), Err(Error::Unsupported(why)), "{name}");
        }
        assert!(Archive::read(&mut &[1u8; 9][..], "zip").unwrap().is_none());
    }
    #[test]
    fn damaged_ones() {
        let mut r = ft_base::Rng::new(9);
        for name in
            ["deflated.zip", "lzma.zip", "lzma2.7z", "lzma.7z", "delta.7z", "gnu.tar", "a.tar.gz", "a.tar.xz", "a.iso"]
        {
            let b = std::fs::read(folder().join(name)).unwrap();
            let ends = ["zip", "7z"].iter().any(|e| name.ends_with(e));
            for _ in 0..1000 {
                let mut b = b.clone();
                for _ in 0..1 + r.below(4) {
                    // where the list is most of the time
                    let near = r.below(600).min(b.len() as u32 - 1) as usize;
                    let at = match r.below(3) {
                        0 => r.below(b.len() as u32) as usize,
                        1 if ends => b.len() - 1 - near,
                        _ if name == "a.iso" => (16 + r.below(8) as usize) * 2048 + near.min(300),
                        _ => near,
                    };
                    b[at] = r.below(256) as u8;
                }
                if r.below(5) == 0 {
                    b.truncate(r.below(b.len() as u32) as usize);
                }
                _ = all(&b, name.rsplit('.').next().unwrap());
            }
        }
    }
    /// `FT_KIT` is a folder with archives of other programs and their lists.
    #[test]
    #[ignore]
    fn made_by_others() {
        let kit = std::env::var("FT_KIT").unwrap();
        let (mut good, mut r) = (0, ft_base::Rng::new(3));
        for f in std::fs::read_dir(kit).unwrap() {
            let at = f.unwrap().path();
            let (name, lines) =
                (at.display().to_string(), at.with_file_name(format!("{}.txt", at.file_name().unwrap().display())));
            if name.ends_with(".txt") {
                continue;
            }
            let b = std::fs::read(&at).unwrap();
            let got = all(&b, &name.rsplit('.').next().unwrap().to_lowercase());
            let short = name.rsplit('/').next().unwrap();
            match (got, lines.exists()) {
                (Ok(mut got), true) => {
                    let mut want = list(&lines);
                    (got.sort(), want.sort());
                    let bare = |v: &[(u64, u32, String)]| v.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>();
                    let same = if got == want {
                        "same"
                    } else if bare(&got) == bare(&want) {
                        "other names"
                    } else {
                        "DIFFERENT"
                    };
                    good += (same != "DIFFERENT") as u32;
                    println!(
                        "{same}: {short} {}",
                        if same == "same" {
                            String::new()
                        } else {
                            format!("{got:?} {want:?}").chars().take(300).collect()
                        }
                    );
                }
                (e, there) => println!(
                    "{short}: {} (list: {there})",
                    match e {
                        Err(e) => format!("{e:?}"),
                        Ok(v) => format!("{} members", v.len()),
                    }
                ),
            }
            for _ in 0..100 {
                let mut b = b.clone();
                for _ in 0..1 + r.below(4) {
                    let at = r.below(b.len() as u32) as usize;
                    b[at] = r.below(256) as u8;
                }
                _ = all(&b, "rar");
            }
        }
        println!("{good} good");
    }
}
