// SPDX-License-Identifier: MIT
//! CD+G subcode. Four packets per sector, 75 sectors per second. Time is the position of the sound.
use alloc::vec::Vec;
use core::cell::RefCell;
use ft_base::{room, Error, Res};
use ft_draw::{Fill, Tex, Upload};

const W: usize = 300;
const H: usize = 216;
const PERIOD: u32 = 5 * 300;
pub const LIMIT: usize = 10 * 60 * 300 * 24;
const SAVED: usize = 3 << 20;
const TEX: Tex = Tex(19);

#[derive(Clone, Copy, Default)]
struct Ink {
    colors: [u16; 16],
    x: usize,
    y: usize,
}
struct Paper {
    ink: Ink,
    dots: Vec<u8>,
    uploaded: bool,
    next: usize,
}
struct Mark {
    next: usize,
    ink: Ink,
    pixels: Vec<u8>,
}
struct Change {
    time: u32,
    op: u8,
    data: [u8; 16],
}
/// The first pass happens on the card worker. It keeps only commands, with their original times.
pub struct Graphics {
    changes: Vec<Change>,
    marks: Vec<Mark>,
    canvas: RefCell<Paper>,
}
impl Paper {
    fn draw(&mut self, c: &Change) {
        let d = &c.data;
        let color = d[0] & 15;
        match c.op {
            1 => self.dots.fill(color),
            2 => {
                for (i, r) in self.dots.as_chunks_mut::<W>().0.iter_mut().enumerate() {
                    if (12..H - 12).contains(&i) {
                        r[..6].fill(color);
                        r[W - 6..].fill(color);
                    } else {
                        r.fill(color);
                    }
                }
            }
            6 | 38 => {
                let x = (d[3] as usize & 63) * 6 + self.ink.x;
                let y = (d[2] as usize & 31) * 12 + self.ink.y;
                if x + 6 > W || y + 12 > H {
                    return;
                }
                for (line, &bits) in self.dots[y * W..].as_chunks_mut::<W>().0.iter_mut().zip(&d[4..]) {
                    for (i, p) in line[x..x + 6].iter_mut().enumerate() {
                        let v = d[(bits >> (5 - i) & 1) as usize] & 15;
                        if c.op == 38 {
                            *p ^= v;
                        } else {
                            *p = v;
                        }
                    }
                }
            }
            20 | 24 => {
                let step = |v: u8, n: i32| match (v >> 4) & 3 {
                    1 => n,
                    2 => -n,
                    _ => 0,
                };
                let x = (d[1] & 7).min(5) as i32;
                let y = (d[2] & 15).min(11) as i32;
                let dx = x - self.ink.x as i32 + step(d[1], 6);
                let dy = self.ink.y as i32 - y + step(d[2], 12);
                (self.ink.x, self.ink.y) = (x as usize, y as usize);
                let shift = |row: &mut [u8], by: i32, stride: usize| {
                    let n = by.unsigned_abs() as usize * stride;
                    if n == 0 {
                        return;
                    }
                    let end = row.len();
                    let edge = if by > 0 {
                        row.rotate_right(n);
                        &mut row[..n]
                    } else {
                        row.rotate_left(n);
                        &mut row[end - n..]
                    };
                    if c.op == 20 {
                        edge.fill(color);
                    }
                };
                shift(&mut self.dots, dy, W);
                if dx != 0 {
                    for r in self.dots.as_chunks_mut::<W>().0 {
                        shift(r, dx, 1);
                    }
                }
            }
            28 => {
                for (v, a) in self.ink.colors.iter_mut().zip(d) {
                    *v = (*v & !1) | u16::from(a & 63 < 32);
                }
            }
            30 | 31 => {
                let offset = (c.op as usize - 30) * 8;
                for (v, b) in self.ink.colors[offset..].iter_mut().zip(d.as_chunks::<2>().0) {
                    let rgb = ((b[0] as u16 & 63) << 6) | (b[1] as u16 & 63);
                    let full = |n: u16| ((n & 15) << 1) | ((n & 15) >> 3);
                    *v = full(rgb >> 8) << 11 | full(rgb >> 4) << 6 | full(rgb) << 1 | (*v & 1);
                }
            }
            _ => {}
        }
    }
    /// Encode eight neighbouring points together, in the order the texture unit reads them.
    /// Four columns outside the picture fill out the last tile.
    fn tiles(&self, x: usize, y: usize, w: usize, h: usize) -> Res<Vec<u8>> {
        let mut out = room::zeros(w * h * 2)?;
        let mut tiles = out.as_chunks_mut::<128>().0.iter_mut();
        let colors = &self.ink.colors;
        let pair = |a: u8, b: u8| {
            let c = |v: u8| u32::from(colors[usize::from(v & 15)]);
            (c(a) | (c(b) << 16)).to_le_bytes()
        };
        for top in (y..y + h).step_by(8) {
            for left in (x..x + w).step_by(8) {
                let Some(tile) = tiles.next() else { return Err(Error::TooBig) };
                let pairs = tile.as_chunks_mut::<4>().0;
                let from = top * W + left;
                // A blank part of a karaoke screen is often many tiles across.
                if left + 8 <= W {
                    let dot = self.dots[from];
                    if (0..8).all(|i| self.dots[from + i * W..][..8] == [dot; 8]) {
                        pairs.fill(pair(dot, dot));
                        continue;
                    }
                }
                for (i, offset) in [0, 1, 4, 5, 16, 17, 20, 21].into_iter().enumerate() {
                    let a = &self.dots[from + i * W..];
                    let tail;
                    let row = if left + 8 > W {
                        tail = [a[0], a[1], a[2], a[3], a[3], a[3], a[3], a[3]];
                        &tail
                    } else {
                        &a[..8]
                    };
                    pairs[offset] = pair(row[0], row[1]);
                    pairs[offset + 2] = pair(row[2], row[3]);
                    pairs[offset + 8] = pair(row[4], row[5]);
                    pairs[offset + 10] = pair(row[6], row[7]);
                }
            }
        }
        Ok(out)
    }

