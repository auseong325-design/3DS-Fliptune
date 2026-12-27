// SPDX-License-Identifier: MIT
//! Zstandard, RFC 8878. Streams that need a dictionary of their own are refused.
use crate::{ring::Ring, In, Unpack};
use alloc::vec::Vec;
use ft_base::{room, Error, Rd, Res};

const BAD: Error = Error::Bad("Zstandard");
/// The most a block can become, and the most it can have
const BLOCK: usize = 128 << 10;

/// Bits from the end of a piece to its beginning. The last byte has a mark above the first bit.
struct Back<'a> {
    data: &'a [u8],
    /// Bits left. Below zero: zeros that are not there were given.
    left: isize,
}
impl<'a> Back<'a> {
    fn new(data: &'a [u8]) -> Res<Self> {
        let last = data.last().copied().filter(|&b| b > 0).ok_or(BAD)?;
        Ok(Back { data, left: data.len() as isize * 8 - 1 - last.leading_zeros() as isize })
    }
    /// At most 25 bits that lie before the place, without taking them
    #[inline(always)]
    fn peek(&self, k: u32) -> u32 {
        let from = self.left - k as isize;
        let byte = |i: isize| if i < 0 { 0 } else { self.data.get(i as usize).copied().unwrap_or(0) as u32 };
        let i = from.div_euclid(8);
        let v = if i >= 0 && i as usize + 4 <= self.data.len() {
            let i = i as usize;
            u32::from_le_bytes([self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]])
        } else {
            byte(i) | byte(i + 1) << 8 | byte(i + 2) << 16 | byte(i + 3) << 24
        };
        v >> from.rem_euclid(8) & ((1 << k) - 1)
    }
    #[inline(always)]
    fn get(&mut self, k: u32) -> u32 {
        let v = self.peek(k);
        self.left -= k as isize;
        v
    }
    fn long(&mut self, k: u32) -> u32 {
        if k <= 16 {
            return self.get(k);
        }
        self.get(k - 16) << 16 | self.get(16)
    }
}

#[derive(Clone, Copy, Default)]
struct Cell {
    symbol: u8,
    bits: u8,
    base: u16,
}
/// The states of one kind of number
#[derive(Default)]
struct Fse {
    log: u32,
    cells: Vec<Cell>,
}
impl Fse {
    /// One symbol and nothing else
    fn single(&mut self, symbol: u8) -> Res<()> {
        (self.log, self.cells) = (0, room::copy(&[Cell { symbol, bits: 0, base: 0 }])?);
        Ok(())
    }
    /// `-1` stands for a symbol that is rarer than one in all.
    fn build(&mut self, odds: &[i16], log: u32) -> Res<()> {
        let size = 1usize << log;
        self.log = log;
        self.cells.clear();
        self.cells.try_reserve(size).map_err(|_| Error::NoMemory)?;
        self.cells.resize(size, Cell::default());
        let mut next = [0u16; 256];
        let mut high = size;
        for (i, &p) in odds.iter().enumerate() {
            next[i] = p.unsigned_abs();
            if p == -1 {
                high = high.checked_sub(1).ok_or(BAD)?;
                self.cells[high].symbol = i as u8;
            }
        }
        let (step, mut at) = ((size >> 1) + (size >> 3) + 3, 0);
        for (i, &p) in odds.iter().enumerate() {
            for _ in 0..p.max(0) {
                self.cells[at].symbol = i as u8;
                at = (at + step) & (size - 1);
                while at >= high && at != 0 {
                    at = (at + step) & (size - 1);
                }
            }
        }
        if at != 0 {
            return Err(BAD);
        }
        for c in &mut self.cells {
            let n = &mut next[c.symbol as usize];
            let bits = log.checked_sub(n.checked_ilog2().ok_or(BAD)?).ok_or(BAD)?;
            c.bits = bits as u8;
            c.base = (((*n as u32) << bits) - size as u32) as u16;
            *n += 1;
        }
        Ok(())
    }
    /// The table as it is written, bits from the lowest up. Returns the bytes it took.
    fn read(&mut self, b: &[u8], symbols: usize, most: u32) -> Res<usize> {
        let mut at = 0usize;
        let peek = |at: usize, k: u32| {
            let byte = |i: usize| b.get(i).copied().unwrap_or(0) as u32;
            let i = at / 8;
            (byte(i) | byte(i + 1) << 8 | byte(i + 2) << 16) >> (at % 8) & ((1 << k) - 1)
        };
        let log = peek(0, 4) + 5;
        at += 4;
        if log > most {
            return Err(BAD);
        }
        let mut odds = [0i16; 256];
        let (mut left, mut n) = ((1i32 << log) + 1, 0);
        while left > 1 {
            if n >= symbols {
                return Err(BAD);
            }
            let k = left.ilog2() + 1;
            let v = peek(at, k) as i32;
            // small numbers need a bit less
            let (half, few) = (1 << (k - 1), (1 << k) - 1 - left);
            let v = if v & (half - 1) < few {
                at += k as usize - 1;
                v & (half - 1)
            } else {
                at += k as usize;
                if v >= half {
                    v - few
                } else {
                    v
                }
            };
            let p = v - 1;
            odds[n] = p as i16;
            left -= p.abs();
            n += 1;
            if p == 0 {
                loop {
                    let r = peek(at, 2) as usize;
                    at += 2;
                    n += r;
                    if r < 3 {
                        break;
                    }
                    if n > symbols {
                        return Err(BAD);
                    }
                }
            }
        }
        if left != 1 || n > symbols {
            return Err(BAD);
        }
        let took = at.div_ceil(8);
        if took > b.len() {
            return Err(Error::Short);
        }
        self.build(&odds[..n], log)?;
        Ok(took)
    }
    #[inline(always)]
    fn at(&self, state: usize) -> Cell {
        self.cells.get(state).copied().unwrap_or_default()
    }
}

