// SPDX-License-Identifier: MIT
//! Photographs for the card: baseline JPEG, colours at half the size, in pieces as small as the caller wants. Two of them in one
//! file (MPO) are a picture with depth, as the console's own camera writes it.
use alloc::vec::Vec;
use ft_base::{room, Error, Res};

/// The code books of the standard (Annex K): bright and colour, each for the first number of a block and for the others
#[rustfmt::skip]
const BOOKS: [u8; 416] = [
    0, 0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6,
    7, 8, 9, 10, 11, 16, 0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125, 1, 2,
    3, 0, 4, 17, 5, 18, 33, 49, 65, 6, 19, 81, 97, 7, 34, 113, 20, 50, 129, 145, 161, 8, 35, 66,
    177, 193, 21, 82, 209, 240, 36, 51, 98, 114, 130, 9, 10, 22, 23, 24, 25, 26, 37, 38, 39, 40, 41, 42,
    52, 53, 54, 55, 56, 57, 58, 67, 68, 69, 70, 71, 72, 73, 74, 83, 84, 85, 86, 87, 88, 89, 90, 99,
    100, 101, 102, 103, 104, 105, 106, 115, 116, 117, 118, 119, 120, 121, 122, 131, 132, 133, 134, 135, 136, 137, 138, 146,
    147, 148, 149, 150, 151, 152, 153, 154, 162, 163, 164, 165, 166, 167, 168, 169, 170, 178, 179, 180, 181, 182, 183, 184,
    185, 186, 194, 195, 196, 197, 198, 199, 200, 201, 202, 210, 211, 212, 213, 214, 215, 216, 217, 218, 225, 226, 227, 228,
    229, 230, 231, 232, 233, 234, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 1, 0, 3, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 17, 0, 2,
    1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119, 0, 1, 2, 3, 17, 4, 5, 33, 49, 6,
    18, 65, 81, 7, 97, 113, 19, 34, 50, 129, 8, 20, 66, 145, 161, 177, 193, 9, 35, 51, 82, 240, 21, 98,
    114, 209, 10, 22, 36, 52, 225, 37, 241, 23, 24, 25, 26, 38, 39, 40, 41, 42, 53, 54, 55, 56, 57, 58,
    67, 68, 69, 70, 71, 72, 73, 74, 83, 84, 85, 86, 87, 88, 89, 90, 99, 100, 101, 102, 103, 104, 105, 106,
    115, 116, 117, 118, 119, 120, 121, 122, 130, 131, 132, 133, 134, 135, 136, 137, 138, 146, 147, 148, 149, 150, 151, 152,
    153, 154, 162, 163, 164, 165, 166, 167, 168, 169, 170, 178, 179, 180, 181, 182, 183, 184, 185, 186, 194, 195, 196, 197,
    198, 199, 200, 201, 202, 210, 211, 212, 213, 214, 215, 216, 217, 218, 226, 227, 228, 229, 230, 231, 232, 233, 234, 242,
    243, 244, 245, 246, 247, 248, 249, 250,
];
/// In which order the 64 numbers of a block are written
#[rustfmt::skip]
const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
/// How finely each is kept, in the order above, at the quality 88
#[rustfmt::skip]
const FINE: [[u8; 64]; 2] = [
    [4, 3, 3, 3, 3, 2, 4, 3, 3, 3, 4, 4, 4, 5, 6, 10, 6, 6, 5, 5, 6, 12, 8, 9, 7, 10, 14, 12, 15, 15, 14, 12,
     13, 14, 16, 18, 23, 19, 16, 17, 21, 17, 13, 14, 20, 27, 20, 21, 23, 25, 26, 26, 26, 15, 19, 28, 30, 28, 25, 30, 23, 25, 26, 25],
    [4, 4, 4, 6, 5, 6, 11, 6, 6, 11, 25, 16, 14, 16, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25,
     25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25],
];
/// What the quick transform leaves in each row and column
const LEFT: [f32; 8] = [1.0, 1.387_039_9, 1.306_563, 1.175_875_6, 1.0, 0.785_694_96, 0.541_196_1, 0.275_899_38];
/// Points on a side of a piece: four blocks of brightness, one each of the two colours
const PIECE: usize = 16;

