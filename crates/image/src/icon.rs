// SPDX-License-Identifier: MIT
//! ICO and CUR: several pictures in one file, each a PNG or a BMP without the head of a file and with a mask below it.
use super::*;

/// A piece of a file that is a file of its own
pub struct Part<S>(pub S, pub u64, pub u64);
impl<S: Source> Source for Part<S> {
    fn len(&self) -> u64 {
        self.2
    }
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Res<usize> {
        let n = self.2.saturating_sub(at).min(b.len() as u64) as usize;
        if n == 0 {
            return Ok(0);
        }
        self.0.read_at(self.1 + at, &mut b[..n])
    }
}
pub fn part(src: Box<dyn Source>, at: u64, long: u64) -> Res<Box<dyn Source>> {
    if at > src.len() || long > src.len() - at {
        return Err(Error::Short);
    }
    Ok(Box::new(Part(src, at, long)))
}
/// Where the largest one lies, and its size
pub(super) fn largest<S: Source>(i: &mut Input<S>) -> Res<([u64; 2], u32, u32)> {
    let (base, end) = first(i)?;
    i.seek(base + 4)?;
    let n = i.be()?.swap_bytes();
    if n == 0 || base != 0 && base + 6 + 16 * n as u64 > end {
        return Err(BAD);
    }
    let mut best = ((0, 0), [0; 2]);
    for _ in 0..n.min(64) {
        // a side of 256 points is written as none
        let [w, h] = [i.byte()?, i.byte()?].map(|v| (v as u32).wrapping_sub(1) & 255);
        i.skip(4)?;
        let bits = i.be()?.swap_bytes();
        let [long, at] = [i.word()?, i.word()?].map(|v| v.swap_bytes() as u64);
        // of two that are of one size the one with more colours; in a cursor it is the place of its tip, which does not matter
        let this = ((w + 1) * (h + 1), bits);
        if this > best.0 {
            best = (this, [at, long])
        }
    }
    let [relative, long] = best.1;
    let at = base + relative;
    if base != 0 && relative < 6 + 16 * n as u64 || long < 40 || at + long > end {
        return Err(BAD);
    }
    i.seek(at)?;
    let (w, h) = if i.word()? == 0x8950_4e47 {
        i.skip(12)?;
        (i.word()?, i.word()?)
    } else {
        (i.word()?.swap_bytes(), i.word()?.swap_bytes() / 2)
    };
    Ok(([at, long], w, h))
}

// First stored frame in the RIFF fram list. No nested RIFF or recursive icon lookup.
fn first<S: Source>(i: &mut Input<S>) -> Res<(u64, u64)> {
    i.seek(0)?;
    if i.word()? != 0x52494646 {
        return Ok((0, i.src.len()));
    }
    let mut end = i.word()?.swap_bytes() as u64 + 8;
    if end > i.src.len() || i.word()? != 0x41434f4e {
        return Err(BAD);
    }
    let mut inside = false;
    for _ in 0..128 {
        let tag = i.word()?;
        let n = i.word()?.swap_bytes() as u64;
        let next = i.at() + n + (n & 1);
        if next > end {
            return Err(BAD);
        }
        if !inside && tag == 0x4c495354 && n >= 4 && i.word()? == 0x6672616d {
            inside = true;
            end = next;
            continue;
        }
        if inside && tag == 0x69636f6e && n >= 22 {
            let start = i.at();
            if !matches!(i.word()?, 0x100 | 0x200) {
                return Err(BAD);
            }
            return Ok((start, start + n));
        }
        i.seek(next)?;
    }
    Err(BAD)
}
