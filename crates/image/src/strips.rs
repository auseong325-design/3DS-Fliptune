// SPDX-License-Identifier: MIT
//! TIFF as programs on a computer write it: one picture in strips or tiles, plain or packed row by row, by LZW or by Deflate.
use super::*;
use crate::raster::{packbits, Feed};

/// Where the numbers of an entry lie
#[derive(Clone, Copy, Default)]
struct List {
    at: u64,
    n: u32,
    wide: bool,
}
#[derive(Clone, Copy)]
pub(super) struct Tiff {
    little: bool,
    bits: usize,
    each: usize,
    /// What the values mean: 0 white is nothing, 1 black is nothing, 2 red, green and blue, 3 an index, 5 ink
    means: u32,
    packed: u32,
    /// Each value is kept as what it differs from the one to its left
    differ: bool,
    /// How solid a point is: 0 nothing is said, 1 the colours are weakened by it already, 2 not yet
    alpha: u8,
    pub turn: u8,
    pub rows: usize,
    tile: usize,
    starts: List,
    sizes: List,
    map: List,
}

fn number<S: Source>(i: &mut Input<S>, little: bool, wide: bool) -> Res<u32> {
    Ok(match (wide, little) {
        (true, true) => i.word()?.swap_bytes(),
        (true, false) => i.word()?,
        (false, true) => i.be()?.swap_bytes() as u32,
        (false, false) => i.be()? as u32,
    })
}
pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(u32, u32, Tiff)> {
    i.seek(0)?;
    let little = i.byte()? == b'I';
    i.seek(4)?;
    let dir = number(i, little, true)? as u64;
    i.seek(dir)?;
    let n = number(i, little, false)? as u64;
    if n > 256 {
        return Err(BAD);
    }
    let (mut w, mut h, mut planes, mut fill) = (0, 0, 1, 1);
    let mut t = Tiff {
        little,
        bits: 1,
        each: 1,
        means: 1,
        packed: 1,
        differ: false,
        alpha: 0,
        turn: 1,
        rows: usize::MAX,
        tile: 0,
        starts: List::default(),
        sizes: List::default(),
        map: List::default(),
    };
    for k in 0..n {
        let at = dir + 2 + 12 * k;
        i.seek(at)?;
        let (tag, kind, n) = (number(i, little, false)?, number(i, little, false)?, number(i, little, true)?);
        let wide = match kind {
            3 => false,
            4 => true,
            _ => continue,
        };
        let long = n as u64 * if wide { 4 } else { 2 };
        let list = List { at: if long > 4 { number(i, little, true)? as u64 } else { at + 8 }, n, wide };
        if !matches!(tag, 256..=259 | 262 | 266 | 273 | 274 | 277..=279 | 284 | 317 | 320 | 322..=325 | 338) || n == 0 {
            continue;
        }
        i.seek(list.at)?;
        let v = number(i, little, wide)?;
        match tag {
            256 => w = v,
            257 => h = v,
            258 => t.bits = v as usize,
            259 => t.packed = v,
            262 => t.means = v,
            266 => fill = v,
            273 => t.starts = list,
            274 => t.turn = v.min(8) as u8,
            277 => t.each = v as usize,
            278 => t.rows = v.max(1) as usize,
            279 => t.sizes = list,
            284 => planes = v,
            317 => t.differ = v == 2,
            320 => t.map = list,
            322 => t.tile = v as usize,
            323 => t.rows = v as usize,
            324 => t.starts = list,
            325 => t.sizes = list,
            _ => t.alpha = v.min(3) as u8,
        }
    }
    let need = match t.means {
        0 | 1 => 1,
        2 => 3,
        3 if t.bits <= 8 && t.map.n as usize >= 3 << t.bits => 1,
        5 => 4,
        _ => 0,
    };
    let known = matches!(t.packed, 1 | 5 | 8 | 32773 | 32946) && fill == 1 && need > 0 && (need..=8).contains(&t.each);
    let depth = matches!(t.bits, 8 | 16) || t.each == 1 && matches!(t.bits, 1 | 2 | 4) && !t.differ;
    if !known || !depth || planes != 1 && t.each > 1 || t.starts.n == 0 {
        return Err(Error::Unsupported("TIFF"));
    }
    if t.tile > 32768 || t.rows == 0 || (t.tile != 0 && t.rows > 32768) {
        return Err(BAD);
    }
    t.rows = t.rows.min(h.max(1) as usize);
    if (t.starts.n as usize) < (h as usize).div_ceil(t.rows) {
        return Err(BAD);
    }
    if t.each == need {
        t.alpha = 0
    }
    Ok((w, h, t))
}
impl Tiff {
    fn list(&self, l: List, n: usize, i: &mut File, b: &mut Budget) -> Res<Vec<u32>> {
        i.seek(l.at)?;
        let mut out = b.array(n, 0)?;
        for v in &mut out {
            *v = number(i, self.little, l.wide)?
        }
        Ok(out)
    }
    /// All reds first, then all greens, then all blues
    pub fn colours(&self, i: &mut File, b: &mut Budget) -> Res<Vec<Rgb>> {
        if self.means != 3 {
            return Ok(Vec::new());
        }
        let n = 1 << self.bits;
        let all = self.list(self.map, 3 * n, i, b)?;
        let mut pal = b.array(n, [0; 3])?;
        pal.iter_mut().enumerate().for_each(|(at, p)| *p = [0, 1, 2].map(|k| (all[k * n + at] >> 8) as u8));
        Ok(pal)
    }
}

