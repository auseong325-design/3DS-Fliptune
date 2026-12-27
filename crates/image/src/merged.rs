// SPDX-License-Identifier: MIT
//! OpenRaster and Krita keep one full-size PNG alongside the layers. Only that name can be opened.
use super::*;

struct Entry {
    at: u64,
    packed: u64,
    size: u64,
    deflated: bool,
}
fn find<S: Source>(i: &mut Input<S>) -> Res<Entry> {
    let end = i.src.len().checked_sub(22).ok_or(BAD)?;
    let mut tail = [0; 22];
    i.src.read_full(end, &mut tail)?;
    if &tail[..4] != b"PK\x05\x06" || tail[4..8] != [0; 4] || tail[20..] != [0; 2] {
        return Err(BAD);
    }
    let count = u16::from_le_bytes([tail[10], tail[11]]);
    let mut at = u32::from_le_bytes(tail[16..20].try_into().map_err(|_| BAD)?) as u64;
    for _ in 0..count.min(4096) {
        if at + 46 > end {
            return Err(BAD);
        }
        i.seek(at)?;
        if i.word()? != 0x504b0102 {
            return Err(BAD);
        }
        i.skip(4)?;
        let flags = i.be()?.swap_bytes();
        let method = i.be()?.swap_bytes();
        i.skip(8)?;
        let packed = i.word()?.swap_bytes() as u64;
        let size = i.word()?.swap_bytes() as u64;
        let len = i.be()?.swap_bytes() as u64;
        at += 46 + len + i.be()?.swap_bytes() as u64 + i.be()?.swap_bytes() as u64;
        if len != 15 {
            continue;
        }
        i.skip(8)?;
        let local = i.word()?.swap_bytes() as u64;
        let mut name = [0; 15];
        for b in &mut name {
            *b = i.byte()?
        }
        if &name != b"mergedimage.png" {
            continue;
        }
        if flags & 1 != 0 || !matches!(method, 0 | 8) || method == 0 && size != packed || size < 24 {
            return Err(BAD);
        }
        i.seek(local)?;
        if i.word()? != 0x504b0304 {
            return Err(BAD);
        }
        i.skip(22)?;
        let start = local + 30 + i.be()?.swap_bytes() as u64 + i.be()?.swap_bytes() as u64;
        if start + packed > end {
            return Err(BAD);
        }
        return Ok(Entry { at: start, packed, size, deflated: method == 8 });
    }
    Err(Error::Unsupported("merged PNG"))
}

struct Merged<S> {
    raw: Part<S>,
    z: Deflate,
    size: u64,
    pos: u64,
    read: u64,
    buf: Vec<u8>,
    used: usize,
    have: usize,
}
impl<S: Source> Source for Merged<S> {
    fn len(&self) -> u64 {
        self.size
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        if at != self.pos {
            return Err(BAD);
        }
        let goal = out.len().min((self.size - self.pos).min(32768) as usize);
        let mut n = 0;
        let mut fetched = false;
        while n < goal {
            if self.used == self.have && self.read < self.raw.len() {
                if fetched {
                    // A stream of empty blocks must not keep the worker reading the card.
                    return if n == 0 { Err(BAD) } else { Ok(n) };
                }
                let k = self.raw.read_at(self.read, &mut self.buf)?;
                if k == 0 || k > self.buf.len() {
                    return Err(Error::Short);
                }
                self.read += k as u64;
                (self.used, self.have, fetched) = (0, k, true);
            }
            let (used, made, done) =
                self.z.decode(&self.buf[self.used..self.have], self.read == self.raw.len(), &mut out[n..goal])?;
            self.used += used;
            n += made;
            self.pos += made as u64;
            if done && self.pos != self.size || used + made == 0 {
                return Err(BAD);
            }
        }
        Ok(n)
    }
}
fn stream<S: Source>(raw: Part<S>, size: u64, b: &mut Budget) -> Res<Merged<S>> {
    b.charge(48 * 1024)?;
    Ok(Merged { raw, z: Deflate::new(true)?, size, pos: 0, read: 0, buf: b.array(8192, 0)?, used: 0, have: 0 })
}
pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(Kind, u32, u32)> {
    let e = find(i)?;
    let mut header = [0; 24];
    let mut part = Part(&mut i.src, e.at, e.packed);
    if e.deflated {
        stream(part, e.size, &mut Budget(64 * 1024))?.read_full(0, &mut header)?;
    } else {
        part.read_full(0, &mut header)?
    }
    if !header.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        return Err(BAD);
    }
    Ok((
        Kind::Raster,
        u32::from_be_bytes(header[16..20].try_into().map_err(|_| BAD)?),
        u32::from_be_bytes(header[20..24].try_into().map_err(|_| BAD)?),
    ))
}
pub(super) fn open(mut i: File, b: &mut Budget) -> Res<File> {
    let e = find(&mut i)?;
    let raw = Part(i.src.0, e.at, e.packed);
    let src: Part<Box<dyn Source>> = if e.deflated { Part(Box::new(stream(raw, e.size, b)?), 0, e.size) } else { raw };
    let mut png = Input { src, pos: 0, end: 0, start: 0, ..i };
    // The forward-only inflater must retain the header until the PNG reader is at byte 24.
    if png.word()? != 0x89504e47 || png.word()? != 0x0d0a1a0a || png.word()? != 13 || png.word()? != 0x49484452 {
        return Err(BAD);
    }
    Ok(png)
}