    fn mark(&self) -> Res<Mark> {
        // Up to sixteen equal dots per byte. Use pairs instead when the scene is busy.
        let mut pixels = Vec::new();
        if self.dots.iter().all(|&v| v == self.dots[0]) {
            pixels.push(self.dots[0]);
            return Ok(Mark { next: self.next, ink: self.ink, pixels });
        }
        pixels.try_reserve_exact(W * H / 2).map_err(|_| Error::NoMemory)?;
        for run in self.dots.chunk_by(|a, b| a == b) {
            for part in run.chunks(16) {
                if pixels.len() + 1 >= W * H / 2 {
                    pixels.clear();
                    for p in self.dots.as_chunks::<2>().0 {
                        pixels.push(p[0] << 4 | p[1]);
                    }
                    return Ok(Mark { next: self.next, ink: self.ink, pixels });
                }
                pixels.push((part.len() as u8 - 1) << 4 | part[0]);
            }
        }
        pixels.shrink_to_fit();
        Ok(Mark { next: self.next, ink: self.ink, pixels })
    }
    fn restore(&mut self, m: &Mark) {
        (self.ink, self.next) = (m.ink, m.next);
        if m.pixels.len() == 1 {
            self.dots.fill(m.pixels[0]);
        } else if m.pixels.len() == W * H / 2 {
            for (p, &v) in self.dots.as_chunks_mut::<2>().0.iter_mut().zip(&m.pixels) {
                p.copy_from_slice(&[v >> 4, v & 15]);
            }
        } else {
            let mut i = 0;
            for &v in &m.pixels {
                let n = (v >> 4) as usize + 1;
                self.dots[i..i + n].fill(v & 15);
                i += n;
            }
        }
    }
}

