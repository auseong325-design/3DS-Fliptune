// SPDX-License-Identifier: MIT
//! Incremental reader for QR Code Model 2. One byte per cell, bit 0 dark, bit 1 uncertain.
#![no_std]
extern crate alloc;
use alloc::{string::String, vec, vec::Vec};
use ft_base::{Error, Res};
mod blocks;
mod find;
mod payload;
pub use blocks::{centres, layout, Blocks};
pub use find::Reader;
const BAD: Error = Error::Bad("QR");
pub fn wipe(data: &mut [u8]) {
    for v in data {
        // A dead store before deallocation must survive optimisation.
        unsafe { core::ptr::write_volatile(v, 0) }
    }
}
pub fn forget(s: &mut String) {
    wipe(&mut core::mem::take(s).into_bytes())
}
#[derive(Default, Debug)]
pub struct Read {
    pub text: String,
    /// Zero based part, count and parity of a structured append.
    pub part: Option<(u8, u8, u8)>,
    pub version: usize,
    pub level: usize,
    pub binary: bool,
}
impl Drop for Read {
    fn drop(&mut self) {
        forget(&mut self.text)
    }
}
fn bch(x: usize, poly: usize, bits: usize) -> usize {
    let mut r = x << bits;
    for shift in (0..(usize::BITS - x.leading_zeros())).rev() {
        if r & (1 << (bits + shift as usize)) != 0 {
            r ^= poly << shift
        }
    }
    r | (x << bits)
}
fn format(n: usize, grid: &[u8]) -> Res<(usize, usize)> {
    let (mut a, mut b) = (0usize, 0usize);
    for i in 0..15 {
        let (x, y) = match i {
            0..=5 => (8, i),
            6 => (8, 7),
            7 => (8, 8),
            8 => (7, 8),
            _ => (14 - i, 8),
        };
        a |= ((grid[y * n + x] & 1) as usize) << i;
        let j = if i < 8 { 9 * n - 1 - i } else { (n + i - 15) * n + 8 };
        b |= ((grid[j] & 1) as usize) << i
    }
    let (dist, id) = (0..32)
        .map(|d| {
            let f = bch(d, 0x537, 10) ^ 0x5412;
            ((a ^ f).count_ones().min((b ^ f).count_ones()), d)
        })
        .min()
        .ok_or(BAD)?;
    if dist > 3 {
        return Err(BAD);
    }
    Ok(([1, 0, 3, 2][id / 8], id % 8))
}
fn toggle(id: usize, x: usize, y: usize) -> u8 {
    let p = x * y;
    let s = x + y;
    u8::from(match id {
        0 => s % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => s % 3 == 0,
        4 => (x / 3 + y / 2) % 2 == 0,
        5 => p % 6 == 0,
        6 => (p + p % 3) % 2 == 0,
        _ => (s + p % 3) % 2 == 0,
    })
}
struct Symbol {
    n: usize,
    level: usize,
    mask: usize,
    blocks: blocks::Blocks,
    reserved: Vec<u8>,
    words: Vec<u8>,
    lost: Vec<u8>,
    shifted: bool,
    plain: Vec<u8>,
    right: usize,
    up: bool,
    bit: usize,
    index: usize,
}
impl Drop for Symbol {
    fn drop(&mut self) {
        wipe(&mut self.words);
        wipe(&mut self.plain)
    }
}
impl Symbol {
    fn new(n: usize, grid: &[u8]) -> Res<Self> {
        if !(21..=177).contains(&n) || n % 4 != 1 || grid.len() != n * n {
            return Err(BAD);
        }
        let (level, mask) = format(n, grid)?;
        let v = (n - 17) / 4;
        let blocks = layout(v, level).ok_or(BAD)?;
        let mut reserved = vec![0; n * n];
        let mut area = |x: usize, y: usize, w: usize, h: usize| {
            for j in y..y + h {
                reserved[j * n + x..j * n + x + w].fill(1)
            }
        };
        area(0, 0, 9, 9);
        area(n - 8, 0, 8, 9);
        area(0, n - 8, 9, 8);
        area(6, 0, 1, n);
        area(0, 6, n, 1);
        if v >= 7 {
            area(n - 11, 0, 3, 6);
            area(0, n - 11, 6, 3)
        }
        let mut axes = centres(v);
        // OpenCV's version 21 puts the outer targets at 92 and reserves two
        // more under the finders. Require four complete targets before adapting.
        let shifted = v == 21
            && [(92, 28), (92, 50), (92, 72), (28, 92), (50, 92), (72, 92)]
                .into_iter()
                .filter(|&(x, y)| {
                    (0usize..5).all(|j| {
                        (0usize..5).all(|i| {
                            let expected = i.abs_diff(2).max(j.abs_diff(2)) != 1;
                            grid[(y + j - 2) * n + x + i - 2] & 1 == u8::from(expected)
                        })
                    })
                })
                .count()
                >= 4;
        if shifted {
            axes[4] = 92;
        }
        for &y in &axes {
            for &x in &axes {
                if (y == 6 && (x == 6 || x == n - 7)) || (x == 6 && y == n - 7) {
                    continue;
                }
                area(x - 2, y - 2, 5, 5)
            }
        }
        Ok(Self {
            n,
            level,
            mask,
            blocks,
            reserved,
            words: vec![0; blocks.bytes],
            lost: vec![0; blocks.bytes],
            shifted,
            plain: Vec::with_capacity(blocks.bytes),
            right: n - 1,
            up: true,
            bit: 0,
            index: 0,
        })
    }
    fn step(&mut self, grid: &[u8]) -> Res<Option<Read>> {
        let n = self.n;
        if self.right > 0 {
            for _ in 0..(1400 / (2 * n)).max(1) {
                if self.right == 0 {
                    break;
                }
                for row in 0..n {
                    let y = if self.up { n - 1 - row } else { row };
                    for x in [self.right, self.right - 1] {
                        let at = y * n + x;
                        if self.reserved[at] != 0 {
                            continue;
                        }
                        let idx = self.bit / 8;
                        if idx < self.words.len() {
                            self.words[idx] |= ((grid[at] & 1) ^ toggle(self.mask, x, y)) << (7 - self.bit % 8);
                            self.lost[idx] |= grid[at] & 2;
                        }
                        self.bit += 1;
                    }
                }
                self.up = !self.up;
                self.right = self.right.saturating_sub(2);
                if self.right == 6 {
                    self.right = 5
                }
            }
            return Ok(None);
        }
        if self.bit / 8 != self.words.len() {
            if !self.shifted || self.bit + 32 < self.words.len() * 8 || self.bit >= self.words.len() * 8 {
                return Err(BAD);
            }
            self.lost[self.bit / 8..].fill(2);
        }
        if self.index < self.blocks.count {
            self.blocks.take(self.index, &self.words, &self.lost, &mut self.plain)?;
            self.index += 1;
            return Ok(None);
        }
        payload::parse(&self.plain, (n - 17) / 4, self.level).map(Some)
    }
}
pub fn decode(side: usize, grid: &[u8]) -> Res<Read> {
    let mut s = Symbol::new(side, grid)?;
    for _ in 0..180 {
        if let Some(r) = s.step(grid)? {
            return Ok(r);
        }
    }
    Err(BAD)
}
