// SPDX-License-Identifier: MIT
//! QR block interleaving and Reed-Solomon correction in GF(256).
use super::*;
pub(super) struct Layout {
    pub total: usize,
    pub room: usize,
    ec: usize,
    blocks: usize,
}
impl Layout {
    pub fn new(v: usize, level: usize) -> Self {
        let ft_qr::Blocks { bytes: total, check: ec, count: blocks } = ft_qr::layout(v, level).unwrap();
        Self { total, room: total - ec * blocks, ec, blocks }
    }
    pub fn transform(&self, src: &[u8], encode: bool) -> Res<Vec<u8>> {
        let mut out = array(if encode { self.total } else { self.room }, 0)?;
        for b in 0..self.blocks {
            self.transform_one(src, encode, b, &mut out)?;
        }
        Ok(out)
    }
    pub fn blocks(&self) -> usize {
        self.blocks
    }
    pub fn transform_one(&self, src: &[u8], encode: bool, b: usize, out: &mut [u8]) -> Res<()> {
        let gf = Field::new();
        let small = self.room / self.blocks;
        let short = self.blocks - self.room % self.blocks;
        let pos = b * small + b.saturating_sub(short);
        let n = small + usize::from(b >= short);
        let mut block = [0; 160];
        let addr = |i: usize| {
            if i < small {
                i * self.blocks + b
            } else if i < n {
                small * self.blocks + b - short
            } else {
                self.room + (i - n) * self.blocks + b
            }
        };
        if encode {
            block[..n].copy_from_slice(&src[pos..pos + n]);
            gf.encode(&mut block[..n + self.ec], n);
            for (i, &c) in block[..n + self.ec].iter().enumerate() {
                out[addr(i)] = c
            }
        } else {
            for (i, c) in block[..n + self.ec].iter_mut().enumerate() {
                *c = src[addr(i)]
            }
            gf.correct(&mut block[..n + self.ec], self.ec)?;
            out[pos..pos + n].copy_from_slice(&block[..n]);
        }
        Ok(())
    }
}
struct Field {
    exp: [u8; 512],
    log: [usize; 256],
}
impl Field {
    fn new() -> Self {
        let mut f = Self { exp: [0; 512], log: [0; 256] };
        let mut x = 1;
        for i in 0..255 {
            f.exp[i] = x as u8;
            f.log[x] = i;
            x <<= 1;
            if x >= 256 {
                x ^= 0x11d
            }
        }
        for i in 255..512 {
            f.exp[i] = f.exp[i - 255]
        }
        f
    }
    fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] + self.log[b as usize]]
        }
    }
    fn inv(&self, a: u8) -> u8 {
        self.exp[255 - self.log[a as usize]]
    }
    fn encode(&self, b: &mut [u8], k: usize) {
        let ec = b.len() - k;
        let mut g = [0; 31];
        g[0] = 1;
        for i in 0..ec {
            for j in (0..=i).rev() {
                g[j + 1] ^= self.mul(self.exp[i], g[j])
            }
        }
        let (input, rem) = b.split_at_mut(k);
        for &x in input.iter() {
            let q = x ^ rem[0];
            rem.copy_within(1.., 0);
            rem[ec - 1] = 0;
            for (r, &v) in rem.iter_mut().zip(&g[1..]) {
                *r ^= self.mul(q, v)
            }
        }
    }
    fn eval(&self, p: &[u8], x: u8) -> u8 {
        p.iter().fold(0, |y, &v| self.mul(y, x) ^ v)
    }
    fn correct(&self, b: &mut [u8], ec: usize) -> Res<()> {
        let mut syn = [0; 30];
        for (i, x) in syn[..ec].iter_mut().enumerate() {
            *x = self.eval(b, self.exp[i])
        }
        if syn[..ec].iter().all(|&x| x == 0) {
            return Ok(());
        }
        // Berlekamp-Massey, coefficients in increasing order.
        let mut c = [0; 31];
        c[0] = 1;
        let mut prev = c;
        let (mut degree, mut delay, mut scale) = (0, 1, 1);
        for t in 0..ec {
            let mut d = syn[t];
            for i in 1..=degree {
                d ^= self.mul(c[i], syn[t - i])
            }
            if d == 0 {
                delay += 1;
                continue;
            }
            let old = c;
            let factor = self.mul(d, self.inv(scale));
            for i in delay..=ec {
                c[i] ^= self.mul(factor, prev[i - delay])
            }
            if 2 * degree <= t {
                degree = t + 1 - degree;
                prev = old;
                scale = d;
                delay = 1
            } else {
                delay += 1
            }
        }
        if degree == 0 || degree > ec / 2 {
            return Err(BAD);
        }
        let mut at = [0; 15];
        let mut n = 0;
        for p in 0..b.len() {
            if self.eval(&c[..=degree], self.exp[p]) == 0 {
                if n >= degree {
                    return Err(BAD);
                }
                at[n] = p;
                n += 1
            }
        }
        if n != degree {
            return Err(BAD);
        }
        // Solve the first n syndrome equations for the error magnitudes.
        let mut mat = [[0u8; 16]; 15];
        for i in 0..n {
            for (j, &p) in at[..n].iter().enumerate() {
                mat[i][j] = self.exp[i * p % 255]
            }
            mat[i][n] = syn[i]
        }
        for i in 0..n {
            if mat[i][i] == 0 {
                return Err(BAD);
            }
            let inv = self.inv(mat[i][i]);
            for x in &mut mat[i][i..=n] {
                *x = self.mul(*x, inv)
            }
            let pivot = mat[i];
            for (j, row) in mat[..n].iter_mut().enumerate() {
                if i == j {
                    continue;
                }
                let factor = row[i];
                for k in i..=n {
                    row[k] ^= self.mul(factor, pivot[k])
                }
            }
        }
        for i in 0..n {
            b[b.len() - 1 - at[i]] ^= mat[i][n]
        }
        if (0..ec).any(|i| self.eval(b, self.exp[i]) != 0) {
            return Err(BAD);
        }
        Ok(())
    }
}
