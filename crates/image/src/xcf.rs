// SPDX-License-Identifier: MIT
//! One flattened GIMP layer. A band of 64 rows is enough to put tiles in display order.
use super::*;

pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(Kind, u32, u32)> {
    i.seek(4)?;
    if i.word()? != 0x20786366 || i.byte()? != 32 {
        return Err(BAD);
    }
    i.skip(5)?;
    Ok((Kind::Raster, i.word()?, i.word()?))
}
fn props(i: &mut File) -> Res<u8> {
    let mut compression = 0;
    for _ in 0..256 {
        let (key, len) = (i.word()?, i.word()? as usize);
        match (key, len) {
            (0, 0) => return Ok(compression),
            (17, 1) => compression = i.byte()?,
            (6, 4) if i.word()? != 255 => return Err(Error::Unsupported("layer opacity")),
            (6, 4) => (),
            _ => i.skip(len)?,
        }
    }
    Err(BAD)
}
pub(super) struct Layer {
    offsets: Vec<u64>,
    band: Vec<Rgb>,
    tile: Vec<u8>,
    packed: Vec<u8>,
    loaded: usize,
    n: usize,
    step: usize,
    method: u8,
    x: usize,
    y: usize,
}
impl Layer {
    pub fn open(i: &mut File, s: &Scale, b: &mut Budget) -> Res<Self> {
        i.seek(9)?;
        let mut v = [0; 4];
        for c in &mut v {
            *c = i.byte()?
        }
        if i.byte()? != 0 {
            return Err(BAD);
        }
        let ver = match &v {
            b"file" => 0,
            [b'v', b'0', d @ b'0'..=b'9', u @ b'0'..=b'9'] => 10 * (d - 48) + (u - 48),
            _ => return Err(BAD),
        };
        let size = |i: &mut File| -> Res<()> {
            if i.word()? as usize != s.w || i.word()? as usize != s.h {
                return Err(Error::Unsupported("layer bounds"));
            }
            Ok(())
        };
        let offset = |i: &mut File| -> Res<u64> {
            let high = if ver >= 11 { i.word()? as u64 } else { 0 };
            Ok(high << 32 | i.word()? as u64)
        };
        size(i)?;
        if i.word()? > 1 {
            return Err(Error::Unsupported("indexed XCF"));
        }
        let step = match ver {
            0..=3 => 1,
            7.. => match i.word()? {
                150 => 1,
                250 => 2,
                _ => return Err(Error::Unsupported("XCF precision")),
            },
            _ => return Err(Error::Unsupported("XCF version")),
        };
        let method = props(i)?;
        if method > 2 {
            return Err(Error::Unsupported("XCF compression"));
        }
        let layer = offset(i)?;
        if layer == 0 || offset(i)? != 0 {
            return Err(Error::Unsupported("XCF layers"));
        }
        i.seek(layer)?;
        size(i)?;
        let n = match i.word()? {
            0 => 3,
            1 => 4,
            2 => 1,
            3 => 2,
            _ => return Err(BAD),
        };
        let len = i.word()? as usize;
        i.skip(len)?;
        props(i)?;
        let hierarchy = offset(i)?;
        if hierarchy == 0 || offset(i)? != 0 {
            return Err(Error::Unsupported("layer mask"));
        }
        i.seek(hierarchy)?;
        size(i)?;
        if i.word()? as usize != n * step {
            return Err(BAD);
        }
        let level = offset(i)?;
        i.seek(level)?;
        size(i)?;
        let mut offsets = b.array(s.w.div_ceil(64) * s.h.div_ceil(64), 0u64)?;
        for p in &mut offsets {
            *p = offset(i)?;
            if *p == 0 || *p >= i.src.len() {
                return Err(BAD);
            }
        }
        if offset(i)? != 0 {
            return Err(BAD);
        }
        let tile = 4096 * n * step;
        let band = b.array(s.w * s.h.min(64), [0; 3])?;
        if method == 2 {
            b.charge(65536 + tile * 2)?
        }
        Ok(Self {
            offsets,
            band,
            tile: b.array(tile, 0)?,
            packed: b.array(2 * tile + 256, 0)?,
            loaded: 0,
            n,
            step,
            method,
            x: 0,
            y: 0,
        })
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        if self.y.is_multiple_of(64) && self.x < s.w {
            let index = self.y / 64 * s.w.div_ceil(64) + self.x / 64;
            let start = self.offsets[index];
            let end = self.offsets.get(index + 1).copied().unwrap_or(i.src.len());
            let length = end.checked_sub(start).ok_or(BAD)?.min(self.packed.len() as u64) as usize;
            // A 16-bit RGBA tile can take more than one card read, especially with literal runs.
            let to = length.min(self.loaded + BUFFER);
            let got = i.src.read_at(start + self.loaded as u64, &mut self.packed[self.loaded..to])?;
            if got == 0 || got > to - self.loaded {
                return Err(Error::Short);
            }
            self.loaded += got;
            if self.loaded != length {
                return Ok(false);
            }
            self.loaded = 0;
            let (w, h) = ((s.w - self.x).min(64), (s.h - self.y).min(64));
            let count = w * h;
            let bytes = self.n * self.step;
            let len = count * bytes;
            let data = &self.packed[..length];
            let raw = match self.method {
                0 => data.get(..len).ok_or(BAD)?,
                1 => {
                    rle(data, &mut self.tile[..len])?;
                    &self.tile[..len]
                }
                _ => {
                    let decoded = zlib(data, len)?;
                    if decoded.len() != len {
                        return Err(BAD);
                    }
                    self.tile[..len].copy_from_slice(&decoded);
                    &self.tile[..len]
                }
            };
            for p in 0..count {
                let c = |k: usize| {
                    let j = k * self.step;
                    raw[if self.method == 1 { j * count + p } else { p * bytes + j }]
                };
                let rgb = if self.n < 3 { [c(0); 3] } else { [c(0), c(1), c(2)] };
                self.band[p / w * s.w + self.x + p % w] =
                    if self.n.is_multiple_of(2) { white(rgb, c(self.n - 1)) } else { rgb };
            }
            self.x += w;
            return Ok(false);
        }
        let at = self.y % 64 * s.w;
        s.begin();
        s.put_all(0, &self.band[at..at + s.w]);
        s.end(self.y, 1, false, false);
        self.y += 1;
        if self.y.is_multiple_of(64) {
            self.x = 0
        }
        Ok(self.y == s.h)
    }
}
fn rle(mut src: &[u8], mut out: &mut [u8]) -> Res<()> {
    while !out.is_empty() {
        let (&k, tail) = src.split_first().ok_or(BAD)?;
        src = tail;
        let n = match k {
            127 | 128 => {
                let (a, b) = src.split_at_checked(2).ok_or(BAD)?;
                src = b;
                u16::from_be_bytes([a[0], a[1]]) as usize
            }
            0..127 => k as usize + 1,
            _ => 256 - k as usize,
        };
        if n == 0 || n > out.len() {
            return Err(BAD);
        }
        let (a, b) = out.split_at_mut(n);
        out = b;
        if k < 128 {
            let (&x, tail) = src.split_first().ok_or(BAD)?;
            src = tail;
            a.fill(x)
        } else {
            let (x, tail) = src.split_at_checked(n).ok_or(BAD)?;
            src = tail;
            a.copy_from_slice(x)
        }
    }
    Ok(())
}