pub struct Writer {
    w: usize,
    h: usize,
    out: Vec<u8>,
    /// Bits that wait for a whole byte, and how many
    bits: u32,
    n: u32,
    at: usize,
    last: [i32; 3],
    scale: [[f32; 64]; 2],
    /// Code and length for each symbol, book by book
    codes: [[(u16, u8); 256]; 4],
}
/// Arai, Agui, Nakajima (1988): eight numbers with five multiplications
fn eight(v: &mut [f32; 64], at: usize, step: usize) {
    let g = |i: usize| v[at + i * step];
    let (a, b): ([f32; 4], [f32; 4]) =
        (core::array::from_fn(|i| g(i) + g(7 - i)), core::array::from_fn(|i| g(i) - g(7 - i)));
    let (p, q, r, s) = (a[0] + a[3], a[1] + a[2], a[1] - a[2], a[0] - a[3]);
    let z = (r + s) * 0.707_106_77;
    let (c, d, e) = (b[3] + b[2], b[2] + b[1], b[1] + b[0]);
    let m = (c - e) * 0.382_683_43;
    let (c, e, d) = (c * 0.541_196_1 + m, e * 1.306_563 + m, d * 0.707_106_77);
    let (f, h) = (b[0] + d, b[0] - d);
    for (i, x) in [p + q, f + e, s + z, h - c, p - q, h + c, s - z, f - e].into_iter().enumerate() {
        v[at + i * step] = x;
    }
}
impl Writer {
    /// Sides are cut down to whole pieces of 16 points.
    pub fn new(w: usize, h: usize) -> Res<Writer> {
        let (w, h) = (w / PIECE * PIECE, h / PIECE * PIECE);
        if w == 0 || h == 0 || w > 2048 || h > 2048 {
            return Err(Error::Bad("picture"));
        }
        let mut out = Vec::new();
        out.try_reserve(w * h / 4 + 1024).map_err(|_| Error::NoMemory)?;
        out.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 16]);
        out.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        for (i, fine) in FINE.iter().enumerate() {
            out.extend_from_slice(&[0xFF, 0xDB, 0, 67, i as u8]);
            out.extend_from_slice(fine);
        }
        out.extend_from_slice(&[0xFF, 0xC0, 0, 17, 8, (h >> 8) as u8, h as u8, (w >> 8) as u8, w as u8, 3]);
        out.extend_from_slice(&[1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        let long = BOOKS.len() as u16 + 2;
        out.extend_from_slice(&[0xFF, 0xC4, (long >> 8) as u8, long as u8]);
        out.extend_from_slice(&BOOKS);
        out.extend_from_slice(&[0xFF, 0xDA, 0, 12, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 63, 0]);
        let mut scale = [[0.0; 64]; 2];
        for (s, fine) in scale.iter_mut().zip(&FINE) {
            for (&to, &q) in ZIGZAG.iter().zip(fine) {
                let to = to as usize;
                s[to] = 1.0 / (LEFT[to / 8] * LEFT[to % 8] * 8.0 * q as f32);
            }
        }
        let mut codes = [[(0, 0); 256]; 4];
        let mut rest = &BOOKS[..];
        for book in &mut codes {
            let (head, tail) = rest.split_at(17);
            let (mut code, mut k) = (0u16, 0);
            for (i, &n) in head[1..].iter().enumerate() {
                for _ in 0..n {
                    book[tail[k] as usize] = (code, i as u8 + 1);
                    (code, k) = (code + 1, k + 1);
                }
                code <<= 1;
            }
            rest = &tail[k..];
        }
        Ok(Writer { w, h, out, bits: 0, n: 0, at: 0, last: [0; 3], scale, codes })
    }
    fn put(&mut self, code: u32, long: u32) {
        self.bits = self.bits << long | code & ((1 << long) - 1);
        self.n += long;
        while self.n >= 8 {
            self.n -= 8;
            let b = (self.bits >> self.n) as u8;
            self.out.push(b);
            if b == 0xFF {
                self.out.push(0);
            }
        }
    }
    fn number(&mut self, book: usize, zeros: u8, v: i32) {
        let long = 32 - v.unsigned_abs().leading_zeros();
        let (code, n) = self.codes[book][(zeros << 4 | long as u8) as usize];
        self.put(code as u32, n as u32);
        self.put(if v < 0 { v - 1 } else { v } as u32, long);
    }
    fn block(&mut self, part: usize, v: &mut [f32; 64]) {
        (0..8).for_each(|i| eight(v, i * 8, 1));
        (0..8).for_each(|i| eight(v, i, 8));
        let kind = (part > 0) as usize;
        let all: [i32; 64] = core::array::from_fn(|i| {
            let k = ZIGZAG[i] as usize;
            ((v[k] * self.scale[kind][k] + 4096.5) as i32 - 4096).clamp(-1023, 1023)
        });
        self.number(2 * kind, 0, all[0] - self.last[part]);
        self.last[part] = all[0];
        let mut zeros = 0;
        for &v in &all[1..] {
            if v == 0 {
                zeros += 1;
                continue;
            }
            while zeros > 15 {
                let (code, n) = self.codes[2 * kind + 1][0xF0];
                self.put(code as u32, n as u32);
                zeros -= 16;
            }
            self.number(2 * kind + 1, zeros, v);
            zeros = 0;
        }
        if zeros > 0 {
            let (code, n) = self.codes[2 * kind + 1][0];
            self.put(code as u32, n as u32);
        }
    }
    /// Goes on for `pieces` of 16 x 16 points. `dots`: all of the picture as RGB565, `row` points to a row. True when it is done
    pub fn step(&mut self, dots: &[u16], row: usize, pieces: usize) -> Res<bool> {
        let wide = self.w / PIECE;
        let all = wide * (self.h / PIECE);
        for _ in 0..pieces {
            if self.at >= all {
                break;
            }
            // more than the wildest piece can need
            self.out.try_reserve(1536).map_err(|_| Error::NoMemory)?;
            let (x0, y0) = (self.at % wide * PIECE, self.at / wide * PIECE);
            let mut light = [[0.0f32; 64]; 4];
            let mut colour = [[0.0f32; 64]; 2];
            for y in 0..PIECE {
                let from = (y0 + y) * row + x0;
                let line = dots.get(from..from + PIECE).unwrap_or(&[]);
                for (x, &p) in line.iter().enumerate() {
                    let r = (p >> 11) as f32 * (255.0 / 31.0);
                    let g = (p >> 5 & 63) as f32 * (255.0 / 63.0);
                    let b = (p & 31) as f32 * (255.0 / 31.0);
                    let l = 0.299 * r + 0.587 * g + 0.114 * b;
                    light[y / 8 * 2 + x / 8][y % 8 * 8 + x % 8] = l - 128.0;
                    let k = y / 2 * 8 + x / 2;
                    // a quarter each: the mean of four points
                    colour[0][k] += (b - l) * (0.25 / 1.772);
                    colour[1][k] += (r - l) * (0.25 / 1.402);
                }
            }
            light.iter_mut().for_each(|v| self.block(0, v));
            colour.iter_mut().enumerate().for_each(|(i, v)| self.block(1 + i, v));
            self.at += 1;
        }
        Ok(self.at >= all)
    }
    /// The file. Before `step` has said that it is done, it ends in the middle of the picture.
    pub fn done(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.put(0x7F, 8 - self.n);
        }
        self.out.extend_from_slice(&[0xFF, 0xD9]);
        self.out
    }
}

