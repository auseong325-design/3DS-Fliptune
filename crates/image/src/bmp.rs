// SPDX-License-Identifier: MIT
//! BMP: indexed, packed in runs, or with bit fields; also without the head of a file, and as it lies in an icon.
use super::*;

/// Pairs of how many and which, or after a zero what comes next
struct Runs {
    line: Vec<u8>,
    x: usize,
    /// So many rows further down it goes on.
    down: usize,
    over: bool,
}
impl Runs {
    fn row(&mut self, i: &mut File, four: bool) -> Res<()> {
        self.line.fill(0);
        self.down = self.down.saturating_sub(1);
        if self.down > 0 || self.over {
            return Ok(());
        }
        let w = self.line.len();
        while self.x <= w + 255 {
            let (n, v) = (i.byte()? as usize, i.byte()?);
            match (n, v) {
                (0, 0) => {
                    (self.x, self.down) = (0, 1);
                    return Ok(());
                }
                (0, 1) => {
                    self.over = true;
                    return Ok(());
                }
                (0, 2) => {
                    let (right, down) = (i.byte()? as usize, i.byte()? as usize);
                    self.x += right;
                    self.down = down;
                    if down > 0 {
                        return Ok(());
                    }
                    if right == 0 {
                        return Err(BAD);
                    }
                }
                _ => {
                    let (many, each) = if n == 0 { (v as usize, true) } else { (n, false) };
                    let mut two = v;
                    for k in 0..many {
                        if each && (!four || k % 2 == 0) {
                            two = i.byte()?
                        }
                        if let Some(p) = self.line.get_mut(self.x + k) {
                            *p = if !four { two } else { two >> (4 - 4 * (k % 2)) & 15 }
                        }
                    }
                    self.x += many;
                    // these end on an even byte
                    if each && (if four { many.div_ceil(2) } else { many }) % 2 == 1 {
                        i.byte()?;
                    }
                }
            }
        }
        Err(BAD)
    }
}

pub(super) struct Bmp {
    offset: u64,
    stride: usize,

