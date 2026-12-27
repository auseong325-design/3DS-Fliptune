// SPDX-License-Identifier: MIT
//! Chance that can be repeated: the same seed gives the same shuffle, the same snow, the same test.

#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);
impl Rng {
    /// Every bit of the seed counts: neighbours like 100 and 101, or two moments of a clock, have nothing in common.
    pub fn new(seed: u32) -> Self {
        // each step can be undone, so no two seeds meet
        let mut s = seed ^ 0x9E37_79B9;
        s = (s ^ s >> 16).wrapping_mul(0x85EB_CA6B);
        s = (s ^ s >> 13).wrapping_mul(0xC2B2_AE35);
        s ^= s >> 16;
        // xorshift never leaves 0; whoever comes there shares the run of one other seed
        Rng(if s == 0 { 0x9E37_79B9 } else { s })
    }
    /// xorshift32: never 0, period 2^32 - 1.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..n, without a division. `n` = 0 gives 0.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next() as u64 * n as u64 >> 32) as u32
    }
    /// 0.0..1.0
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    /// a..b
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i as u32 + 1) as usize);
        }
    }
    /// To be kept in a file, so that a shuffle goes on where it was.
    pub fn state(&self) -> u32 {
        self.0
    }
    pub fn from_state(s: u32) -> Self {
        Rng(s | (s == 0) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighbours_differ() {
        let mut all: alloc::vec::Vec<u32> =
            (0..1000).chain([u32::MAX, 0x9E37_79B9]).map(|s| Rng::new(s).next()).collect();
        assert!(all.iter().all(|&x| x != 0));
        // the first dice of a thousand seeds in a row are fair as well
        let sixes = (0..6000).filter(|&s| Rng::new(s).below(6) == 5).count();
        assert!((900..1100).contains(&sixes), "{sixes}");
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 1002);
    }
    #[test]
    fn fair_enough() {
        let mut r = Rng::new(1);
        let mut n = [0u32; 10];
        for _ in 0..100_000 {
            n[r.below(10) as usize] += 1;
        }
        assert!(n.iter().all(|&c| (9_600..10_400).contains(&c)), "{n:?}");
        let mut v: alloc::vec::Vec<u32> = (0..1000).collect();
        r.shuffle(&mut v);
        assert!(v.iter().enumerate().filter(|(i, &x)| *i as u32 == x).count() < 8);
        v.sort();
        assert!(v.iter().enumerate().all(|(i, &x)| i as u32 == x));
        assert_eq!((r.below(0), r.below(1)), (0, 0));
    }
}
