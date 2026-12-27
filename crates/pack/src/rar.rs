// SPDX-License-Identifier: MIT
//! RAR: the lists of versions 4 and 5, and the way both pack most files (LZ with prefix codes). Written from the descriptions
//! of the format in libarchive's documentation and its comments. The other way of version 4, PPMd, is for texts, and is not
//! here. Members of a solid archive go on where the last one ended, so the last needs all the others.
use crate::archive::{le, Archive, Block, How, Look, LOCKED};
use crate::bits::{Bits, Huff};
use crate::ring::Ring;
use crate::{In, Unpack};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{crc32, room, why::PIECES, why::RARE as WAY, Error, Res, Source};

const BAD: Error = Error::Bad("RAR");
const RARE: Error = Error::Unsupported(WAY);

/// Members that were packed one after the other
#[derive(Debug)]
pub(crate) struct Solid {
    five: bool,
    window: u64,
    /// Place, length and what it becomes
    parts: Vec<(u64, u64, u64)>,
}
impl Solid {
    pub fn unpack<'a>(&self, src: Box<dyn Source + 'a>) -> Res<Box<dyn Unpack + 'a>> {
        let parts = room::copy(&self.parts)?;
        let all = parts.iter().map(|p| p.2).fold(0, u64::saturating_add);
        let window = usize::try_from(self.window.min(all).max(1 << 16)).map_err(|_| Error::TooBig)?;
        Ok(Box::new(Rar {
            b: Bits::new(In::new(src, 0, 0)?),
            ring: Ring::new(window),
            five: self.five,
            parts,
            now: 0,
            left: 0,
            open: false,
            made: 0,
            given: 0,
            filters: Vec::new(),
            ready: (Vec::new(), 0),
            mixed: false,
            lengths: [0; 430],
            main: Huff::default(),
            far: Huff::default(),
            low: Huff::default(),
            again: Huff::default(),
            known: false,
            old: [1; 4],
            len: 0,
            low_last: (0, 0),
            programs: Vec::new(),
            program: 0,
            end: (0, 0, false),
        }))
    }
}
fn member(a: &mut Archive, name: Vec<u8>, m: (u64, u64, u64), five: bool, window: u64, solid: bool) -> Res<()> {
    let last = a.blocks.len().wrapping_sub(1);
    match a.blocks.last_mut() {
        Some(Block::Rar(s)) if solid => {
            let skip = s.parts.iter().map(|p| p.2).fold(0, u64::saturating_add);
            s.parts.try_reserve(1).map_err(|_| Error::NoMemory)?;
            s.parts.push(m);
            s.window = s.window.max(window);
            a.add(name, m.2, How::Block { block: last as u16, skip })
        }
        _ => {
            let block = a.block(Block::Rar(Solid { five, window, parts: alloc::vec![m] }))?;
            a.add(name, m.2, How::Block { block, skip: 0 })
        }
    }
}
pub(crate) fn read(a: &mut Archive, w: &mut Look) -> Res<()> {
    if w.get(0, 8)?[6..] == [1, 0] {
        five(a, w)
    } else {
        four(a, w)
    }
}
fn four(a: &mut Archive, w: &mut Look) -> Res<()> {
    let mut at = 7;
    while at + 7 <= w.len() {
        let b = w.peek(at, 40)?;
        let (kind, flags, len) = (b[2], le(&b[3..5]), le(&b[5..7]));
        if len < 7 {
            return Err(BAD);
        }
        let mut data = if flags & 0x8000 != 0 && b.len() >= 11 { le(&b[7..11]) } else { 0 };
        match kind {
            0x73 if flags & 0x80 != 0 => return Err(LOCKED),
            0x7B => break,
            0x74 if b.len() == 40 && len >= 32 => {
                let (mut size, version, method, n) = (le(&b[11..15]), b[24], b[25], le(&b[26..28]));
                let mut from = at + 32;
                if flags & 0x100 != 0 {
                    data |= le(&b[32..36]) << 32;
                    size |= le(&b[36..40]) << 32;
                    from += 8;
                }
                let mut raw = room::zeros(n.min(len) as usize)?;
                w.copy(from, &mut raw)?;
                let name = if flags & 0x200 != 0 { wide(&raw) } else { raw };
                let name = name.into_iter().map(|c| if c == b'\\' { b'/' } else { c }).collect();
                let from = at + len;
                match method {
                    _ if flags & 0xE0 == 0xE0 => {}
                    _ if flags & 4 != 0 => a.add(name, size, How::No(ft_base::why::LOCKED))?,
                    _ if flags & 3 != 0 => a.add(name, size, How::No(PIECES))?,
                    0x30 => a.add(name, size, How::Stored { at: from })?,
                    0x31..=0x35 if version == 29 => {
                        let window = 0x10000 << ((flags & 0xE0) >> 5);
                        member(a, name, (from, data, size), false, window, flags & 0x10 != 0)?;
                    }
                    _ => a.add(name, size, How::No(WAY))?,
                }
            }
            _ => {}
        }
        at = at.checked_add(len).and_then(|a| a.checked_add(data)).ok_or(BAD)?;
    }
    Ok(())
}
/// A name in the letters of an old system, zero, and how it differs in UTF-16: often only the upper bytes are written.
fn wide(raw: &[u8]) -> Vec<u8> {
    let Some(end) = raw.iter().position(|c| *c == 0) else { return raw.into() };
    let (plain, code) = (&raw[..end], &raw[end + 1..]);
    let mut units: Vec<u16> = Vec::new();
    let mut c = code.iter().copied();
    let mut each = || -> Option<()> {
        let high = (c.next()? as u16) << 8;
        loop {
            let flags = c.next()?;
            for shift in [6, 4, 2, 0] {
                match flags >> shift & 3 {
                    0 => units.push(c.next()? as u16),
                    1 => units.push(c.next()? as u16 | high),
                    2 => units.push(c.next()? as u16 | (c.next()? as u16) << 8),
                    _ => {
                        let n = c.next()?;
                        let (add, high) = if n & 0x80 != 0 { (c.next()?, high) } else { (0, 0) };
                        for _ in 0..(n & 0x7F) + 2 {
                            units.push(plain.get(units.len())?.wrapping_add(add) as u16 | high);
                        }
                    }
                }
            }
        }
    };
    each();
    if units.is_empty() {
        return plain.into();
    }
    char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect::<String>().into_bytes()
}
fn number(b: &mut &[u8]) -> Res<u64> {
    let mut n = 0;
    for shift in (0..63).step_by(7) {
        let (&c, rest) = b.split_first().ok_or(BAD)?;
        *b = rest;
        n |= (c as u64 & 0x7F) << shift;
        if c & 0x80 == 0 {
            return Ok(n);
        }
    }
    Err(BAD)
}
fn five(a: &mut Archive, w: &mut Look) -> Res<()> {
    let mut at = 8;
    while at + 7 <= w.len() {
        let mut b = &w.peek(at, 14)?[4..];
        let all = b.len();
        let len = number(&mut b)?;
        at += 4 + (all - b.len()) as u64;
        if len > 1 << 20 {
            return Err(BAD);
        }
        let mut head = room::zeros(len as usize)?;
        w.copy(at, &mut head)?;
        at += len;
        let mut b = &head[..];
        let (kind, flags) = (number(&mut b)?, number(&mut b)?);
        let extra = if flags & 1 != 0 { number(&mut b)? as usize } else { 0 };
        let data = if flags & 2 != 0 { number(&mut b)? } else { 0 };
        let from = at;
        at = at.checked_add(data).ok_or(BAD)?;
        match kind {
            4 => return Err(LOCKED),
            5 => break,
            2 => {
                let (has, size) = (number(&mut b)?, number(&mut b)?);
                number(&mut b)?;
                let skip = if has & 2 != 0 { 4 } else { 0 } + if has & 4 != 0 { 4 } else { 0 };
                b = b.get(skip..).ok_or(BAD)?;
                let how = number(&mut b)?;
                number(&mut b)?;
                let n = number(&mut b)? as usize;
                let name = b.get(..n).ok_or(BAD)?.to_vec();
                // one of the further fields says that it is locked
                let mut more = head.get(head.len().saturating_sub(extra)..).unwrap_or(&[]);
                let mut locked = false;
                while let Ok(n) = number(&mut more) {
                    let Some(mut field) = more.get(..n as usize) else { break };
                    more = &more[n as usize..];
                    locked |= number(&mut field) == Ok(1);
                }
                let window = (128 << 10) << (how >> 10 & 15);
                match how >> 7 & 7 {
                    _ if has & 1 != 0 => {}
                    _ if locked => a.add(name, size, How::No(ft_base::why::LOCKED))?,
                    _ if flags & 0x18 != 0 => a.add(name, size, How::No(PIECES))?,
                    0 => a.add(name, size, How::Stored { at: from })?,
                    _ if how & 0x3F != 0 || has & 8 != 0 => a.add(name, size, How::No(WAY))?,
                    _ => member(a, name, (from, data, size), true, window, how & 0x40 != 0)?,
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// What is done with some bytes after they were unpacked
#[derive(Clone, Copy)]
enum Kind {
    /// So many values beside each other, each written as the difference to the last of its own
    Delta(usize),
    /// The same with sound, where a guess goes ahead
    Sound(usize),
    /// Not known here
    Other,
}
struct Filter {
    at: u64,
    len: usize,
    kind: Kind,
}
struct Rar<'a> {
    b: Bits<'a>,
    ring: Ring,
    five: bool,
    parts: Vec<(u64, u64, u64)>,
    /// The member that is unpacked, and how many bytes of it are still to come
    now: usize,
    left: u64,
    open: bool,
    /// Bytes since the beginning: unpacked, and given away
    made: u64,
    given: u64,
    filters: Vec<Filter>,
    /// A filtered piece, and how much of it was given away
    ready: (Vec<u8>, usize),
    /// There was a filter: the window does not hold what was given away.
    mixed: bool,
    /// Of the words of all codes: version 4 writes how they change
    lengths: [u8; 430],
    main: Huff,
    far: Huff,
    low: Huff,
    again: Huff,
    /// The codes are there.
    known: bool,
    old: [usize; 4],
    len: usize,
    /// The last low bits of a distance, and how often they are to be used once more
    low_last: (usize, u8),
    /// Version 4: the filters that were described so far, each with its last length
    programs: Vec<(Kind, usize)>,
    program: usize,
    /// Version 5: where the block ends, how many bits of its last byte count, and whether it is the last one
    end: (u64, u32, bool),
}
const MAIN: usize = 299;
const FAR: usize = 60;
const LOW: usize = 17;
const AGAIN: usize = 28;
const LONG: [u8; AGAIN] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224];
/// Bits behind symbol `n` for a length of version 4
fn long(n: usize) -> (usize, u32) {
    (LONG[n] as usize, if n < 8 { 0 } else { n as u32 / 4 - 1 })
}
/// The same for a distance: two for each number of bits, then fourteen with 16 and twelve with 18
fn distance(n: usize) -> (usize, u32) {
    match n {
        0..=3 => (n, 0),
        4..=33 => {
            let bits = n as u32 / 2 - 1;
            ((2 | n & 1) << bits, bits)
        }
        34..=47 => ((n - 32) << 16, 16),
        _ => ((n - 44) << 18, 18),
    }
}
impl Rar<'_> {
    /// The lengths of `n` words, packed with a code of their own, whose lengths have four bits each
    fn lengths(&mut self, n: usize) -> Res<()> {
        let b = &mut self.b;
        let (mut small, mut i) = ([0; 20], 0);
        while i < 20 {
            let len = b.get(4)? as u8;
            i += match len {
                15 => match b.get(4)? as usize {
                    0 => {
                        small[i] = 15;
                        1
                    }
                    zeros => zeros + 2,
                },
                _ => {
                    small[i] = len;
                    1
                }
            };
        }
        let small = Huff::new(&small, false)?;
        let mut i = 0;
        while i < n {
            let k = small.read(b)? as usize;
            if k < 16 {
                let before = if self.five { 0 } else { self.lengths[i] };
                self.lengths[i] = (before + k as u8) & 15;
                i += 1;
                continue;
            }
            let many = if k % 2 == 0 { b.get(3)? + 3 } else { b.get(7)? + 11 } as usize;
            let len = match k {
                16 | 17 if i == 0 => return Err(BAD),
                16 | 17 => self.lengths[i - 1],
                _ => 0,
            };
            let to = (i + many).min(n);
            self.lengths[i..to].fill(len);
            i = to;
        }
        let sizes = if self.five { [306, 64, 16, 44] } else { [MAIN, FAR, LOW, AGAIN] };
        let mut at = 0;
        for (code, size) in [&mut self.main, &mut self.far, &mut self.low, &mut self.again].into_iter().zip(sizes) {
            *code = Huff::new(&self.lengths[at..at + size], false)?;
            at += size;
        }
        self.known = true;
        Ok(())
    }
    fn codes(&mut self) -> Res<()> {
        self.b.align();
        if self.b.bit()? {
            return Err(RARE);
        }
        if !self.b.bit()? {
            self.lengths.fill(0);
        }
        self.low_last = (0, 0);
        self.lengths(MAIN + FAR + LOW + AGAIN)
    }
    /// The head of a block of version 5
    fn head(&mut self) -> Res<()> {
        self.b.align();
        let flags = self.b.get(8)?;
        let sum = self.b.get(8)?;
        let n = (flags >> 3 & 3) + 1;
        if n == 4 {
            return Err(BAD);
        }
        let mut size = 0;
        for i in 0..n {
            size |= self.b.get(8)? << (8 * i);
        }
        if sum != (0x5A ^ flags ^ size ^ size >> 8 ^ size >> 16) & 0xFF || size == 0 {
            return Err(BAD);
        }
        self.end = (self.b.place() + size as u64 - 1, (flags & 7) + 1, flags & 0x40 != 0);
        if flags & 0x80 != 0 {
            self.lengths(430)?;
        }
        if !self.known {
            return Err(BAD);
        }
        Ok(())
    }
    /// Goes on with the next member. False at the end
    fn next(&mut self) -> Res<bool> {
        if self.open && !self.five {
            // the end of the last one says whether new codes follow
            loop {
                match self.main.read(&mut self.b)? {
                    256 => {
                        let more = self.b.bit()?;
                        if more {
                            self.codes()?;
                            continue;
                        }
                        self.known = !self.b.bit()?;
                        break;
                    }
                    257 => self.program()?,
                    _ => return Err(BAD),
                }
            }
        }
        if self.open {
            self.now += 1;
        }
        let Some(&(at, len, size)) = self.parts.get(self.now) else { return Ok(false) };
        self.b.go(at, len)?;
        (self.open, self.left) = (true, size);
        match self.five {
            true if size > 0 => self.head()?,
            false if !self.known => self.codes()?,
            _ => {}
        }
        Ok(true)
    }
    fn copy(&mut self, far: usize, len: usize) -> Res<()> {
        let len = (len as u64).min(self.left) as usize;
        self.ring.copy(far, len)?;
        self.left -= len as u64;
        self.made += len as u64;
        Ok(())
    }
    fn fresh(&mut self, far: usize, len: usize) -> Res<()> {
        self.old.rotate_right(1);
        self.old[0] = far;
        self.len = len;
        self.copy(far, len)
    }
    fn used(&mut self, i: usize) -> usize {
        self.old[..=i].rotate_right(1);
        self.old[0]
    }
    /// One symbol
    fn step(&mut self) -> Res<()> {
        if self.five {
            let used = self.b.used();
            let here = self.b.place() - (used > 0) as u64;
            if here > self.end.0 || here == self.end.0 && used >= self.end.1 {
                if self.end.2 {
                    return Err(Error::Short);
                }
                self.b.go_on(self.end.0 + 1)?;
                self.head()?;
            }
        }
        let k = self.main.read(&mut self.b)? as usize;
        if k < 256 {
            self.ring.push(k as u8);
            self.left -= 1;
            self.made += 1;
            return Ok(());
        }
        if self.five {
            self.step_five(k)
        } else {
            self.step_four(k)
        }
    }
    fn step_four(&mut self, k: usize) -> Res<()> {
        let b = &mut self.b;
        match k {
            256 => match b.bit()? {
                true => self.codes(),
                // the member should be longer
                false => Err(Error::Short),
            },
            257 => self.program(),
            258 if self.len == 0 => Ok(()),
            258 => self.copy(self.old[0], self.len),
            259..=262 => {
                let (len, bits) = long(self.again.read(b)? as usize);
                self.len = len + 2 + b.get(bits)? as usize;
                let far = self.used(k - 259);
                self.copy(far, self.len)
            }
            263..=270 => {
                let bits = [2, 2, 3, 4, 5, 6, 6, 6][k - 263];
                let far = [0, 4, 8, 16, 32, 64, 128, 192][k - 263] + 1 + b.get(bits)? as usize;
                self.fresh(far, 2)
            }
            _ => {
                let (len, bits) = long(k - 271);
                let mut len = len + 3 + b.get(bits)? as usize;
                let n = self.far.read(b)? as usize;
                let (from, bits) = distance(n);
                let mut far = from + 1;
                if n > 9 {
                    far += (b.get(bits - 4)? as usize) << 4;
                    if self.low_last.1 > 0 {
                        self.low_last.1 -= 1;
                    } else {
                        match self.low.read(b)? as usize {
                            16 => self.low_last.1 = 15,
                            low => self.low_last.0 = low,
                        }
                    }
                    far += self.low_last.0;
                } else {
                    far += b.get(bits)? as usize;
                }
                len += (far >= 0x2000) as usize + (far >= 0x40000) as usize;
                self.fresh(far, len)
            }
        }
    }
    fn step_five(&mut self, k: usize) -> Res<()> {
        let b = &mut self.b;
        let long = |b: &mut Bits, n: usize| -> Res<usize> {
            Ok(match n as u32 / 4 {
                0 | 1 => 2 + n,
                bits => 2 + ((4 | n & 3) << (bits - 1)) + b.get(bits - 1)? as usize,
            })
        };
        match k {
            256 => {
                let mut number = || -> Res<u64> {
                    let n = b.get(2)? + 1;
                    (0..n).try_fold(0, |v, i| Ok(v | (b.get(8)? as u64) << (8 * i)))
                };
                let (at, len) = (number()?, number()? as usize);
                let kind = match b.get(3)? {
                    0 => Kind::Delta(b.get(5)? as usize + 1),
                    _ => Kind::Other,
                };
                self.filter(at, len, kind)
            }
            257 if self.len == 0 => Ok(()),
            257 => self.copy(self.old[0], self.len),
            258..=261 => {
                let n = self.again.read(b)? as usize;
                self.len = long(b, n)?;
                let far = self.used(k - 258);
                self.copy(far, self.len)
            }
            _ => {
                let mut len = long(b, k - 262)?;
                let n = self.far.read(b)? as usize;
                let mut far = 1;
                if n < 4 {
                    far += n;
                } else {
                    let bits = n as u32 / 2 - 1;
                    far += (2 | n & 1) << bits;
                    if bits >= 4 {
                        far += (b.long(bits - 4)? as usize) << 4;
                        far += self.low.read(b)? as usize;
                    } else {
                        far += b.get(bits)? as usize;
                    }
                }
                len += (far > 0x100) as usize + (far > 0x2000) as usize + (far > 0x40000) as usize;
                self.fresh(far, len)
            }
        }
    }
    fn filter(&mut self, ahead: u64, len: usize, kind: Kind) -> Res<()> {
        let at = self.made + ahead;
        if len > 4 << 20 || self.filters.len() >= 1024 || self.filters.last().is_some_and(|f| f.at > at) {
            return Err(BAD);
        }
        if len > 0 {
            self.filters.push(Filter { at, len, kind });
            self.mixed = true;
        }
        Ok(())
    }
    /// Version 4 brings its filters as programs for a machine that was made for them. There are only a few, told by their sums.
    fn program(&mut self) -> Res<()> {
        let b = &mut self.b;
        let first = b.get(8)?;
        let len = match first & 7 {
            6 => b.get(8)? + 7,
            7 => b.get(16)?,
            n => n + 1,
        };
        let mut code: Vec<u8> = room::zeros(len as usize)?;
        for c in &mut code {
            *c = b.get(8)? as u8;
        }
        // the numbers in it have 4, 8, 16 or 32 bits
        let end = code.len() as u64;
        let mut b = Bits::new(In::of(&code)?);
        fn number(b: &mut Bits) -> Res<u32> {
            match b.get(2)? {
                0 => b.get(4),
                1 => match b.get(4)? {
                    0 => Ok(0xFFFF_FF00 | b.get(8)?),
                    high => Ok(high << 4 | b.get(4)?),
                },
                2 => b.get(16),
                _ => b.long(32),
            }
        }
        if first & 0x80 != 0 {
            self.program = match number(&mut b)? as usize {
                0 => {
                    self.programs.clear();
                    0
                }
                n => n - 1,
            };
        }
        let new = self.program == self.programs.len();
        if self.program > self.programs.len() || self.program > 1024 {
            return Err(BAD);
        }
        let mut at = number(&mut b)? as u64;
        if first & 0x40 != 0 {
            at += 258;
        }
        let mut len = if new { 0 } else { self.programs[self.program].1 };
        if first & 0x20 != 0 {
            len = number(&mut b)? as usize;
        }
        let mut registers = [0; 7];
        if first & 0x10 != 0 {
            let set = b.get(7)?;
            for (i, r) in registers.iter_mut().enumerate() {
                if set >> i & 1 != 0 {
                    *r = number(&mut b)?;
                }
            }
        }
        if new {
            let n = number(&mut b)? as u64;
            if n == 0 || n > end {
                return Err(BAD);
            }
            let mut program = Vec::new();
            for _ in 0..n {
                program.push(b.get(8)? as u8);
            }
            let kind = match (n, crc32(0, &program)) {
                (29, 0x0E06_077D) => Kind::Delta(0),
                (216, 0xBC85_E701) => Kind::Sound(0),
                _ => Kind::Other,
            };
            self.programs.push((kind, len));
        }
        self.programs[self.program].1 = len;
        let n = registers[0] as usize;
        let kind = match self.programs[self.program].0 {
            Kind::Delta(_) if (1..=1024).contains(&n) => Kind::Delta(n),
            Kind::Sound(_) if (1..=128).contains(&n) => Kind::Sound(n),
            _ => Kind::Other,
        };
        self.filter(at, len, kind)
    }
}
fn delta(b: &[u8], n: usize) -> Res<Vec<u8>> {
    let mut out = room::zeros(b.len())?;
    let mut from = b.iter();
    for k in 0..n {
        let mut last = 0u8;
        for (o, d) in out.iter_mut().skip(k).step_by(n).zip(&mut from) {
            last = last.wrapping_sub(*d);
            *o = last;
        }
    }
    Ok(out)
}
fn sound(b: &[u8], n: usize) -> Res<Vec<u8>> {
    let mut out = room::zeros(b.len())?;
    let mut from = 0;
    for k in 0..n {
        // the last value and its step, the steps before, how much each counts, and how well other numbers would have done
        let (mut last, mut step, mut steps, mut weights, mut sums) = (0i32, 0i32, [0i32; 3], [0i32; 3], [0u32; 7]);
        for (i, o) in out.iter_mut().skip(k).step_by(n).enumerate() {
            steps = [step, step - steps[0], steps[1]];
            let guess: i32 = 8 * last + weights.iter().zip(&steps).map(|(w, s)| w * s).sum::<i32>();
            let d = b[from];
            from += 1;
            let v = (guess >> 3 & 0xFF).wrapping_sub(d as i32) & 0xFF;
            *o = v as u8;
            step = (v - last) as i8 as i32;
            last = v;
            let d = (d as i8 as i32) << 3;
            sums[0] += d.unsigned_abs();
            for (j, s) in steps.iter().enumerate() {
                sums[2 * j + 1] += (d - s).unsigned_abs();
                sums[2 * j + 2] += (d + s).unsigned_abs();
            }
            if i % 32 == 0 {
                let best = (0..7).fold(0, |m, j| if sums[j] < sums[m] { j } else { m });
                sums = [0; 7];
                if best > 0 {
                    let w = &mut weights[(best - 1) / 2];
                    match best % 2 {
                        1 if *w >= -16 => *w -= 1,
                        0 if *w < 16 => *w += 1,
                        _ => {}
                    }
                }
            }
        }
    }
    Ok(out)
}
impl Unpack for Rar<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        loop {
            let (ready, at) = &mut self.ready;
            if *at < ready.len() {
                let n = out.len().min(ready.len() - *at);
                out[..n].copy_from_slice(&ready[*at..*at + n]);
                *at += n;
                return Ok(n);
            }
            self.ring.reach(16 << 10)?;
            let have = self.ring.fresh();
            let next = self.filters.first().map(|f| (f.at, f.len));
            let free = next.map_or(u64::MAX, |f| f.0.saturating_sub(self.given)).min(have as u64) as usize;
            let want = out.len().min(self.ring.room() + have);
            // a filter may still come for what is there, but only for what lies behind it
            let end = self.now >= self.parts.len();
            if free >= want || free > 0 && (end || next.is_some_and(|f| f.0 == self.given + free as u64)) {
                let n = free.min(out.len());
                let n = self.ring.take(&mut out[..n]);
                self.given += n as u64;
                return Ok(n);
            }
            if let Some((_, len)) = next.filter(|f| f.0 == self.given && have >= f.1) {
                let mut b = room::zeros(len)?;
                self.ring.take(&mut b);
                while self.filters.first().is_some_and(|f| f.at == self.given && f.len == len) {
                    b = match self.filters.remove(0).kind {
                        Kind::Delta(n) => delta(&b, n)?,
                        Kind::Sound(n) => sound(&b, n)?,
                        Kind::Other => return Err(RARE),
                    };
                }
                self.given += len as u64;
                self.ready = (b, 0);
                continue;
            }
            if end {
                return if next.is_some() { Err(BAD) } else { Ok(0) };
            }
            // as much as goes in before somebody has to take it
            let most = have + 4096;
            while self.ring.fresh() < most {
                if self.ring.copying() {
                    self.ring.go(usize::MAX);
                    if self.ring.copying() {
                        break;
                    }
                } else if self.left == 0 {
                    if !self.next()? {
                        break;
                    }
                } else if self.ring.room() == 0 {
                    break;
                } else {
                    self.step()?;
                }
            }
            if self.ring.fresh() == have && self.now < self.parts.len() {
                // a filter that is longer than the window
                return Err(BAD);
            }
        }
    }
    fn expect(&mut self, n: u64) -> Res<()> {
        self.ring.expect(n)
    }
    fn kept(&self) -> u64 {
        if self.mixed {
            0
        } else {
            self.ring.kept()
        }
    }
    fn again(&self, back: u64, out: &mut [u8]) -> usize {
        self.ring.again(back, out)
    }
}
