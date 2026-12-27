// SPDX-License-Identifier: MIT
//! LZMA and LZMA2
use crate::{ring::Ring, In, Unpack};
use alloc::vec::Vec;
use ft_base::{room, Error, Res, Source};

// Where the odds of each kind of bit lie in one long table
const MATCH: usize = 0;
const REP: usize = 192;
const REP0: usize = 204;
const REP1: usize = 216;
const REP2: usize = 228;
const REP0_LONG: usize = 240;
const SLOT: usize = 432;
const SPECIAL: usize = 688;
const ALIGN: usize = 803;
const LEN: usize = 819;
const REP_LEN: usize = LEN + 514;
const LITERAL: usize = REP_LEN + 514;

const BAD: Error = Error::Bad("LZMA");

struct Odds<'a> {
    input: In<'a>,
    range: u32,
    code: u32,
    odds: Vec<u16>,
}
impl Odds<'_> {
    fn begin(&mut self) -> Res<()> {
        if self.input.byte()? != 0 {
            return Err(BAD);
        }
        (self.range, self.code) = (u32::MAX, 0);
        for _ in 0..4 {
            self.code = self.code << 8 | self.input.byte()? as u32;
        }
        Ok(())
    }
    #[inline(always)]
    fn normal(&mut self) -> Res<()> {
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = self.code << 8 | self.input.byte()? as u32;
        }
        Ok(())
    }
    #[inline(always)]
    fn bit(&mut self, i: usize) -> Res<usize> {
        self.normal()?;
        let p = self.odds[i] as u32;
        let bound = (self.range >> 11) * p;
        if self.code < bound {
            self.range = bound;
            self.odds[i] = (p + ((2048 - p) >> 5)) as u16;
            Ok(0)
        } else {
            self.range -= bound;
            self.code -= bound;
            self.odds[i] = (p - (p >> 5)) as u16;
            Ok(1)
        }
    }
    /// Bits that are as likely 0 as 1
    #[inline]
    fn even(&mut self, n: u32) -> Res<u32> {
        let mut v = 0;
        for _ in 0..n {
            self.normal()?;
            self.range >>= 1;
            let one = self.code >= self.range;
            if one {
                self.code -= self.range;
            }
            v = v << 1 | one as u32;
        }
        Ok(v)
    }
    #[inline(always)]
    fn tree(&mut self, at: usize, bits: u32) -> Res<usize> {
        let mut m = 1;
        for _ in 0..bits {
            m = m << 1 | self.bit(at + m)?;
        }
        Ok(m - (1 << bits))
    }
    /// The lowest bit first
    #[inline]
    fn reverse(&mut self, at: usize, bits: u32) -> Res<u32> {
        let (mut m, mut v) = (1, 0);
        for i in 0..bits {
            let b = self.bit(at + m)?;
            m = m << 1 | b;
            v |= (b as u32) << i;
        }
        Ok(v)
    }
    fn len(&mut self, at: usize, pos: usize) -> Res<usize> {
        if self.bit(at)? == 0 {
            return Ok(2 + self.tree(at + 2 + pos * 8, 3)?);
        }
        if self.bit(at + 1)? == 0 {
            return Ok(10 + self.tree(at + 130 + pos * 8, 3)?);
        }
        Ok(18 + self.tree(at + 258, 8)?)
    }
}