/// Words for literals: symbol and length of everything that begins with the next `log` bits
#[derive(Default)]
struct Words {
    log: u32,
    cells: Vec<(u8, u8)>,
}
impl Words {
    fn read(&mut self, b: &[u8]) -> Res<usize> {
        let head = *b.first().ok_or(Error::Short)? as usize;
        let mut w = [0u8; 256];
        let (mut n, took);
        if head >= 128 {
            n = head - 127;
            took = 1 + n.div_ceil(2);
            let b = b.get(1..took).ok_or(Error::Short)?;
            for i in 0..n {
                w[i] = b[i / 2] >> (4 - i % 2 * 4) & 15;
            }
        } else {
            took = 1 + head;
            let b = b.get(1..took).ok_or(Error::Short)?;
            let mut t = Fse::default();
            let from = t.read(b, 13, 6)?;
            let mut r = Back::new(&b[from..])?;
            let mut state = [r.get(t.log) as usize, r.get(t.log) as usize];
            if r.left < 0 {
                return Err(BAD);
            }
            n = 0;
            // two of them take turns until the bits are used up
            loop {
                let which = n % 2;
                let c = t.at(state[which]);
                w[n] = c.symbol;
                n += 1;
                if n > 254 {
                    return Err(BAD);
                }
                if r.left < c.bits as isize {
                    w[n] = t.at(state[1 - which]).symbol;
                    n += 1;
                    break;
                }
                state[which] = c.base as usize + r.get(c.bits as u32) as usize;
            }
        }
        if w[..n].iter().any(|&w| w > 12) {
            return Err(BAD);
        }
        let sum: u32 = w[..n].iter().filter(|&&w| w > 0).map(|&w| 1 << (w - 1)).sum();
        if sum == 0 {
            return Err(BAD);
        }
        // the last weight is not written: it fills the table
        self.log = sum.ilog2() + 1;
        let rest = (1 << self.log) - sum;
        if self.log > 11 || !rest.is_power_of_two() {
            return Err(BAD);
        }
        w[n] = rest.ilog2() as u8 + 1;
        n += 1;
        self.cells.clear();
        self.cells.try_reserve(1 << self.log).map_err(|_| Error::NoMemory)?;
        for weight in 1..=self.log as u8 {
            for (i, _) in w[..n].iter().enumerate().filter(|w| *w.1 == weight) {
                let cell = (i as u8, self.log as u8 + 1 - weight);
                self.cells.extend(core::iter::repeat_n(cell, 1 << (weight - 1)));
            }
        }
        Ok(took)
    }
    fn run(&self, b: &[u8], out: &mut [u8]) -> Res<()> {
        let mut r = Back::new(b)?;
        for o in out {
            let (symbol, len) = self.cells[r.peek(self.log) as usize];
            r.left -= len as isize;
            *o = symbol;
        }
        if r.left == 0 {
            Ok(())
        } else {
            Err(BAD)
        }
    }
}

