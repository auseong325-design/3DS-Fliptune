// SPDX-License-Identifier: MIT
use alloc::vec::Vec;
/// Times in milliseconds, kept to be sorted once at the end.
#[derive(Default, Clone)]
pub struct Times(pub Vec<f32>);
impl Times {
    pub fn with(n: usize) -> Times {
        Times(Vec::with_capacity(n))
    }
    /// Never grows: measuring must not allocate.
    pub fn add(&mut self, v: f32) {
        if self.0.len() < self.0.capacity() {
            self.0.push(v)
        }
    }
    pub fn pct(&self, p: f32) -> f32 {
        if self.0.is_empty() {
            return 0.0;
        }
        let mut v = self.0.clone();
        v.sort_unstable_by(|a, b| a.total_cmp(b));
        v[(libm::ceilf(v.len() as f32 * p / 100.0) as usize).clamp(1, v.len()) - 1]
    }
    pub fn p95(&self) -> f32 {
        self.pct(95.0)
    }
    pub fn max(&self) -> f32 {
        self.0.iter().fold(0.0, |a, &b| a.max(b))
    }
    pub fn mean(&self) -> f32 {
        if self.0.is_empty() {
            0.0
        } else {
            self.0.iter().sum::<f32>() / self.0.len() as f32
        }
    }
}
/// CRC-32 (IEEE), four bits at a time: small table, fast enough for a few megabytes.
pub struct Crc(u32);
impl Default for Crc {
    fn default() -> Self {
        Crc(!0)
    }
}
impl Crc {
    pub fn add(&mut self, d: &[u8]) {
        const T: [u32; 256] = {
            let mut t = [0u32; 256];
            let mut i = 0;
            while i < 256 {
                let mut c = i as u32;
                let mut k = 0;
                while k < 8 {
                    c = if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 };
                    k += 1
                }
                t[i] = c;
                i += 1
            }
            t
        };
        for &b in d {
            self.0 = T[((self.0 ^ b as u32) & 255) as usize] ^ self.0 >> 8
        }
    }
    pub fn done(&self) -> u32 {
        !self.0
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc() {
        let mut c = Crc::default();
        c.add(b"123456789");
        assert_eq!(c.done(), 0xCBF4_3926)
    }
    #[test]
    fn percentile() {
        let mut t = Times::with(100);
        for i in (1..=100).rev() {
            t.add(i as f32)
        }
        t.add(1e9);
        assert_eq!(t.p95(), 95.0);
        assert_eq!(t.max(), 100.0);
        assert_eq!(t.mean(), 50.5)
    }
}