enum Way {
    Plain,
    Rows,
    Lzw(Lzw),
    Deflate(Deflate),
}
/// The rows of a picture one after another
pub(super) struct Strips {
    t: Tiff,
    starts: Vec<u32>,
    sizes: Vec<u32>,
    feed: Feed,
    need: usize,
    begun: bool,
    left: usize,
    raw: Vec<u8>,
    way: Way,
    // Keep just one horizontal band. Every tile shares the same decompressor.
    band: Vec<Rgb>,
    width: usize,
    filled: usize,
}
impl Strips {
    pub fn new(t: Tiff, w: usize, h: usize, i: &mut File, b: &mut Budget) -> Res<Strips> {
        let width = w;
        let mut band = Vec::new();
        let mut n = h.div_ceil(t.rows);
        let w = if t.tile == 0 {
            w
        } else {
            n *= w.div_ceil(t.tile);
            if n > t.starts.n as usize || n > 65536 {
                return Err(BAD);
            }
            band = b.array(w * t.rows, [0; 3])?;
            t.tile
        };
        let starts = t.list(t.starts, n, i, b)?;
        // who leaves the lengths out has everything in one piece up to the end
        let sizes = if t.sizes.n as usize >= n { t.list(t.sizes, n, i, b)? } else { b.array(n, u32::MAX)? };
        let way = match t.packed {
            1 => Way::Plain,
            5 => Way::Lzw(Lzw::new(b)?),
            32773 => Way::Rows,
            _ => {
                b.charge(48 * 1024)?;
                Way::Deflate(Deflate::new(false)?)
            }
        };
        let raw = b.array((w * t.each * t.bits).div_ceil(8), 0)?;
        // packed badly a row can be longer than it is
        let need = if t.packed == 1 { raw.len() } else { 2 * raw.len() + 1024 };
        Ok(Strips {
            band,
            width,
            filled: 0,
            t,
            starts,
            sizes,
            feed: Feed::new(0, need, b)?,
            need,
            begun: false,
            left: 0,
            raw,
            way,
        })
    }
    /// What row `y` needs is in memory. It comes after the one before it or at the beginning of a strip.
    pub fn ready(&mut self, src: &mut dyn Source, y: usize, pal: &[Rgb]) -> Res<bool> {
        let t = self.t;
        if t.tile == 0 {
            return self.prepare(src, y / t.rows, y.is_multiple_of(t.rows));
        }
        if !y.is_multiple_of(t.rows) {
            return Ok(true);
        }
        let cols = self.width.div_ceil(t.tile);
        let col = self.filled / t.rows;
        if col == cols {
            return Ok(true);
        }
        let row = self.filled % t.rows;
        if !self.prepare(src, y / t.rows * cols + col, row == 0)? {
            return Ok(false);
        }
        let mut band = core::mem::take(&mut self.band);
        let x = col * t.tile;
        let start = row * self.width + x;
        let n = (self.width - x).min(t.tile);
        let result = self.decode(pal, &mut band[start..start + n]);
        self.band = band;
        result?;
        self.filled += 1;
        Ok(false)
    }
    fn prepare(&mut self, src: &mut dyn Source, index: usize, first: bool) -> Res<bool> {
        if first && !self.begun {
            self.begun = true;
            self.feed.go(self.starts[index] as u64);
            self.left = self.sizes[index] as usize;
            match &mut self.way {
                Way::Lzw(l) => l.begin(),
                Way::Deflate(d) => d.again(),
                _ => {}
            }
        }
        self.feed.ready(src, self.need)
    }
    pub fn row(&mut self, pal: &[Rgb], line: &mut [Rgb], y: usize) -> Res<()> {
        if self.t.tile == 0 {
            return self.decode(pal, line);
        }
        let start = y % self.t.rows * self.width;
        line.copy_from_slice(&self.band[start..start + self.width]);
        self.filled = 0;
        Ok(())
    }
    fn decode(&mut self, pal: &[Rgb], line: &mut [Rgb]) -> Res<()> {
        let t = self.t;
        self.begun = false;
        match &mut self.way {
            Way::Plain => self.feed.bytes(&mut self.raw)?,
            Way::Rows => packbits(&mut self.feed, &mut self.raw)?,
            Way::Lzw(l) => l.fill(&mut self.feed, &mut self.raw)?,
            Way::Deflate(d) => {
                let mut done = 0;
                while done < self.raw.len() {
                    let some = if self.left > 0 { self.feed.some()? } else { &[] };
                    let n = some.len().min(self.left);
                    let (used, made, over) = d.decode(&some[..n], n == self.left, &mut self.raw[done..])?;
                    self.feed.used(used);
                    self.left -= used;
                    done += made;
                    if made == 0 && (over || used == 0) {
                        return Err(Error::Short);
                    }
                }
            }
        }
        let n = t.each;
        if t.differ && t.bits == 8 {
            for k in n..self.raw.len() {
                self.raw[k] = self.raw[k].wrapping_add(self.raw[k - n])
            }
        } else if t.differ {
            // added with the lower byte in front, whatever the file has
            let low = if t.little { u16::from_le } else { u16::from_be };
            let v = self.raw.as_chunks_mut::<2>().0;
            for k in n..v.len() {
                let sum = low(u16::from_ne_bytes(v[k])).wrapping_add(low(u16::from_ne_bytes(v[k - n])));
                v[k] = low(sum).to_ne_bytes()
            }
        }
        let raw = &self.raw;
        // of two bytes the higher one is enough
        let high = if t.bits == 16 && t.little { 1 } else { 0 };
        let value = |x: usize, k: usize| match t.bits {
            8 => raw[x * n + k],
            16 => raw[2 * (x * n + k) + high],
            b => raw[x * b / 8] >> (8 - b - x * b % 8) & ((1 << b) - 1),
        };
        for (x, p) in line.iter_mut().enumerate() {
            let (c, solid) = match t.means {
                2 => ([0, 1, 2].map(|k| value(x, k)), 3),
                3 => (*pal.get(value(x, 0) as usize).ok_or(BAD)?, 1),
                5 => {
                    let k = 255 - value(x, 3) as u16;
                    ([0, 1, 2].map(|i| ((255 - value(x, i) as u16) * k / 255) as u8), 4)
                }
                m => {
                    let v =
                        if t.bits < 8 { (value(x, 0) as usize * 255 / ((1 << t.bits) - 1)) as u8 } else { value(x, 0) };
                    ([if m == 0 { 255 - v } else { v }; 3], 1)
                }
            };
            *p = match t.alpha {
                1 => c.map(|v| v.saturating_add(255 - value(x, solid))),
                2 => white(c, value(x, solid)),
                _ => c,
            }
        }
        Ok(())
    }
}

