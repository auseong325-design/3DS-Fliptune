// SPDX-License-Identifier: MIT
//! PNG with Adam7 passes. Retain one unfiltered row and a pixel of history.
use super::{inflate::Inflate, *};

pub(super) struct Png {
    z: Inflate,
    remaining: usize,
    eof: bool,
    depth: usize,
    kind: u8,
    bits: usize,
    packed: usize,
    sub: usize,
    gray: u8,
    bytes: usize,
    pal: [[u8; 3]; 256],
    alpha: [u8; 256],
    entries: usize,
    trans: Option<[u16; 3]>,
    pass: usize,
    x: usize,
    y: usize,
    prev: Vec<u8>,
    upper_left: [u8; 8],
    pos: usize,
    filter: Option<u8>,
}
// First sample and stride for each Adam7 pass, followed by plain rows.
const PASS: [(usize, usize, usize, usize); 8] =
    [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2), (0, 0, 1, 1)];
impl Png {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        i.seek(24)?;
        let depth = i.byte()? as usize;
        let kind = i.byte()?;
        let channels = match kind {
            0 | 3 => 1,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => return Err(BAD),
        };
        if !matches!(depth, 1 | 2 | 4 | 8 | 16) || kind == 3 && depth == 16 || channels > 1 && depth < 8 || i.be()? != 0
        {
            return Err(BAD);
        }
        let pass = match i.byte()? {
            0 => 7,
            1 => 0,
            _ => return Err(BAD),
        };
        let mut p = Self {
            z: Inflate::new(b)?,
            remaining: 0,
            eof: false,
            depth,
            kind,
            bits: depth.min(8),
            packed: 8 / depth.min(8),
            sub: 0,
            gray: if depth < 8 { 255 / ((1 << depth) - 1) } else { 1 },
            bytes: (depth * channels).div_ceil(8),
            pal: [[0; 3]; 256],
            alpha: [255; 256],
            entries: 0,
            trans: None,
            pass,
            x: 0,
            y: 0,
            prev: b.array((s.w * depth * channels).div_ceil(8), 0)?,
            upper_left: [0; 8],
            pos: 0,
            filter: None,
        };
        for _ in 0..4096 {
            i.skip(4)?;
            let n = i.word()? as usize;
            match i.word()? {
                0x504c5445 if n <= 768 && n.is_multiple_of(3) => {
                    p.entries = n / 3;
                    for c in &mut p.pal[..p.entries] {
                        *c = [i.byte()?, i.byte()?, i.byte()?]
                    }
                }
                0x74524e53 => match kind {
                    0 if n == 2 => p.trans = Some([i.be()?, 0, 0]),
                    2 if n == 6 => p.trans = Some([i.be()?, i.be()?, i.be()?]),
                    3 if n <= p.entries => {
                        for c in &mut p.alpha[..n] {
                            *c = i.byte()?
                        }
                    }
                    _ => return Err(BAD),
                },
                0x63494350 if n == 4 && s.map.is_none() && b.0 >= 16384 => {
                    let (prim, trc) = (i.byte()?, i.byte()?);
                    i.skip(2)?;
                    s.map = colour::Map::cicp(prim as u32, trc as u32);
                    if s.map.is_some() {
                        b.charge(16384)?
                    }
                }
                0x69434350 if n <= 65536 && b.0 >= n + 160000 && s.map.is_none() => {
                    let mut data = Budget(n).array(n, 0)?;
                    for a in &mut data {
                        *a = i.byte()?
                    }
                    if let Some(k) = data.iter().position(|&c| c == 0) {
                        if data.get(k + 1) == Some(&0) {
                            if let Ok(profile) = zlib(&data[k + 2..], 65536) {
                                s.map = colour::Map::icc(&profile);
                                if s.map.is_some() {
                                    b.charge(16384)?
                                }
                            }
                        }
                    }
                }
                0x49444154 => {
                    p.remaining = n;
                    return Ok(p);
                }
                tag if tag & 0x20000000 != 0 => i.skip(n)?,
                _ => return Err(BAD),
            }
        }
        Err(BAD)
    }
    fn refill(&mut self, i: &mut File) -> Res<()> {
        let data = self.z.room();
        for _ in 0..128 {
            if self.remaining == 0 {
                if !i.ready(12)? {
                    break;
                }
                if i.left() < 12 {
                    self.eof = true;
                    break;
                }
                i.skip(4)?;
                self.remaining = i.word()? as usize;
                if i.word()? != 0x49444154 {
                    self.eof = true;
                    break;
                }
                continue;
            }
            if !i.ready(1)? {
                break;
            }
            let n = self.remaining.min(i.left()).min(4096 - data.len());
            if n == 0 {
                self.eof = i.left() == 0;
                break;
            }
            data.extend_from_slice(&i.buf[i.pos..i.pos + n]);
            i.pos += n;
            self.remaining -= n;
            if data.len() == 4096 {
                break;
            }
        }
        Ok(())
    }
    fn pixel(&self, s: &Scale, raw: &[u8], v: u8) -> Res<Rgb> {
        if self.kind == 3 {
            if v as usize >= self.entries {
                return Err(BAD);
            }
            return Ok(s.over(self.pal[v as usize], self.alpha[v as usize]));
        }
        if let Some(key) = self.trans {
            let mut c = [0; 3];
            if self.depth < 8 {
                c[0] = v as u16
            } else {
                for (dst, src) in c.iter_mut().zip(raw.chunks_exact(self.depth / 8)) {
                    *dst = if self.depth == 8 { src[0] as u16 } else { u16::from_be_bytes([src[0], src[1]]) }
                }
            }
            if key == c {
                return Ok(s.ground);
            }
        }
        if self.depth < 8 {
            return Ok(s.over([v * self.gray; 3], 255));
        }
        let d = self.depth / 8;
        Ok(match self.kind {
            0 => s.over([raw[0]; 3], 255),
            2 => s.over([raw[0], raw[d], raw[2 * d]], 255),
            4 => s.over([raw[0]; 3], raw[d]),
            _ => s.over([raw[0], raw[d], raw[d * 2]], raw[d * 3]),
        })
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        let (x0, _, dx, dy) = PASS[self.pass];
        let mut run = scale::Run::default();
        let mut fuel = 2048i32;
        while fuel > 0 {
            fuel -= if self.z.in_header() { 512 } else { self.packed as i32 };
            if !self.eof && self.z.hungry() {
                self.refill(i)?;
                if !self.eof && self.z.hungry() {
                    break;
                }
            }
            let Some(v) = self.z.next()? else { continue };
            let Some(f) = self.filter else {
                if v > 4 {
                    return Err(BAD);
                }
                self.filter = Some(v);
                self.upper_left.fill(0);
                s.begin();
                continue;
            };
            let j = self.pos;
            let d = self.bytes;
            let a = if j < d { 0 } else { self.prev[j - d] };
            let b = self.prev[j];
            let c = self.upper_left[self.sub];
            self.upper_left[self.sub] = b;
            let val = v.wrapping_add(match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) >> 1) as u8,
                _ => paeth(a, b, c),
            });
            self.prev[j] = val;
            self.pos += 1;
            self.sub += 1;
            if self.sub != d {
                continue;
            }
            self.sub = 0;
            let raw = &self.prev[self.pos - d..self.pos];
            let bits = self.bits;
            for t in 0..self.packed {
                let index = if bits == 8 { val } else { (val >> (8 - bits * (t + 1))) & ((1 << bits) - 1) };
                let p = self.pixel(s, raw, index)?;
                if dx == 1 {
                    run.push(s, self.x, p)
                } else {
                    s.put(self.x, p)
                }
                self.x += dx;
                if self.x >= s.w {
                    break;
                }
            }
            if self.x >= s.w {
                run.flush(s, self.x);
                let last = self.y + dy >= s.h;
                s.end(self.y, dy, self.pass != 7, last);
                self.pos = 0;
                self.filter = None;
                self.x = x0;
                self.y += dy;
                if last {
                    if self.pass == 7 {
                        return Ok(true);
                    }
                    loop {
                        self.pass += 1;
                        if self.pass == 7 {
                            return Ok(true);
                        }
                        (self.x, self.y, _, _) = PASS[self.pass];
                        if self.x < s.w && self.y < s.h {
                            break;
                        }
                    }
                    self.prev.fill(0)
                }
                return Ok(false);
            }
        }
        run.flush(s, self.x);
        Ok(false)
    }
}
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let x = b as i16 - c as i16;
    let y = a as i16 - c as i16;
    if x.abs() <= y.abs().min((x + y).abs()) {
        a
    } else if y.abs() <= (x + y).abs() {
        b
    } else {
        c
    }
}
