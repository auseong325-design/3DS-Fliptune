// SPDX-License-Identifier: MIT
//! PNG files, one picture or several that follow each other (APNG: every browser shows it moving).
use ft_base::crc32;

/// Bits, lowest first, as DEFLATE wants them
struct Bits {
    out: Vec<u8>,
    hold: u32,
    n: u32,
}
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.hold |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.hold as u8);
            self.hold >>= 8;
            self.n -= 8;
        }
    }
    /// A letter or length in the fixed code of DEFLATE
    fn symbol(&mut self, s: u32) {
        let (code, n) = match s {
            0..=143 => (0x30 + s, 8),
            144..=255 => (0x190 + s - 144, 9),
            256..=279 => (s - 256, 7),
            _ => (0xC0 + s - 280, 8),
        };
        self.put(code.reverse_bits() >> (32 - n), n);
    }
}
/// The largest base that is not above `v`, its number, and how many bits the rest has. `per`: codes for each number of bits.
fn step(v: u32, per: u32, least: u32) -> (u32, u32, u32) {
    let v = v - least;
    if v < 2 * per {
        return (v, 0, 0);
    }
    let extra = v.ilog2() - per.ilog2();
    (extra * per + (v >> extra), v & ((1 << extra) - 1), extra)
}
/// zlib with one block and the fixed code: simple, and small enough for flat pictures
fn squeeze(d: &[u8]) -> Vec<u8> {
    let mut b = Bits { out: vec![0x78, 0x01], hold: 0, n: 0 };
    b.put(0b011, 3);
    let mut seen = vec![usize::MAX; 1 << 15];
    let mut i = 0;
    while i < d.len() {
        let mut len = 0;
        if i + 4 <= d.len() {
            let key = u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]).wrapping_mul(0x9E37_79B1) >> 17;
            let j = std::mem::replace(&mut seen[key as usize], i);
            if j != usize::MAX && i - j <= 32768 {
                len = d[i..].iter().take(258).zip(&d[j..]).take_while(|(a, b)| a == b).count();
            }
            if len >= 4 {
                let (code, rest, bits) = if len == 258 { (28, 0, 0) } else { step(len as u32, 4, 3) };
                b.symbol(257 + code);
                b.put(rest, bits);
                let (code, rest, bits) = step((i - j) as u32, 2, 1);
                b.put(code.reverse_bits() >> 27, 5);
                b.put(rest, bits);
                i += len;
                continue;
            }
        }
        b.symbol(d[i] as u32);
        i += 1;
    }
    b.symbol(256);
    b.put(0, 7);
    let (mut s1, mut s2) = (1u32, 0u32);
    for v in d {
        s1 = (s1 + *v as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    b.out.extend_from_slice(&(s2 << 16 | s1).to_be_bytes());
    b.out
}
fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[&[u8]]) {
    let at = out.len();
    let len: usize = data.iter().map(|d| d.len()).sum();
    out.extend_from_slice(&(len as u32).to_be_bytes());
    out.extend_from_slice(name);
    data.iter().for_each(|d| out.extend_from_slice(d));
    let sum = crc32(0, &out[at + 4..]);
    out.extend_from_slice(&sum.to_be_bytes());
}
/// `frames`: red, green, blue, all of the same size; each is shown for `ms`.
pub fn file(w: usize, h: usize, frames: &[&[u8]], ms: u16) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let size = [(w as u32).to_be_bytes(), (h as u32).to_be_bytes()].concat();
    chunk(&mut out, b"IHDR", &[&size, &[8, 2, 0, 0, 0]]);
    if frames.len() > 1 {
        chunk(&mut out, b"acTL", &[&(frames.len() as u32).to_be_bytes(), &[0; 4]]);
    }
    let mut n = 0u32;
    for (i, rgb) in frames.iter().enumerate() {
        // each row as the difference to the one above: ramps and grain get small
        let row = 3 * w;
        let mut raw = Vec::with_capacity((row + 1) * h);
        for y in 0..h {
            raw.push(2);
            raw.extend((0..row).map(|x| {
                let up = if y > 0 { rgb[(y - 1) * row + x] } else { 0 };
                rgb[y * row + x].wrapping_sub(up)
            }));
        }
        let data = squeeze(&raw);
        if frames.len() > 1 {
            let time = [ms.to_be_bytes(), 1000u16.to_be_bytes()].concat();
            chunk(&mut out, b"fcTL", &[&n.to_be_bytes(), &size, &[0; 8], &time, &[0, 0]]);
            n += 1;
        }
        if i == 0 {
            chunk(&mut out, b"IDAT", &[&data]);
        } else {
            chunk(&mut out, b"fdAT", &[&n.to_be_bytes(), &data]);
            n += 1;
        }
    }
    chunk(&mut out, b"IEND", &[]);
    out
}
