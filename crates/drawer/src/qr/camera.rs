// SPDX-License-Identifier: MIT
//! Locate finder centres by crossing runs, then sample the grid.
//! The three corners may occur in either order (front camera mirror).
use super::*;
#[derive(Default, Debug, Clone, Copy)]
pub struct Work {
    pub pixels: usize,
    pub scanned: usize,
    pub runs: usize,
    pub cross: usize,
    pub triples: usize,
    pub sampled: usize,
    pub attempts: usize,
    pub decoded: usize,
}
impl Work {
    /// ARM11 estimate, including branches and local loads. Not elapsed device time.
    pub fn cycles(&self) -> usize {
        self.pixels * 24
            + self.scanned * 9
            + self.runs * 55
            + self.cross * 32
            + self.triples * 200
            + self.sampled * 85
            + self.decoded * 440
            + 250000 * self.attempts
            + 250000
    }
}
#[derive(Clone, Copy, Default)]
struct Spot {
    x: f32,
    y: f32,
    size: f32,
    hits: u32,
    c: u8,
}
fn ratio(r: [usize; 5]) -> bool {
    let w = r.iter().sum::<usize>();
    if w < 10 || r[2] * 7 < 2 * w || r[2] * 7 > 4 * w {
        return false;
    }
    [0, 1, 3, 4].iter().all(|&i| r[i] * 18 >= w && r[i] * 4 <= w)
}
struct Pic {
    w: usize,
    h: usize,
    b: Vec<u8>,
}
impl Pic {
    fn new(w: usize, h: usize, gray: &[u8]) -> Res<Self> {
        if !(21..=640).contains(&w) || !(21..=480).contains(&h) || gray.len() != w * h {
            return Err(BAD);
        }
        let mut b = array(w * h, 0)?;
        let tw = w.div_ceil(16);
        let th = h.div_ceil(16);
        let mut ranges = array(tw * th, (255u8, 0u8))?;
        for (y, row) in gray.chunks(w).enumerate() {
            for (x, part) in row.chunks(16).enumerate() {
                let v = &mut ranges[y / 16 * tw + x];
                for &p in part {
                    v.0 = v.0.min(p);
                    v.1 = v.1.max(p)
                }
            }
        }
        for y in 0..th {
            for x in 0..tw {
                let (mut lo, mut hi) = (255, 0);
                for j in y.saturating_sub(1)..=(y + 1).min(th - 1) {
                    for i in x.saturating_sub(1)..=(x + 1).min(tw - 1) {
                        let (a, b) = ranges[j * tw + i];
                        lo = lo.min(a);
                        hi = hi.max(b)
                    }
                }
                let threshold = ((lo as u16 + hi as u16) / 2) as u8;
                for j in 16 * y..(16 * y + 16).min(h) {
                    let start = j * w + 16 * x;
                    let end = j * w + (16 * x + 16).min(w);
                    for (p, &v) in b[start..end].iter_mut().zip(&gray[start..end]) {
                        *p = u8::from(v < threshold)
                    }
                }
            }
        }
        Ok(Self { w, h, b })
    }
    fn sample(&self, x: f32, y: f32) -> Option<u8> {
        if x < 0. || y < 0. || x >= self.w as f32 || y >= self.h as f32 {
            return None;
        }
        Some(self.b[(y as usize) * self.w + x as usize])
    }
    fn cross(&self, x: usize, y: usize, vertical: bool, span: usize, work: &mut Work) -> Option<(f32, usize)> {
        let mut r = [0; 5];
        let c = self.b[y * self.w + x];
        let (axis, len, step, base) = if vertical { (y, self.h, self.w, x) } else { (x, self.w, 1, y * self.w) };
        let mut center = 0;
        for side in 0..2 {
            let mut at = if side == 0 { axis } else { axis + 1 };
            for k in 0..3 {
                let mut n = 0;
                while n < span {
                    if side == 0 && at == 0 || side == 1 && at == len {
                        break;
                    }
                    let pos = if side == 0 { at - 1 } else { at };
                    if self.b[base + pos * step] != c ^ (k as u8 & 1) {
                        break;
                    }
                    at = if side == 0 { at - 1 } else { at + 1 };
                    n += 1;
                }
                work.cross += n + 1;
                if n == 0 && (k != 0 || side == 0) {
                    return None;
                }
                r[if side == 0 { 2 - k } else { 2 + k }] += n;
                if k == 0 {
                    center += at
                }
            }
        }
        let size = r.iter().sum::<usize>();
        (ratio(r) && size * 2 >= span && size * 2 <= span * 3).then_some((center as f32 * 0.5, size))
    }
    fn spots(&self, work: &mut Work) -> Res<Vec<Spot>> {
        let mut spots = array(48, Spot::default())?;
        spots.clear();
        let step = if self.h > 300 { 3 } else { 2 };
        for y in (0..self.h).step_by(step) {
            let row = &self.b[y * self.w..][..self.w];
            let mut start = 0;
            let mut runs = [0; 5];
            for x in 1..=self.w {
                work.scanned += 1;
                if x < self.w && row[x] == row[start] {
                    continue;
                }
                let c = row[start];
                runs.copy_within(1.., 0);
                runs[4] = x - start;
                start = x;
                work.runs += 1;
                if !ratio(runs) || work.cross > self.w * self.h / 2 {
                    continue;
                }
                let span = runs.iter().sum::<usize>();
                let mid = x - runs[4] - runs[3] - runs[2].div_ceil(2);
                let Some((cy, sy)) = self.cross(mid, y, true, span, work) else { continue };
                let Some((cx, sx)) = self.cross(mid, cy as usize, false, span, work) else { continue };
                let size = (sy + sx) as f32 / 14.;
                if let Some(s) =
                    spots.iter_mut().find(|s| s.c == c && (s.x - cx).abs() < size && (s.y - cy).abs() < size)
                {
                    s.hits += 1;
                    let k = 1. / s.hits as f32;
                    s.x += (cx - s.x) * k;
                    s.y += (cy - s.y) * k;
                    s.size += (size - s.size) * k;
                } else if spots.len() < 48 {
                    spots.push(Spot { x: cx, y: cy, size, hits: 1, c })
                }
            }
        }
        spots.sort_unstable_by_key(|p| core::cmp::Reverse(p.hits));
        spots.truncate(10);
        Ok(spots)
    }
}
fn distance(a: Spot, b: Spot) -> f32 {
    (a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y)
}
// A rotated square has a longer horizontal chord through its centre.
fn span(a: Spot, b: Spot, d2: f32) -> f32 {
    d2 / (a.x - b.x).abs().max((a.y - b.y).abs())
}
#[derive(Clone, Copy)]
struct Grid {
    a: Spot,
    ux: f32,
    uy: f32,
    vx: f32,
    vy: f32,
    n: usize,
}
impl Grid {
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a.x + x * self.ux + y * self.vx, self.a.y + x * self.uy + y * self.vy)
    }
    fn align(&self, p: &Pic, work: &mut Work) -> (f32, f32) {
        let d = (self.n - 10) as f32;
        let mut best = (0, 0., 0.);
        for y in -6i32..=6 {
            for x in -6i32..=6 {
                let mut score = 0;
                let dx = x as f32 * 0.5;
                let dy = y as f32 * 0.5;
                for j in -2i32..=2 {
                    for i in -2i32..=2 {
                        let (a, b) = self.map(d + dx + i as f32, d + dy + j as f32);
                        work.sampled += 1;
                        let expected = self.a.c ^ u8::from(i.abs().max(j.abs()) == 1);
                        if p.sample(a, b) == Some(expected) {
                            score += 1
                        }
                    }
                }
                let cost = score * 100 - x * x - y * y;
                if cost > best.0 {
                    best = (cost, dx, dy)
                }
            }
        }
        if best.0 < 2190 {
            return (0., 0.);
        }
        (best.1 / (d * d), best.2 / (d * d))
    }
    fn sample(&self, p: &Pic, work: &mut Work, warp: (f32, f32)) -> Res<String> {
        if p.w <= 400 && work.cycles() + self.n * self.n * 85 > 15_900_000 {
            return Err(Error::Stopped);
        }
        let mut m = array(self.n * self.n, 0u8)?;
        for y in 0..self.n {
            for x in 0..self.n {
                let (u, v) = (x as f32 - 3., y as f32 - 3.);
                let (a, b) = self.map(u + warp.0 * u * v, v + warp.1 * u * v);
                m[y * self.n + x] = p.sample(a, b).ok_or(BAD)? ^ self.a.c ^ 1;
                work.sampled += 1;
            }
        }
        for flip in 0..2 {
            if flip == 1 {
                for y in 1..self.n {
                    for x in 0..y {
                        m.swap(y * self.n + x, x * self.n + y)
                    }
                }
            }
            if self.n * self.n * 440 + 250000 + work.cycles() > 15_900_000 && p.w <= 400 {
                return Err(Error::Stopped);
            }
            work.decoded += self.n * self.n;
            work.attempts += 1;
            if let Ok(s) = decode(self.n, &m) {
                return Ok(s);
            }
        }
        Err(BAD)
    }
}
pub fn scan(gray: &[u8], w: usize, h: usize, work: &mut Work) -> Res<String> {
    let pic = Pic::new(w, h, gray)?;
    *work = Work { pixels: w * h, ..Work::default() };
    let spots = pic.spots(work)?;
    let mut grids = Vec::new();
    grids.try_reserve(360).map_err(|_| Error::NoMemory)?;
    for (i, &a) in spots.iter().enumerate() {
        for (j, &b) in spots.iter().enumerate() {
            if j == i || a.c != b.c {
                continue;
            }
            for (k, &c) in spots.iter().enumerate().skip(j + 1) {
                if k == i || a.c != c.c {
                    continue;
                }
                work.triples += 1;
                let (u, v, d) = (distance(a, b), distance(a, c), distance(b, c));
                if u.min(v) * 2. < u.max(v) || (u + v - d).abs() > 0.25 * (u + v) || u.min(v) < 100. {
                    continue;
                }
                let scale = a.size.min(b.size).min(c.size);
                if a.size.max(b.size).max(c.size) > scale * 1.8 {
                    continue;
                }
                let span = (span(a, b, u) + span(a, c, v)) * 1.5 / (a.size + b.size + c.size);
                if !(10.0..=56.0).contains(&span) {
                    continue;
                }
                let version = (((span - 8.) * 0.25) as usize).clamp(1, 10);
                let quality = ((u + v - d).abs() + (u - v).abs()) / (u + v);
                let rank = ((quality * 1000.) as usize + 50) * 100 / (a.hits + b.hits + c.hits) as usize;
                grids.push((rank, a, b, c, version))
            }
        }
    }
    grids.sort_unstable_by_key(|g| g.0);
    for &(.., a, b, c, version) in grids.iter().take(3) {
        for v in [version, version + 1, version - 1] {
            if !(1..=10).contains(&v) {
                continue;
            }
            let n = 4 * v + 17;
            let s = 1. / (n - 7) as f32;
            let g = Grid { a, ux: (b.x - a.x) * s, uy: (b.y - a.y) * s, vx: (c.x - a.x) * s, vy: (c.y - a.y) * s, n };
            if work.attempts >= 12 {
                return Err(BAD);
            }
            match g.sample(&pic, work, (0., 0.)) {
                Ok(s) => return Ok(s),
                Err(Error::Stopped) => return Err(BAD),
                _ => {}
            }
            if v > 1 && (w > 400 || work.cycles() + 4225 * 85 <= 15_900_000) {
                let warp = g.align(&pic, work);
                if warp != (0., 0.) {
                    match g.sample(&pic, work, warp) {
                        Ok(s) => return Ok(s),
                        Err(Error::Stopped) => return Err(BAD),
                        _ => {}
                    }
                }
            }
        }
    }
    Err(BAD)
}
pub fn read(gray: &[u8], w: usize, h: usize) -> Res<String> {
    scan(gray, w, h, &mut Work::default())
}
