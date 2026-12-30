// SPDX-License-Identifier: MIT
//! Locate centres in pixel coordinates. The edge of the first pixel is zero.
use super::{wipe, Read, Res, Symbol, BAD};
use alloc::{vec, vec::Vec};
#[derive(Clone, Copy, Default)]
struct Mark {
    x: f32,
    y: f32,
    pitch: f32,
    count: u16,
    dark: u8,
}
#[derive(Clone, Copy, Default)]
struct Map {
    a: Mark,
    b: Mark,
    c: Mark,
    n: usize,
    g: f32,
    h: f32,
}
impl Map {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let z = 1. / (self.n as f32 - 7. + self.g * (x - 3.) + self.h * (y - 3.));
        let u = (x - 3.) * (1. + self.g) * z;
        let v = (y - 3.) * (1. + self.h) * z;
        (
            self.a.x + (self.b.x - self.a.x) * u + (self.c.x - self.a.x) * v,
            self.a.y + (self.b.y - self.a.y) * u + (self.c.y - self.a.y) * v,
        )
    }
    fn sample(&self, p: &Photo, x: f32, y: f32) -> u8 {
        let (u, v) = self.point(x, y);
        if u < 0. || v < 0. || u >= p.w as f32 || v >= p.h as f32 {
            return 2;
        }
        p.bytes[u as usize + v as usize * p.w] ^ self.a.dark ^ 1
    }
    fn timing(&self, p: &Photo, vertical: bool) -> i32 {
        let mut score = 0;
        let len = self.n - 16;
        for j in (8..self.n - 8).step_by(1 + len / 45 * 2) {
            let x = j as f32;
            let bit = if vertical { self.sample(p, 6., x) } else { self.sample(p, x, 6.) };
            score += if bit & 1 != (j & 1) as u8 { 1 } else { -1 };
        }
        score
    }
    fn fit(&self, p: &Photo, vertical: bool) -> f32 {
        let mut q = *self;
        let steps = (self.n as i32 / 8).max(4);
        let mut best = (i32::MIN, 0.);
        for i in -steps..=steps {
            let k = i as f32 * 1.6 / (self.n - 7) as f32;
            if vertical {
                q.h = k
            } else {
                q.g = k
            }
            let cost = q.timing(p, vertical) * 128 - i.abs();
            if cost > best.0 {
                best = (cost, k)
            }
        }
        best.1
    }
    fn score(&self, p: &Photo) -> i32 {
        let mut s = (self.timing(p, false) + self.timing(p, true)) * 30
            / ((self.n - 16).div_ceil(1 + (self.n - 16) / 45 * 2)) as i32;
        if self.n >= 45 {
            let bits = super::bch((self.n - 17) / 4, 0x1f25, 12);
            let mut errors = [0; 2];
            for i in 0..18 {
                let (x, y) = ((self.n - 11 + i % 3) as f32, (i / 3) as f32);
                let b = (bits >> i & 1) as u8;
                errors[0] += i32::from(self.sample(p, x, y) & 1 != b);
                errors[1] += i32::from(self.sample(p, y, x) & 1 != b)
            }
            s += 32 - 4 * (errors[0] + errors[1])
        }
        s
    }
    // Version one has no alignment target. The inner edges of the three eyes
    // constrain the two remaining degrees of freedom better than five timing dots.
    fn edges(self, p: &Photo) -> i32 {
        let mut score = 0;
        for (x, y) in [(3., 3.), (17., 3.), (3., 17.)] {
            for (u, v) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
                for (d, b) in [(1.32, 1), (1.68, 0), (2.32, 0), (2.68, 1)] {
                    score += i32::from(self.sample(p, x + d * u, y + d * v) == b)
                }
            }
        }
        score
    }
    // The fourth constraint is the alignment target. Solve in the basis of the finder triangle.
    fn seek(self, p: &Photo, row: usize, best: &mut (i32, f32, f32)) {
        let end = (self.n - 7) as f32;
        for j in row as i32 - 9..=(row as i32 - 7).min(9) {
            for i in -9i32..=9 {
                let dx = i as f32 / 3.;
                let dy = j as f32 / 3.;
                if self.sample(p, end + dx, end + dy) & 1 == 0 {
                    continue;
                }
                let mut score = 0;
                for y in -2i32..=2 {
                    for x in -2i32..=2 {
                        let bit = self.sample(p, end + dx + x as f32, end + dy + y as f32);
                        score += i32::from((bit & 1 == 1) == (x.abs().max(y.abs()) != 1))
                    }
                }
                let rank = score * 32 - i.abs() - j.abs();
                if rank > best.0 {
                    *best = (rank, dx, dy)
                }
            }
        }
    }
    fn aligned(self, p: &Photo, best: (i32, f32, f32)) -> Self {
        let end = (self.n - 7) as f32;
        if best.0 < 22 * 32 {
            return self;
        }
        let mut q = self;
        let mut sx = 0.;
        let mut sy = 0.;
        let mut count = 0.;
        for j in -3..=3 {
            for i in -3..=3 {
                let dx = best.1 + i as f32 / 6.;
                let dy = best.2 + j as f32 / 6.;
                if self.sample(p, end + dx, end + dy) & 1 != 0 {
                    sx += dx;
                    sy += dy;
                    count += 1.
                }
            }
        }
        if count == 0. {
            return self;
        }
        let t = end - 3.;
        let u = t + sx / count;
        let v = t + sy / count;
        let k = (end - 2. * t) / (end - u - v) / t;
        let g = k * u * (1. + self.g) - 1.;
        let h = k * v * (1. + self.h) - 1.;
        if g.abs() < 0.35 && h.abs() < 0.35 {
            q.g = g;
            q.h = h
        }
        q
    }
}
struct Photo {
    w: usize,
    h: usize,
    bytes: Vec<u8>,
    ranges: Vec<(u8, u8)>,
    flat: u8,
}
impl Drop for Photo {
    fn drop(&mut self) {
        wipe(&mut self.bytes)
    }
}
const TILE: usize = 16;
impl Photo {
    fn band(&mut self, y: usize, threshold: bool) {
        let cols = self.w.div_ceil(TILE);
        if threshold && y == 0 && self.flat != 0 {
            let (lo, hi) = self.ranges.iter().fold((255u8, 0u8), |(lo, hi), &(a, b)| (lo.min(a), hi.max(b)));
            self.flat = self.flat.min((hi - lo) / 5);
        }
        for x in 0..cols {
            let (mut min, mut max) = (255u8, 0u8);
            if threshold {
                for j in y.saturating_sub(1)..=(y + 1).min(self.h.div_ceil(TILE) - 1) {
                    for i in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                        let (lo, hi) = self.ranges[j * cols + i];
                        min = min.min(lo);
                        max = max.max(hi);
                    }
                }
            }
            let cut = min.midpoint(max);
            for row in y * TILE..self.h.min((y + 1) * TILE) {
                let start = row * self.w;
                let pixels = &mut self.bytes[start + x * TILE..start + self.w.min((x + 1) * TILE)];
                if threshold && max - min < self.flat {
                    pixels.fill(u8::from(cut < 128));
                } else if threshold {
                    for b in pixels {
                        *b = u8::from(*b <= cut)
                    }
                } else {
                    for &b in pixels.iter() {
                        min = min.min(b);
                        max = max.max(b)
                    }
                }
            }
            if !threshold {
                self.ranges[y * cols + x] = (min, max)
            }
        }
    }
    fn ratio(r: &[usize; 5]) -> Option<usize> {
        let n = r.iter().sum::<usize>();
        if n < 7 || r[2] * 7 < n * 2 || r[2] * 7 > n * 4 || [0, 1, 3, 4].iter().any(|&k| r[k] * 18 < n || r[k] * 4 > n)
        {
            None
        } else {
            Some(n)
        }
    }
    fn across(&self, x: usize, y: usize, vertical: bool, limit: usize) -> Option<(f32, usize)> {
        let (offset, step, at, len) = if vertical { (x, self.w, y, self.h) } else { (y * self.w, 1, x, self.w) };
        let c = self.bytes[offset + step * at];
        let mut r = [0; 5];
        let mut sum = 0;
        for right in [false, true] {
            let mut k = at + usize::from(right);
            for i in 0..3 {
                let start = k;
                while k.abs_diff(start) < limit && if right { k < len } else { k > 0 } {
                    let pos = if right { k } else { k - 1 };
                    if self.bytes[offset + step * pos] != c ^ (i as u8 % 2) {
                        break;
                    }
                    k = if right { k + 1 } else { k - 1 };
                }
                if i == 0 {
                    sum += k
                }
                r[if right { 2 + i } else { 2 - i }] += k.abs_diff(start);
            }
        }
        r[2] += 1; // The scan starts beside the centre on both sides.
        let size = Self::ratio(&r)?;
        (size * 2 >= limit && size * 2 <= limit * 3).then_some((sum as f32 * 0.5, size))
    }
    fn row(&self, y: usize, marks: &mut Vec<Mark>) {
        let line = &self.bytes[y * self.w..(y + 1) * self.w];
        let mut sizes = [0; 5];
        let mut start = 0;
        let mut tries = 0;
        for end in 1..=self.w {
            if end != self.w && line[end] == line[start] {
                continue;
            }
            sizes.rotate_left(1);
            sizes[4] = end - start;
            start = end;
            let Some(span) = Self::ratio(&sizes) else { continue };
            if tries >= 48 {
                break;
            }
            tries += 1;
            let x = end - sizes[4] - sizes[3] - sizes[2].div_ceil(2);
            let Some((cy, h)) = self.across(x, y, true, span) else { continue };
            let Some((cx, w)) = self.across(x, cy as usize, false, span) else { continue };
            let pitch = (w + h) as f32 / 14.;
            let dark = line[x];
            // A one-pixel finder can have only one crossing on the sampled rows. Verify the whole square.
            let mut count = 1;
            if pitch == 1. {
                let (u, v) = (cx as usize, cy as usize);
                if u < 3 || v < 3 || u + 3 >= self.w || v + 3 >= self.h {
                    continue;
                }
                if !(v - 3..=v + 3).all(|j| {
                    (u - 3..=u + 3)
                        .all(|i| self.bytes[j * self.w + i] == dark ^ u8::from(i.abs_diff(u).max(j.abs_diff(v)) == 2))
                }) {
                    continue;
                }
                count = 8;
            } else if pitch == 2.0 {
                let (u, v) = (cx as usize, cy as usize);
                if u >= 7
                    && v >= 7
                    && u + 6 < self.w
                    && v + 6 < self.h
                    && (0..7usize).all(|j| {
                        (0..7usize).all(|i| {
                            self.bytes[(v + 2 * j - 6) * self.w + u + 2 * i - 6]
                                == dark ^ u8::from(i.abs_diff(3).max(j.abs_diff(3)) == 2)
                        })
                    })
                {
                    count = 8
                }
            }
            if let Some(a) = marks.iter_mut().find(|m| {
                m.dark == dark
                    && (m.pitch == 1.) == (pitch == 1.)
                    && (m.x - cx).abs() < pitch
                    && (m.y - cy).abs() < pitch
            }) {
                a.count += 1;
                let t = 1. / a.count as f32;
                a.x += t * (cx - a.x);
                a.y += t * (cy - a.y);
                a.pitch += t * (pitch - a.pitch)
            } else if marks.len() < 96 || count == 8 && marks.len() < 224 || pitch <= 2.0 && marks.len() < 192 {
                marks.push(Mark { x: cx, y: cy, pitch, count, dark })
            }
        }
    }
}
fn triangles(marks: &mut Vec<Mark>) -> Vec<Map> {
    marks.sort_unstable_by_key(|m| core::cmp::Reverse(m.count));
    marks.truncate(12);
    let mut options = Vec::new();
    for &a in marks.iter() {
        for (i, &b) in marks.iter().enumerate() {
            for &c in &marks[i + 1..] {
                if a.dark != b.dark || a.dark != c.dark {
                    continue;
                }
                let (x, y, u, v) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
                let (s, t) = (x * x + y * y, u * u + v * v);
                if s < 96. || t < 96. || s > 2.5 * t || t > 2.5 * s || (x * u + y * v).abs() > 0.22 * (s + t) {
                    continue;
                }
                let d = 2. * s / (x.abs().max(y.abs()) * (a.pitch + b.pitch));
                let e = 2. * t / (u.abs().max(v.abs()) * (a.pitch + c.pitch));
                if d.min(e) < 10. || d.max(e) > 217. || (d - e).abs() > (d + e) * 0.23 {
                    continue;
                }
                let rank = (a.count + b.count + c.count) as f32 * (1. - (x * u + y * v).abs() / (s + t));
                let (b, c) = if x * v > y * u { (b, c) } else { (c, b) };
                options.push((
                    rank as i32,
                    Map { a, b, c, n: (((d + e - 20.) / 8. + 0.5) as usize).clamp(1, 40) * 4 + 17, g: 0., h: 0. },
                ))
            }
        }
    }
    options.sort_unstable_by_key(|p| core::cmp::Reverse(p.0));
    options.into_iter().take(4).map(|p| p.1).collect()
}
enum Phase {
    Range,
    Threshold,
    Find,
    Fit,
    Align,
    Target,
    Sample,
    Check,
    Clear,
    End,
}
/// Owns the image until completion or cancellation. No card or camera access.
pub struct Reader {
    photo: Photo,
    phase: Phase,
    row: usize,
    marks: Vec<Mark>,
    maps: Vec<Map>,
    fit: Vec<(i32, Map)>,
    tries: usize,
    variant: usize,
    map: Map,
    grid: Vec<u8>,
    symbol: Option<Symbol>,
    best: (i32, f32, f32),
    result: Option<Res<Read>>,
}
impl Drop for Reader {
    fn drop(&mut self) {
        wipe(&mut self.grid)
    }
}
impl Reader {
    pub fn new(bytes: Vec<u8>, w: usize, h: usize) -> Res<Self> {
        if !(21..=1024).contains(&w) || !(21..=1024).contains(&h) || bytes.len() != w * h {
            return Err(BAD);
        }
        let ranges = vec![(0, 0); w.div_ceil(TILE) * h.div_ceil(TILE)];
        Ok(Self {
            photo: Photo { bytes, w, h, ranges, flat: 0 },
            phase: Phase::Range,
            row: 0,
            marks: Vec::new(),
            maps: Vec::new(),
            fit: Vec::new(),
            tries: 0,
            variant: 0,
            map: Map::default(),
            grid: Vec::new(),
            symbol: None,
            best: (0, 0., 0.),
            result: None,
        })
    }
    /// For a bright code on a monitor, with a noisy camera image around it.
    /// A local threshold in a nearly blank region amplifies sensor noise and
    /// can fill the bounded finder list before all three corners are reached.
    /// A blank tile and all its neighbours must span less than a fifth of the
    /// frame's range and fewer than 48 levels. Ordinary photos keep all detail.
    pub fn screen(bytes: Vec<u8>, w: usize, h: usize) -> Res<Self> {
        let mut r = Self::new(bytes, w, h)?;
        r.photo.flat = 48;
        Ok(r)
    }
    pub fn seen(&self) -> bool {
        !self.maps.is_empty()
    }
    pub fn step(&mut self) -> Res<Option<Read>> {
        use Phase::*;
        let p = &mut self.photo;
        match self.phase {
            Range | Threshold => {
                let threshold = matches!(self.phase, Threshold);
                p.band(self.row, threshold);
                self.row += 1;
                if self.row == p.h.div_ceil(TILE) {
                    self.row = 0;
                    self.phase = if threshold { Find } else { Threshold }
                }
            }
            Find => {
                for _ in 0..4 {
                    if self.row >= p.h {
                        break;
                    }
                    p.row(self.row, &mut self.marks);
                    self.row += 2;
                }
                if self.row >= p.h {
                    self.maps = triangles(&mut self.marks);
                    self.row = 0;
                    self.phase = Fit
                }
            }
            Fit => {
                if self.row >= self.maps.len() * 11 {
                    self.fit.sort_unstable_by_key(|a| a.0);
                    self.phase = Align;
                } else {
                    let base = self.maps[self.row / 11];
                    let mut q = base;
                    let delta = self.row % 11;
                    self.row += 1;
                    let n = q.n as i32 + 4 * (delta.div_ceil(2) as i32) * if delta % 2 == 0 { 1 } else { -1 };
                    if !(21..=177).contains(&n) {
                        return Ok(None);
                    }
                    q.n = n as usize;
                    q.g = q.fit(p, false);
                    q.h = q.fit(p, true);
                    let score = q.score(p) - delta as i32 * 2 - (self.row as i32 - 1) / 11 * 6;
                    self.fit.push((score, q));
                    if q.n == 21 && delta == 0 {
                        for g in [-0.14, -0.07, 0., 0.07, 0.14] {
                            for h in [-0.14, -0.07, 0., 0.07, 0.14] {
                                let map = Map { g, h, ..q };
                                self.fit.push((map.score(p) + map.edges(p) - 34, map));
                            }
                        }
                    }
                }
            }
            Align => {
                if self.variant == 0 {
                    if self.tries >= 8 || self.fit.is_empty() {
                        self.result = Some(Err(BAD));
                        self.phase = Clear;
                        return Ok(None);
                    }
                    self.map = self.fit.pop().ok_or(BAD)?.1;
                    self.tries += 1;
                }
                let q = self.map;
                self.grid.resize(q.n * q.n, 0);
                self.row = 0;
                self.best = (0, 0., 0.);
                self.phase = if self.variant == 1 {
                    self.map = Map { g: 0., h: 0., ..q };
                    Sample
                } else if q.n == 21 {
                    Sample
                } else {
                    Target
                };
            }
            Target => {
                self.map.seek(p, self.row, &mut self.best);
                self.row += 3;
                if self.row >= 19 {
                    self.map = self.map.aligned(p, self.best);
                    self.row = 0;
                    self.phase = Sample
                }
            }
            Sample => {
                let q = self.map;
                for _ in 0..(1000 / q.n) {
                    if self.row >= q.n {
                        break;
                    }
                    for x in 0..q.n {
                        self.grid[self.row * q.n + x] = q.sample(p, x as f32, self.row as f32)
                    }
                    self.row += 1;
                }
                if self.row == q.n {
                    self.phase = Check
                }
            }
            Check => {
                let n = self.map.n;
                if self.symbol.is_none() {
                    self.symbol = Symbol::new(n, &self.grid).ok()
                }
                if let Some(sym) = &mut self.symbol {
                    match sym.step(&self.grid) {
                        Ok(Some(r)) => {
                            self.result = Some(Ok(r));
                            self.phase = Clear;
                            return Ok(None);
                        }
                        Ok(None) => return Ok(None),
                        Err(_) => self.symbol = None,
                    }
                }
                if self.row == n {
                    for y in 0..n {
                        for x in 0..y {
                            self.grid.swap(y * n + x, x * n + y)
                        }
                    }
                    self.row += 1;
                } else {
                    self.variant = if self.variant == 0 && (self.map.g != 0. || self.map.h != 0.) { 1 } else { 0 };
                    self.phase = Align;
                }
            }
            Clear => {
                let cut = p.bytes.len().saturating_sub(32768);
                wipe(&mut p.bytes[cut..]);
                p.bytes.truncate(cut);
                if cut == 0 {
                    self.phase = End;
                    return self.result.take().unwrap_or(Err(BAD)).map(Some);
                }
            }
            End => return Err(BAD),
        }
        Ok(None)
    }
}