impl Graphics {
    /// Prepare seek points before sending the disc picture to the main thread.
    pub fn read(bytes: &[u8]) -> Res<Self> {
        if bytes.len() > LIMIT {
            return Err(Error::TooBig);
        }
        let mut paper = Paper {
            ink: Ink { colors: [1; 16], ..Ink::default() },
            dots: room::zeros(W * H)?,
            uploaded: false,
            next: 0,
        };
        let (mut changes, mut marks) = (Vec::new(), Vec::new());
        let (mut next, mut saved, mut costly) = (0, 0, 0);
        for (k, b) in bytes.as_chunks::<24>().0.iter().enumerate() {
            let op = b[1] & 63;
            if b[0] & 63 != 9 || !matches!(op, 1 | 2 | 6 | 20 | 24 | 28 | 30 | 31 | 38) || (op == 1 && b[5] & 15 != 0) {
                continue;
            }
            let time = k as u32;
            if time >= next || costly >= 4 {
                if marks.len() >= 256 {
                    return Err(Error::TooBig);
                }
                let mark = paper.mark()?;
                saved += mark.pixels.len();
                if saved > SAVED {
                    return Err(Error::TooBig);
                }
                marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                marks.push(mark);
                next = time + PERIOD;
                costly = 0;
            }
            if matches!(op, 1 | 2 | 20 | 24) {
                costly += 1;
            }
            let mut data = [0; 16];
            data.copy_from_slice(&b[4..20]);
            let change = Change { time, op, data };
            paper.draw(&change);
            paper.next += 1;
            changes.try_reserve(1).map_err(|_| Error::NoMemory)?;
            changes.push(change);
        }
        if changes.is_empty() {
            return Err(Error::Missing);
        }
        Ok(Self { changes, marks, canvas: RefCell::new(paper) })
    }
    pub(crate) fn position(&self, ms: u32) -> usize {
        self.changes.partition_point(|c| c.time <= ms.saturating_mul(3) / 10)
    }
    pub(crate) fn rest(&self, ms: u32) -> u32 {
        self.changes.get(self.position(ms)).map_or(u32::MAX, |c| (c.time * 10).div_ceil(3).saturating_sub(ms))
    }
    fn seek(&self, p: &mut Paper, stop: usize) {
        let m = &self.marks[self.marks.partition_point(|m| m.next <= stop) - 1];
        if p.next > stop || p.next < m.next {
            p.restore(m);
        }
        for c in &self.changes[p.next..stop] {
            p.draw(c);
        }
        p.next = stop;
    }
}
#[derive(Default)]
pub(crate) struct Display {
    shown: Option<(usize, usize)>,
}
impl Display {
    pub(crate) fn uploads(&mut self, graphics: Option<&Graphics>, ms: u32, settled: bool, to: &mut Vec<Upload>) {
        let Some(g) = graphics else {
            if settled && self.shown.take().is_some() {
                to.push(Upload { tex: TEX, what: Fill::Drop });
            }
            return;
        };
        let stop = g.position(ms);
        let key = (g.changes.as_ptr() as usize, stop);
        // The allocator can reuse the previous song's address.
        let mut p = g.canvas.borrow_mut();
        if p.uploaded && self.shown == Some(key) {
            return;
        }
        // Consecutive highlights usually change a single six-by-twelve cell.
        let mut rect = (0, 0, 304, H);
        if p.uploaded && self.shown == Some((key.0, p.next)) && p.next.abs_diff(stop) <= 128 {
            let mut bounds = (W, H, 0, 0);
            for c in &g.changes[p.next.min(stop)..p.next.max(stop)] {
                if !matches!(c.op, 6 | 38) {
                    bounds = rect;
                    break;
                }
                let x = (c.data[3] as usize & 63) * 6 + p.ink.x;
                let y = (c.data[2] as usize & 31) * 12 + p.ink.y;
                if x + 6 <= W && y + 12 <= H {
                    bounds = (
                        bounds.0.min(x & !7),
                        bounds.1.min(y & !7),
                        bounds.2.max((x + 13) & !7),
                        bounds.3.max((y + 19) & !7),
                    );
                }
            }
            if bounds.2 != 0 {
                rect = bounds;
            }
        }
        g.seek(&mut p, stop);
        let (x, y, r, b) = rect;
        let (w, h) = (r - x, b - y);
        let Ok(tiles) = p.tiles(x, y, w, h) else {
            p.uploaded = false;
            return;
        };
        if self.shown.is_none() {
            to.push(Upload { tex: TEX, what: Fill::Make { w: 512, h: 256, clear: true, smooth: false } });
        }
        to.push(Upload { tex: TEX, what: Fill::Part { x: x as u16, y: y as u16, w: w as u16, h: h as u16, tiles } });
        p.uploaded = true;
        self.shown = Some(key);
    }
}

