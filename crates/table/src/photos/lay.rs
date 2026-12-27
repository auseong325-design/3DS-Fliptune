// SPDX-License-Identifier: GPL-3.0-only
//! What the worker makes of a decoded picture before it reaches the screens: RGB565 in tiles, a row of tiles at each step. A
//! small print of it comes out beside, so that nobody has to read the file a second time for that.
use alloc::vec::Vec;
use ft_base::{room, Error, Res};
use ft_draw::tiled;
use ft_image::Picture;
use ft_photo::Info;

pub fn colour([r, g, b]: [u8; 3]) -> u16 {
    (r as u16 >> 3) << 11 | (g as u16 >> 2) << 5 | b as u16 >> 3
}
/// The small picture in the head of a photo has the shape of a screen, with black bars where the photo is narrower. They go.
pub fn without_bars(p: Picture, i: &Info) -> Res<Picture> {
    let (w, h, iw, ih) = (p.w as u32, p.h as u32, i.w.max(1) as u32, i.h.max(1) as u32);
    let (wide, high) = if w * ih > h * iw { ((h * iw).div_ceil(ih), h) } else { (w, (w * ih).div_ceil(iw)) };
    // half a point more or less is no bar
    if w - wide < 2 && h - high < 2 || wide == 0 || high == 0 {
        return Ok(p);
    }
    let (x, y) = ((w - wide) / 2, (h - high) / 2);
    let mut rgb = room::zeros((wide * high * 3) as usize)?;
    for (to, y) in rgb.chunks_exact_mut(wide as usize * 3).zip(y..) {
        let at = ((y * w + x) * 3) as usize;
        to.copy_from_slice(p.rgb.get(at..at + to.len()).ok_or(Error::Short)?);
    }
    Ok(Picture { w: wide as u16, h: high as u16, rgb })
}

