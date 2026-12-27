// SPDX-License-Identifier: MIT
//! Unpacks what images of discs and archives are packed with. Everything is given piece by piece and in order, with no more
//! memory than the window that the format asks for. Nothing here knows what the bytes mean.
//!
//! Written from the public descriptions: LZMA (the SDK is in the public domain), Zstandard (RFC 8878).
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, vec::Vec};
use ft_base::{room, Error, Res, Source};

pub mod archive;
pub mod bits;
mod bzip2;
mod lzh;
pub mod lzma;
mod rar;
pub mod ring;
mod seven;
pub mod zstd;

/// Something packed, from its beginning to its end
pub trait Unpack: Send {
    /// The next bytes, at least one. 0 only at the end.
    fn read(&mut self, out: &mut [u8]) -> Res<usize>;
    /// All of `out`, or `Error::Short`
    fn fill(&mut self, mut out: &mut [u8]) -> Res<()> {
        while !out.is_empty() {
            match self.read(out)? {
                0 => return Err(Error::Short),
                n => out = &mut out[n..],
            }
        }
        Ok(())
    }
    /// So many more bytes are going to be read. Takes the memory for them now or says that there is none, for later it would be
    /// in the middle of a song.
    fn expect(&mut self, _n: u64) -> Res<()> {
        Ok(())
    }
    /// So many of the bytes that were given last are still in the window.
    fn kept(&self) -> u64 {
        0
    }
    /// Gives some of them once more, from the one that is so far back on; `back` is not more than `kept`.
    fn again(&self, _back: u64, _out: &mut [u8]) -> usize {
        0
    }
}

/// Reads a piece of a file from its first byte to its last.
pub struct In<'a> {
    src: Box<dyn Source + 'a>,
    /// Of the next byte that is not in `buf`, and of the end
    at: u64,
    end: u64,
    buf: Vec<u8>,
    p: usize,
    n: usize,
    /// Zeros given behind the end: whoever reads bits looks a little ahead.
    over: u8,
}
const READ: usize = 8 << 10;
impl<'a> In<'a> {
    pub fn new(src: Box<dyn Source + 'a>, at: u64, len: u64) -> Res<Self> {
        let end = at.checked_add(len).filter(|&e| e <= src.len()).ok_or(Error::Short)?;
        Ok(In { src, at, end, buf: room::zeros(len.clamp(1, READ as u64) as usize)?, p: 0, n: 0, over: 0 })
    }
    pub fn of(data: &'a [u8]) -> Res<Self> {
        In::new(Box::new(data), 0, data.len() as u64)
    }
    #[inline(always)]
    pub fn byte(&mut self) -> Res<u8> {
        if self.p == self.n {
            self.more()?;
        }
        let b = self.buf[self.p];
        self.p += 1;
        Ok(b)
    }
    #[inline(never)]
    fn more(&mut self) -> Res<()> {
        let n = (self.end - self.at).min(self.buf.len() as u64) as usize;
        (self.p, self.n) = (0, 0);
        if n == 0 {
            self.over += 1;
            if self.over > 8 {
                return Err(Error::Short);
            }
            self.buf[0] = 0;
            self.n = 1;
            return Ok(());
        }
        self.src.read_full(self.at, &mut self.buf[..n])?;
        self.at += n as u64;
        self.n = n;
        Ok(())
    }
    /// Place in the file of the next byte
    pub fn place(&self) -> u64 {
        self.at + self.over as u64 - (self.n - self.p) as u64
    }
    pub fn end(&self) -> u64 {
        self.end
    }
    pub fn left(&self) -> u64 {
        self.end - self.place().min(self.end)
    }
    /// Goes on at another place of the same file, up to another end.
    pub fn go(&mut self, at: u64, len: u64) -> Res<()> {
        let end = at.checked_add(len).filter(|&e| e <= self.src.len()).ok_or(Error::Short)?;
        let from = self.at - self.n as u64;
        if self.over == 0 && (from..=self.at).contains(&at) && end >= self.at {
            self.p = (at - from) as usize;
        } else {
            (self.at, self.p, self.n) = (at, 0, 0);
        }
        (self.end, self.over) = (end, 0);
        Ok(())
    }
    /// The next bytes, at least one and at most `n`
    pub fn some(&mut self, n: usize) -> Res<&[u8]> {
        if self.p == self.n {
            self.more()?;
        }
        let from = self.p;
        self.p = self.n.min(from + n);
        Ok(&self.buf[from..self.p])
    }
    pub fn full(&mut self, out: &mut [u8]) -> Res<()> {
        for b in out {
            *b = self.byte()?;
        }
        Ok(())
    }
}

/// DEFLATE without a head, as in ZIP and gzip
pub struct Inflate<'a> {
    input: In<'a>,
    inner: ft_image::Deflate,
    done: bool,
}
impl<'a> Inflate<'a> {
    pub fn new(input: In<'a>) -> Res<Self> {
        Ok(Inflate { input, inner: ft_image::Deflate::new(true)?, done: false })
    }
}
impl Unpack for Inflate<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        while !self.done && !out.is_empty() {
            let i = &mut self.input;
            if i.p == i.n && i.at < i.end {
                i.more()?;
            }
            let (took, gave, end) = self.inner.decode(&i.buf[i.p..i.n], i.at == i.end, out)?;
            i.p += took;
            self.done = end;
            if gave > 0 {
                return Ok(gave);
            }
            if took == 0 && !end {
                return Err(Error::Short);
            }
        }
        Ok(0)
    }
}

/// What is not packed at all
pub struct Plain<'a>(pub In<'a>);
impl Unpack for Plain<'_> {
    fn read(&mut self, out: &mut [u8]) -> Res<usize> {
        let i = &mut self.0;
        if i.p == i.n && i.at < i.end {
            i.more()?;
        }
        let n = out.len().min(i.n - i.p);
        out[..n].copy_from_slice(&i.buf[i.p..i.p + n]);
        i.p += n;
        Ok(n)
    }
}

/// For the tests: `python3 tools/packed.py` has made these with the programs everybody uses.
#[cfg(test)]
pub(crate) fn all(mut u: impl Unpack, step: usize) -> Res<Vec<u8>> {
    let (mut all, mut b) = (Vec::new(), alloc::vec![0; step]);
    loop {
        match u.read(&mut b)? {
            0 => return Ok(all),
            n => all.extend_from_slice(&b[..n]),
        }
        assert!(all.len() < 64 << 20);
    }
}