pub struct Lzma<'a> {
    o: Odds<'a>,
    ring: Ring,
    lc: u32,
    /// Masks of the position for literals and for the rest
    lp: usize,
    pb: usize,
    state: usize,
    reps: [usize; 4],
    /// Bytes since the beginning, as far as the masks need them
    pos: usize,
    /// Bytes still to come, of the whole or of a chunk
    left: u64,
    /// The end may also be a mark in the stream.
    marked: bool,
    /// LZMA2: the place of the next chunk, and is this one packed?
    chunk: Option<(u64, u64, bool)>,
    begun: bool,
    done: bool,
}
impl<'a> Lzma<'a> {
    /// `props` is the first byte of the five that describe a stream, `window` what the other four say, `size` that of the
    /// result if anybody knows.
    pub fn new(input: In<'a>, props: u8, window: u32, size: Option<u64>) -> Res<Self> {
        let window = size.map_or(window as u64, |s| s.min(window as u64)).max(4096);
        let mut l = Lzma::with(input, window as usize)?;
        l.props(props)?;
        (l.left, l.marked) = (size.unwrap_or(u64::MAX), true);
        Ok(l)
    }
    /// LZMA2, whose window is described by one byte
    pub fn two(input: In<'a>, window: u8, size: Option<u64>) -> Res<Self> {
        let window = match window {
            0..=39 => (2 | window as u64 & 1) << (window / 2 + 11),
            40 => u32::MAX as u64,
            _ => return Err(BAD),
        };
        let mut l = Lzma::with(input, size.map_or(window, |s| s.min(window)).max(4096) as usize)?;
        l.chunk = Some((l.o.input.place(), l.o.input.left(), false));
        Ok(l)
    }
    /// Where in the result one can begin to unpack to get to `to`, and where that lies in `at..at + len`: a chunk that wants
    /// nothing of what was before it. Only the heads of the chunks are read.
    pub fn enter(src: &mut dyn Source, at: u64, len: u64, to: u64) -> Res<(u64, u64)> {
        let (mut here, end, mut made, mut found) = (at, at.saturating_add(len), 0u64, (0, at));
        while here + 3 <= end && made <= to {
            let mut b = [0; 5];
            let n = b.len().min((end - here) as usize);
            src.read_full(here, &mut b[..n])?;
            let [kind, a1, a2, a3, a4] = b.map(u64::from);
            let size = a1 << 8 | a2;
            if kind == 1 || kind >= 0xE0 {
                found = (made, here);
            }
            (made, here) = match kind {
                0 => break,
                1 | 2 => (made + size + 1, here + 4 + size),
                0x80.. => (made + ((kind & 31) << 16 | size) + 1, here + 6 + (a3 << 8 | a4) + (kind >= 0xC0) as u64),
                _ => return Err(BAD),
            };
        }
        Ok(found)
    }
    fn with(input: In<'a>, window: usize) -> Res<Self> {
        Ok(Lzma {
            o: Odds { input, range: 0, code: 0, odds: Vec::new() },
            ring: Ring::new(window),
            lc: 0,
            lp: 0,
            pb: 0,
            state: 0,
            reps: [0; 4],
            pos: 0,
            left: 0,
            marked: false,
            chunk: None,
            begun: false,
            done: false,
        })
    }
    fn props(&mut self, p: u8) -> Res<()> {
        if p >= 225 {
            return Err(BAD);
        }
        let (lc, lp, pb) = (p as u32 % 9, p as u32 / 9 % 5, p as u32 / 45);
        (self.lc, self.lp, self.pb) = (lc, (1 << lp) - 1, (1 << pb) - 1);
        let n = LITERAL + (0x300 << (lc + lp));
        if self.o.odds.len() != n {
            self.o.odds = Vec::new();
            self.o.odds = room::zeros(n)?;
        }
        self.reset();
        Ok(())
    }
    fn reset(&mut self) {
        self.o.odds.fill(1024);
        (self.state, self.reps) = (0, [0; 4]);
    }
    /// The head of the next chunk. False: there is none.
    fn next(&mut self) -> Res<bool> {
        let Some((at, left, _)) = self.chunk else { return Ok(false) };
        self.o.input.go(at, left)?;
        let mut byte = || self.o.input.byte().map(u64::from);
        let kind = byte()?;
        if kind == 0 {
            return Ok(false);
        }
        let size = byte()? << 8 | byte()?;
        if kind < 0x80 {
            if kind > 2 {
                return Err(BAD);
            }
            if kind == 1 {
                self.ring.forget();
                self.pos = 0;
            }
            self.left = size + 1;
            let head = 3 + self.left;
            self.chunk = Some((at + head, left.checked_sub(head).ok_or(Error::Short)?, false));
            return Ok(true);
        }
        let packed = (byte()? << 8 | byte()?) + 1;
        self.left = ((kind & 31) << 16 | size) + 1;
        let mode = kind >> 5 & 3;
        if mode == 3 {
            self.ring.forget();
            self.pos = 0;
        }
        if mode >= 2 {
            let p = byte()? as u8;
            self.props(p)?;
        } else if mode == 1 {
            self.reset();
        }
        if self.o.odds.is_empty() {
            return Err(BAD);
        }
        let head = if mode >= 2 { 6 } else { 5 } + packed;
        self.chunk = Some((at + head, left.checked_sub(head).ok_or(Error::Short)?, true));
        self.o.begin()?;
        Ok(true)
    }
    /// One byte or one copy. False at the mark of the end.
    #[inline]
    fn token(&mut self) -> Res<bool> {
        let (o, state) = (&mut self.o, self.state);
        let pos = self.pos & self.pb;
        if o.bit(MATCH + state * 16 + pos)? == 0 {
            let last = self.ring.last() as usize;
            let which = (self.pos & self.lp) << self.lc | last >> (8 - self.lc);
            let at = LITERAL + 0x300 * which;
            let mut m = 1;
            if state >= 7 {
                // what stands where the last copy would have gone on tells what this is not
                let mut other = self.ring.back(self.reps[0] + 1) as usize;
                while m < 0x100 {
                    other <<= 1;
                    let like = other & 0x100;
                    let b = o.bit(at + 0x100 + like + m)?;
                    m = m << 1 | b;
                    if (like != 0) != (b == 1) {
                        break;
                    }
                }
            }
            while m < 0x100 {
                m = m << 1 | o.bit(at + m)?;
            }
            self.ring.push(m as u8);
            self.pos = self.pos.wrapping_add(1);
            self.left -= 1;
            self.state = match state {
                0..=3 => 0,
                4..=9 => state - 3,
                _ => state - 6,
            };
            return Ok(true);
        }
        let len;
        if o.bit(REP + state)? == 0 {
            len = o.len(LEN, pos)?;
            let slot = o.tree(SLOT + (len - 2).min(3) * 64, 6)? as u32;
            let far = if slot < 4 {
                slot
            } else {
                let n = (slot >> 1) - 1;
                let base = (2 | slot & 1) << n;
                if slot < 14 {
                    base + o.reverse(SPECIAL + (base - slot) as usize, n)?
                } else {
                    (base + (o.even(n - 4)? << 4)).wrapping_add(o.reverse(ALIGN, 4)?)
                }
            };
            self.reps = [far as usize, self.reps[0], self.reps[1], self.reps[2]];
            if far == u32::MAX {
                return if self.marked && self.left > u64::MAX / 2 || self.left == 0 { Ok(false) } else { Err(BAD) };
            }
            self.state = if state < 7 { 7 } else { 10 };
        } else {
            if o.bit(REP0 + state)? == 0 {
                if o.bit(REP0_LONG + state * 16 + pos)? == 0 {
                    self.state = if state < 7 { 9 } else { 11 };
                    self.ring.copy(self.reps[0] + 1, 1)?;
                    self.pos = self.pos.wrapping_add(1);
                    self.left -= 1;
                    return Ok(true);
                }
            } else if o.bit(REP1 + state)? == 0 {
                self.reps.swap(0, 1);
            } else if o.bit(REP2 + state)? == 0 {
                self.reps[..3].rotate_right(1);
            } else {
                self.reps.rotate_right(1);
            }
            len = o.len(REP_LEN, pos)?;
            self.state = if state < 7 { 8 } else { 11 };
        }
        // the last copy may be cut off by the size
        let len = (len as u64).min(self.left);
        self.ring.copy(self.reps[0] + 1, len as usize)?;
        self.pos = self.pos.wrapping_add(len as usize);
        self.left -= len;
        Ok(true)
    }
    /// Unpacks until so many bytes wait to be taken, or the end.
    fn work(&mut self, want: usize) -> Res<()> {
        while self.ring.fresh() < want && !self.done {
            if self.ring.copying() {
                self.ring.go(want - self.ring.fresh());
            } else if self.left == 0 {
                self.done = self.chunk.is_none() || !self.next()?;
            } else if matches!(self.chunk, Some((_, _, false))) {
                let b = self.o.input.some(self.left.min((want - self.ring.fresh()) as u64) as usize)?;
                self.ring.write(b);
                self.pos = self.pos.wrapping_add(b.len());
                self.left -= b.len() as u64;
            } else {
                self.done = !self.token()?;
            }
        }
        Ok(())
    }
}
impl Unpack for Lzma<'_> {
    #[optimize(speed)]
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        if !self.begun {
            self.begun = true;
            if self.chunk.is_none() {
                self.o.begin()?;
            }
        }
        // a copy of the old ones is still to be made, and every byte needs a place that nobody waits for
        self.ring.reach(4096)?;
        self.work(out.len().min(4096))?;
        Ok(self.ring.take(out))
    }
    fn expect(&mut self, n: u64) -> Res<()> {
        self.ring.expect(n)
    }
    fn kept(&self) -> u64 {
        self.ring.kept()
    }
    fn again(&self, back: u64, out: &mut [u8]) -> usize {
        self.ring.again(back, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::all;
    use ft_base::Rng;

    const ONE: &[u8] = include_bytes!("../tests/text.lzma");
    const TWO: &[u8] = include_bytes!("../tests/mixed.lzma2");
    fn one(b: &[u8]) -> Res<Vec<u8>> {
        let head: [u8; 13] = b.get(..13).ok_or(Error::Short)?.try_into().unwrap();
        let window = u32::from_le_bytes(head[1..5].try_into().unwrap());
        let size = u64::from_le_bytes(head[5..].try_into().unwrap());
        all(Lzma::new(In::of(&b[13..])?, head[0], window.min(1 << 20), Some(size).filter(|&s| s != u64::MAX))?, 1000)
    }
    #[test]
    fn as_others_pack() {
        assert_eq!(ft_base::crc32(0, &one(ONE).unwrap()), include!("../tests/text.crc"));
        for step in [1, 7, 5000] {
            let two = all(Lzma::two(In::of(TWO).unwrap(), 16, None).unwrap(), step).unwrap();
            assert_eq!(ft_base::crc32(0, &two), include!("../tests/mixed.crc"));
        }
    }
    /// Beginning anywhere gives the same as beginning at the front.
    #[test]
    fn in_the_middle() {
        let whole = all(Lzma::two(In::of(TWO).unwrap(), 16, None).unwrap(), 5000).unwrap();
        // the same twice: the second half wants nothing of the first
        let end = TWO.len() - 1;
        assert_eq!(TWO[end], 0);
        let both = [&TWO[..end], TWO].concat();
        for (to, begin) in
            [(0, 0), (whole.len() - 1, 0), (whole.len(), whole.len()), (2 * whole.len() - 1, whole.len())]
        {
            let (made, at) = Lzma::enter(&mut &both[..], 0, both.len() as u64, to as u64).unwrap();
            assert_eq!(made as usize, begin);
            let rest = all(Lzma::two(In::of(&both[at as usize..]).unwrap(), 16, None).unwrap(), 4096).unwrap();
            assert!(rest == [&whole[..], &whole].concat()[begin..]);
        }
    }
    #[test]
    fn damaged() {
        let mut r = Rng::new(5);
        for k in 0..1000 {
            let of = if k % 2 == 0 { ONE } else { TWO };
            let mut b = of[..1 + r.below(of.len() as u32) as usize].to_vec();
            for _ in 0..r.below(4) {
                let i = r.below(b.len() as u32) as usize;
                b[i] = r.next() as u8;
            }
            let _ = if k % 2 == 0 { one(&b) } else { all(Lzma::two(In::of(&b).unwrap(), 12, None).unwrap(), 900) };
        }
    }
}
