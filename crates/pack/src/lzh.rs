// SPDX-License-Identifier: MIT
//! LHA, in which many old collections of Japanese computer music are kept: `-lh4-` to `-lh7-`, and `-lh0-`, which is not
//! packed.
use crate::archive::{le, Archive, Block, How, Look};
use crate::bits::{Bits, Huff};
use crate::ring::Ring;
use crate::{In, Unpack};
use alloc::vec::Vec;
use ft_base::{room, Error, Res};

const BAD: Error = Error::Bad("LHA");

pub(crate) fn read(a: &mut Archive, w: &mut Look) -> Res<()> {
    let mut at = 0;
    while at + 22 < w.len() {
        let b = w.peek(at, 27)?;
        if b.len() < 22 || b[0] == 0 && b[20] != 2 {
            break;
        }
        if b[2] != b'-' || b[6] != b'-' {
            return if at == 0 { Err(BAD) } else { Ok(()) };
        }
        let (kind, method, level) = ([b[3], b[4]], b[5], b[20]);
        let (mut packed, size) = (le(&b[7..11]), le(&b[11..15]));
        let (mut name, mut folder): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        // where the first of the further heads is, and the length it says it has
        let (mut next, mut more, end) = match level {
            0 | 1 => {
                let (head, n) = (b[0] as u64 + 2, b[21] as usize);
                name = room::zeros(n)?;
                w.copy(at + 22, &mut name)?;
                match level {
                    0 => (0, 0, at + head),
                    _ => (at + head, le(w.get(at + head - 2, 2)?), 0),
                }
            }
            2 => (at + 26, le(&b[24..26]), at + le(&b[..2])),
            _ => return Err(Error::Unsupported(ft_base::why::RARE)),
        };
        for _ in 0..64 {
            if more < 3 {
                break;
            }
            let n = more.min(1024) as usize;
            let h = w.get(next, n)?;
            let text = &h[1..n - 2];
            match h[0] {
                1 => name = text.to_vec(),
                2 => folder = text.to_vec(),
                _ => {}
            }
            let long = more;
            (more, next) = (le(w.get(next + long - 2, 2)?), next + long);
            if level == 1 {
                packed = packed.checked_sub(long).ok_or(BAD)?;
            }
        }
        let from = if level == 1 { next } else { end };
        if from <= at || from.checked_add(packed).is_none_or(|e| e > w.len()) {
            return Err(Error::Short);
        }
        at = from + packed;
        if !folder.is_empty() {
            folder.iter_mut().filter(|c| **c == 0xFF).for_each(|c| *c = b'/');
            if folder.last() != Some(&b'/') {
                folder.push(b'/');
            }
            folder.append(&mut name);
            name = folder;
        }
        let how = match (&kind, method) {
            (b"lh", b'd') => continue,
            (b"lh", b'0') => How::Stored { at: from },
            (b"lh", b'4'..=b'7') => {
                let block = a.block(Block::Lzh { at: from, len: packed, size, method: method - b'0' })?;
                How::Block { block, skip: 0 }
            }
            _ => How::No(ft_base::why::RARE),
        };
        a.add(name, size, how)?;
    }
    Ok(())
}

/// A code, or one symbol that needs no bits
#[derive(Default)]
struct Code(Huff, Option<u16>);
impl Code {
    fn read(&self, b: &mut Bits) -> Res<u16> {
        self.1.map_or_else(|| self.0.read(b), Ok)
    }
}
pub(crate) struct Lzh<'a> {
    b: Bits<'a>,
    ring: Ring,
    symbols: Code,
    places: Code,
    /// Kinds of distances, and bits of the number of them
    kinds: usize,
    wide: u32,
    /// Symbols until the next codes come, bytes until the end
    block: u32,
    left: u64,
}
impl<'a> Lzh<'a> {
    pub fn new(input: In<'a>, method: u8, size: u64) -> Res<Self> {
        let (window, kinds, wide) = match method {
            4 => (12, 14, 4),
            5 => (13, 14, 4),
            6 => (15, 16, 5),
            _ => (16, 17, 5),
        };
        let mut ring = Ring::new(1 << window);
        ring.expect(1 << window)?;
        // before the first byte there are blanks
        for _ in 0..1 << window {
            ring.push(b' ');
        }
        let mut drop = [0; 256];
        while ring.take(&mut drop) > 0 {}
        let (symbols, places) = Default::default();
        Ok(Lzh { b: Bits::new(input), ring, symbols, places, kinds, wide, block: 0, left: size })
    }
    /// The lengths of a small code. Behind the third of the code for lengths there may be a gap.
    fn small(&mut self, most: usize, wide: u32, gap: bool) -> Res<Code> {
        let b = &mut self.b;
        let n = b.get(wide)? as usize;
        if n == 0 {
            return Ok(Code(Huff::default(), Some(b.get(wide)? as u16)));
        }
        if n > most {
            return Err(BAD);
        }
        let (mut lengths, mut i) = ([0; 32], 0);
        while i < n {
            let mut len = b.get(3)? as u8;
            while len >= 7 && b.bit()? {
                len += 1;
                if len > 16 {
                    return Err(BAD);
                }
            }
            lengths[i] = len;
            i += 1;
            if gap && i == 3 {
                i += b.get(2)? as usize;
            }
        }
        Ok(Code(Huff::new(&lengths[..most], false)?, None))
    }
    fn codes(&mut self) -> Res<()> {
        self.block = match self.b.get(16)? {
            0 => 65_536,
            n => n,
        };
        let short = self.small(19, 5, true)?;
        let n = self.b.get(9)? as usize;
        self.symbols = if n == 0 {
            Code(Huff::default(), Some(self.b.get(9)? as u16))
        } else {
            let (mut lengths, mut i) = ([0; 510], 0);
            while i < n {
                let zeros = match short.read(&mut self.b)? {
                    0 => 1,
                    1 => self.b.get(4)? as usize + 3,
                    2 => self.b.get(9)? as usize + 20,
                    k => {
                        *lengths.get_mut(i).ok_or(BAD)? = k as u8 - 2;
                        i += 1;
                        continue;
                    }
                };
                i += zeros;
            }
            Code(Huff::new(&lengths, false)?, None)
        };
        self.places = self.small(self.kinds, self.wide, false)?;
        Ok(())
    }
}
impl Unpack for Lzh<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        while self.ring.fresh() < out.len() {
            if self.ring.copying() {
                self.ring.go(usize::MAX);
                if self.ring.copying() {
                    break;
                }
                continue;
            }
            if self.left == 0 || self.ring.room() == 0 {
                break;
            }
            if self.block == 0 {
                self.codes()?;
            }
            self.block -= 1;
            let c = self.symbols.read(&mut self.b)? as usize;
            if c < 256 {
                self.ring.push(c as u8);
                self.left -= 1;
                continue;
            }
            let len = (c as u64 - 253).min(self.left);
            let far = match self.places.read(&mut self.b)? as u32 {
                0 => 0,
                k @ 1..=17 => (1 << (k - 1)) + self.b.get(k - 1)?,
                _ => return Err(BAD),
            };
            self.ring.copy(far as usize + 1, len as usize)?;
            self.left -= len;
        }
        Ok(self.ring.take(out))
    }
}
