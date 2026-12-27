// SPDX-License-Identifier: MIT
//! DEFLATE with a circular history. A block header or one token is atomic.
use super::*;
#[derive(Clone)]
struct Code {
    table: [u16; 512],
    syms: [u16; 288],
    first: [u16; 16],
    count: [u16; 16],
    offset: [u16; 16],
}
impl Code {
    fn empty() -> Self {
        Self { table: [0; 512], syms: [0; 288], first: [0; 16], count: [0; 16], offset: [0; 16] }
    }
    fn build(&mut self, lens: &[u8]) -> Res<()> {
        self.table.fill(0);
        self.count.fill(0);
        for &v in lens {
            self.count[v as usize] += 1
        }
        let (mut start, mut index) = (0u32, 0);
        for n in 1..16 {
            self.offset[n] = index;
            index += self.count[n];
            self.first[n] = start as u16;
            start += self.count[n] as u32;
            if start > 1 << n {
                return Err(BAD);
            }
            start *= 2
        }
        let mut next = self.offset;
        for (s, &v) in lens.iter().enumerate() {
            let n = v as usize;
            if n == 0 {
                continue;
            }
            let j = next[n];
            next[n] += 1;
            self.syms[j as usize] = s as u16;
            if n <= 9 {
                let code = self.first[n] + (j - self.offset[n]);
                let low = code.reverse_bits() >> (16 - n);
                for k in (low as usize..512).step_by(1 << n) {
                    self.table[k] = (s as u16) << 4 | n as u16
                }
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct Stream {
    data: Vec<u8>,
    pos: usize,
    word: u32,
    bits: u32,
}
impl Stream {
    fn fill(&mut self) {
        while self.bits <= 24 && self.pos < self.data.len() {
            self.word |= (self.data[self.pos] as u32) << self.bits;
            self.bits += 8;
            self.pos += 1
        }
    }
    #[inline]
    fn take(&mut self, n: u32) -> Res<usize> {
        if self.bits < n {
            self.fill();
            if self.bits < n {
                return Err(Error::Short);
            }
        }
        let d = self.word & ((1 << n) - 1);
        self.word >>= n;
        self.bits -= n;
        Ok(d as usize)
    }
    #[inline]
    fn sym(&mut self, c: &Code) -> Res<usize> {
        if self.bits < 15 {
            self.fill()
        }
        let e = c.table[(self.word & 511) as usize];
        if e != 0 {
            self.take((e & 15) as u32)?;
            return Ok((e >> 4) as usize);
        }
        let rev = (self.word as u16).reverse_bits();
        for n in 10..16 {
            let off = (rev >> (16 - n)).wrapping_sub(c.first[n]);
            if off < c.count[n] {
                self.take(n as u32)?;
                return Ok(c.syms[(c.offset[n] + off) as usize] as usize);
            }
        }
        Err(BAD)
    }
}

pub(super) struct Inflate {
    stream: Stream,
    codes: Vec<Code>,
    window: Vec<u8>,
    written: usize,
    zlib: bool,
    header: bool,
    last: bool,
    raw: usize,
    copy: usize,
    distance: usize,
}
impl Inflate {
    pub fn new(b: &mut Budget) -> Res<Self> {
        let mut data = b.array(4096, 0)?;
        data.clear();
        Ok(Self {
            stream: Stream { data, ..Default::default() },
            codes: b.array(2, Code::empty())?,
            window: b.array(32768, 0)?,
            written: 0,
            zlib: false,
            header: true,
            last: false,
            raw: 0,
            copy: 0,
            distance: 0,
        })
    }
    pub fn room(&mut self) -> &mut Vec<u8> {
        let st = &mut self.stream;
        st.data.copy_within(st.pos.., 0);
        st.data.truncate(st.data.len() - st.pos);
        st.pos = 0;
        &mut st.data
    }
    pub fn hungry(&self) -> bool {
        self.copy == 0 && self.stream.data.len() - self.stream.pos < if self.header { 512 } else { 8 }
    }
    pub fn in_header(&self) -> bool {
        self.header
    }
    fn header(&mut self) -> Res<()> {
        let s = &mut self.stream;
        if !self.zlib {
            let a = s.take(8)?;
            let b = s.take(8)?;
            if a & 15 != 8 || a > 120 || b & 32 != 0 || !(a * 256 + b).is_multiple_of(31) {
                return Err(BAD);
            }
            self.zlib = true;
        }
        if self.last {
            return Err(Error::Short);
        }
        self.last = s.take(1)? != 0;
        self.header = false;
        let mut lens = [0; 320];
        match s.take(2)? {
            0 => {
                s.take(s.bits & 7)?;
                self.raw = s.take(16)?;
                if self.raw ^ s.take(16)? != 65535 {
                    return Err(BAD);
                }
                self.header = self.raw == 0
            }
            1 => {
                lens[..144].fill(8);
                lens[144..256].fill(9);
                lens[256..280].fill(7);
                lens[280..288].fill(8);
                self.codes[0].build(&lens[..288])?;
                self.codes[1].build(&[5; 32])?
            }
            2 => {
                let nl = s.take(5)? + 257;
                let nd = s.take(5)? + 1;
                let nc = s.take(4)? + 4;
                if nl > 286 {
                    return Err(BAD);
                }
                let mut len = [0; 19];
                for &j in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..nc] {
                    len[j] = s.take(3)? as u8
                }
                self.codes[0].build(&len)?;
                let mut pos = 0;
                while pos < nl + nd {
                    let v = s.sym(&self.codes[0])?;
                    let (n, d) = match v {
                        0..=15 => (1, v as u8),
                        16 if pos > 0 => (3 + s.take(2)?, lens[pos - 1]),
                        17 => (3 + s.take(3)?, 0),
                        18 => (11 + s.take(7)?, 0),
                        _ => return Err(BAD),
                    };
                    if pos + n > nl + nd {
                        return Err(BAD);
                    }
                    lens[pos..pos + n].fill(d);
                    pos += n;
                }
                if lens[256] == 0 {
                    return Err(BAD);
                }
                self.codes[0].build(&lens[..nl])?;
                self.codes[1].build(&lens[nl..nl + nd])?
            }
            _ => return Err(BAD),
        }
        Ok(())
    }
    pub fn next(&mut self) -> Res<Option<u8>> {
        if self.header {
            self.header()?;
            return Ok(None);
        }
        let s = &mut self.stream;
        let byte = if self.copy > 0 {
            self.copy -= 1;
            self.window[(self.written - self.distance) & 32767]
        } else if self.raw > 0 {
            self.raw -= 1;
            self.header = self.raw == 0;
            s.take(8)? as u8
        } else {
            match s.sym(&self.codes[0])? {
                n @ 0..=255 => n as u8,
                256 => {
                    self.header = true;
                    return Ok(None);
                }
                n @ 257..=285 => {
                    let l = n - 257;
                    self.copy = match l {
                        0..=7 => 3 + l,
                        28 => 258,
                        _ => {
                            let extra = (l >> 2) - 1;
                            3 + ((4 + (l & 3)) << extra) + s.take(extra as u32)?
                        }
                    };
                    let d = s.sym(&self.codes[1])?;
                    self.distance = match d {
                        0..=3 => d + 1,
                        4..=29 => {
                            let extra = (d >> 1) - 1;
                            1 + ((2 + (d & 1)) << extra) + s.take(extra as u32)?
                        }
                        _ => return Err(BAD),
                    };
                    if self.distance > self.written {
                        return Err(BAD);
                    }
                    return Ok(None);
                }
                _ => return Err(BAD),
            }
        };
        self.window[self.written & 32767] = byte;
        self.written += 1;
        Ok(Some(byte))
    }
}

/// Inflate one bounded zlib stream (including the Adler-32 trailer).
pub fn zlib(data: &[u8], limit: usize) -> Res<Vec<u8>> {
    let mut d = Inflate::new(&mut Budget(65536))?;
    let mut out = Vec::new();
    let mut input = data;
    let (mut a, mut b) = (1u32, 0u32);
    while !(d.header && d.last) {
        if d.hungry() && !input.is_empty() {
            let room = d.room();
            let n = input.len().min(4096 - room.len());
            room.extend_from_slice(&input[..n]);
            input = &input[n..];
        }
        if let Some(byte) = d.next()? {
            if out.len() == limit {
                return Err(Error::TooBig);
            }
            if out.len() == out.capacity() {
                out.try_reserve_exact((limit - out.len()).min(32768)).map_err(|_| Error::NoMemory)?
            }
            out.push(byte);
            a += byte as u32;
            if a >= 65521 {
                a -= 65521
            }
            b += a;
            if b >= 65521 {
                b -= 65521
            }
        }
    }
    let s = &mut d.stream;
    s.take(s.bits & 7)?;
    let mut sum = [0; 4];
    for v in &mut sum {
        if s.bits == 0 && s.pos == s.data.len() {
            (*v, input) = input.split_first().map(|(&x, t)| (x, t)).ok_or(Error::Short)?;
        } else {
            *v = s.take(8)? as u8
        }
    }
    if u32::from_be_bytes(sum) != (b << 16 | a) || !input.is_empty() || s.bits > 0 || s.pos != s.data.len() {
        return Err(BAD);
    }
    Ok(out)
}

/// Streaming DEFLATE for archive members and document streams.
/// The caller limits the total output, and verifies the container checksum.
pub struct Deflate(Inflate);
impl Deflate {
    pub fn new(raw: bool) -> Res<Self> {
        let mut inner = Inflate::new(&mut Budget(48 * 1024))?;
        inner.zlib = raw;
        Ok(Self(inner))
    }
    /// The same decoder once more, to go on from here a second time
    pub fn mark(&self) -> Res<Self> {
        fn copy<T: Clone>(v: &[T], room: usize) -> Res<Vec<T>> {
            let mut new = Vec::new();
            new.try_reserve_exact(room.max(v.len())).map_err(|_| Error::NoMemory)?;
            new.extend_from_slice(v);
            Ok(new)
        }
        let d = &self.0;
        let stream = Stream { data: copy(&d.stream.data, 4096)?, ..d.stream };
        let (codes, window) = (copy(&d.codes, 0)?, copy(&d.window, 0)?);
        let Inflate { written, zlib, header, last, raw, copy, distance, .. } = *d;
        Ok(Self(Inflate { stream, codes, window, written, zlib, header, last, raw, copy, distance }))
    }
    /// Another stream with a head of its own, in the same memory
    pub(super) fn again(&mut self) {
        let d = &mut self.0;
        d.stream.data.clear();
        (d.stream.pos, d.stream.word, d.stream.bits) = (0, 0, 0);
        (d.written, d.zlib, d.header, d.last) = (0, false, true, false);
        (d.raw, d.copy, d.distance) = (0, 0, 0);
    }
    /// Returns (input accepted, output written, final block complete).
    /// Pass end only if the slice reaches the end of the compressed input.
    pub fn decode(&mut self, mut data: &[u8], end: bool, out: &mut [u8]) -> Res<(usize, usize, bool)> {
        let initial = data.len();
        let mut n = 0;
        let d = &mut self.0;
        while n < out.len() && !(d.header && d.last) {
            if d.hungry() {
                let buf = d.room();
                let k = data.len().min(4096 - buf.len());
                buf.extend_from_slice(&data[..k]);
                data = &data[k..];
                if d.hungry() && !end {
                    break;
                }
            }
            if let Some(v) = d.next()? {
                out[n] = v;
                n += 1;
            }
        }
        Ok((initial - data.len(), n, d.header && d.last))
    }
}

impl Deflate {
    /// Bytes accepted in advance of the next byte boundary, excluding padding bits.
    pub fn buffered_bytes(&self) -> usize {
        let s = &self.0.stream;
        s.data.len() - s.pos + (s.bits / 8) as usize
    }
}