const LITERALS: [i16; 36] =
    [4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1, -1, -1, -1, -1];
const LENGTHS: [i16; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1,
];
const FAR: [i16; 29] = [1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1];
/// What a code begins with, and the bits that are added
const fn literals(code: u8) -> (u32, u32) {
    match code {
        0..=15 => (code as u32, 0),
        16..=19 => (16 + (code as u32 - 16) * 2, 1),
        20 | 21 => (24 + (code as u32 - 20) * 4, 2),
        22 | 23 => (32 + (code as u32 - 22) * 8, 3),
        24 => (48, 4),
        _ => (1 << (code - 19), code as u32 - 19),
    }
}
const fn lengths(code: u8) -> (u32, u32) {
    match code {
        0..=31 => (code as u32 + 3, 0),
        32..=35 => (35 + (code as u32 - 32) * 2, 1),
        36 | 37 => (43 + (code as u32 - 36) * 4, 2),
        38 | 39 => (51 + (code as u32 - 38) * 8, 3),
        40 | 41 => (67 + (code as u32 - 40) * 16, 4),
        42 => (99, 5),
        _ => (3 + (1 << (code - 36)), code as u32 - 36),
    }
}

/// What a frame keeps from one block to the next
struct Tables {
    words: Words,
    /// Literals, distances, lengths
    kinds: [Fse; 3],
    reps: [u32; 3],
}
/// One block as it is worked on
#[derive(Default)]
struct Work {
    data: Vec<u8>,
    literals: Vec<u8>,
    /// Used so far
    used: usize,
    /// Copies left, and where their bits begin and are now
    copies: usize,
    from: usize,
    left: isize,
    states: [usize; 3],
}
enum Now {
    Frame,
    /// Bytes to be taken over as they are, or one byte so many times
    Raw(usize),
    Same(u8, usize),
    Copies,
    /// Literals of this copy still to come, then the copy
    Between(usize, usize, usize),
    Block,
}
pub struct Zstd<'a> {
    input: In<'a>,
    ring: Ring,
    now: Now,
    last: bool,
    sums: bool,
    t: Tables,
    w: Work,
    /// The most a window may have
    most: usize,
    done: bool,
}
impl<'a> Zstd<'a> {
    /// `most`: of the memory for the window. Whoever knows how long the result is says that.
    pub fn new(input: In<'a>, most: usize) -> Res<Self> {
        Ok(Zstd {
            input,
            ring: Ring::new(1),
            now: Now::Frame,
            last: true,
            sums: false,
            t: Tables { words: Words::default(), kinds: Default::default(), reps: [1, 4, 8] },
            w: Work::default(),
            most,
            done: false,
        })
    }
    fn number(&mut self, n: usize) -> Res<u64> {
        (0..n).try_fold(0, |v, i| Ok(v | (self.input.byte()? as u64) << (8 * i)))
    }
    fn frame(&mut self) -> Res<()> {
        if self.input.left() < 4 {
            self.done = true;
            return Ok(());
        }
        let sign = self.number(4)?;
        if sign & 0xFFFF_FFF0 == 0x184D_2A50 {
            for _ in 0..self.number(4)? {
                self.input.byte()?;
            }
            return Ok(());
        }
        if sign != 0xFD2F_B528 {
            return Err(BAD);
        }
        let d = self.input.byte()?;
        let single = d & 0x20 != 0;
        self.sums = d & 4 != 0;
        let mut window = 0;
        if !single {
            let w = self.input.byte()? as u64;
            let base = 1u64 << (10 + (w >> 3));
            window = base + base / 8 * (w & 7);
        }
        if self.number([0, 1, 2, 4][d as usize & 3])? != 0 {
            return Err(Error::Unsupported("Zstandard dictionary"));
        }
        let n = [single as usize, 2, 4, 8][d as usize >> 6];
        let size = self.number(n)? + if n == 2 { 256 } else { 0 };
        if single {
            window = size;
        }
        // copies are cut at 4 KB, and a result that is shorter than its window needs less
        let window = (window.min(self.most as u64) as usize).max(4096);
        if self.ring.room() != window {
            self.ring = Ring::new(window);
            self.ring.expect(window as u64)?;
        }
        self.ring.forget();
        self.t.reps = [1, 4, 8];
        self.t.words.log = 0;
        self.t.kinds = Default::default();
        (self.now, self.last) = (Now::Block, false);
        Ok(())
    }
    fn block(&mut self) -> Res<()> {
        if self.last {
            if self.sums {
                self.number(4)?;
            }
            self.now = Now::Frame;
            return Ok(());
        }
        let h = self.number(3)? as usize;
        self.last = h & 1 == 1;
        let size = h >> 3;
        self.now = match h >> 1 & 3 {
            0 => Now::Raw(size),
            1 => Now::Same(self.input.byte()?, size),
            2 if size <= BLOCK => {
                self.w.data.clear();
                self.w.data.try_reserve(size).map_err(|_| Error::NoMemory)?;
                self.w.data.resize(size, 0);
                self.input.full(&mut self.w.data)?;
                self.open()?;
                Now::Copies
            }
            _ => return Err(BAD),
        };
        Ok(())
    }
    /// Reads the literals and tables of a block.
    fn open(&mut self) -> Res<()> {
        let Zstd { w, t, .. } = self;
        let d = &w.data[..];
        let h = d.iter().take(5).rev().fold(0u64, |v, &b| v << 8 | b as u64);
        let (kind, form) = (h & 3, h >> 2 & 3);
        let head;
        let (size, packed) = if kind < 2 {
            let bits = [5, 12, 5, 20][form as usize];
            head = [1, 2, 1, 3][form as usize];
            let n = (h >> if bits == 5 { 3 } else { 4 }) as usize & ((1 << bits) - 1);
            (n, if kind == 0 { n } else { 1 })
        } else {
            let bits = [10, 10, 14, 18][form as usize];
            head = [3, 3, 4, 5][form as usize];
            let field = |at: u32| (h >> at) as usize & ((1 << bits) - 1);
            (field(4), field(4 + bits))
        };
        let b = d.get(head..head + packed).ok_or(Error::Short)?;
        if size > BLOCK {
            return Err(BAD);
        }
        w.literals.clear();
        w.literals.try_reserve(size).map_err(|_| Error::NoMemory)?;
        match kind {
            0 => w.literals.extend_from_slice(b),
            1 => w.literals.resize(size, b[0]),
            _ => {
                let from = if kind == 2 { t.words.read(b)? } else { 0 };
                if t.words.log == 0 {
                    return Err(BAD);
                }
                let b = &b[from..];
                w.literals.resize(size, 0);
                if form == 0 {
                    t.words.run(b, &mut w.literals)?;
                } else {
                    let mut r = Rd::new(b);
                    let n = [r.u16le()?, r.u16le()?, r.u16le()?].map(usize::from);
                    let part = size.div_ceil(4);
                    if part * 3 > size {
                        return Err(BAD);
                    }
                    let mut out = w.literals.chunks_mut(part.max(1));
                    for n in n {
                        t.words.run(r.take(n)?, out.next().ok_or(BAD)?)?;
                    }
                    t.words.run(r.take(r.left())?, out.next().unwrap_or(&mut []))?;
                }
            }
        }
        w.used = 0;
        let mut r = Rd { data: d, at: head + packed };
        let n = r.u8()? as usize;
        w.copies = match n {
            0..=127 => n,
            128..=254 => (n - 128) << 8 | r.u8()? as usize,
            _ => r.u16le()? as usize + 0x7F00,
        };
        if w.copies == 0 {
            return Ok(());
        }
        let modes = r.u8()?;
        let defaults: [(&[i16], u32, usize, u32); 3] = [(&LITERALS, 6, 36, 9), (&FAR, 5, 32, 8), (&LENGTHS, 6, 53, 9)];
        for (i, (table, (odds, log, symbols, most))) in t.kinds.iter_mut().zip(defaults).enumerate() {
            match modes >> (6 - 2 * i) & 3 {
                0 => table.build(odds, log)?,
                1 => table.single(r.u8()?)?,
                2 => {
                    let n = table.read(&d[r.at..], symbols, most)?;
                    r.skip(n)?;
                }
                _ if table.cells.is_empty() => return Err(BAD),
                _ => {}
            }
        }
        let mut bits = Back::new(&d[r.at..])?;
        for (state, table) in w.states.iter_mut().zip(&t.kinds) {
            *state = bits.get(table.log) as usize;
        }
        (w.from, w.left) = (r.at, bits.left);
        Ok(())
    }
    /// The next copy, or the literals behind the last one
    fn copy(&mut self) -> Res<()> {
        let Zstd { w, t, .. } = self;
        if w.copies == 0 {
            let rest = w.literals.len() - w.used;
            self.now = if rest > 0 { Now::Between(rest, 0, 0) } else { Now::Block };
            return Ok(());
        }
        w.copies -= 1;
        let mut r = Back { data: &w.data[w.from..], left: w.left };
        let [a, b, c] = [0, 1, 2].map(|i| t.kinds[i].at(w.states[i]));
        if b.symbol > 31 || a.symbol > 35 || c.symbol > 52 {
            return Err(BAD);
        }
        let far = ((1u64 << b.symbol) + r.long(b.symbol as u32) as u64).min(u32::MAX as u64) as u32;
        let (base, bits) = lengths(c.symbol);
        let len = base + r.get(bits);
        let (base, bits) = literals(a.symbol);
        let literal = base + r.get(bits);
        let reps = &mut t.reps;
        let far = if far > 3 {
            *reps = [far - 3, reps[0], reps[1]];
            far - 3
        } else {
            let i = far as usize - 1 + (literal == 0) as usize;
            let v = if i == 3 { reps[0].checked_sub(1).ok_or(BAD)? } else { reps[i] };
            match i {
                0 => {}
                1 => reps.swap(0, 1),
                _ => *reps = [v, reps[0], reps[1]],
            }
            v
        };
        if w.copies > 0 {
            for (i, cell) in [(0, a), (2, c), (1, b)] {
                w.states[i] = cell.base as usize + r.get(cell.bits as u32) as usize;
            }
        }
        w.left = r.left;
        if r.left < 0 || literal as usize > w.literals.len() - w.used {
            return Err(BAD);
        }
        self.now = Now::Between(literal as usize, far as usize, len as usize);
        Ok(())
    }
    fn work(&mut self, want: usize) -> Res<()> {
        while self.ring.fresh() < want && !self.done {
            if self.ring.copying() {
                self.ring.go(want - self.ring.fresh());
                continue;
            }
            let room = want - self.ring.fresh();
            match self.now {
                Now::Frame if self.ring.fresh() > 0 => return Ok(()), // the next one may have another window
                Now::Frame => self.frame()?,
                Now::Block => self.block()?,
                Now::Copies => self.copy()?,
                Now::Raw(n) => {
                    for _ in 0..n.min(room) {
                        let b = self.input.byte()?;
                        self.ring.push(b);
                    }
                    self.now = if n > room { Now::Raw(n - room) } else { Now::Block };
                }
                Now::Same(b, n) => {
                    (0..n.min(room)).for_each(|_| self.ring.push(b));
                    self.now = if n > room { Now::Same(b, n - room) } else { Now::Block };
                }
                Now::Between(n, far, len) => {
                    let k = n.min(room);
                    let w = &mut self.w;
                    w.literals[w.used..w.used + k].iter().for_each(|&b| self.ring.push(b));
                    w.used += k;
                    self.now = Now::Between(n - k, far, len);
                    if n == k {
                        if len > 0 {
                            self.ring.copy(far, len)?;
                        }
                        self.now = Now::Copies;
                    }
                }
            }
        }
        Ok(())
    }
}
impl Unpack for Zstd<'_> {
    #[optimize(speed)]
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        self.work(out.len().min(4096))?;
        Ok(self.ring.take(out))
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
    const FILES: [&[u8]; 3] = [
        include_bytes!("../tests/text.zst"),
        include_bytes!("../tests/mixed.zst"),
        include_bytes!("../tests/fast.zst"),
    ];
    #[test]
    fn as_others_pack() {
        for (f, sum) in FILES.iter().zip([
            include!("../tests/text.crc"),
            include!("../tests/mixed.crc"),
            include!("../tests/mixed.crc"),
        ]) {
            for step in [1, 100, 9000] {
                let out = all(Zstd::new(In::of(f).unwrap(), 1 << 20).unwrap(), step).unwrap();
                assert_eq!(ft_base::crc32(0, &out), sum);
            }
        }
    }
    #[test]
    fn damaged() {
        let mut r = Rng::new(9);
        for k in 0..1500 {
            let of = FILES[k % 3];
            let mut b = of[..1 + r.below(of.len() as u32) as usize].to_vec();
            for _ in 0..r.below(4) {
                let i = r.below(b.len() as u32) as usize;
                b[i] = r.next() as u8;
            }
            let _ = all(Zstd::new(In::of(&b).unwrap(), 1 << 18).unwrap(), 2000);
        }
    }
}