    bits: usize,
    pal: Vec<Rgb>,
    masks: [(u32, u32); 3],
    x: usize,
    y: usize,
    packed: u8,
    runs: Option<Runs>,
    /// In an icon: the fourth byte says how solid a point is, or else a bit of these that it is none
    solid: bool,
    holes: Vec<u8>,
}
impl Bmp {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget, icon: bool) -> Res<Self> {
        let filed = i.be()? == 0x424d;
        let start = if filed { 14 } else { 0 };
        i.seek(10)?;
        let mut offset = i.word()?.swap_bytes() as u64;
        i.seek(start)?;
        let header = i.word()?.swap_bytes();
        let core = header == 12;
        if !matches!(header, 12 | 40 | 52 | 56 | 64 | 108 | 124) {
            return Err(Error::Unsupported("BMP header"));
        }
        let up = if core {
            i.skip(4)?;
            true
        } else {
            i.skip(4)?;
            i.word()?.swap_bytes() as i32 > 0
        };
        if i.be()?.swap_bytes() != 1 {
            return Err(BAD);
        }
        let bits = i.be()?.swap_bytes() as usize;
        if !matches!(bits, 1 | 2 | 4 | 8 | 16 | 24 | 32) {
            return Err(Error::Unsupported("BMP depth"));
        }
        let mut masks = if bits == 16 { [0x7c00, 0x3e0, 31] } else { [0xff0000, 0xff00, 255] };
        let (mut entries, mut runs) = (0, None);
        if !core {
            let compression = i.word()?.swap_bytes();
            i.skip(12)?;
            entries = i.word()?.swap_bytes() as usize;
            i.skip(4)?;
            match compression {
                0 => (),
                1 | 2 if bits == 8 / compression as usize && s.w <= 16000 => {
                    runs = Some(Runs { line: b.array(s.w, 0)?, x: 0, down: 0, over: false })
                }
                3 | 6 if bits == 16 || bits == 32 => {
                    for m in &mut masks {
                        *m = i.word()?.swap_bytes();
                        // At most 16 bits per component. Wider masks overflow conversion to eight bits.
                        if *m == 0 || *m >> m.trailing_zeros() > 65535 {
                            return Err(BAD);
                        }
                    }
                }
                _ => return Err(Error::Unsupported("BMP compression")),
            }
        }
        i.seek(i.at().max(start + header as u64))?;
        let mut pal = Vec::new();
        if bits <= 8 {
            if entries == 0 {
                entries = 1 << bits
            }
            if entries > 1 << bits {
                return Err(BAD);
            }
            pal = b.array(entries, [0; 3])?;
            for p in &mut pal {
                let b = i.byte()?;
                *p = [0, i.byte()?, b];
                p[0] = i.byte()?;
                if !core {
                    i.skip(1)?
                }
            }
        }
        if !filed {
            offset = i.at()
        }
        if offset < i.at() {
            return Err(BAD);
        }
        let masks = masks.map(|m: u32| {
            let shift = m.trailing_zeros();
            (shift, m >> shift)
        });
        if masks.iter().any(|&(_, n)| n > 65535 || n & (n + 1) != 0) {
            return Err(BAD);
        }
        let stride = (s.w * bits).div_ceil(32) * 4;
        s.flip = up;
        let solid = icon && bits == 32;
        let mut holes = Vec::new();
        if icon && !solid {
            holes = b.array(s.w.div_ceil(32) * 4 * s.h, 0)?;
            i.seek(offset + (stride * s.h) as u64)?;
            for v in &mut holes {
                *v = i.byte()?
            }
        }
        let mut new = Self { offset, stride, bits, pal, masks, x: 0, y: 0, packed: 0, runs, solid, holes };
        if new.runs.is_none() {
            (new.y, _) = new.rows_seen(s)
        } else {
            i.seek(offset)?
        }
        Ok(new)
    }
    /// The rows of the file from and to which somebody looks at the picture
    fn rows_seen(&self, s: &Scale) -> (usize, usize) {
        let [_, y0, _, y1] = s.region.unwrap_or([0, 0, 0, s.h]);
        if s.flip {
            (s.h - y1, s.h - y0)
        } else {
            (y0, y1)
        }
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        let (first, last) = self.rows_seen(s);
        if self.y >= last {
            return Ok(true);
        }
        if let Some(r) = &mut self.runs {
            if !i.ready(2 * s.w + 512)? {
                return Ok(false);
            }
            r.row(i, self.bits == 4)?;
            if self.y >= first {
                s.begin();
                let mut run = scale::Run::default();
                for (x, &k) in r.line.iter().enumerate() {
                    run.push(s, x, *self.pal.get(k as usize).ok_or(BAD)?)
                }
                run.flush(s, r.line.len());
                s.end(self.y, 1, false, false)
            }
            self.y += 1;
            return Ok(self.y == last);
        }
        let [x0, _, x1, _] = s.region.unwrap_or([0, 0, s.w, 0]);
        if self.x == 0 {
            // whole bytes, whatever the depth is
            self.x = x0 & !7;
            i.seek(self.offset + (self.y * self.stride + self.x * self.bits / 8) as u64)?;
            s.begin()
        }
        let mut run = scale::Run::default();
        for _ in 0..2048 {
            if !i.ready(4)? {
                break;
            }
            let p = match self.bits {
                24 | 32 if self.masks == [(16, 255), (8, 255), (0, 255)] => {
                    let b = i.byte()?;
                    let g = i.byte()?;
                    let r = i.byte()?;
                    match self.bits == 32 {
                        true if self.solid => s.over([r, g, b], i.byte()?),
                        true => {
                            i.skip(1)?;
                            [r, g, b]
                        }
                        false => [r, g, b],
                    }
                }
                16 | 32 => {
                    let d = if self.bits == 16 { i.be()?.swap_bytes() as u32 } else { i.word()?.swap_bytes() };
                    self.masks.map(|(shift, mask)| ((((d >> shift) & mask) * 255 + mask / 2) / mask) as u8)
                }
                n => {
                    let off = (self.x * n) & 7;
                    if off == 0 {
                        self.packed = i.byte()?
                    }
                    let k = (self.packed as usize >> (8 - off - n)) & ((1 << n) - 1);
                    *self.pal.get(k).ok_or(BAD)?
                }
            };
            let hole = self.holes.get(self.y * (s.w.div_ceil(32) * 4) + self.x / 8).copied().unwrap_or(0);
            run.push(s, self.x, if hole >> (7 - self.x % 8) & 1 == 1 { s.ground } else { p });
            self.x += 1;
            if self.x == x1 {
                run.flush(s, self.x);
                s.end(self.y, 1, false, false);
                self.x = 0;
                self.y += 1;
                break;
            }
        }
        run.flush(s, self.x);
        Ok(self.y == last)
    }
}
