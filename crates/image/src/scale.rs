// SPDX-License-Identifier: MIT
use super::*;

// Coordinates in output-width units. An input cell covers exactly 'out' units.
// Clipping at the centre of the source keeps the accumulator independent of input height.
pub(super) struct Scale {
    pub ground: Rgb,
    pub map: Option<colour::Map>,
    pub w: usize,
    pub h: usize,
    pub pic: Picture,
    pub any: bool,
    pub flip: bool,
    pub cw: usize,
    pub ch: usize,
    pub region: Option<[usize; 4]>,
    x0: usize,
    y0: usize,
    d: usize,
    cursor: usize,
    sum: Vec<[i32; 3]>,
    line: Vec<[i32; 3]>,
    row: usize,
    // Signed deltas from grey keep missing pixels neutral across passes.
    // Q23 horizontal normalization, Q6 row sums and Q24 vertical normalization.
    fx: i32,
    fy: i64,
    pending: Option<Row>,
}
struct Row {
    a: usize,
    end: usize,
    flush: usize,
    add: bool,
}
impl Scale {
    pub fn new(w: usize, h: usize, fit: Fit, b: &mut Budget) -> Res<Self> {
        let (mut x, mut y) = (fit.w as usize, fit.h as usize);
        let (mut cw, mut ch) = (w, h);
        if w * y > h * x {
            if fit.fill {
                cw = ((h * x + y / 2) / y).max(1)
            } else {
                y = ((h * x + w / 2) / w).max(1)
            }
        } else if fit.fill {
            ch = ((w * y + x / 2) / x).max(1)
        } else {
            x = ((w * y + h / 2) / h).max(1)
        }
        let pic = Picture { w: x as u16, h: y as u16, rgb: b.array(x * y * 3, 128)? };
        Ok(Self {
            ground: [255; 3],
            map: None,
            w,
            h,
            pic,
            any: false,
            flip: false,
            cw,
            ch,
            region: None,
            x0: (w - cw) * x / 2,
            y0: (h - ch) * y / 2,
            d: 1,
            cursor: 0,
            sum: b.array(x, [0; 3])?,
            line: b.array(x, [0; 3])?,
            row: usize::MAX,
            fx: (((1 << 23) + cw / 2) / cw) as i32,
            fy: (((1 << 24) + ch / 2) / ch) as i64,
            pending: None,
        })
    }
    pub fn locate(&mut self, w: usize, h: usize, x: usize, y: usize) {
        self.region = Some([x, y, x + self.w, y + self.h]);
        self.x0 += x * self.pic.w as usize;
        self.y0 += y * self.pic.h as usize;
        self.w = w;
        self.h = h;
    }
    pub fn over(&self, rgb: Rgb, a: u8) -> Rgb {
        colour::over(self.map.as_ref(), rgb, a, self.ground)
    }
    pub fn factor(&self) -> usize {
        self.d
    }
    pub fn reduce(&mut self, d: usize) {
        // Keep fractional crop origins even for odd JPEG dimensions.
        self.w = self.w.div_ceil(d);
        self.h = self.h.div_ceil(d);
        self.d = d;
    }
    pub fn begin(&mut self) {
        self.cursor = 0;
        self.line.fill([0; 3])
    }
    #[inline]
    pub fn put(&mut self, x: usize, p: Rgb) {
        let width = self.line.len() * self.d;
        let mut a = (x * width).saturating_sub(self.x0);
        let end = ((x + 1) * width).saturating_sub(self.x0).min(self.line.len() * self.cw);
        if a >= end {
            return;
        }
        let mut j = self.cursor;
        while (j + 1) * self.cw <= a {
            j += 1
        }
        self.cursor = j;
        while a < end {
            let z = end.min((j + 1) * self.cw);
            for (v, c) in self.line[j].iter_mut().zip(p) {
                *v += (c as i32 - 128) * (z - a) as i32
            }
            j += 1;
            a = z;
        }
    }
    /// The same as `put` for one point after the other
    pub fn put_all(&mut self, mut x: usize, mut all: &[Rgb]) {
        let width = self.line.len() * self.d;
        while let Some((&p, rest)) = all.split_first().filter(|_| width > self.cw || x * width < self.x0) {
            self.put(x, p);
            (x, all) = (x + 1, rest);
        }
        if all.is_empty() {
            return;
        }
        // now a point is no wider than an output cell and lies in one of them or in two
        let (a, mut j) = (x * width - self.x0, self.cursor);
        while (j + 1) * self.cw <= a {
            j += 1
        }
        let mut left = (j + 1) * self.cw - a;
        let Some(mut cell) = self.line.get_mut(j) else { return };
        let mut sum = *cell;
        let add = |s: &mut [i32; 3], p: Rgb, n: usize| {
            for (s, c) in s.iter_mut().zip(p) {
                *s += (c as i32 - 128) * n as i32
            }
        };
        for &p in all {
            if width < left {
                add(&mut sum, p, width);
                left -= width;
                continue;
            }
            add(&mut sum, p, left);
            *cell = sum;
            j += 1;
            let Some(next) = self.line.get_mut(j) else { return };
            (sum, cell) = (*next, next);
            add(&mut sum, p, width - left);
            left += self.cw - width;
        }
        *cell = sum;
        self.cursor = j;
    }
    // Interlaced passes contribute to the same destination, rounded once per pass.
    pub fn end(&mut self, y: usize, dy: usize, add: bool, last: bool) {
        let h = self.pic.h as usize * self.d;
        let origin = if self.flip { self.h * h - self.ch * h - self.y0 } else { self.y0 };
        let a = (y * h).saturating_sub(origin);
        let end = ((y + 1) * h).saturating_sub(origin).min(self.pic.h as usize * self.ch);
        let flush = if last { usize::MAX } else { ((y + dy) * h).saturating_sub(origin) };
        self.pending = Some(Row { a, end, flush, add });
        self.advance()
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    // Limit expansion too. A single source pixel may fill the entire field.
    pub fn advance(&mut self) {
        let Some(Row { mut a, end, flush, add }) = self.pending.take() else { return };
        let mut points = 0;
        while a < end {
            if points >= 1536 {
                self.pending = Some(Row { a, end, flush, add });
                break;
            }
            points += self.line.len();
            let j = a / self.ch;
            if self.row != j {
                self.row = j;
                self.sum.fill([0; 3])
            }
            let z = end.min((j + 1) * self.ch);
            for (l, s) in self.line.iter().zip(&mut self.sum) {
                for k in 0..3 {
                    s[k] += ((l[k] * self.fx + (1 << 16)) >> 17) * (z - a) as i32
                }
            }
            if flush >= (j + 1) * self.ch || z == (j + 1) * self.ch {
                let out = if self.flip { self.pic.h as usize - 1 - j } else { j };
                let off = out * self.line.len() * 3;
                for (c, &v) in self.pic.rgb[off..].iter_mut().zip(self.sum.as_flattened()) {
                    let n = ((v as i64 * self.fy + (1 << 29)) >> 30) as i32;
                    let base = if add { *c as i32 } else { 128 };
                    *c = (base + n).clamp(0, 255) as u8
                }
                self.any = true;
                self.row = usize::MAX;
            }
            a = z;
        }
    }
}
/// A small group of adjacent pixels between yields, without a second full row.
#[derive(Default)]
pub(super) struct Run {
    points: [Rgb; 32],
    len: usize,
}
impl Run {
    #[inline]
    pub fn push(&mut self, s: &mut Scale, x: usize, p: Rgb) {
        self.points[self.len] = p;
        self.len += 1;
        if self.len == self.points.len() {
            self.flush(s, x + 1);
        }
    }
    #[inline]
    pub fn flush(&mut self, s: &mut Scale, end: usize) {
        if self.len != 0 {
            s.put_all(end - self.len, &self.points[..self.len]);
            self.len = 0;
        }
    }
}

#[test]
fn a_line_at_once() {
    for (w, to, fill, d) in
        [(1200, 300, false, 2), (1200, 290, true, 1), (37, 36, true, 1), (90, 200, true, 1), (1000, 7, false, 8)]
    {
        let mut b = Budget(1 << 20);
        let fit = Fit { w: to, h: 50, fill };
        let mut two = [(); 2].map(|_| Scale::new(w, 400, fit, &mut b).unwrap());
        two.iter_mut().for_each(|s| s.reduce(d));
        let all: Vec<Rgb> = (0..w.div_ceil(d)).map(|x| [x as u8, (x * 7) as u8, (x * x) as u8]).collect();
        for (x, &p) in all.iter().enumerate() {
            two[0].put(x, p)
        }
        // in pieces, as the decoders hand it over
        for (i, part) in all.chunks(33).enumerate() {
            two[1].put_all(i * 33, part)
        }
        assert_eq!(two[0].line, two[1].line, "{w} {to}");
    }
}

/// A frame already decoded to straight BGRA. Convert only the requested result to RGB.
pub struct Frame(Scale, usize);
impl Frame {
    pub fn new(w: u16, h: u16, fit: Fit, limit: usize) -> Res<(Self, usize)> {
        if w == 0 || h == 0 || w.max(h) > 16384 || fit.w == 0 || fit.h == 0 || fit.w.max(fit.h) > 1024 {
            return Err(Error::TooBig);
        }
        let mut b = Budget(limit);
        b.charge(size_of::<Self>())?;
        let scale = Scale::new(w as usize, h as usize, fit, &mut b)?;
        Ok((Self(scale, 0), b.0))
    }
    pub fn ground(&mut self, rgb: Rgb) {
        self.0.ground = rgb
    }
    pub fn webp(&mut self, src: &mut dyn Source, left: usize) -> Res<usize> {
        self.0.map = colour::webp(src, left)?;
        Ok(if self.0.map.is_some() { left.saturating_sub(16384) } else { left })
    }
    pub fn step(&mut self, bgra: &[u8]) -> Res<bool> {
        let Self(s, y) = self;
        if s.pending() {
            s.advance()
        } else if *y < s.h {
            let start = *y * s.w * 4;
            let row = bgra.get(start..start + s.w * 4).ok_or(Error::Short)?;
            s.begin();
            let mut run = Run::default();
            for (x, &[b, g, r, a]) in row.as_chunks::<4>().0.iter().enumerate() {
                run.push(s, x, s.over([r, g, b], a))
            }
            run.flush(s, s.w);
            s.end(*y, 1, false, false);
            *y += 1;
        }
        Ok(*y == s.h && !s.pending())
    }
    pub fn take(self) -> Res<Picture> {
        if self.1 != self.0.h || self.0.pending() {
            return Err(Error::Short);
        }
        Ok(self.0.pic)
    }
}
