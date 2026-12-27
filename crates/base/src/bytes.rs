// SPDX-License-Identifier: MIT
//! Numbers out of bytes and back, with the byte order written down every time: later consoles read them the other way round.
use crate::{Error, Res};
use alloc::{string::String, vec::Vec};

/// Reads through a slice. Every step is checked; a failed step moves nothing.
#[derive(Clone, Copy, Debug)]
pub struct Rd<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

macro_rules! num {
    ($le:ident, $be:ident, $t:ty, $n:literal) => {
        pub fn $le(&mut self) -> Res<$t> {
            Ok(<$t>::from_le_bytes(self.array::<$n>()?))
        }
        pub fn $be(&mut self) -> Res<$t> {
            Ok(<$t>::from_be_bytes(self.array::<$n>()?))
        }
    };
}

impl<'a> Rd<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Rd { data, at: 0 }
    }
    pub fn left(&self) -> usize {
        self.data.len() - self.at
    }
    pub fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        if n > self.left() {
            return Err(Error::Short);
        }
        let s = &self.data[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    pub fn skip(&mut self, n: usize) -> Res<()> {
        self.take(n).map(|_| ())
    }
    pub fn array<const N: usize>(&mut self) -> Res<[u8; N]> {
        let mut a = [0; N];
        a.copy_from_slice(self.take(N)?);
        Ok(a)
    }
    pub fn u8(&mut self) -> Res<u8> {
        Ok(self.array::<1>()?[0])
    }
    num!(u16le, u16be, u16, 2);
    num!(u32le, u32be, u32, 4);
    num!(u64le, u64be, u64, 8);
    num!(i16le, i16be, i16, 2);
    num!(i32le, i32be, i32, 4);
    /// A string written by `Wr::str`. Damaged letters become U+FFFD, a damaged length is an error.
    pub fn str(&mut self) -> Res<String> {
        let n = self.u32le()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

/// Builds a block of bytes, least significant byte first.
#[derive(Default, Debug)]
pub struct Wr {
    pub data: Vec<u8>,
}
impl Wr {
    pub fn new() -> Self {
        Wr { data: Vec::new() }
    }
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.data.push(v);
        self
    }
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.data.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.data.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.data.extend_from_slice(&v.to_le_bytes());
        self
    }
    pub fn i16(&mut self, v: i16) -> &mut Self {
        self.u16(v as u16)
    }
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.u32(v as u32)
    }
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.data.extend_from_slice(v);
        self
    }
    pub fn str(&mut self, s: &str) -> &mut Self {
        self.u32(s.len() as u32).bytes(s.as_bytes())
    }
}

const fn crc_table() -> [[u32; 256]; 4] {
    let mut t = [[0u32; 256]; 4];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 1;
    while n < 4 {
        let mut i = 0;
        while i < 256 {
            let c = t[n - 1][i];
            t[n][i] = t[0][(c & 0xFF) as usize] ^ (c >> 8);
            i += 1;
        }
        n += 1;
    }
    t
}
static CRC: [[u32; 256]; 4] = crc_table();

/// CRC-32 as in PNG and ZIP. `seed` is 0, or the result so far when the data comes in pieces.
pub fn crc32(seed: u32, data: &[u8]) -> u32 {
    let mut c = !seed;
    let mut it = data.chunks_exact(4);
    for q in &mut it {
        c ^= u32::from_le_bytes([q[0], q[1], q[2], q[3]]);
        c = CRC[3][(c & 0xFF) as usize]
            ^ CRC[2][(c >> 8 & 0xFF) as usize]
            ^ CRC[1][(c >> 16 & 0xFF) as usize]
            ^ CRC[0][(c >> 24) as usize];
    }
    for &b in it.remainder() {
        c = CRC[0][((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc() {
        assert_eq!(crc32(0, b"123456789"), 0xCBF4_3926);
        let d: Vec<u8> = (0..1000u32).map(|i| (i * 7 + i / 13) as u8).collect();
        for cut in [0, 1, 3, 4, 5, 500, 999, 1000] {
            assert_eq!(crc32(crc32(0, &d[..cut]), &d[cut..]), crc32(0, &d));
        }
    }
    #[test]
    fn numbers_come_back() {
        let mut w = Wr::new();
        w.u8(1).u16(0x0203).u32(0x0405_0607).u64(0x0809_0A0B_0C0D_0E0F).i16(-2).i32(-3).str("봄");
        let mut r = Rd::new(&w.data);
        assert_eq!((r.u8(), r.u16le(), r.u32le()), (Ok(1), Ok(0x0203), Ok(0x0405_0607)));
        assert_eq!((r.u64le(), r.i16le(), r.i32le()), (Ok(0x0809_0A0B_0C0D_0E0F), Ok(-2), Ok(-3)));
        assert_eq!(r.str().unwrap(), "봄");
        assert_eq!((r.left(), r.u8()), (0, Err(Error::Short)));
        assert_eq!(Rd::new(&[1, 2, 3, 4]).u32be(), Ok(0x0102_0304));
    }
    #[test]
    fn a_false_length_does_no_harm() {
        let mut w = Wr::new();
        w.u32(u32::MAX).u8(0);
        assert_eq!(Rd::new(&w.data).str(), Err(Error::Short));
    }
}
