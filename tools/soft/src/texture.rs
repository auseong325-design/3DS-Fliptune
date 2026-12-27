// SPDX-License-Identifier: MIT
//! Textures as the picture chip reads them: every format unpacked, one point or a mixture of four looked up.
use ft_draw::asset::{self, Texture};

pub type Point = [u8; 4];

/// One picture and its smaller copies, first row at the top
#[derive(Clone, Default)]
pub struct Pic {
    pub levels: Vec<Level>,
    pub smooth: bool,
    pub wrap: [bool; 2],
    /// Only opacity: the colour is that of the corners
    pub no_colour: bool,
}
#[derive(Clone, Default)]
pub struct Level {
    pub w: usize,
    pub h: usize,
    pub points: Vec<Point>,
}

fn five(v: u16) -> u8 {
    let v = (v & 31) as u8;
    v << 3 | v >> 2
}
fn six(v: u16) -> u8 {
    let v = (v & 63) as u8;
    v << 2 | v >> 4
}
fn four(v: u8) -> u8 {
    (v & 15) * 17
}

impl Pic {
    pub fn empty(size: usize, colour: bool) -> Pic {
        let points = vec![if colour { [0, 0, 0, 255] } else { [255, 255, 255, 0] }; size * size];
        Pic { levels: vec![Level { w: size, h: size, points }], smooth: true, wrap: [false; 2], no_colour: !colour }
    }
    pub fn read(t: &Texture, mut data: &[u8]) -> Pic {
        let mut levels = Vec::new();
        for l in 0..=t.smaller() {
            let (now, rest) = data.split_at(t.size(l));
            levels.push(Level::read(t.kind, t.w as usize >> l, t.h as usize >> l, now));
            data = rest;
        }
        let wrap = [t.flags & asset::WRAP_X != 0, t.flags & asset::WRAP_Y != 0];
        Pic { levels, smooth: t.flags & asset::SMOOTH != 0, wrap, no_colour: t.no_colour() }
    }
    /// Which copy fits a triangle, in 1/256: the longer way in the texture for one step on the screen decides. One value for
    /// the whole triangle; the chip goes by small groups of points. `at` in 1/16 of a point, `uv` in points of the texture.
    pub fn lod(&self, at: [[i32; 2]; 3], uv: [[f32; 2]; 3]) -> i32 {
        if self.levels.len() < 2 {
            return 0;
        }
        let d = |i: usize, k: usize| (at[i][k] - at[0][k]) as f32 / 16.0;
        let t = |i: usize, k: usize| uv[i][k] - uv[0][k];
        let area = d(1, 0) * d(2, 1) - d(2, 0) * d(1, 1);
        let along = |k: usize| (0..2).map(|j| ((t(1, j) * d(2, k) - t(2, j) * d(1, k)) / area).powi(2)).sum::<f32>();
        // the logarithm of a square is twice that of the length
        (along(0).max(along(1)).max(1e-9).log2() * 128.0) as i32
    }
    /// The colour at (u, v), in 1/256 of the points of the full picture. `lod`: 0 the picture itself, 256 the first copy, ...
    pub fn at(&self, u: i64, v: i64, lod: i32) -> Point {
        let last = self.levels.len() as i32 - 1;
        let lod = lod.clamp(0, last * 256);
        let (l, part) = ((lod >> 8) as usize, (lod & 255) as u32);
        let one = |l: usize| self.look_up(&self.levels[l], u >> l, v >> l);
        let a = one(l);
        if part == 0 {
            return a;
        }
        let b = one(l + 1);
        std::array::from_fn(|i| ((a[i] as u32 * (256 - part) + b[i] as u32 * part) >> 8) as u8)
    }
    fn look_up(&self, l: &Level, u: i64, v: i64) -> Point {
        let side = |v: i64, n: usize, wrap: bool| {
            if wrap {
                v.rem_euclid(n as i64) as usize
            } else {
                v.clamp(0, n as i64 - 1) as usize
            }
        };
        let get = |x: i64, y: i64| l.points[side(y, l.h, self.wrap[1]) * l.w + side(x, l.w, self.wrap[0])];
        if !self.smooth {
            return get(u >> 8, v >> 8);
        }
        let (u, v) = (u - 128, v - 128);
        let (x, y, fx, fy) = (u >> 8, v >> 8, (u & 255) as u32, (v & 255) as u32);
        let a = get(x, y);
        if fx | fy == 0 {
            return a;
        }
        let (b, c, d) = (get(x + 1, y), get(x, y + 1), get(x + 1, y + 1));
        std::array::from_fn(|i| {
            let top = a[i] as u32 * (256 - fx) + b[i] as u32 * fx;
            let low = c[i] as u32 * (256 - fx) + d[i] as u32 * fx;
            ((top * (256 - fy) + low * fy) >> 16) as u8
        })
    }
}

