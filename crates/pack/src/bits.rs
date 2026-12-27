// SPDX-License-Identifier: MIT
//! Bits from the highest to the lowest, and the prefix codes that are written with them.
use crate::In;
use alloc::vec::Vec;
use ft_base::{Error, Res};

pub struct Bits<'a> {
    pub input: In<'a>,
    hold: u32,
    n: u32,
}
impl<'a> Bits<'a> {
    pub fn new(input: In<'a>) -> Self {
        Bits { input, hold: 0, n: 0 }
    }
    /// The next `k` bits, at most 25, without taking them
    #[inline(always)]
    pub fn peek(&mut self, k: u32) -> Res<u32> {
        while self.n < k {
            self.hold = self.hold << 8 | self.input.byte()? as u32;
            self.n += 8;
        }
        Ok(((self.hold as u64 >> (self.n - k)) & ((1 << k) - 1)) as u32)
    }
    /// Only what was seen
    #[inline(always)]
    pub fn skip(&mut self, k: u32) {
        self.n -= k;
    }
    #[inline(always)]
    pub fn get(&mut self, k: u32) -> Res<u32> {
        let v = self.peek(k)?;
        self.n -= k;
        Ok(v)
    }
    pub fn bit(&mut self) -> Res<bool> {
        Ok(self.get(1)? == 1)
    }
    /// Up to 32 bits
    pub fn long(&mut self, k: u32) -> Res<u32> {
        let high = self.get(k - k.min(16))?;
        Ok(((high as u64) << k.min(16)) as u32 | self.get(k.min(16))?)
    }
    /// To the next whole byte
    pub fn align(&mut self) {
        self.n -= self.n % 8;
    }
    /// Place in the file of the next whole byte that was not touched
    pub fn place(&self) -> u64 {
        self.input.place() - (self.n / 8) as u64
    }
    /// Bits that were taken from the byte at `place`
    pub fn used(&self) -> u32 {
        (8 - self.n % 8) % 8
    }
    /// Goes on at another place before the same end.
    pub fn go_on(&mut self, at: u64) -> Res<()> {
        let end = self.input.end();
        self.go(at, end.checked_sub(at).ok_or(Error::Short)?)
    }
    /// Goes on at another place.
    pub fn go(&mut self, at: u64, len: u64) -> Res<()> {
        (self.hold, self.n) = (0, 0);
        self.input.go(at, len)
    }
}

const QUICK: u32 = 9;
const LONG: usize = 16;
/// A prefix code given by the lengths of its words. Among words of one length those of later symbols have larger numbers.
#[derive(Default)]
pub struct Huff {
    /// Behind the last word of each length, as if all words had 16 bits
    limit: [u32; LONG + 1],
    /// What has to be added to the number of a word to get its place in `order`
    place: [i32; LONG + 1],
    order: Vec<u16>,
    /// Symbol and length of all words that begin like this, length 0 for the longer ones
    quick: Vec<(u16, u8)>,
}
impl Huff {
    /// `long_first`: the longest words have the smallest numbers, as MAME does it, and not the shortest.
    pub fn new(lengths: &[u8], long_first: bool) -> Res<Huff> {
        let mut h = Huff { quick: ft_base::room::zeros(1 << QUICK)?, ..Huff::default() };
        h.order = ft_base::room::zeros(lengths.len())?;
        let mut count = [0u32; LONG + 1];
        for &l in lengths {
            *count.get_mut(l as usize).ok_or(Error::Bad("code length"))? += 1;
        }
        count[0] = 0;
        let mut from = [0; LONG + 2];
        for l in 1..=LONG {
            from[l + 1] = from[l] + count[l];
        }
        let mut next = from;
        for (i, &l) in lengths.iter().enumerate().filter(|&(_, &l)| l > 0) {
            h.order[next[l as usize] as usize] = i as u16;
            next[l as usize] += 1;
        }
        let mut at = 0;
        let mut each = |l: usize| {
            let step = 1u32 << (LONG - l);
            h.place[l] = from[l] as i32 - (at >> (LONG - l)) as i32;
            for k in 0..count[l] {
                if at >= 1 << LONG {
                    return Err(Error::Bad("code"));
                }
                if l as u32 <= QUICK {
                    let i = (at >> (LONG as u32 - QUICK)) as usize;
                    let word = (h.order[(from[l] + k) as usize], l as u8);
                    h.quick[i..i + (1 << (QUICK - l as u32))].fill(word);
                }
                at += step;
            }
            h.limit[l] = at;
            Ok(())
        };
        if long_first {
            (1..=LONG).rev().try_for_each(&mut each)?;
        } else {
            (1..=LONG).try_for_each(&mut each)?;
        }
        Ok(h)
    }
    /// Only for codes with the short words first, unless no word is longer than 9 bits
    #[inline(always)]
    pub fn read(&self, b: &mut Bits) -> Res<u16> {
        let v = b.peek(LONG as u32)?;
        let (symbol, len) = self.quick[(v >> (LONG as u32 - QUICK)) as usize];
        if len > 0 {
            b.skip(len as u32);
            return Ok(symbol);
        }
        self.slow(b, v)
    }
    fn slow(&self, b: &mut Bits, v: u32) -> Res<u16> {
        for l in QUICK as usize + 1..=LONG {
            if v < self.limit[l] {
                b.skip(l as u32);
                let i = (v >> (LONG - l)) as i32 + self.place[l];
                return self.order.get(i as usize).copied().ok_or(Error::Bad("code word"));
            }
        }
        Err(Error::Bad("code word"))
    }
}
