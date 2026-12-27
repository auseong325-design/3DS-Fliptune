// SPDX-License-Identifier: MIT
//! bzip2: blocks of up to 900 KB, each sorted, so four bytes of memory for every byte of a block. Written from the description
//! of the format by J. Tsai.
use crate::{bits::Bits, In, Unpack};
use alloc::vec::Vec;
use ft_base::{room, Error, Res};

const BAD: Error = Error::Bad("bzip2");
const LONGEST: usize = 20;
/// Symbols of one code
const GROUP: usize = 50;

/// A code whose words may be longer than those of `bits::Huff`
struct Code {
    /// The shortest word, and for each length: behind its last word if all had twenty bits, and what turns a word into its place
    first: usize,
    limit: [u32; LONGEST + 1],
    place: [i32; LONGEST + 1],
    order: [u16; 258],
}
impl Code {
    fn new(lengths: &[u8]) -> Res<Code> {
        let mut c = Code { first: LONGEST, limit: [0; LONGEST + 1], place: [0; LONGEST + 1], order: [0; 258] };
        let (mut at, mut n) = (0u32, 0);
        for len in 1..=LONGEST {
            let step = 1 << (LONGEST - len);
            c.place[len] = n as i32 - (at >> (LONGEST - len)) as i32;
            for (i, _) in lengths.iter().enumerate().filter(|l| *l.1 as usize == len) {
                c.first = c.first.min(len);
                c.order[n] = i as u16;
                (n, at) = (n + 1, at + step);
            }
            if at > 1 << LONGEST {
                return Err(BAD);
            }
            c.limit[len] = at;
        }
        Ok(c)
    }
    #[inline(always)]
    fn read(&self, b: &mut Bits) -> Res<u16> {
        let v = b.peek(LONGEST as u32)?;
        for len in self.first..=LONGEST {
            if v < self.limit[len] {
                b.skip(len as u32);
                let i = (v >> (LONGEST - len)) as i32 + self.place[len];
                return self.order.get(i as usize).copied().ok_or(BAD);
            }
        }
        Err(BAD)
    }
}
pub struct Bzip2<'a> {
    b: Bits<'a>,
    /// Bytes a block may have, 0 before the head of a stream
    most: usize,
    /// Of the block: in the low byte its letters in sorted order, above that where the next one stands
    all: Vec<u32>,
    at: u32,
    left: usize,
    /// The last byte, how often it came in a row, and how often it is still to be repeated
    last: u8,
    run: u8,
    again: u8,
    done: bool,
}
impl<'a> Bzip2<'a> {
    pub fn new(input: In<'a>) -> Self {
        let b = Bits::new(input);
        Bzip2 { b, most: 0, all: Vec::new(), at: 0, left: 0, last: 0, run: 0, again: 0, done: false }
    }
    /// The next block, or the next stream. False behind the last one
    fn next(&mut self) -> Res<bool> {
        loop {
            if self.most == 0 {
                let size = match (self.b.get(24)?, self.b.get(8)?) {
                    (0x42_5A68, n @ 0x31..=0x39) => n as usize - 0x30,
                    _ => return Err(BAD),
                };
                self.most = size * 100_000;
            }
            match (self.b.get(24)?, self.b.get(24)?) {
                (0x31_4159, 0x26_5359) => {
                    self.block()?;
                    return Ok(true);
                }
                (0x17_7245, 0x38_5090) => {
                    self.b.long(32)?;
                    self.b.align();
                    self.most = 0;
                    // several of them may follow one another
                    if self.b.input.end().saturating_sub(self.b.place()) < 14 || self.b.peek(24)? != 0x42_5A68 {
                        return Ok(false);
                    }
                }
                _ => return Err(BAD),
            }
        }
    }
    fn block(&mut self) -> Res<()> {
        let b = &mut self.b;
        b.long(32)?; // a sum that nobody needs
        if b.bit()? {
            return Err(Error::Unsupported(ft_base::why::RARE)); // stirred, by programs from before 1999
        }
        let first = b.get(24)?;
        // the letters that come up
        let (mut letters, mut n) = ([0u8; 256], 0);
        let groups = b.get(16)?;
        for i in (0..16).filter(|i| groups & 0x8000 >> i != 0) {
            let set = b.get(16)?;
            for j in (0..16).filter(|j| set & 0x8000 >> j != 0) {
                letters[n] = i * 16 + j;
                n += 1;
            }
        }
        let codes = b.get(3)? as usize;
        let many = b.get(15)? as usize;
        if n == 0 || !(2..=6).contains(&codes) || many == 0 {
            return Err(BAD);
        }
        let mut order = [0, 1, 2, 3, 4, 5];
        let mut which: Vec<u8> = room::zeros(many)?;
        for w in &mut which {
            let mut i = 0;
            while b.bit()? {
                i += 1;
                if i == codes {
                    return Err(BAD);
                }
            }
            order[..=i].rotate_right(1);
            *w = order[0];
        }
        let end = n as u16 + 1;
        let mut tables = Vec::new();
        for _ in 0..codes {
            let (mut lengths, mut len) = ([0u8; 258], b.get(5)? as u8);
            for l in &mut lengths[..=end as usize] {
                while b.bit()? {
                    len = if b.bit()? { len.wrapping_sub(1) } else { len + 1 };
                    if !(1..=LONGEST as u8).contains(&len) {
                        return Err(BAD);
                    }
                }
                *l = len;
            }
            tables.push(Code::new(&lengths[..=end as usize])?);
        }
        if self.all.len() < self.most {
            self.all = Vec::new();
            self.all = room::zeros(self.most)?;
        }
        let all = &mut self.all[..self.most];
        let (mut size, mut count) = (0, [0u32; 256]);
        // a row of the letter in front is a number whose digits are 1 and 2
        let (mut row, mut digit) = (0usize, 1usize);
        'all: for w in which {
            let table = tables.get(w as usize).ok_or(BAD)?;
            for _ in 0..GROUP {
                let k = table.read(b)?;
                if k < 2 {
                    row += digit << k;
                    digit <<= 1;
                    if row > self.most {
                        return Err(BAD);
                    }
                    continue;
                }
                if row > 0 {
                    let c = letters[0];
                    all.get_mut(size..size + row).ok_or(BAD)?.fill(c as u32);
                    count[c as usize] += row as u32;
                    (size, row, digit) = (size + row, 0, 1);
                }
                if k == end {
                    digit = 0;
                    break 'all;
                }
                letters[..k as usize].rotate_right(1);
                let c = letters[0];
                *all.get_mut(size).ok_or(BAD)? = c as u32;
                count[c as usize] += 1;
                size += 1;
            }
        }
        if digit > 0 || first as usize >= size {
            return Err(BAD);
        }
        let mut sum = 0;
        for c in &mut count {
            sum += core::mem::replace(c, sum);
        }
        for i in 0..size {
            let c = &mut count[(all[i] & 0xFF) as usize];
            all[*c as usize] |= (i as u32) << 8;
            *c += 1;
        }
        (self.at, self.left, self.run) = (all[first as usize] >> 8, size, 0);
        Ok(())
    }
}
impl Unpack for Bzip2<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        let mut n = 0;
        while n < out.len() {
            if self.again > 0 {
                let k = (out.len() - n).min(self.again as usize);
                out[n..n + k].fill(self.last);
                (n, self.again) = (n + k, self.again - k as u8);
                continue;
            }
            if self.left == 0 {
                if self.done || !self.next()? {
                    self.done = true;
                    break;
                }
                continue;
            }
            let v = self.all[self.at as usize];
            (self.at, self.left) = (v >> 8, self.left - 1);
            let c = v as u8;
            if self.run == 4 {
                // behind four of a kind stands how many more there are
                (self.again, self.run) = (c, 0);
                continue;
            }
            self.run = if self.run > 0 && c == self.last { self.run + 1 } else { 1 };
            self.last = c;
            out[n] = c;
            n += 1;
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::all;
    use ft_base::Rng;

    /// Two streams, one behind the other; `python3 tools/packed.py` has made them.
    const MIXED: &[u8] = include_bytes!("../tests/mixed.bz2");
    #[test]
    fn as_others_pack() {
        for step in [1, 7, 5000] {
            let b = all(Bzip2::new(In::of(MIXED).unwrap()), step).unwrap();
            assert_eq!(ft_base::crc32(0, &b), include!("../tests/mixed.crc"));
        }
    }
    #[test]
    fn damaged() {
        let mut r = Rng::new(5);
        for _ in 0..1000 {
            let mut b = MIXED[..1 + r.below(MIXED.len() as u32) as usize].to_vec();
            for _ in 0..r.below(4) {
                let near = if r.below(2) == 0 { 200 } else { u32::MAX };
                let i = r.below((b.len() as u32).min(near)) as usize;
                b[i] = r.next() as u8;
            }
            let _ = all(Bzip2::new(In::of(&b).unwrap()), 900);
        }
    }
}
