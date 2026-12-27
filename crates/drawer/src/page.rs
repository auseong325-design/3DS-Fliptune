// SPDX-License-Identifier: MIT
//! BGR555 pages. Bit 15 marks opaque paint. Layers are consecutive planes.
//! Trail bytes are preserved verbatim for the drawing tool.
use super::*;
use ft_base::{crc32, Rd};
const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
const TRAIL: usize = 256 * 1024;
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub w: usize,
    pub h: usize,
    pub flat: Vec<u16>,
    pub layers: Vec<u16>,
    pub thumb: Vec<u16>,
    pub active: u8,
    pub paper: u8,
    pub mark: u8,
    pub trail: Vec<u8>,
}
fn area(w: usize, h: usize) -> Res<usize> {
    if w == 0 || h == 0 || w > 1024 || h > 1024 || w * h > 512 * 384 {
        return Err(BAD);
    }
    Ok(w * h)
}
fn chunk(put: &mut Output<'_>, tag: &[u8; 4], data: &[u8]) -> Res<()> {
    let mut b = Vec::new();
    b.try_reserve_exact(data.len() + 12).map_err(|_| Error::NoMemory)?;
    b.extend((data.len() as u32).to_be_bytes());
    b.extend(tag);
    b.extend(data);
    b.extend(crc32(0, &b[4..]).to_be_bytes());
    put(&b)
}
type Output<'a> = dyn FnMut(&[u8]) -> Res<()> + 'a;
/// Bits of DEFLATE, the lowest first
#[derive(Clone, Copy, Default)]
struct Bits {
    acc: u32,
    have: u32,
}
impl Bits {
    fn put(&mut self, out: &mut Vec<u8>, v: u32, n: u32) {
        self.acc |= v << self.have;
        self.have += n;
        while self.have >= 8 {
            out.push(self.acc as u8);
            self.acc >>= 8;
            self.have -= 8;
        }
    }
    /// The codes of the fixed table begin with their highest bit.
    fn code(&mut self, out: &mut Vec<u8>, v: u32, n: u32) {
        self.put(out, v.reverse_bits() >> (32 - n), n);
    }
    fn symbol(&mut self, out: &mut Vec<u8>, s: u32) {
        match s {
            0..144 => self.code(out, 0x30 + s, 8),
            144..256 => self.code(out, 0x190 + s - 144, 9),
            256..280 => self.code(out, s - 256, 7),
            _ => self.code(out, 0xc0 + s - 280, 8),
        }
    }
    /// `n` bytes (3 to 258) as they lie `back` (1 to 4) bytes before
    fn again(&mut self, out: &mut Vec<u8>, n: usize, back: usize) {
        let l = n as u32 - 3;
        match l {
            255 => self.symbol(out, 285),
            0..8 => self.symbol(out, 257 + l),
            _ => {
                let extra = l.ilog2() - 2;
                self.symbol(out, 257 + 4 * extra + (l >> extra));
                self.put(out, l & ((1 << extra) - 1), extra);
            }
        }
        self.code(out, back as u32 - 1, 5);
    }
    fn whole_byte(&mut self, out: &mut Vec<u8>) {
        if self.have > 0 {
            self.put(out, 0, 8 - self.have);
        }
    }
}
const BLOCK: usize = 8192;
/// Points of drawings repeat themselves, so every block is written as repetitions of what lies `back` bytes before, or as it is
/// where that would be longer. A plane never has to lie packed in the memory as a whole.
fn stream(put: &mut Output<'_>, tag: &[u8; 4], back: usize, mut bytes: impl ExactSizeIterator<Item = u8>) -> Res<u32> {
    let (mut a, mut b) = (1u32, 0u32);
    let mut raw = array(BLOCK + 4, 0u8)?;
    let mut block = array(BLOCK + 32, 0u8)?;
    let (mut bits, mut from) = (Bits::default(), 0);
    block.clear();
    block.extend([0x78, 1]);
    while bytes.len() > 0 {
        let n = bytes.len().min(BLOCK);
        let last = bytes.len() == n;
        // the end of the block before stands before this one
        raw.copy_within(BLOCK.., 0);
        for (to, byte) in raw[4..].iter_mut().zip(bytes.by_ref().take(n)) {
            a += byte as u32;
            if a >= 65521 {
                a -= 65521
            }
            b += a;
            if b >= 65521 {
                b -= 65521
            }
            *to = byte;
        }
        let (begin, was) = (block.len(), bits);
        bits.put(&mut block, last as u32 | 2, 3);
        let mut i = 4;
        while i < n + 4 && block.len() < begin + n {
            let room = (n + 4 - i).min(258);
            let same =
                if from + i >= 4 + back { (i..i + room).take_while(|&k| raw[k] == raw[k - back]).count() } else { 0 };
            if same >= 3 {
                bits.again(&mut block, same, back);
                i += same;
            } else {
                bits.symbol(&mut block, raw[i] as u32);
                i += 1;
            }
        }
        if i < n + 4 {
            block.truncate(begin);
            bits = was;
            bits.put(&mut block, last as u32, 3);
            bits.whole_byte(&mut block);
            block.extend((n as u16).to_le_bytes());
            block.extend((!(n as u16)).to_le_bytes());
            block.extend(&raw[4..n + 4]);
        } else {
            bits.symbol(&mut block, 256);
        }
        from += n;
        if last {
            bits.whole_byte(&mut block);
            block.extend((b << 16 | a).to_be_bytes())
        }
        // small ones go together
        if last || block.len() >= BLOCK / 2 {
            chunk(put, tag, &block)?;
            block.clear()
        }
    }
    Ok(b << 16 | a)
}
impl Page {
    pub fn thumbnail(&self) -> Res<Vec<u16>> {
        let (w, h) = (self.w, self.h);
        if self.flat.len() != area(w, h)? {
            return Err(BAD);
        }
        let sh = h.min(w * 3 / 4).max(1);
        let mut v = array(48 * 36, 0x8000)?;
        for (i, out) in v.iter_mut().enumerate() {
            let (x, y) = (i % 48, i / 48);
            let (x0, y0) = (x * w / 48, y * sh / 36);
            let (mut sum, mut n) = ([0u32; 3], 0);
            for j in y0..((y + 1) * sh / 36).max(y0 + 1) {
                for k in x0..((x + 1) * w / 48).max(x0 + 1) {
                    let c = self.flat[j * w + k];
                    for (p, t) in sum.iter_mut().enumerate() {
                        *t += if c < 32768 { 31 } else { u32::from(c >> (5 * p) & 31) }
                    }
                    n += 1
                }
            }
            for (p, t) in sum.iter().enumerate() {
                *out |= ((t / n) as u16) << (p * 5)
            }
        }
        Ok(v)
    }
    pub fn write(&self, mut put: impl FnMut(&[u8]) -> Res<()>) -> Res<()> {
        let n = area(self.w, self.h)?;
        let count = self.layers.len() / n;
        if self.flat.len() != n
            || count > 2
            || self.layers.len() != count * n
            || self.trail.len() > TRAIL
            || (count == 0 && !self.trail.is_empty())
            || self.active as usize >= count.max(1)
        {
            return Err(BAD);
        }
        let mut head = [0; 13];
        head[..4].copy_from_slice(&(self.w as u32).to_be_bytes());
        head[4..8].copy_from_slice(&(self.h as u32).to_be_bytes());
        head[8] = 8;
        head[9] = 6;
        put(MAGIC)?;
        chunk(&mut put, b"IHDR", &head)?;
        let mut thumb = array(3456, 0)?;
        for (dst, c) in thumb.as_chunks_mut::<2>().0.iter_mut().zip(self.thumbnail()?) {
            dst.copy_from_slice(&c.to_le_bytes())
        }
        chunk(&mut put, b"dsTH", &thumb)?;
        let stride = 4 * self.w + 1;
        let mut x = 0;
        let mut pixels = self.flat.iter();
        let mut rgba = [0; 4];
        let sum = stream(
            &mut put,
            b"IDAT",
            4,
            (0..stride * self.h).map(|_| {
                let pos = x;
                x += 1;
                if x == stride {
                    x = 0
                }
                if pos == 0 {
                    return 0;
                }
                let ch = (pos - 1) & 3;
                if ch == 0 {
                    let c = *pixels.next().unwrap_or(&0);
                    for (k, v) in rgba[..3].iter_mut().enumerate() {
                        let t = (c >> (5 * k) & 31) as u8;
                        *v = (t << 3) | (t >> 2)
                    }
                    rgba[3] = if c >= 32768 { 255 } else { 0 };
                }
                rgba[ch]
            }),
        )?;
        if count != 0 {
            let mut info = [1, count as u8, self.active, self.paper, self.mark, 0, 0, 0, 0, 0, 0, 0];
            info[8..].copy_from_slice(&sum.to_be_bytes());
            chunk(&mut put, b"dsPG", &info)?;
            stream(&mut put, b"dsRP", 1, self.trail.iter().copied())?;
            stream(&mut put, b"dsLA", 2, (0..self.layers.len() * 2).map(|i| self.layers[i >> 1].to_le_bytes()[i & 1]))?;
        }
        chunk(&mut put, b"IEND", &[])
    }
}
fn words(b: &[u8]) -> Res<Vec<u16>> {
    let mut out = array(b.len() / 2, 0)?;
    for (v, p) in out.iter_mut().zip(b.as_chunks::<2>().0) {
        *v = u16::from_le_bytes([p[0], p[1]])
    }
    Ok(out)
}
fn extend(buf: &mut Vec<u8>, data: &[u8]) -> Res<()> {
    buf.try_reserve(data.len()).map_err(|_| Error::NoMemory)?;
    buf.extend(data);
    Ok(())
}
pub fn read(data: &[u8]) -> Res<Page> {
    if data.len() > 1536 * 1024 {
        return Err(Error::TooBig);
    }
    let mut r = Rd::new(data.strip_prefix(MAGIC).ok_or(BAD)?);
    let mut p = Page::default();
    let (mut flat, mut layers, mut trail) = (Vec::new(), Vec::new(), Vec::new());
    let mut palette = [[255u8; 4]; 256];
    let mut kind = 0;
    let mut info = None;
    loop {
        let n = r.u32be()? as usize;
        let tag = r.array::<4>()?;
        let b = r.take(n)?;
        if r.u32be()? != crc32(crc32(0, &tag), b) {
            return Err(BAD);
        }
        match &tag {
            b"IHDR" if n == 13 && p.w == 0 => {
                let mut h = Rd::new(b);
                p.w = h.u32be()? as usize;
                p.h = h.u32be()? as usize;
                area(p.w, p.h)?;
                if b[8] != 8 || b[10..] != [0, 0, 0] {
                    return Err(Error::Unsupported("PNG depth or interlace"));
                }
                kind = b[9];
            }
            b"PLTE" => {
                for (c, rgb) in palette.iter_mut().zip(b.as_chunks::<3>().0) {
                    c[..3].copy_from_slice(rgb)
                }
            }
            b"tRNS" if kind == 3 => {
                for (c, &a) in palette.iter_mut().zip(b) {
                    c[3] = a
                }
            }
            b"dsTH" if n == 3456 => p.thumb = words(b)?,
            b"IDAT" => extend(&mut flat, b)?,
            b"dsPG" if n == 12 && b[0] == 1 && (1..=2).contains(&b[1]) => info = Some(b),
            b"dsLA" => extend(&mut layers, b)?,
            b"dsRP" => extend(&mut trail, b)?,
            b"IEND" if n == 0 => break,
            _ => {}
        }
    }
    let n = area(p.w, p.h)?;
    let channels = match kind {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => return Err(BAD),
    };
    let stride = p.w * channels + 1;
    let mut raw = ft_image::zlib(&flat, stride * p.h)?;
    if raw.len() != stride * p.h {
        return Err(BAD);
    }
    p.flat = array(n, 0)?;
    for y in 0..p.h {
        let (prev, rows) = raw.split_at_mut(y * stride);
        let row = &mut rows[..stride];
        for i in 1..stride {
            let a = if i > channels { row[i - channels] } else { 0 };
            let b = if y > 0 { prev[prev.len() - stride + i] } else { 0 };
            let c = if y > 0 && i > channels { prev[prev.len() - stride + i - channels] } else { 0 };
            let predict = match row[0] {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) >> 1) as u8,
                4 => paeth(a, b, c),
                _ => return Err(BAD),
            };
            row[i] = row[i].wrapping_add(predict);
        }
        for (x, s) in row[1..].chunks_exact(channels).enumerate() {
            let [r, g, b, a] = match kind {
                0 => [s[0], s[0], s[0], 255],
                4 => [s[0], s[0], s[0], s[1]],
                3 => palette[s[0] as usize],
                2 => [s[0], s[1], s[2], 255],
                _ => [s[0], s[1], s[2], s[3]],
            };
            if a >= 128 {
                p.flat[y * p.w + x] = 0x8000 | u16::from(r >> 3) | u16::from(g >> 3) << 5 | u16::from(b >> 3) << 10
            }
        }
    }
    drop(raw);
    if let Some(b) = info.filter(|b| flat.ends_with(&b[8..])) {
        let size = n * 2 * b[1] as usize;
        let bytes = ft_image::zlib(&layers, size)?;
        if bytes.len() != size {
            return Err(BAD);
        }
        p.layers = words(&bytes)?;
        if b[2] < b[1] {
            p.active = b[2]
        }
        p.paper = b[3];
        p.mark = b[4];
        if !trail.is_empty() {
            p.trail = ft_image::zlib(&trail, TRAIL)?
        }
    }
    Ok(p)
}
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let x = b as i16 - c as i16;
    let y = a as i16 - c as i16;
    let z = (x + y).abs();
    if x.abs() <= y.abs().min(z) {
        a
    } else if y.abs() <= z {
        b
    } else {
        c
    }
}

/// The DSi puts dsTH before image data. Read just the header and thumbnail.
pub fn preview(src: &mut dyn ft_base::Source) -> Res<Vec<u16>> {
    let mut sig = [0; 8];
    src.read_full(0, &mut sig)?;
    if sig != MAGIC {
        return Err(BAD);
    }
    let mut at = 8;
    for _ in 0..64 {
        src.read_full(at, &mut sig)?;
        let n = Rd::new(&sig).u32be()? as u64;
        let tag = &sig[4..];
        if tag == b"IDAT" || tag == b"IEND" {
            break;
        }
        if n == 3456 && tag == b"dsTH" {
            let mut bytes = array(3460, 0)?;
            src.read_full(at + 8, &mut bytes)?;
            let (pixels, sum) = bytes.split_at(3456);
            if crc32(crc32(0, tag), pixels).to_be_bytes() != sum {
                return Err(BAD);
            }
            return words(pixels);
        }
        at += 12 + n;
        if at > src.len() {
            return Err(Error::Short);
        }
    }
    Err(Error::Missing)
}
