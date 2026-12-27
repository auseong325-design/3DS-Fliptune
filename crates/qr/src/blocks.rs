// SPDX-License-Identifier: MIT
//! Model 2, levels L M Q H in that order. Table entries are per block and per symbol respectively.
use super::{Res, BAD};
const CHECK: [[u8; 40]; 4] = [
    [
        7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28,
        28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    ],
    [
        13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
    [
        17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30,
        30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
    ],
];
const COUNT: [[u8; 40]; 4] = [
    [
        1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18,
        19, 19, 20, 21, 22, 24, 25,
    ],
    [
        1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31,
        33, 35, 37, 38, 40, 43, 45, 47, 49,
    ],
    [
        1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40,
        43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
    ],
    [
        1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48,
        51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
    ],
];
#[derive(Clone, Copy)]
pub struct Blocks {
    pub count: usize,
    pub check: usize,
    pub bytes: usize,
}
pub fn layout(v: usize, level: usize) -> Option<Blocks> {
    if !(1..=40).contains(&v) || level > 3 {
        return None;
    }
    let a = v / 7 + 2;
    let cells =
        16 * v * v + 128 * v + 64 - if v > 1 { 25 * a * a - 10 * a - 55 } else { 0 } - if v >= 7 { 36 } else { 0 };
    Some(Blocks { count: COUNT[level][v - 1] as usize, check: CHECK[level][v - 1] as usize, bytes: cells / 8 })
}
pub fn centres(v: usize) -> alloc::vec::Vec<usize> {
    if !(2..=40).contains(&v) {
        return alloc::vec::Vec::new();
    }
    let a = v / 7 + 2;
    let gap = if v == 32 { 26 } else { 2 * ((4 * v + 4).div_ceil(2 * (a - 1))) };
    (0..a).map(|i| if i == 0 { 6 } else { 4 * v + 10 - gap * (a - 1 - i) }).collect()
}
const fn powers() -> ([u8; 510], [u8; 256]) {
    let mut e = [0; 510];
    let mut l = [0; 256];
    let mut n = 1usize;
    let mut i = 0;
    while i < 255 {
        e[i] = n as u8;
        e[i + 255] = n as u8;
        l[n] = i as u8;
        n *= 2;
        if n >= 256 {
            n ^= 0x11d
        }
        i += 1
    }
    (e, l)
}
static GF: ([u8; 510], [u8; 256]) = powers();
fn mul(x: u8, y: u8) -> u8 {
    if x == 0 || y == 0 {
        0
    } else {
        GF.0[GF.1[x as usize] as usize + GF.1[y as usize] as usize]
    }
}
fn div(x: u8, y: u8) -> u8 {
    mul(x, GF.0[255 - GF.1[y as usize] as usize])
}
fn eval(coeff: &[u8], x: u8) -> u8 {
    coeff.iter().rev().fold(0, |a, &b| mul(a, x) ^ b)
}
fn syndromes(block: &[u8], s: &mut [u8]) {
    for (k, t) in s.iter_mut().enumerate() {
        *t = block.iter().fold(0, |a, &b| mul(a, GF.0[k]) ^ b)
    }
}
fn repair(block: &mut [u8], s: &[u8], known: &[usize]) -> Res<()> {
    if known.len() > s.len() {
        return Err(BAD);
    }
    // Each known location cancels one exponential and consumes one equation.
    let mut reduced = [0; 30];
    reduced[..s.len()].copy_from_slice(s);
    let mut n = s.len();
    for &p in known {
        n -= 1;
        for i in 0..n {
            reduced[i] = reduced[i + 1] ^ mul(GF.0[p], reduced[i])
        }
    }
    // Shortest recurrence for the remaining syndromes.
    let mut loc = [0; 31];
    loc[0] = 1;
    let mut backup = loc;
    let (mut degree, mut shift, mut pivot) = (0, 1, 1);
    for k in 0..n {
        let delta = (0..=degree).fold(0, |d, j| d ^ mul(loc[j], reduced[k - j]));
        if delta != 0 {
            let before = loc;
            let scale = div(delta, pivot);
            for j in shift..=n {
                loc[j] ^= mul(backup[j - shift], scale)
            }
            if degree * 2 <= k {
                degree = k + 1 - degree;
                backup = before;
                pivot = delta;
                shift = 0
            }
        }
        shift += 1
    }
    if degree * 2 > n {
        return Err(BAD);
    }
    for &p in known {
        degree += 1;
        for i in (1..=degree).rev() {
            loc[i] ^= mul(GF.0[p], loc[i - 1])
        }
    }
    let mut omega = [0; 30];
    for j in 0..degree {
        for i in 0..=j {
            omega[j] ^= mul(loc[i], s[j - i])
        }
    }
    // Roots are reciprocal positions. With first root 1, Forney includes one factor X.
    let mut hits = 0;
    for p in 0..block.len() {
        let x = GF.0[255 - p];
        if eval(&loc[..=degree], x) != 0 {
            continue;
        }
        let deriv = (1..=degree).rev().filter(|i| i % 2 == 1).fold(0, |a, j| mul(a, mul(x, x)) ^ loc[j]);
        if deriv == 0 {
            return Err(BAD);
        }
        block[block.len() - 1 - p] ^= div(eval(&omega[..degree], x), mul(deriv, x));
        hits += 1
    }
    if hits != degree {
        return Err(BAD);
    }
    let mut verify = [0; 30];
    syndromes(block, &mut verify[..s.len()]);
    if verify.iter().any(|&x| x != 0) {
        return Err(BAD);
    }
    Ok(())
}
impl Blocks {
    pub(super) fn take(self, index: usize, words: &[u8], erased: &[u8], out: &mut alloc::vec::Vec<u8>) -> Res<()> {
        let data = self.bytes - self.check * self.count;
        let short = self.count - data % self.count;
        let min = data / self.count;
        let size = min + usize::from(index >= short);
        let mut b = [0; 160];
        let len = size + self.check;
        let mut lost = [0; 30];
        let mut used = 0;
        for (j, byte) in b[..len].iter_mut().enumerate() {
            let pos = if j < min {
                j * self.count + index
            } else if j < size {
                min * self.count + index - short
            } else {
                data + (j - size) * self.count + index
            };
            *byte = words[pos];
            if erased[pos] != 0 && used < self.check {
                lost[used] = len - 1 - j;
                used += 1
            }
        }
        let mut s = [0; 30];
        syndromes(&b[..len], &mut s[..self.check]);
        let result = if s.iter().any(|&v| v != 0) {
            let mut tmp = b;
            let simple = repair(&mut tmp[..len], &s[..self.check], &[]);
            if simple.is_ok() {
                b = tmp;
                Ok(())
            } else if used > 0 {
                repair(&mut b[..len], &s[..self.check], &lost[..used])
            } else {
                Err(BAD)
            }
        } else {
            Ok(())
        };
        if result.is_ok() {
            out.extend_from_slice(&b[..size])
        }
        super::wipe(&mut b);
        result
    }
}
#[test]
fn errors_and_erasures() {
    for ec in 7..=30 {
        for lost in 0..=ec {
            let mut b = [0u8; 128];
            let mut s = [0; 30];
            for (i, x) in b.iter_mut().take(lost + (ec - lost) / 2).enumerate() {
                *x = (i + 17) as u8
            }
            syndromes(&b, &mut s[..ec]);
            let pos: alloc::vec::Vec<_> = (128 - lost..128).collect();
            repair(&mut b, &s[..ec], &pos).unwrap();
            assert_eq!(b, [0; 128])
        }
    }
}
