// SPDX-License-Identifier: MIT
//! DSPG v2. The front of the file lists three layers per page. Each layer
//! indexes independent baseline JPEGs in row order, with short edge tiles.
use super::*;

pub fn count(header: &[u8], len: u64) -> Res<u32> {
    let mut r = ft_base::Rd::new(header);
    if r.take(8)? != b"DSPG\x02\0\0\0" {
        return Err(BAD);
    }
    let n = r.u32le()?;
    if !(1..=65535).contains(&n) || r.u32le()? as u64 != len || len < 16 + n as u64 * 24 {
        return Err(BAD);
    }
    Ok(n)
}

fn layers<S: Source>(i: &mut Input<S>) -> Res<[(u64, u32, u32); 3]> {
    i.seek(0)?;
    let mut h = [0; 16];
    for byte in &mut h {
        *byte = i.byte()?
    }
    let n = count(&h, i.src.len())?;
    let mut a = [(0, 0, 0); 3];
    for (k, entry) in a.iter_mut().enumerate() {
        let at = i.word()?.swap_bytes() as u64;
        let w = i.be()?.swap_bytes() as u32;
        let h = i.be()?.swap_bytes() as u32;
        let tiles = w.div_ceil(256) * h.div_ceil(192);
        if w == 0
            || h == 0
            || w > 256 << k
            || h > 384 << k
            || at < 16 + n as u64 * 24
            || at + tiles as u64 * 8 > i.src.len()
        {
            return Err(BAD);
        }
        *entry = (at, w, h);
    }
    Ok(a)
}
pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(Kind, u32, u32)> {
    let (_, w, h) = layers(i)?[2];
    Ok((Kind::Pages, w, h))
}

struct Tile {
    jpeg: jpeg::Jpeg,
    scale: Scale,
    y: usize,
    done: bool,
}
pub(super) struct Page {
    offsets: Vec<[u64; 2]>,
    index: usize,
    tile: Option<Tile>,
    limit: usize,
}
impl Page {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        let a = layers(i)?;
        if a[2].1 as usize != s.w || a[2].2 as usize != s.h {
            return Err(BAD);
        }
        let mut level = 2;
        // Use smaller layers only where their samples fall on exactly the same grid.
        for (k, &(_, w, h)) in a.iter().enumerate().take(2) {
            let d = 4 >> k;
            if w as usize * d == s.w
                && h as usize * d == s.h
                && s.cw >= d * s.pic.w as usize
                && s.ch >= d * s.pic.h as usize
            {
                level = k;
                s.reduce(d);
                break;
            }
        }
        let (at, w, h) = a[level];
        let count = (w.div_ceil(256) * h.div_ceil(192)) as usize;
        i.seek(at)?;
        let mut offsets = b.array(count, [0; 2])?;
        for p in &mut offsets {
            let start = i.word()?.swap_bytes() as u64;
            let len = i.word()?.swap_bytes() as u64;
            if start < at + count as u64 * 8 || !(4..=262144).contains(&len) || start + len > i.src.len() {
                return Err(BAD);
            }
            *p = [start, len];
        }
        Ok(Self { offsets, index: 0, tile: None, limit: b.0 })
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        let Some(&[start, len]) = self.offsets.get(self.index) else { return Ok(true) };
        let cols = s.w.div_ceil(256);
        let (x, y) = (self.index % cols * 256, self.index / cols * 192);
        if let Some(t) = &mut self.tile {
            if !t.done {
                t.done = t.jpeg.step(i, &mut t.scale)?;
                return Ok(false);
            }
            let at = t.y * t.scale.w * 3;
            let row = &t.scale.pic.rgb[at..at + t.scale.w * 3];
            s.begin();
            s.put_all(x, row.as_chunks::<3>().0);
            t.y += 1;
            // Only edge cells may receive fractions from neighbouring tiles.
            let last = t.y == t.scale.h;
            s.end(y + t.y - 1, 1, true, last);
            if last {
                self.tile = None;
                self.index += 1;
            }
            return Ok(false);
        }
        let (w, h) = ((s.w - x).min(256), (s.h - y).min(192));
        if let Some([a, b, r, bottom]) = s.region {
            let d = s.factor();
            if x * d >= r || y * d >= bottom || (x + w) * d <= a || (y + h) * d <= b {
                self.index += 1;
                return Ok(false);
            }
        }
        (i.src.1, i.src.2, i.pos, i.end, i.start) = (start, len, 0, 0, 0);
        if i.be()? != 0xffd8 {
            return Err(BAD);
        }
        i.seek(0)?;
        let mut b = Budget(self.limit);
        let mut scale = Scale::new(w, h, Fit { w: w as u16, h: h as u16, fill: false }, &mut b)?;
        let jpeg = jpeg::Jpeg::new(i, &mut scale, &mut b)?;
        self.tile = Some(Tile { jpeg, scale, y: 0, done: false });
        Ok(false)
    }
}