pub struct Laying {
    from: Picture,
    /// So many points of it become one, each way.
    by: usize,
    pair: Option<bool>,
    size: (usize, usize),
    y: usize,
    tiles: Vec<u8>,
    /// The small one: its size, and the sums and numbers of the points that fall on each of its own
    small: (usize, usize),
    sums: Vec<[u32; 4]>,
}
impl Laying {
    /// What is larger than `most` is made smaller by a whole number.
    /// `print`: the longest side of the small one, or 0 when nobody wants it
    pub fn new(from: Picture, most: (usize, usize), print: u16) -> Res<Laying> {
        Self::make(from, most, print, None)
    }
    fn make(from: Picture, most: (usize, usize), print: u16, pair: Option<bool>) -> Res<Laying> {
        let (w, h) = (from.w as usize, from.h as usize);
        if w == 0 || h == 0 || from.rgb.len() < w * h * 3 {
            return Err(Error::Short);
        }
        let by = w.div_ceil(most.0).max(h.div_ceil(most.1)).max(1);
        let size = match pair {
            Some(true) => (w.min(256), h),
            Some(false) => (w, h.min(256)),
            None => ((w / by).max(1), (h / by).max(1)),
        };
        if pair.is_some() && (by != 1 || size.0.max(size.1) > 256) {
            return Err(Error::TooBig);
        }
        let mut tiles = Vec::new();
        let n = size.0.next_multiple_of(8) * size.1.next_multiple_of(8) * 2;
        tiles.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
        let long = w.max(h).max(print as usize);
        let small = ((w * print as usize).div_ceil(long), (h * print as usize).div_ceil(long));
        let mut sums = Vec::new();
        sums.try_reserve_exact(small.0 * small.1).map_err(|_| Error::NoMemory)?;
        sums.resize(small.0 * small.1, [0; 4]);
        Ok(Laying { from, by, size, y: 0, tiles, small, sums, pair })
    }
    /// Reduce only along the LCD's short axis. A partial tile may need no reduction.
    pub fn detail(from: Picture, turned: bool) -> Res<Laying> {
        Self::make(from, (512, 512), 0, Some(turned))
    }
    /// True when it was the last row.
    pub fn step(&mut self) -> bool {
        let ((w, h), by, rgb, wide) = (self.size, self.by, &self.from.rgb[..], self.from.w as usize);
        let point = |x: usize, y: usize| {
            // the rim goes on outside, so that nothing dark comes in when it is drawn at another size
            let (x, y) = (x.min(w - 1), (self.y + y).min(h - 1));
            if let Some(turned) = self.pair {
                let (along, n, start, stride) =
                    if turned { (x, wide, y * wide, 1) } else { (y, self.from.h as usize, x, wide) };
                // Sample the centre of each output point, 9 fractional bits. At 512 this averages exact pairs.
                let at = if n > 256 { (2 * along + 1) * n - 256 } else { along << 9 };
                let a = 3 * (start + (at >> 9) * stride);
                let mix = at & 511;
                if mix == 0 {
                    return colour([rgb[a], rgb[a + 1], rgb[a + 2]]);
                }
                let b = a + 3 * stride;
                return colour(core::array::from_fn(|k| {
                    ((rgb[a + k] as usize * (512 - mix) + rgb[b + k] as usize * mix) >> 9) as u8
                }));
            }
            if by == 1 {
                let at = (y * wide + x) * 3;
                return colour([rgb[at], rgb[at + 1], rgb[at + 2]]);
            }
            let mut sum = [0u32; 3];
            for v in y * by..(y + 1) * by {
                for p in rgb[(v * wide + x * by) * 3..][..by * 3].as_chunks::<3>().0 {
                    (0..3).for_each(|k| sum[k] += p[k] as u32);
                }
            }
            colour(sum.map(|s| (s / (by * by) as u32) as u8))
        };
        self.tiles.extend(tiled(w.next_multiple_of(8), 8, point));
        // every second point each way is enough for the small one
        let rows = if self.sums.is_empty() { 0..0 } else { self.y * by..(self.y + 8).min(h) * by };
        for y in rows.step_by(2) {
            let to = &mut self.sums[y * self.small.1 / self.from.h as usize * self.small.0..][..self.small.0];
            let row = &rgb[y * wide * 3..][..wide * 3];
            let mut at = 0;
            for p in row.as_chunks::<6>().0 {
                let s = &mut to[at / wide];
                (s[0], s[1], s[2], s[3]) = (s[0] + p[0] as u32, s[1] + p[1] as u32, s[2] + p[2] as u32, s[3] + 1);
                at += 2 * self.small.0;
            }
        }
        self.y += 8;
        self.y >= h
    }
    /// The picture in tiles, and the small one as it is
    pub fn finish(self) -> Res<(Picture, Option<Picture>)> {
        let small = if self.sums.iter().all(|s| s[3] > 0) && !self.sums.is_empty() {
            let mut rgb = Vec::new();
            rgb.try_reserve_exact(self.sums.len() * 3).map_err(|_| Error::NoMemory)?;
            rgb.extend(self.sums.iter().flat_map(|s| [s[0] / s[3], s[1] / s[3], s[2] / s[3]].map(|v| v as u8)));
            Some(Picture { w: self.small.0 as u16, h: self.small.1 as u16, rgb })
        } else {
            None
        };
        Ok((Picture { w: self.size.0 as u16, h: self.size.1 as u16, rgb: self.tiles }, small))
    }
}

#[test]
fn short_axis_pairs_fit_one_texture() {
    for (w, h, turned) in [(256, 512, false), (512, 256, true), (1, 1, true)] {
        let mut rgb = alloc::vec![0;w as usize*h as usize*3];
        rgb[..3].fill(254);
        let mut l = Laying::detail(Picture { w, h, rgb }, turned).unwrap();
        while !l.step() {}
        let (p, small) = l.finish().unwrap();
        assert!(small.is_none() && p.w.max(p.h) <= 256 && p.rgb.capacity() <= 256 * 256 * 2);
        assert_eq!(u16::from_le_bytes([p.rgb[0], p.rgb[1]]), colour([if w == 1 { 254 } else { 127 }; 3]));
    }
}
