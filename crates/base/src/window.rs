// SPDX-License-Identifier: MIT
//! A look into a file through a piece of memory: small, scattered reads become a few large ones.
use crate::{Error, Res, Source};
use alloc::vec::Vec;

pub struct Window<S: Source> {
    pub src: S,
    buf: Vec<u8>,
    size: usize,
    at: u64,
    have: usize,
}
/// The memory of a window and what is in it
#[derive(Default)]
pub struct Pane(Vec<u8>, u64, usize);

impl<S: Source> Window<S> {
    /// `size` is the most one `get` may ask for, and how much is read at a time. Memory is taken with the first read.
    pub fn new(src: S, size: usize) -> Self {
        Window { src, buf: Vec::new(), size, at: 0, have: 0 }
    }
    pub fn len(&self) -> u64 {
        self.src.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Goes on with another memory of the same file. Two that read at two places would else take it from each other all the time.
    pub fn exchange(&mut self, other: &mut Pane) {
        core::mem::swap(&mut self.buf, &mut other.0);
        core::mem::swap(&mut self.at, &mut other.1);
        core::mem::swap(&mut self.have, &mut other.2);
    }
    /// Up to `n` bytes at `at`. Fewer only at the end of the file. `n` above `size` is an error.
    pub fn peek(&mut self, at: u64, n: usize) -> Res<&[u8]> {
        if n > self.size {
            return Err(Error::TooBig);
        }
        if n == 0 {
            return Ok(&[]);
        }
        let inside = at >= self.at && at <= self.at + self.have as u64;
        let kept = if inside { (self.at + self.have as u64 - at) as usize } else { 0 };
        if kept < n && !(inside && self.at + self.have as u64 >= self.src.len()) {
            if self.buf.is_empty() {
                self.buf.try_reserve_exact(self.size).map_err(|_| Error::NoMemory)?;
                self.buf.resize(self.size, 0);
            }
            if kept > 0 {
                let from = (at - self.at) as usize;
                self.buf.copy_within(from..from + kept, 0);
            }
            self.at = at;
            self.have = kept;
            while self.have < self.size && self.at + (self.have as u64) < self.src.len() {
                let to = self.at + self.have as u64;
                match self.src.read_at(to, &mut self.buf[self.have..]) {
                    Ok(0) => break,
                    Ok(k) => self.have += k,
                    // what was read before still counts, if it is enough
                    Err(_) if self.have >= n => break,
                    Err(e) => return Err(e),
                }
            }
        }
        let from = (at - self.at) as usize;
        Ok(&self.buf[from.min(self.have)..(from + n).min(self.have)])
    }
    /// Exactly `n` bytes at `at`, or `Error::Short`.
    pub fn get(&mut self, at: u64, n: usize) -> Res<&[u8]> {
        let s = self.peek(at, n)?;
        if s.len() < n {
            Err(Error::Short)
        } else {
            Ok(s)
        }
    }
    /// Any number of bytes, copied. Large pieces go past the window.
    pub fn copy(&mut self, at: u64, out: &mut [u8]) -> Res<()> {
        if out.len() <= self.size {
            let s = self.get(at, out.len())?;
            out.copy_from_slice(s);
            return Ok(());
        }
        self.src.read_full(at, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;
    /// Gives a few bytes at a time and counts the calls.
    struct Slow(Vec<u8>, usize);
    impl Source for Slow {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
            self.1 += 1;
            let k = buf.len().min(97);
            (&self.0[..]).read_at(at, &mut buf[..k])
        }
    }
    #[test]
    fn anywhere_at_any_size() {
        let d: Vec<u8> = (0..5000u32).map(|i| (i * 31 >> 3) as u8).collect();
        let mut w = Window::new(Slow(d.clone(), 0), 256);
        let mut r = Rng::new(5);
        for _ in 0..20_000 {
            let (at, n) = (r.below(5300) as usize, r.below(257) as usize);
            let want = &d[at.min(5000)..(at + n).min(5000)];
            assert_eq!(w.peek(at as u64, n).unwrap(), want);
            assert_eq!(w.get(at as u64, n).is_ok(), at + n <= 5000 || n == 0);
        }
        assert_eq!(w.peek(0, 257), Err(Error::TooBig));
        let mut big = vec![0; 3000];
        w.copy(1000, &mut big).unwrap();
        assert_eq!(big, d[1000..4000]);
        assert_eq!(w.copy(3000, &mut big), Err(Error::Short));
    }
    #[test]
    fn walking_through_reads_every_byte_once() {
        let mut w = Window::new(Slow(vec![7; 10_000], 0), 970);
        for i in 0..1000 {
            w.get(i * 10, 10).unwrap();
        }
        assert!(w.src.1 < 125, "{}", w.src.1);
    }
}
