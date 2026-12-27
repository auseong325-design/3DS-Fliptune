// SPDX-License-Identifier: MIT
//! The list of a 7z file (its format is described by its author, in the public domain). It is packed itself more often than
//! not. Members of one block are packed one behind the other, so the last of them needs all the others.
use crate::archive::{le, Archive, Block, Coder, How, Look, LOCKED};
use crate::{lzma::Lzma, In, Unpack};
use alloc::{string::String, vec::Vec};
use ft_base::{room, why::RARE, Error, Rd, Res};

const BAD: Error = Error::Bad("7z list");
/// A list as long as this has more than anybody wants to see.
const LIST: u64 = 4 << 20;

/// Numbers have as many bytes as the first one says with its upper bits.
fn number(r: &mut Rd) -> Res<u64> {
    let first = r.u8()?;
    let (mut mask, mut n) = (0x80, 0);
    for i in 0..8 {
        if first & mask == 0 {
            return Ok(n | (first as u64 & (mask as u64 - 1)) << (8 * i));
        }
        n |= (r.u8()? as u64) << (8 * i);
        mask >>= 1;
    }
    Ok(n)
}
fn count(r: &mut Rd) -> Res<usize> {
    let n = number(r)?;
    if n > 65_536 {
        return Err(Error::TooBig);
    }
    Ok(n as usize)
}
/// A bit for each of `n`, unless a byte in front says that all are set
fn bits(r: &mut Rd, n: usize, short: bool) -> Res<Vec<bool>> {
    if short && r.u8()? != 0 {
        let mut all = room::zeros(n)?;
        all.fill(true);
        return Ok(all);
    }
    let b = r.take(n.div_ceil(8))?;
    let mut all = room::zeros(n)?;
    all.iter_mut().enumerate().for_each(|(i, o)| *o = b[i / 8] & 0x80 >> (i % 8) != 0);
    Ok(all)
}
#[derive(Default)]
struct Folder {
    coder: Option<(Coder, u8)>,
    locked: bool,
    packed: usize,
    outs: usize,
    size: u64,
    /// A sum of its bytes is known.
    summed: bool,
}
#[derive(Default)]
struct Streams {
    at: u64,
    packed: Vec<u64>,
    folders: Vec<Folder>,
    /// For each folder the sizes of what is in it
    inside: Vec<Vec<u64>>,
}
fn folder(r: &mut Rd) -> Res<Folder> {
    let mut f = Folder { packed: 1, ..Folder::default() };
    let (mut delta, mut rare) = (0, false);
    let n = count(r)?;
    if !(1..=8).contains(&n) {
        return Err(BAD);
    }
    let mut ins = 0;
    for _ in 0..n {
        let head = r.u8()?;
        let id = r.take((head & 15) as usize)?;
        let (i, o) = if head & 0x10 != 0 { (count(r)?, count(r)?) } else { (1, 1) };
        if i > 8 || o > 8 {
            return Err(BAD);
        }
        let len = if head & 0x20 != 0 { count(r)? } else { 0 };
        let p = r.take(len)?;
        (ins, f.outs) = (ins + i, f.outs + o);
        let coder = match (id, p) {
            ([0], _) => Coder::Copy,
            ([3, 1, 1], [props, window @ ..]) if window.len() == 4 => {
                Coder::Lzma { props: *props, window: le(window) as u32 }
            }
            ([0x21], [window]) => Coder::Two { window: *window },
            ([4, 1, 8], _) => Coder::Deflate,
            ([4, 2, 2], _) => Coder::Bzip2,
            ([4, 1, 1] | [3], [n]) if id.len() == 1 => {
                delta = *n as u16 + 1;
                continue;
            }
            ([6, 0xF1, ..], _) => {
                f.locked = true;
                continue;
            }
            _ => {
                rare = true;
                continue;
            }
        };
        rare |= f.coder.is_some();
        f.coder = Some((coder, 0));
    }
    let pairs = f.outs - 1;
    for _ in 0..2 * pairs {
        number(r)?;
    }
    f.packed = ins.checked_sub(pairs).filter(|&n| n > 0).ok_or(BAD)?;
    if f.packed > 1 {
        for _ in 0..f.packed {
            number(r)?;
        }
        rare = true;
    }
    f.coder = f.coder.filter(|_| !rare && delta <= 255).map(|c| (c.0, delta as u8));
    Ok(f)
}
/// Sums of bytes, which nobody needs here
fn sums(r: &mut Rd, n: usize) -> Res<Vec<bool>> {
    let set = bits(r, n, true)?;
    r.take(4 * set.iter().filter(|b| **b).count())?;
    Ok(set)
}
fn streams(r: &mut Rd) -> Res<Streams> {
    let mut s = Streams::default();
    loop {
        match r.u8()? {
            0 => break,
            6 => {
                s.at = number(r)?;
                let n = count(r)?;
                loop {
                    match r.u8()? {
                        0 => break,
                        9 => s.packed = (0..n).map(|_| number(r)).collect::<Res<_>>()?,
                        0xA => _ = sums(r, n)?,
                        _ => return Err(BAD),
                    }
                }
            }
            7 => {
                if r.u8()? != 0xB {
                    return Err(BAD);
                }
                let n = count(r)?;
                if r.u8()? != 0 {
                    return Err(Error::Unsupported(RARE));
                }
                s.folders = (0..n).map(|_| folder(r)).collect::<Res<_>>()?;
                loop {
                    match r.u8()? {
                        0 => break,
                        0xC => {
                            for f in &mut s.folders {
                                // of a chain the largest is what comes out of it: sizes stay the same or grow
                                f.size = 0;
                                for _ in 0..f.outs {
                                    f.size = f.size.max(number(r)?);
                                }
                            }
                        }
                        0xA => s.folders.iter_mut().zip(sums(r, n)?).for_each(|(f, known)| f.summed = known),
                        _ => return Err(BAD),
                    }
                }
                s.inside = s.folders.iter().map(|f| alloc::vec![f.size]).collect();
            }
            8 => {
                let mut kind = r.u8()?;
                if kind == 0xD {
                    for sizes in &mut s.inside {
                        let n = count(r)?;
                        *sizes = room::zeros(n)?;
                    }
                    kind = r.u8()?;
                }
                for (sizes, f) in s.inside.iter_mut().zip(&s.folders) {
                    let Some((last, first)) = sizes.split_last_mut() else { continue };
                    let mut sum = 0u64;
                    for size in first {
                        *size = if kind == 9 { number(r)? } else { 0 };
                        sum = sum.saturating_add(*size);
                    }
                    *last = f.size.checked_sub(sum).ok_or(BAD)?;
                }
                if kind == 9 {
                    kind = r.u8()?;
                }
                // which of them have sums is not kept: read over what is there until the end of this part
                while kind != 0 {
                    if kind != 0xA {
                        return Err(BAD);
                    }
                    let n = s.inside.iter().map(|i| i.len()).sum::<usize>();
                    let known = s.folders.iter().zip(&s.inside).filter(|(f, i)| f.summed && i.len() == 1).count();
                    sums(r, n - known)?;
                    kind = r.u8()?;
                }
            }
            _ => return Err(BAD),
        }
    }
    Ok(s)
}
impl Streams {
    /// Where the block of a folder lies, and how it is packed
    fn block(&self, i: usize) -> Res<Block> {
        let before: usize = self.folders[..i].iter().map(|f| f.packed).sum();
        let at = self.packed.get(..before).ok_or(BAD)?.iter().fold(32 + self.at, |a, n| a.saturating_add(*n));
        let len = *self.packed.get(before).ok_or(BAD)?;
        let f = &self.folders[i];
        let (coder, delta) = match f.coder {
            _ if f.locked => return Err(LOCKED),
            Some(c) => c,
            None => return Err(Error::Unsupported(RARE)),
        };
        Ok(Block::One { at, len, size: f.size, coder, delta })
    }
}
pub(crate) fn read(a: &mut Archive, w: &mut Look) -> Res<()> {
    let b = w.get(0, 32)?;
    let (mut at, mut len) = (le(&b[12..20]), le(&b[20..28]));
    at = at.checked_add(32).ok_or(BAD)?;
    if len == 0 {
        return Ok(());
    }
    if len > LIST {
        return Err(Error::TooBig);
    }
    let mut list = room::zeros(len as usize)?;
    w.copy(at, &mut list)?;
    // a list inside of a list has not been seen more than twice
    for _ in 0..4 {
        if list.first() != Some(&0x17) {
            break;
        }
        let s = streams(&mut Rd::new(&list[1..]))?;
        if s.folders.is_empty() {
            return Err(BAD);
        }
        let Block::One { at: from, len: n, size, coder, .. } = s.block(0)? else { return Err(BAD) };
        (at, len) = (from, n);
        if size > LIST || len > LIST {
            return Err(Error::TooBig);
        }
        let mut packed = room::zeros(len as usize)?;
        w.copy(at, &mut packed)?;
        list = room::zeros(size as usize)?;
        match coder {
            Coder::Copy => list.copy_from_slice(packed.get(..size as usize).ok_or(BAD)?),
            Coder::Lzma { props, window } => {
                Lzma::new(In::of(&packed)?, props, window, Some(size))?.fill(&mut list)?;
            }
            Coder::Two { window } => Lzma::two(In::of(&packed)?, window, Some(size))?.fill(&mut list)?,
            _ => return Err(Error::Unsupported(RARE)),
        }
    }
    let mut r = Rd::new(&list);
    if r.u8()? != 1 {
        return Err(BAD);
    }
    let mut kind = r.u8()?;
    if kind == 2 {
        // properties that nobody writes
        while number(&mut r)? != 0 {
            let n = count(&mut r)?;
            r.take(n)?;
        }
        kind = r.u8()?;
    }
    let mut s = Streams::default();
    if kind == 4 {
        s = streams(&mut r)?;
        kind = r.u8()?;
    }
    if kind != 5 {
        return Ok(());
    }
    let n = count(&mut r)?;
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut empty: Vec<bool> = room::zeros(n)?;
    loop {
        let kind = number(&mut r)?;
        if kind == 0 {
            break;
        }
        let len = number(&mut r)? as usize;
        let mut r = Rd::new(r.take(len)?);
        match kind {
            0xE => empty = bits(&mut r, n, false)?,
            0x11 if r.u8()? == 0 => {
                let rest = r.take(r.left())?;
                let units = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
                let all: String = char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect();
                names = all.split('\0').take(n).map(|s| s.as_bytes().to_vec()).collect();
            }
            _ => {}
        }
    }
    // the members with contents, in the order of the blocks
    let mut inside = Vec::new();
    for (i, sizes) in s.inside.iter().enumerate() {
        let block = match s.block(i) {
            Ok(b) => Ok(a.block(b)?),
            Err(Error::Unsupported(why)) => Err(why),
            Err(e) => return Err(e),
        };
        let mut skip = 0u64;
        for &size in sizes {
            let how = match block {
                Ok(block) => How::Block { block, skip },
                Err(why) => How::No(why),
            };
            inside.push((size, how));
            skip = skip.saturating_add(size);
        }
    }
    let mut inside = inside.into_iter();
    for (name, _) in names.into_iter().zip(&empty).filter(|(_, e)| !**e) {
        let (size, how) = inside.next().ok_or(BAD)?;
        // one that is not packed needs no unpacking
        let how = match how {
            How::Block { block, skip } => a.plain(block, skip),
            how => how,
        };
        a.add(name, size, how)?;
    }
    Ok(())
}