/// Where point (x, y) lies in a picture of 8x8 tiles in Z order
pub fn morton(x: usize, y: usize, width: usize) -> usize {
    let z = |v: usize| v & 1 | (v & 2) << 1 | (v & 4) << 2;
    (y >> 3) * width * 8 + (x >> 3) * 64 + z(x) + 2 * z(y)
}

impl Level {
    pub fn read(kind: u8, w: usize, h: usize, d: &[u8]) -> Level {
        let mut points = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = morton(x, y, w);
                let two = || u16::from_le_bytes([d[2 * i], d[2 * i + 1]]);
                let half = || four(d[i / 2] >> (4 * (i & 1)));
                points.push(match kind {
                    0 => [d[4 * i + 3], d[4 * i + 2], d[4 * i + 1], d[4 * i]],
                    1 => [d[3 * i + 2], d[3 * i + 1], d[3 * i], 255],
                    2 => [five(two() >> 11), five(two() >> 6), five(two() >> 1), (two() & 1) as u8 * 255],
                    3 => [five(two() >> 11), six(two() >> 5), five(two()), 255],
                    4 => [four(d[2 * i + 1] >> 4), four(d[2 * i + 1]), four(d[2 * i] >> 4), four(d[2 * i])],
                    5 => [d[2 * i + 1], d[2 * i + 1], d[2 * i + 1], d[2 * i]],
                    7 => [d[i], d[i], d[i], 255],
                    8 => [255, 255, 255, d[i]],
                    9 => [four(d[i] >> 4), four(d[i] >> 4), four(d[i] >> 4), four(d[i])],
                    10 => [half(), half(), half(), 255],
                    11 => [255, 255, 255, half()],
                    12 => etc1(&d[i / 16 * 8..][..8], x & 3, y & 3),
                    13 => {
                        let b = &d[i / 16 * 16..][..16];
                        let [r, g, bl, _] = etc1(&b[8..], x & 3, y & 3);
                        let n = 4 * (x & 3) + (y & 3);
                        [r, g, bl, four(b[n / 2] >> (4 * (n & 1)))]
                    }
                    _ => [255, 0, 255, 255],
                });
            }
        }
        Level { w, h, points }
    }
    /// The next smaller copy of a cover, made by the console when the cover arrives: means of four points in RGB565
    pub fn half(&self) -> Level {
        let (w, h) = (self.w / 2, self.h / 2);
        let mean = |x: usize, y: usize, k: usize, cut: u8| {
            let at = |i: usize| self.points[(2 * y + i / 2) * self.w + 2 * x + i % 2][k] >> cut;
            ((0..4).map(|i| at(i) as u16).sum::<u16>() + 2) / 4
        };
        let point = |i: usize| {
            let (x, y) = (i % w, i / w);
            [five(mean(x, y, 0, 3)), six(mean(x, y, 1, 2)), five(mean(x, y, 2, 3)), 255]
        };
        Level { w, h, points: (0..w * h).map(point).collect() }
    }
}

