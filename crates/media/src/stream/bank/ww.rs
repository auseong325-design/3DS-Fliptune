// SPDX-License-Identifier: MIT
//! Earlier Wwise Vorbis keeps the codebooks inside the stream.
use super::*;
const SETUP: Error = Error::Unsupported("Wwise Vorbis setup");
struct Input<'a> {
    b: &'a [u8],
    at: usize,
}
impl Input<'_> {
    fn skip(&mut self, n: usize) -> Res<()> {
        if n > self.b.len() * 8 - self.at {
            return Err(Error::Short);
        }
        self.at += n;
        Ok(())
    }
    fn take(&mut self, n: usize) -> Res<usize> {
        let p = self.at;
        self.skip(n)?;
        Ok((p..p + n).fold(0, |v, i| v | (((self.b[i / 8] >> (i % 8)) & 1) as usize) << (i - p)))
    }
}
// Section 3 of the Vorbis specification. Locate the omitted time transform after the codebooks.
fn boundary(b: &[u8]) -> Res<usize> {
    let mut r = Input { b, at: 0 };
    for _ in 0..=r.take(8)? {
        if r.take(24)? != 0x564342 {
            return Err(SETUP);
        }
        let dim = r.take(16)?;
        let mut n = r.take(24)?;
        if dim == 0 || n == 0 {
            return Err(SETUP);
        }
        let entries = n;
        if r.take(1)? != 0 {
            let mut depth = r.take(5)? + 1;
            while n != 0 {
                if depth > 32 {
                    return Err(SETUP);
                }
                let k = r.take(n.ilog2() as usize + 1)?;
                n = n.checked_sub(k).ok_or(SETUP)?;
                depth += 1;
            }
        } else if r.take(1)? == 0 {
            r.skip(n * 5)?
        } else {
            if n > b.len() * 8 {
                return Err(SETUP);
            }
            for _ in 0..n {
                if r.take(1)? != 0 {
                    r.skip(5)?
                }
            }
        }
        match r.take(4)? {
            0 => (),
            x @ (1 | 2) => {
                r.skip(64)?;
                let bits = r.take(4)? + 1;
                r.skip(1)?;
                let count = if x == 2 {
                    entries.checked_mul(dim).ok_or(SETUP)?
                } else {
                    let (mut lo, mut hi) = (1usize, entries + 1);
                    while hi - lo > 1 {
                        let mid = (hi + lo) / 2;
                        if mid.checked_pow(dim as u32).is_some_and(|k| k <= entries) {
                            lo = mid
                        } else {
                            hi = mid
                        }
                    }
                    lo
                };
                r.skip(count.checked_mul(bits).ok_or(SETUP)?)?
            }
            _ => return Err(SETUP),
        }
    }
    Ok(r.at)
}
fn restore(b: &[u8]) -> Res<Vec<u8>> {
    let bit = boundary(b)?;
    let mut out = Vec::new();
    out.try_reserve_exact(b.len() + 10).map_err(|_| Error::NoMemory)?;
    out.extend_from_slice(b"\x05vorbis");
    out.resize(10 + b.len(), 0);
    for i in 0..b.len() * 8 {
        let j = if i < bit { i } else { i + 22 };
        out[7 + j / 8] |= ((b[i / 8] >> (i % 8)) & 1) << (j % 8);
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    Ok(out)
}
#[derive(Clone, Copy)]
struct Layout {
    wide: bool,
    big: bool,
}
impl Layout {
    fn span(self, s: File, p: &mut u64, end: u64) -> Res<(u64, u64)> {
        let size = if self.wide { 8 } else { 6 };
        if end.saturating_sub(*p) < size {
            return Err(Error::Short);
        }
        let b = read::<4>(s, *p)?;
        let n = match (self.wide, self.big) {
            (true, true) => u32::from_be_bytes(b),
            (true, false) => u32::from_le_bytes(b),
            (false, true) => u16::from_be_bytes([b[0], b[1]]) as u32,
            (false, false) => u16::from_le_bytes([b[0], b[1]]) as u32,
        } as u64;
        let start = *p + size;
        if n == 0 || n > end - start {
            return Err(Error::Short);
        }
        *p = start + n;
        Ok((start, n))
    }
}
struct Ww {
    layout: Layout,
    first: u64,
    p: u64,
    end: u64,
    at: u64,
    prev: u32,
    kind: crate::ogg::Kind,
    marks: Vec<(u64, u64)>,
    k: usize,
}
impl Reader for Ww {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.p == self.end || self.at >= t.length() {
            return Ok(None);
        }
        let header = self.p;
        let (p, n) = self.layout.span(s, &mut self.p, self.end)?;
        let buf = out.get_mut(..n as usize).ok_or(Error::Short)?;
        s.read_full(p, buf)?;
        let frames = self.kind.frames(buf, &mut self.prev).ok_or(SETUP)?;
        let at = self.at;
        self.at += frames as u64;
        if self.k.is_multiple_of(128) && self.k / 128 == self.marks.len() && self.marks.len() < 8192 {
            self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.marks.push((header, self.at));
        }
        self.k += 1;
        Ok(Some(Packet { len: n as usize, at, frames, warm_up: frames == 0 }))
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        // Replaying the preceding packet primes overlap. The time saved is its end.
        let i = self.marks.partition_point(|&(_, at)| at <= to).saturating_sub(1);
        (self.p, self.at) = self.marks.get(i).copied().unwrap_or((self.first, 0));
        self.k = i * 128;
        self.prev = 0;
        Ok(self.at)
    }
}

pub(super) fn open(s: File, x: Item, v: u64, wide: bool, big: bool) -> Res<Track> {
    let layout = Layout { wide, big };
    let end = x.at + x.len;
    let offset = |b| if big { u32::from_be_bytes(b) as u64 } else { u32::from_le_bytes(b) as u64 };
    let mut p = x.at + offset(read::<4>(s, v + 24)?);
    let first = x.at + offset(read::<4>(s, v + 28)?);
    if first >= end || p >= first {
        return Err(SETUP);
    }
    let mut id = [0; 30];
    let setup = if wide {
        let (at, len) = layout.span(s, &mut p, first)?;
        if len != 30 {
            return Err(SETUP);
        }
        s.read_full(at, &mut id)?;
        layout.span(s, &mut p, first)?;
        let (at, len) = layout.span(s, &mut p, first)?;
        bytes(s, at, len, 61440)?
    } else {
        let [sm, lg] = read::<2>(s, v + 48)?;
        if sm > lg || lg > 13 {
            return Err(SETUP);
        }
        id[..7].copy_from_slice(b"\x01vorbis");
        id[11] = x.ch as u8;
        id[12..16].copy_from_slice(&x.rate.to_le_bytes());
        id[28] = sm | (lg << 4);
        id[29] = 1;
        let (at, len) = layout.span(s, &mut p, first)?;
        restore(&bytes(s, at, len, 61440)?)?
    };
    let mut t = stream(Codec::Vorbis, x.rate, x.ch, 0, Some(x.frames as u64), 4096, 61440)?;
    let kind = crate::ogg::vorbis(&id, &setup, &mut t)?;
    if t.rate != x.rate || t.channels as u32 != x.ch {
        return Err(SETUP);
    }
    super::super::compressed::mark(&mut t, x.from, x.to);
    Ok((t, Box::new(Ww { layout, first, p: first, end, at: 0, prev: 0, kind, marks: Vec::new(), k: 0 })))
}