/// Two pictures by the two eyes in one file
pub fn pair(left: &[u8], right: &[u8]) -> Res<Vec<u8>> {
    /// Marker, length, name; the table of three entries; two pictures of 16 bytes each
    const HEAD: usize = 8 + 8 + 2 + 3 * 12 + 4 + 2 * 16;
    if left.len() < 4 || right.len() < 4 {
        return Err(Error::Short);
    }
    let mut out = room::zeros(0)?;
    let all = left.len() + HEAD + right.len();
    out.try_reserve_exact(all).map_err(|_| Error::NoMemory)?;
    out.extend_from_slice(&left[..2]);
    out.extend_from_slice(&[0xFF, 0xE2, 0, (HEAD - 2) as u8]);
    out.extend_from_slice(b"MPF\0MM\0*\0\0\0\x08\0\x03");
    // version, how many, where they are described
    out.extend_from_slice(
        b"\xB0\0\0\x07\0\0\0\x040100\xB0\x01\0\x04\0\0\0\x01\0\0\0\x02\xB0\x02\0\x07\0\0\0\x20\0\0\0\x32\0\0\0\0",
    );
    let first = left.len() + HEAD;
    // places are counted from the table on, which begins 10 bytes into the file
    for [kind, long, at] in [[0x2002_0002, first, 0], [0x0002_0002, right.len(), first - 10]] {
        for v in [kind, long, at, 0] {
            out.extend_from_slice(&(v as u32).to_be_bytes());
        }
    }
    out.extend_from_slice(&left[2..]);
    out.extend_from_slice(right);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fit, Loader};
    use alloc::boxed::Box;

    fn hills(w: usize, h: usize, shift: usize) -> Vec<u16> {
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w + shift, i / w);
                let (r, g, b) = (x * 31 / (w + shift), y * 63 / h, if (x / 40 + y / 40) % 2 == 0 { 28 } else { 6 });
                (r << 11 | g << 5 | b) as u16
            })
            .collect()
    }
    fn written(dots: &[u16], w: usize, h: usize) -> Vec<u8> {
        let mut j = Writer::new(w, h).unwrap();
        while !j.step(dots, w, 7).unwrap() {}
        j.done()
    }
    #[test]
    fn what_was_written_is_read_again() {
        let (w, h) = (160, 96);
        let dots = hills(w, h, 0);
        let file = written(&dots, w, h);
        assert!(file.len() < 9000, "{}", file.len());
        let mut d =
            Loader::open(Box::new(alloc::sync::Arc::new(file)), Fit { w: w as u16, h: h as u16, fill: false }, 1 << 20)
                .unwrap();
        while !d.step().unwrap() {}
        let p = d.take().unwrap();
        assert_eq!((p.w as usize, p.h as usize), (w, h));
        let mut off = 0;
        for (q, d) in p.rgb.chunks(3).zip(&dots) {
            let to = [(d >> 11) as i32 * 255 / 31, (d >> 5 & 63) as i32 * 255 / 63, (d & 31) as i32 * 255 / 31];
            off += (0..3).map(|i| (q[i] as i32 - to[i]).abs()).sum::<i32>();
        }
        assert!(off / ((w * h) as i32) < 14, "{}", off / (w * h) as i32);
    }
    #[test]
    fn odd_sizes_and_missing_points_do_no_harm() {
        assert!(Writer::new(8, 480).is_err() && Writer::new(4096, 16).is_err());
        let mut j = Writer::new(40, 40).unwrap();
        while !j.step(&[0xFFFF; 100], 40, 1).unwrap() {}
        assert!(j.done().ends_with(&[0xFF, 0xD9]));
        assert!(pair(&[], &[1, 2, 3, 4]).is_err());
    }
    #[test]
    fn two_pictures_know_of_each_other() {
        let (a, b) = (written(&hills(64, 48, 0), 64, 48), written(&hills(64, 48, 5), 64, 48));
        let both = pair(&a, &b).unwrap();
        let at = both.len() - b.len();
        assert_eq!(&both[at..], &b[..]);
        assert_eq!(&both[..2], &[0xFF, 0xD8]);
        // the second entry: how long, and from where on
        let word = |p: usize| u32::from_be_bytes(both[p..p + 4].try_into().unwrap()) as usize;
        assert_eq!((word(76 + 4), word(76 + 8) + 10), (b.len(), at));
    }
}