pub(crate) fn draw(list: &mut ft_draw::List) {
    use ft_draw::{Blend, Rgba};
    list.quad(
        TEX,
        Blend::Alpha,
        [(50., 21.), (350., 21.), (50., 237.), (350., 237.)],
        [(0., 0.), (300., 0.), (0., 216.), (300., 216.)],
        [Rgba::WHITE; 4],
        [0.; 4],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    fn command(data: &mut [u8], k: usize, op: u8, d: &[u8]) {
        let p = &mut data[k * 24..][..24];
        p[0] = 0xc9;
        p[1] = op | 0x80;
        p[4..4 + d.len()].copy_from_slice(d);
    }
    fn sample() -> Vec<u8> {
        let mut b = vec![0; 24 * 6000];
        command(&mut b, 0, 1, &[3]);
        command(&mut b, 1, 1, &[1, 1]);
        command(&mut b, 2, 2, &[0]);
        command(&mut b, 3, 30, &[0, 0, 63, 63, 60, 0, 0, 15]);
        command(&mut b, 300, 6, &[1, 2, 2, 2, 32, 63]);
        command(&mut b, 600, 38, &[0, 3, 2, 2, 32]);
        command(&mut b, 1501, 24, &[1, 16, 0]);
        command(&mut b, 3001, 20, &[1, 32, 0]);
        command(&mut b, 5020, 6, &[7, 7, 31, 63]);
        command(&mut b, 5050, 1, &[5]);
        b
    }
    #[test]
    fn packets_follow_the_sound() {
        let g = Graphics::read(&sample()).unwrap();
        let mut p = g.canvas.borrow_mut();
        let at = |ms| g.position(ms);
        assert_eq!((at(999), g.rest(999), g.rest(1000)), (3, 1, 1000));
        for _ in 0..2 {
            g.seek(&mut p, at(999));
            assert_eq!((p.dots[0], p.dots[24 * W + 12]), (0, 3));
            assert_eq!(p.ink.colors[1], 65535);
            assert_eq!(p.ink.colors[2], 0xf801);
            g.seek(&mut p, at(1000));
            assert_eq!(&p.dots[24 * W + 12..24 * W + 14], &[2, 1]);
            g.seek(&mut p, at(2000));
            assert_eq!(p.dots[24 * W + 12], 1);
            g.seek(&mut p, at(6000));
            assert_eq!(p.dots[24 * W + 18], 1);
            g.seek(&mut p, at(16000));
            assert_eq!(p.dots[W - 1], 1);
            g.seek(&mut p, at(19000));
            assert_eq!(p.dots[0], 5);
            g.seek(&mut p, at(10000));
            assert_eq!(p.dots[24 * W + 18], 1);
        }
    }
    #[test]
    fn texture_matches_the_console_layout() {
        let g = Graphics::read(&sample()).unwrap();
        let mut p = g.canvas.borrow_mut();
        for (i, dot) in p.dots.iter_mut().enumerate() {
            *dot = ((i + i / W * 5) % 16) as u8;
        }
        for (i, c) in p.ink.colors.iter_mut().enumerate() {
            *c = (i as u16) * 0x1111;
        }
        for (x, y, w, h) in [(0, 0, 304, H), (296, 208, 8, 8), (40, 88, 16, 24)] {
            assert_eq!(
                p.tiles(x, y, w, h).unwrap(),
                ft_draw::tiled(w, h, |i, j| p.ink.colors[p.dots[(y + j) * W + (x + i).min(W - 1)] as usize])
            );
        }
    }
    #[test]
    fn idle_and_damaged_discs() {
        let g = Graphics::read(&sample()).unwrap();
        let mut d = Display::default();
        let mut out = Vec::new();
        d.uploads(Some(&g), 1001, true, &mut out);
        assert_eq!(out.len(), 2);
        out.clear();
        d.uploads(Some(&g), 1500, true, &mut out);
        assert!(out.is_empty());
        d.uploads(Some(&g), 2000, true, &mut out);
        assert!(matches!(out[0].what, Fill::Part { x: 8, y: 24, w: 16, h: 16, .. }));
        out.clear();
        d.uploads(Some(&g), 1500, true, &mut out);
        assert!(matches!(out[0].what, Fill::Part { x: 8, y: 24, w: 16, h: 16, .. }));
        out.clear();
        d.uploads(None, 0, true, &mut out);
        assert!(matches!(out[0].what, Fill::Drop));
        let mut b = vec![0; 24 * 6];
        for i in 0..1000 {
            let rand = (i as u32).wrapping_mul(13897931).to_le_bytes();
            for k in 0..6 {
                command(&mut b, k, [1, 2, 6, 20, 24, 38][k], &rand.repeat(4));
            }
            if let Ok(g) = Graphics::read(&b[..b.len() - i % 24]) {
                let mut p = g.canvas.borrow_mut();
                g.seek(&mut p, 0);
                g.seek(&mut p, g.position(50));
            }
        }
    }
}