const SHADES: [[i32; 2]; 8] = [[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]];
/// Point (x, y) of a block of 4x4 in the byte order of the console: the eight bytes of the standard turned round
fn etc1(b: &[u8], x: usize, y: usize) -> Point {
    let bits = |at: usize, n: usize| (b[at / 8] >> (at % 8)) as i32 & ((1 << n) - 1);
    let lies = bits(32, 1) == 1;
    let second = if lies { y >= 2 } else { x >= 2 };
    let rgb = [59, 51, 43].map(|at| {
        if bits(33, 1) == 1 {
            // five bits, and for the second half a difference of three bits with a sign
            let step = bits(at - 3, 3);
            let step = if step > 3 { step - 8 } else { step };
            let v = bits(at, 5) + if second { step } else { 0 };
            (v << 3 | (v & 31) >> 2) & 255
        } else {
            bits(if second { at - 3 } else { at + 1 }, 4) * 17
        }
    });
    let table = SHADES[bits(if second { 34 } else { 37 }, 3) as usize];
    let n = 4 * x + y;
    let shade = table[bits(n, 1) as usize] * if bits(16 + n, 1) == 1 { -1 } else { 1 };
    let [r, g, b] = rgb.map(|v| (v + shade).clamp(0, 255) as u8);
    [r, g, b, 255]
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 64 blocks of chance, each with the 16 points that rg_etc1 (in tex3ds) makes of it
    #[test]
    fn etc1_blocks() {
        let data = include_bytes!("../tests/data/blocks.etc1");
        for (n, b) in data.as_chunks::<{ 8 + 64 }>().0.iter().enumerate() {
            for i in 0..16 {
                assert_eq!(etc1(&b[..8], i % 4, i / 4), b[8 + 4 * i..][..4], "block {n}, point {i}");
            }
        }
    }
    /// A ramp packed by tex3ds: blocks and opacity in their places
    #[test]
    fn etc1_picture() {
        let l = Level::read(13, 32, 16, include_bytes!("../tests/data/ramp.etc1a4"));
        for y in 0..16 {
            for x in 0..32 {
                let [r, g, b, a] = l.points[y * 32 + x].map(|v| v as i32);
                let (x, y) = (x as i32, y as i32);
                assert_eq!(a, ((x + 2 * y) / 4 + 1).min(15) * 17);
                for (is, was) in [(r, x * 8), (g, y * 16), (b, 255 - 4 * x - 4 * y)] {
                    assert!((is - was).abs() < 26, "{x} {y}: {is} {was}");
                }
            }
        }
    }
    #[test]
    fn formats() {
        let first = |kind: u8, bytes: &[u8]| {
            let mut d = vec![0; 256];
            d[..bytes.len()].copy_from_slice(bytes);
            let l = Level::read(kind, 8, 8, &d);
            (l.points[0], l.points[1])
        };
        assert_eq!(first(0, &[4, 3, 2, 1, 8, 7, 6, 5]), ([1, 2, 3, 4], [5, 6, 7, 8]));
        assert_eq!(first(1, &[3, 2, 1, 6, 5, 4]), ([1, 2, 3, 255], [4, 5, 6, 255]));
        assert_eq!(first(2, &(0b10000_00001_11111_1u16).to_le_bytes()).0, [132, 8, 255, 255]);
        assert_eq!(first(3, &(0b10000_000001_11111u16).to_le_bytes()).0, [132, 4, 255, 255]);
        assert_eq!(first(4, &0x1234u16.to_le_bytes()).0, [17, 34, 51, 68]);
        assert_eq!(first(5, &[7, 9]).0, [9, 9, 9, 7]);
        assert_eq!(first(7, &[7, 9]), ([7, 7, 7, 255], [9, 9, 9, 255]));
        assert_eq!(first(8, &[7, 9]), ([255, 255, 255, 7], [255, 255, 255, 9]));
        assert_eq!(first(9, &[0x21]).0, [34, 34, 34, 17]);
        assert_eq!(first(10, &[0x21]), ([17, 17, 17, 255], [34, 34, 34, 255]));
        assert_eq!(first(11, &[0x21]), ([255, 255, 255, 17], [255, 255, 255, 34]));
    }
    #[test]
    fn between_points() {
        let points = vec![[0, 0, 0, 0], [255, 100, 0, 255], [0, 0, 0, 0], [255, 100, 0, 255]];
        let mut p = Pic { levels: vec![Level { w: 2, h: 2, points }], smooth: true, ..Pic::default() };
        assert_eq!(p.at(128, 128, 0), [0; 4]);
        assert_eq!(p.at(256, 200, 0), [127, 50, 0, 127]);
        assert_eq!(p.at(0, 0, 0), [0; 4]);
        p.wrap = [true; 2];
        assert_eq!(p.at(0, 0, 0), [127, 50, 0, 127]);
        p.smooth = false;
        assert_eq!(
            (p.at(255, 0, 0), p.at(256, 0, 0), p.at(-1, 0, 0)),
            ([0; 4], p.levels[0].points[1], p.levels[0].points[1])
        );
    }
}
