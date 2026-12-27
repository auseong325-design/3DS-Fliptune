// SPDX-License-Identifier: MIT
//! JPEG-LS lossless, default thresholds, grayscale or RGB interleaved by row.
use super::*;

#[derive(Clone, Copy)]
struct Context {
    count: i32,
    sum: i32,
    bias: i32,
    correct: i32,
}
impl Context {
    fn update(&mut self, magnitude: i32, bias: i32) {
        self.sum += magnitude;
        self.bias += bias;
        if self.count == 64 {
            self.count = 32;
            self.sum >>= 1;
            self.bias >>= 1;
        }
        self.count += 1;
    }
}
#[derive(Default)]
struct Bits {
    byte: u8,
    left: u8,
    stuffed: bool,
}
impl Bits {
    fn read(&mut self, f: &mut raster::Feed, n: u32) -> Res<i32> {
        let mut result = 0;
        for _ in 0..n {
            if self.left == 0 {
                self.byte = f.byte()?;
                if self.stuffed && self.byte >= 128 {
                    return Err(BAD);
                }
                self.left = 8 - self.stuffed as u8;
                self.stuffed = self.byte == 255;
            }
            self.left -= 1;
            result = result * 2 + i32::from(self.byte >> self.left & 1);
        }
        Ok(result)
    }
    fn code(&mut self, f: &mut raster::Feed, bits: u32, ctx: Context, extra: i32, shorter: u32) -> Res<(i32, bool)> {
        let mut k = 0;
        while ctx.count << k < ctx.sum + extra {
            if k == 17 {
                return Err(BAD);
            }
            k += 1;
        }
        let limit = bits * 3 - 1 - shorter;
        for zeros in 0..=limit {
            if self.read(f, 1)? == 0 {
                continue;
            }
            let v = if zeros == limit { self.read(f, bits)? + 1 } else { ((zeros as i32) << k) + self.read(f, k)? };
            if v > 1 << bits {
                return Err(BAD);
            }
            return Ok((v, k == 0));
        }
        Err(BAD)
    }
}
pub(super) struct Ls {
    f: raster::Feed,
    bits: Bits,
    ctx: Vec<Context>,
    rows: Vec<i32>,
    depth: u32,
    channels: usize,
    run: [u32; 3],
    prev: [i32; 3],
    y: usize,
    w: usize,
    line: Vec<Rgb>,
}
impl Ls {
    pub fn new(i: &mut File, s: &Scale, b: &mut Budget) -> Res<Self> {
        i.seek(2)?;
        let (mut channels, mut depth) = (0, 0);
        let mut ids = [0; 3];
        for _ in 0..128 {
            let marker = i.be()?;
            let len = i.be()?.checked_sub(2).ok_or(BAD)? as usize;
            match marker {
                0xfff7 => {
                    depth = i.byte()? as u32;
                    if !(8..=16).contains(&depth) || i.be()? as usize != s.h || i.be()? as usize != s.w {
                        return Err(BAD);
                    }
                    channels = i.byte()? as usize;
                    if !matches!(channels, 1 | 3) || len != 6 + 3 * channels {
                        return Err(BAD);
                    }
                    for id in &mut ids[..channels] {
                        *id = i.byte()?;
                        if i.be()? != 0x1100 {
                            return Err(BAD);
                        }
                    }
                }
                0xffda if channels != 0 => {
                    if len != 4 + channels * 2 || i.byte()? as usize != channels {
                        return Err(BAD);
                    }
                    for id in &ids[..channels] {
                        if i.byte()? != *id || i.byte()? != 0 {
                            return Err(BAD);
                        }
                    }
                    if i.byte()? != 0 || i.byte()? != u8::from(channels == 3) || i.byte()? != 0 {
                        return Err(Error::Unsupported("JPEG-LS scan"));
                    }
                    let initial = Context { count: 1, sum: 1 << (depth - 6), bias: 0, correct: 0 };
                    return Ok(Self {
                        f: raster::Feed::new(i.at(), s.w * channels * 10 + 32, b)?,
                        bits: Bits::default(),
                        ctx: b.array(367, initial)?,
                        rows: b.array(s.w * 2 * channels, 0)?,
                        depth,
                        channels,
                        run: [0; 3],
                        prev: [0; 3],
                        y: 0,
                        w: s.w,
                        line: b.array(s.w, [0; 3])?,
                    });
                }
                0xffe0..=0xffef | 0xfffe => i.skip(len)?,
                _ => return Err(Error::Unsupported("JPEG-LS parameters")),
            }
        }
        Err(BAD)
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        if !self.f.ready(&mut i.src, self.w * self.channels * 10 + 32)? {
            return Ok(false);
        }
        let max = (1i32 << self.depth) - 1;
        let factor = (max.min(4095) + 128) >> 8;
        let quant = |d: i32| {
            let v = d.abs();
            d.signum()
                * (1 + i32::from(v >= factor + 2) + i32::from(v >= factor * 4 + 3) + i32::from(v >= factor * 17 + 4))
        };
        for ch in 0..self.channels {
            let (up, cur) = self.rows[2 * ch * self.w..2 * (ch + 1) * self.w].split_at_mut(self.w);
            let mut x = 0;
            while x < self.w {
                let top = up[x];
                let (left, corner) = if x == 0 { (top, self.prev[ch]) } else { (cur[x - 1], up[x - 1]) };
                let next = up.get(x + 1).copied().unwrap_or(top);
                let q = quant(next - top) * 81 + quant(top - corner) * 9 + quant(corner - left);
                let v = if q != 0 {
                    let c = &mut self.ctx[q.unsigned_abs() as usize];
                    let pred = (left + top - corner).clamp(left.min(top), left.max(top));
                    let pred = (pred + q.signum() * c.correct).clamp(0, max);
                    let (m, zero) = self.bits.code(&mut self.f, self.depth, *c, 0, 0)?;
                    let mut e = (m >> 1) ^ -(m & 1);
                    if zero && c.bias * 2 <= -c.count {
                        e = !e
                    }
                    c.update(e.abs(), e);
                    if c.bias > 0 {
                        c.correct = (c.correct + 1).min(127);
                        c.bias = (c.bias - c.count).min(0);
                    } else if c.bias <= -c.count {
                        c.correct = (c.correct - 1).max(-128);
                        c.bias = (c.bias + c.count).max(1 - c.count);
                    }
                    pred + e * q.signum()
                } else {
                    let r = &mut self.run[ch];
                    let power = |n: u32| match n {
                        0..=15 => n / 4,
                        16..=23 => n / 2 - 4,
                        _ => n - 16,
                    };
                    while x < self.w && self.bits.read(&mut self.f, 1)? != 0 {
                        let n = 1 << power(*r);
                        let end = (x + n).min(self.w);
                        cur[x..end].fill(left);
                        if end - x == n {
                            *r = (*r + 1).min(31)
                        }
                        x = end;
                    }
                    if x == self.w {
                        break;
                    }
                    let j = power(*r);
                    let end = x + self.bits.read(&mut self.f, j)? as usize;
                    if end >= self.w {
                        return Err(BAD);
                    }
                    cur[x..end].fill(left);
                    x = end;
                    *r = r.saturating_sub(1);
                    let same = i32::from(up[x] == left);
                    let c = &mut self.ctx[365 + same as usize];
                    let (m, zero) = self.bits.code(&mut self.f, self.depth, *c, same * (c.count / 2), j + 1)?;
                    let invert = i32::from(zero && m + same != 0 && c.bias * 2 < c.count);
                    let t = m + same + invert;
                    let e = if t & 1 == 0 { t / 2 } else { invert - ((t + 1) / 2) };
                    c.update(e.abs() - same, i32::from(e < 0));
                    if up[x] < left {
                        up[x] - e
                    } else {
                        up[x] + e
                    }
                };
                cur[x] = v & max;
                x += 1;
            }
            self.prev[ch] = up[0];
            for (p, &v) in self.line.iter_mut().zip(cur.iter()) {
                let value = (v >> (self.depth - 8)) as u8;
                if self.channels == 1 {
                    *p = [value; 3]
                } else {
                    p[ch] = value
                }
            }
            up.copy_from_slice(cur);
        }
        s.begin();
        s.put_all(0, &self.line);
        s.end(self.y, 1, false, false);
        self.y += 1;
        Ok(self.y == s.h)
    }
}
