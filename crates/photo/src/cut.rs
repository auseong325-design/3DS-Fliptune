// SPDX-License-Identifier: MIT
//! Closed lasso in source pixels. Nonzero winding keeps overlapping loops filled.
use super::*;
use core::ops::Deref;
use ft_drawer::page::Page;
use ft_image::Picture;
/// Points of the white rim and the line round it, and of the longer side within them
const RIM: usize = 3;
const SIDE: usize = 58;
/// The picture and the path may be borrowed, or belong to it (`Box<Picture>`, `Vec`).
pub struct Sticker<I, P> {
    image: I,
    path: P,
    /// Twice as large as a stamp when it is only looked at
    times: usize,
    bounds: [usize; 4],
    crossings: Vec<(i32, i16)>,
    mask: Vec<u8>,
    page: Page,
    row: usize,
    paint: bool,
    area: usize,
}
/// The box round a line, and how large the sticker in it becomes. An error when the line goes round nothing.
fn frame(image: &Picture, path: &[[u16; 2]], times: usize) -> Res<([usize; 4], usize, usize)> {
    if path.len() < 3
        || path.len() > 1024
        || image.w.max(image.h) > 32768
        || image.rgb.len() != image.w as usize * image.h as usize * 3
    {
        return Err(BAD);
    }
    let (mut x, mut y, mut r, mut b) = (image.w, image.h, 0, 0);
    for &[u, v] in path {
        if u > image.w || v > image.h {
            return Err(BAD);
        }
        x = x.min(u);
        y = y.min(v);
        r = r.max(u);
        b = b.max(v);
    }
    let (cw, ch) = ((r - x) as usize, (b - y) as usize);
    let longest = cw.max(ch).max(SIDE);
    let size = |v: usize| (v * SIDE * times + longest / 2) / longest;
    let (w, h, rim) = (size(cw), size(ch), RIM * times);
    if w.min(h) < 4 * times {
        return Err(BAD);
    }
    Ok(([x as usize, y as usize, cw, ch], w + 2 * rim, h + 2 * rim))
}
/// Can a sticker be cut out along this line? `Sticker::new` keeps the picture when it cannot.
pub fn is_line(image: &Picture, path: &[[u16; 2]]) -> bool {
    frame(image, path, 1).is_ok()
}
impl<I: Deref<Target = Picture>, P: AsRef<[[u16; 2]]>> Sticker<I, P> {
    pub fn new(image: I, points: P) -> Res<Self> {
        Self::sized(image, points, 1)
    }
    /// The same sticker as it is seen when it is held in the hand: twice as many points, 128 x 128 at most, and only a hint of a
    /// line round its rim. It is no stamp.
    pub fn held(image: I, points: P) -> Res<Self> {
        Self::sized(image, points, 2)
    }
    fn sized(image: I, points: P, times: usize) -> Res<Self> {
        let path = points.as_ref();
        let (bounds, w, h) = frame(&image, path, times)?;
        let mut flat = Vec::new();
        flat.try_reserve_exact(w * h).map_err(|_| Error::NoMemory)?;
        flat.resize(w * h, 0);
        let mut crossings = Vec::new();
        crossings.try_reserve_exact(path.len()).map_err(|_| Error::NoMemory)?;
        Ok(Self {
            image,
            path: points,
            times,
            bounds,
            crossings,
            mask: bytes(w * h)?,
            page: Page { w, h, flat, ..Page::default() },
            row: 0,
            paint: false,
            area: 0,
        })
    }
    fn cover(&mut self) {
        let [x, y, cw, ch] = self.bounds;
        let rim = RIM * self.times;
        let (w, h) = (self.page.w - 2 * rim, self.page.h - 2 * rim);
        // Sample four subrows and four columns per output pixel.
        let sy = self.row % 4;
        let row = self.row / 4;
        let py = (row * 8 + sy * 2 + 1) * ch;
        let path = self.path.as_ref();
        let mut prev = path[path.len() - 1];
        self.crossings.clear();
        for &next in path {
            let ay = (prev[1] as usize - y) * 8 * h;
            let by = (next[1] as usize - y) * 8 * h;
            if (ay <= py) != (by <= py) {
                let dx = next[0] as i64 - prev[0] as i64;
                let a = (prev[0] as i64 - x as i64) * 8 * w as i64;
                let cross = a + dx * (py as i64 - ay as i64) * 8 * w as i64 / (by as i64 - ay as i64);
                self.crossings.push((cross as i32, if ay < by { 1 } else { -1 }));
            }
            prev = next;
        }
        self.crossings.sort_unstable();
        let mut wind = 0i16;
        let mut j = 0;
        for u in 0..w * 4 {
            let px = ((u * 2 + 1) * cw) as i32;
            while j < self.crossings.len() && self.crossings[j].0 <= px {
                wind += self.crossings[j].1;
                j += 1
            }
            if wind != 0 {
                self.area += 1;
                self.mask[(row + rim) * self.page.w + rim + u / 4] += 1
            }
        }
    }
    pub fn mask(&self) -> &[u8] {
        &self.mask
    }
    pub fn size(&self) -> [usize; 2] {
        [self.page.w, self.page.h]
    }
    pub fn step(&mut self) -> Res<bool> {
        if !self.paint {
            if self.row < (self.page.h - 2 * RIM * self.times) * 4 {
                self.cover();
                self.row += 1;
                return Ok(false);
            }
            if self.area < 40 * 16 * self.times * self.times {
                return Err(BAD);
            }
            self.row = 0;
            self.paint = true
        }
        let (w, h) = (self.page.w, self.page.h);
        if self.row == h {
            return Ok(true);
        }
        let [x0, y0, cw, ch] = self.bounds;
        let (y, rim) = (self.row, RIM * self.times);
        // where the white ends and the line round it
        let (white, line, grey) = if self.times == 1 {
            (5, 10, 0x8000 | 18 | 17 << 5 | 18 << 10)
        } else {
            (26, 36, 0x8000 | 26 | 26 << 5 | 25 << 10)
        };
        for x in 0..w {
            let index = y * w + x;
            let coverage = self.mask[index] as u32;
            if coverage != 0 {
                let mut sum = [0u32; 3];
                for sy in [1, 3] {
                    let v = y0 + ((y - rim) * 4 + sy) * ch / (4 * (h - 2 * rim));
                    for sx in [1, 3] {
                        let u = x0 + ((x - rim) * 4 + sx) * cw / (4 * (w - 2 * rim));
                        let p = 3 * (v * self.image.w as usize + u);
                        for (k, c) in sum.iter_mut().enumerate() {
                            *c += self.image.rgb[p + k] as u32
                        }
                    }
                }
                let [r, g, b] = sum.map(|s| ((s * coverage + 1020 * (16 - coverage) + 256) / 512).min(31) as u16);
                self.page.flat[index] = 0x8000 | r | g << 5 | b << 10;
            } else {
                let mut near = 99;
                for v in y.saturating_sub(rim)..=(y + rim).min(h - 1) {
                    for u in x.saturating_sub(rim)..=(x + rim).min(w - 1) {
                        if self.mask[v * w + u] > 0 {
                            near = near.min(v.abs_diff(y).pow(2) + u.abs_diff(x).pow(2))
                        }
                    }
                }
                self.page.flat[index] = match near {
                    n if n <= white => 0xffff,
                    n if n <= line => grey,
                    _ => 0,
                };
            }
        }
        self.row += 1;
        Ok(self.row == h)
    }
    pub fn finish(self) -> Res<Page> {
        self.back().1
    }
    /// The sticker, and the picture that it was cut out of
    pub fn back(self) -> (I, Res<Page>) {
        let whole = self.paint && self.row == self.page.h;
        (self.image, if whole { Ok(self.page) } else { Err(Error::Short) })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ft_drawer::{stamps, store::Place};
    /// What is held in the hand is the same piece as the stamp, with more points.
    #[test]
    fn held() {
        let p = Picture { w: 320, h: 240, rgb: (0..320 * 240 * 3).map(|i| (i / 960) as u8).collect() };
        let path = [[120, 60], [200, 60], [250, 90], [250, 150], [200, 180], [120, 180], [70, 150], [70, 90]];
        let all = |mut s: Sticker<&Picture, &[[u16; 2]; 8]>| {
            while !s.step().unwrap() {}
            s.finish().unwrap()
        };
        let (stamp, held) = (all(Sticker::new(&p, &path).unwrap()), all(Sticker::held(&p, &path).unwrap()));
        assert_eq!((stamp.w, held.w), (64, 128));
        assert!((held.h as i32 - 2 * stamp.h as i32).abs() <= 1);
        for y in 0..stamp.h.min(held.h / 2) {
            for x in 1..63 {
                let (a, b) = (stamp.flat[y * 64 + x], held.flat[2 * y * 128 + 2 * x]);
                let green = |c: u16| (c >> 5 & 31) as i32;
                let deep = x.abs_diff(32).pow(2) * 4 + y.abs_diff(stamp.h / 2).pow(2) * 9 < 2400;
                assert!(!deep || (green(a) - green(b)).abs() <= 1, "{x} {y}");
            }
        }
    }
    #[test]
    fn round_trip() {
        let p = Picture { w: 320, h: 240, rgb: alloc::vec![0;320*240*3] };
        let path = [[0, 0], [320, 120], [10, 240], [0, 0], [320, 120], [10, 240]];
        let mut cut = Sticker::new(&p, &path).unwrap();
        while !cut.step().unwrap() {}
        assert!(cut.mask().iter().any(|v| (1..16).contains(v)));
        let page = cut.finish().unwrap();
        assert_eq!(page.w, 64);
        for c in [0, 0x8000, 0xffff] {
            assert!(page.flat.contains(&c))
        }
        let fs = ft_base::Mem::new();
        let name = stamps::save(&fs, None, &page).unwrap();
        assert_eq!(stamps::read(&fs, Place::Ctr, &name).unwrap().flat, page.flat);
        assert!(fs.paths().iter().all(|p| p.starts_with("/3ds/Fliptune/")));
    }
}
