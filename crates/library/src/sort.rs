// SPDX-License-Identifier: MIT
//! Sorting and grouping that can stop at any moment and go on later.
use crate::table::{filled, push, room, NONE};
use alloc::vec::Vec;
use core::mem;
use ft_base::Res;

/// Merge sort, equal ones keep their order.
pub struct Sort<T> {
    from: Vec<T>,
    to: Vec<T>,
    /// Pieces of this length are in order already.
    run: usize,
    /// Where the present pair of pieces begins, and the next one of each
    at: usize,
    left: usize,
    right: usize,
}
impl<T: Copy> Sort<T> {
    pub fn new(items: Vec<T>) -> Res<Sort<T>> {
        let mut to = room(items.len())?;
        to.extend_from_slice(&items);
        Ok(Sort { from: items, to, run: 1, at: 0, left: 0, right: 1 })
    }
    /// Moves at most `moves` items. The sorted ones when all is done.
    pub fn step(&mut self, mut moves: usize, before: impl Fn(&T, &T) -> bool) -> Option<Vec<T>> {
        let n = self.from.len();
        while self.run < n {
            while self.at < n {
                let (middle, end) = ((self.at + self.run).min(n), (self.at + 2 * self.run).min(n));
                while self.left < middle || self.right < end {
                    if moves == 0 {
                        return None;
                    }
                    moves -= 1;
                    let next = if self.left < middle
                        && (self.right >= end || !before(&self.from[self.right], &self.from[self.left]))
                    {
                        &mut self.left
                    } else {
                        &mut self.right
                    };
                    let item = self.from[*next];
                    *next += 1;
                    self.to[self.left + self.right - middle - 1] = item;
                }
                self.begin(end);
            }
            mem::swap(&mut self.from, &mut self.to);
            self.run *= 2;
            self.begin(0);
        }
        Some(mem::take(&mut self.from))
    }
    fn begin(&mut self, at: usize) {
        (self.at, self.left, self.right) = (at, at, (at + self.run).min(self.from.len()));
    }
}

/// Numbers for keys, in the order in which they come up.
#[derive(Default)]
pub struct Groups {
    keys: Vec<u64>,
    /// Numbers of keys, at the place their key wants or behind it. A power of two long, at most half full
    table: Vec<u16>,
}
impl Groups {
    /// The number of `key`, and whether it is a new one.
    pub fn of(&mut self, key: u64) -> Res<(u16, bool)> {
        if self.keys.len() * 2 >= self.table.len() {
            self.table = filled((self.table.len() * 2).max(64), NONE)?;
            for (n, &k) in self.keys.iter().enumerate() {
                let at = Self::find(&self.table, &self.keys, k).1;
                self.table[at] = n as u16;
            }
        }
        let (known, at) = Self::find(&self.table, &self.keys, key);
        if let Some(n) = known {
            return Ok((n, false));
        }
        let n = self.keys.len() as u16;
        push(&mut self.keys, key)?;
        self.table[at] = n;
        Ok((n, true))
    }
    fn find(table: &[u16], keys: &[u64], key: u64) -> (Option<u16>, usize) {
        let mask = table.len() - 1;
        let mut at = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize & mask;
        while table[at] != NONE {
            if keys[table[at] as usize] == key {
                return (Some(table[at]), at);
            }
            at = (at + 1) & mask;
        }
        (None, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;
    #[test]
    fn sorts_in_any_steps_and_keeps_equal_ones_in_order() {
        let mut r = Rng::new(3);
        for n in [0, 1, 2, 3, 7, 8, 9, 100, 1000, 1025] {
            for moves in [1, 7, 100_000] {
                let v: Vec<(u32, usize)> = (0..n).map(|i| (r.below(n as u32 / 3 + 1), i)).collect();
                let mut want = v.clone();
                want.sort_by_key(|x| x.0);
                let mut s = Sort::new(v).unwrap();
                let got = loop {
                    if let Some(v) = s.step(moves, |a, b| a.0 < b.0) {
                        break v;
                    }
                };
                assert_eq!(got, want);
            }
        }
    }
    #[test]
    fn groups_keep_their_numbers() {
        let (mut g, mut r, mut seen) = (Groups::default(), Rng::new(1), Vec::new());
        for _ in 0..50_000 {
            let k = (r.below(20_000) as u64) << 40;
            let (n, new) = g.of(k).unwrap();
            if new {
                seen.push(k);
            }
            assert_eq!(seen[n as usize], k);
        }
        assert!(seen.len() > 15_000);
    }
}
