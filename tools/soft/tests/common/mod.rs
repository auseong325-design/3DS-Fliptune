// SPDX-License-Identifier: MIT
//! Pictures and shapes made on the spot, as files that go through the same door as the real ones.
#![allow(dead_code)]
use ft_base::{crc32, Wr};
use ft_draw::asset::{self, Kind};
use ft_draw::Group;
use ft_image::tile::morton;

pub struct Maker(Vec<([u16; 3], Vec<u8>)>);
impl Maker {
    pub fn new() -> Maker {
        Maker(Vec::new())
    }
    /// A picture in RGBA8: `f` gives the colour of every point.
    pub fn picture(&mut self, w: usize, h: usize, flags: u8, f: impl Fn(usize, usize) -> [u8; 4]) -> &mut Maker {
        let mut data = Vec::new();
        let (mut w1, mut h1, mut now) = (w, h, (0..w * h).map(|i| f(i % w, i / w)).collect::<Vec<_>>());
        loop {
            let at = data.len();
            data.resize(at + 4 * w1 * h1, 0);
            for (i, c) in now.iter().enumerate() {
                let to = at + 4 * morton(i % w1, i / w1, w1);
                data[to..to + 4].copy_from_slice(&[c[3], c[2], c[1], c[0]]);
            }
            if flags & asset::SMALLER == 0 || w1.min(h1) == 8 {
                break;
            }
            let (w2, h2) = (w1 / 2, h1 / 2);
            now = (0..w2 * h2)
                .map(|i| {
                    let (x, y) = (i % w2 * 2, i / w2 * 2);
                    let four = [now[y * w1 + x], now[y * w1 + x + 1], now[(y + 1) * w1 + x], now[(y + 1) * w1 + x + 1]];
                    std::array::from_fn(|k| (four.iter().map(|c| c[k] as u32).sum::<u32>() / 4) as u8)
                })
                .collect();
            (w1, h1) = (w2, h2);
        }
        self.raw(Kind::Rgba8, flags, w, h, data)
    }
    pub fn raw(&mut self, kind: Kind, flags: u8, w: usize, h: usize, data: Vec<u8>) -> &mut Maker {
        self.0.push(([kind as u16 | (flags as u16) << 8, w as u16, h as u16], data));
        self
    }
    pub fn mesh(&mut self, corners: &[asset::Corner], solid: &[u16], glass: &[u16]) -> &mut Maker {
        let mut w = Wr::new();
        w.u32(solid.len() as u32).u32(glass.len() as u32);
        for c in corners {
            for v in c.at.iter().chain(&c.normal).chain(&c.uv) {
                w.bytes(&v.to_le_bytes());
            }
            w.bytes(&c.rgba);
        }
        for n in solid.iter().chain(glass) {
            w.u16(*n);
        }
        self.raw(Kind::Mesh, 0, corners.len(), 0, w.data)
    }
    pub fn file(&self) -> Vec<u8> {
        let mut rest = Wr::new();
        let mut at = (16 + 16 * self.0.len()).next_multiple_of(128);
        for ([kind, w, h], d) in &self.0 {
            rest.u16(*kind).u16(*w).u16(*h).u16(0).u32(at as u32).u32(d.len() as u32);
            at = (at + d.len()).next_multiple_of(128);
        }
        for (_, d) in &self.0 {
            rest.data.resize((16 + rest.data.len()).next_multiple_of(128) - 16, 0);
            rest.bytes(d);
        }
        let mut out = Wr::new();
        out.bytes(b"FTG1").u16(self.0.len() as u16).u16(0);
        out.u32(16 + rest.data.len() as u32).u32(crc32(0, &rest.data)).bytes(&rest.data);
        out.data
    }
    pub fn group(&self) -> Group {
        Group::parse(self.file()).unwrap()
    }
}

type P = [f32; 3];
#[derive(Default)]
pub struct Shape {
    pub corners: Vec<asset::Corner>,
    pub numbers: Vec<u16>,
}
impl Shape {
    /// Lays a net of `n` x `m` cells over what `f` gives for (0..1, 0..1): place, normal, colour
    pub fn net(&mut self, n: usize, m: usize, f: impl Fn(f32, f32) -> (P, P, [u8; 4])) -> &mut Shape {
        let first = self.corners.len() as u16;
        for j in 0..=m {
            for i in 0..=n {
                let (u, v) = (i as f32 / n as f32, j as f32 / m as f32);
                let (at, normal, rgba) = f(u, v);
                self.corners.push(asset::Corner { at, normal, uv: [u, v], rgba });
            }
        }
        let row = n as u16 + 1;
        for j in 0..m as u16 {
            for i in 0..n as u16 {
                let a = first + j * row + i;
                self.numbers.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
        self
    }
}
/// A ball: seen from outside, u to the right and v down
pub fn ball(u: f32, v: f32, r: f32, c: [u8; 4]) -> (P, P, [u8; 4]) {
    let (a, b) = (u * std::f32::consts::TAU, v * std::f32::consts::PI);
    let n = [b.sin() * a.sin(), b.cos(), b.sin() * a.cos()];
    (n.map(|v| v * r), n, c)
}
/// Half a box with round edges: a flat face to the eye and sides that bend away
pub fn slab(u: f32, v: f32, [w, h, d]: P, r: f32, c: [u8; 4]) -> (P, P, [u8; 4]) {
    let bend = |t: f32, half: f32| {
        // the outer thirds are the round edge
        let s = (t - 0.5) * 6.0;
        let a = (s.abs() - 1.0).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
        let k = s.clamp(-1.0, 1.0) * (half - r);
        if s.abs() <= 1.0 {
            (k, 0.0)
        } else {
            (k + s.signum() * r * a.sin(), s.signum() * a.sin())
        }
    };
    let ((x, nx), (y, ny)) = (bend(u, w / 2.0), bend(1.0 - v, h / 2.0));
    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
    let k = (nx * nx + ny * ny + nz * nz).sqrt();
    ([x, y, d - r + r * nz], [nx / k, ny / k, nz / k], c)
}