/// Words of 9 to 12 bits, the highest bit first, and wider one word earlier than it would be needed: that is how TIFF has it
struct Lzw {
    before: Vec<u16>,
    last: Vec<u8>,
    /// What a word stands for comes out from the back
    out: Vec<u8>,
    many: usize,
    next: usize,
    width: u32,
    old: Option<usize>,
    bits: u32,
    held: u32,
}
impl Lzw {
    fn new(b: &mut Budget) -> Res<Lzw> {
        Ok(Lzw {
            before: b.array(4096, 0)?,
            last: b.array(4096, 0)?,
            out: b.array(4097, 0)?,
            many: 0,
            next: 258,
            width: 9,
            old: None,
            bits: 0,
            held: 0,
        })
    }
    fn begin(&mut self) {
        (self.many, self.bits, self.held) = (0, 0, 0);
        self.clear()
    }
    fn clear(&mut self) {
        (self.next, self.width, self.old) = (258, 9, None)
    }
    fn fill(&mut self, f: &mut Feed, to: &mut [u8]) -> Res<()> {
        for v in to {
            while self.many == 0 {
                while self.held < self.width {
                    self.bits = self.bits << 8 | f.byte()? as u32;
                    self.held += 8
                }
                self.held -= self.width;
                let word = (self.bits >> self.held) as usize & ((1 << self.width) - 1);
                match (word, self.old) {
                    (256, _) => self.clear(),
                    (257, _) => return Err(Error::Short),
                    (0..256, None) => {
                        (self.out[0], self.many) = (word as u8, 1);
                        self.old = Some(word)
                    }
                    (_, None) => return Err(BAD),
                    (_, Some(old)) => {
                        // a word that is only just being made ends as it begins
                        let new = word == self.next;
                        let mut at = if new { old } else { word };
                        if at >= self.next {
                            return Err(BAD);
                        }
                        let mut n = new as usize;
                        while at > 255 {
                            self.out[n] = self.last[at];
                            at = self.before[at] as usize;
                            n += 1
                        }
                        self.out[n] = at as u8;
                        if new {
                            self.out[0] = at as u8
                        }
                        self.many = n + 1;
                        if self.next < 4096 {
                            (self.before[self.next], self.last[self.next]) = (old as u16, at as u8);
                            self.next += 1
                        }
                        self.width = match self.next {
                            ..511 => 9,
                            511..1023 => 10,
                            1023..2047 => 11,
                            _ => 12,
                        };
                        self.old = Some(word)
                    }
                }
            }
            self.many -= 1;
            *v = self.out[self.many]
        }
        Ok(())
    }
}
