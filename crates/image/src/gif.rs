// SPDX-License-Identifier: MIT
//! GIF first frame. Dictionary entries only point to earlier entries.
use super::*;
pub(super) struct Gif {
    pal: Vec<Rgb>,
    transparent: Option<usize>,
    prefix: Vec<u16>,
    suffix: Vec<u8>,
    stack: Vec<u8>,
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    x: usize,
    y: usize,
    pass: usize,
    clear: usize,
    next: usize,
    width: u32,
    old: Option<usize>,
    first: u8,
    word: usize,
    bits: u32,
    remaining: u8,
}
fn palette(i: &mut File, p: &mut [Rgb], flags: u8) -> Res<usize> {
    if flags & 128 == 0 {
        return Ok(0);
    }
    let n = 2 << (flags & 7);
    for rgb in &mut p[..n] {
        *rgb = [i.byte()?, i.byte()?, i.byte()?]
    }
    Ok(n)
}
const PASS: [(usize, usize); 5] = [(0, 8), (4, 8), (2, 4), (1, 2), (0, 1)];
impl Gif {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        i.seek(10)?;
        let flags = i.byte()?;
        i.skip(2)?;
        let mut pal = b.array(256, [0; 3])?;
        let mut entries = palette(i, &mut pal, flags)?;
        let mut transparent = None;
        let mut subblocks = 65536usize;
        for _ in 0..1024 {
            match i.byte()? {
                0x21 => {
                    if i.byte()? == 249 {
                        if i.byte()? != 4 {
                            return Err(BAD);
                        }
                        let alpha = i.byte()? & 1 != 0;
                        i.skip(2)?;
                        let index = i.byte()? as usize;
                        transparent = alpha.then_some(index)
                    }
                    loop {
                        subblocks = subblocks.checked_sub(1).ok_or(BAD)?;
                        let n = i.byte()?;
                        if n == 0 {
                            break;
                        }
                        i.skip(n as usize)?
                    }
                }
                0x2c => {
                    let left = i.be()?.swap_bytes() as usize;
                    let top = i.be()?.swap_bytes() as usize;
                    let right = left + i.be()?.swap_bytes() as usize;
                    let bottom = top + i.be()?.swap_bytes() as usize;
                    if left == right || right > s.w || top == bottom || bottom > s.h {
                        return Err(BAD);
                    }
                    let flags = i.byte()?;
                    if flags & 128 != 0 {
                        entries = palette(i, &mut pal, flags)?
                    }
                    pal.truncate(entries);
                    let width = i.byte()? as u32;
                    if !(1..=8).contains(&width) {
                        return Err(BAD);
                    }
                    let clear = 1 << width;
                    let mut stack = b.array(4097, 0)?;
                    stack.clear();
                    let pass = if flags & 64 == 0 { 4 } else { 0 };

                    return Ok(Self {
                        pal,
                        transparent,
                        prefix: b.array(4096, 0)?,
                        suffix: b.array(4096, 0)?,
                        stack,
                        left,
                        top,
                        right,
                        bottom,
                        x: 0,
                        y: 0,
                        pass,
                        clear,
                        next: clear + 2,
                        width: width + 1,
                        old: None,
                        first: 0,
                        word: 0,
                        bits: 0,
                        remaining: 0,
                    });
                }
                _ => return Err(BAD),
            }
        }
        Err(BAD)
    }
    fn code(&mut self, i: &mut File) -> Res<()> {
        while self.bits < self.width {
            if self.remaining == 0 {
                self.remaining = i.byte()?;
                if self.remaining == 0 {
                    return Err(Error::Short);
                }
            }
            self.word |= (i.byte()? as usize) << self.bits;
            self.bits += 8;
            self.remaining -= 1;
        }
        let code = self.word & ((1 << self.width) - 1);
        self.word >>= self.width;
        self.bits -= self.width;
        if code == self.clear {
            self.old = None;
            self.width = self.clear.trailing_zeros() + 1;
            self.next = self.clear + 2;
            return Ok(());
        }
        if code == self.clear + 1 {
            return Err(Error::Short);
        }
        if code > self.next {
            return Err(BAD);
        }
        let mut k = code;
        if k == self.next {
            k = self.old.ok_or(BAD)?;
            self.stack.push(self.first)
        }
        while k >= self.clear {
            if k < self.clear + 2 || k >= self.next {
                return Err(BAD);
            }
            self.stack.push(self.suffix[k]);
            k = self.prefix[k] as usize;
        }
        self.first = k as u8;
        self.stack.push(self.first);
        if let Some(old) = self.old {
            if self.next < 4096 {
                self.prefix[self.next] = old as u16;
                self.suffix[self.next] = self.first;
                self.next += 1;
                if self.next >= 1 << self.width && self.width < 12 {
                    self.width += 1
                }
            }
        }
        self.old = Some(code);
        Ok(())
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        if self.x == 0 {
            if let Some(p) = self.transparent.and_then(|k| self.pal.get_mut(k)) {
                *p = s.ground;
            }
            s.begin()
        }
        let mut run = scale::Run::default();
        for _ in 0..2048 {
            let p = if (self.top..self.bottom).contains(&self.y) && (self.left..self.right).contains(&self.x) {
                if let Some(index) = self.stack.pop() {
                    *self.pal.get(index as usize).ok_or(BAD)?
                } else {
                    if !i.ready(4)? {
                        break;
                    }
                    self.code(i)?;
                    continue;
                }
            } else {
                s.ground
            };
            run.push(s, self.x, p);
            self.x += 1;
            if self.x == s.w {
                run.flush(s, self.x);
                self.x = 0;
                if self.y < self.top || self.y >= self.bottom {
                    self.y += 1;
                    s.end(self.y - 1, 1, true, self.y == self.top || self.y == s.h)
                } else {
                    let dy = PASS[self.pass].1;
                    self.y += dy;
                    s.end(self.y - dy, dy, true, self.y >= self.bottom);
                    if self.y >= self.bottom {
                        loop {
                            self.pass += 1;
                            if self.pass >= 4 {
                                self.y = self.bottom;
                                break;
                            }
                            self.y = self.top + PASS[self.pass].0;
                            if self.y < self.bottom {
                                break;
                            }
                        }
                    }
                }
                return Ok(self.y == s.h);
            }
        }
        run.flush(s, self.x);
        Ok(false)
    }
}
