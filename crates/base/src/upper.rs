// SPDX-License-Identifier: MIT
//! Where the large pieces of memory lie: at the upper end, apart from everything else. Only the reckoning. The console gives
//! out its memory by it (`app/src/heap.rs`), and the desk tells by it when that memory would have run out.
//!
//! Left to the C library, small pieces that stay settle in the holes the large ones leave behind: the first look at a card
//! with 20,000 long names then reached over 40 MB to hold 28.

/// Larger than this is refused if less than as much again would be left after it, and less than `SPARE`. Pictures and tables
/// can do without, but a small piece that is refused ends the program, and the music with it.
pub const LARGE: usize = 32 << 10;
pub const SPARE: usize = 512 << 10;
/// From this size on a piece lies at the upper end.
pub const HUGE: usize = 128 << 10;
pub const PAGE: usize = 4 << 10;

/// The large pieces, from the highest down. Each lies in the highest gap that holds it.
pub struct Upper {
    /// Where one begins, and its length
    at: [(usize, usize); 64],
    n: usize,
    end: usize,
}
impl Upper {
    /// `end`: the upper end of all memory
    pub const fn new(end: usize) -> Upper {
        Upper { at: [(0, 0); 64], n: 0, end: end / PAGE * PAGE }
    }
    /// The lower end of all
    pub fn bottom(&self) -> usize {
        self.at[..self.n].last().map_or(self.end, |p| p.0)
    }
    /// A place for one, 0 if there is no room; `None` if it holds as many as it can. `floor`: the upper end of everything else
    pub fn take(&mut self, size: usize, floor: usize) -> Option<usize> {
        if self.n == self.at.len() {
            return None;
        }
        let size = size.next_multiple_of(PAGE);
        let (mut i, mut above) = (0, self.end);
        while i < self.n && above - (self.at[i].0 + self.at[i].1) < size {
            above = self.at[i].0;
            i += 1;
        }
        let start = above.saturating_sub(size);
        if i == self.n && start < floor + size.min(SPARE) {
            return Some(0);
        }
        self.at.copy_within(i..self.n, i + 1);
        self.at[i] = (start, size);
        self.n += 1;
        Some(start)
    }
    fn find(&self, start: usize) -> Option<usize> {
        self.at[..self.n].binary_search_by(|p| start.cmp(&p.0)).ok()
    }
    /// False if it is not one of these
    pub fn give(&mut self, start: usize) -> bool {
        let Some(i) = self.find(start) else { return false };
        self.at.copy_within(i + 1..self.n, i);
        self.n -= 1;
        true
    }
    /// Another size for one of them, and a place as high as there is: in a gap further up that holds all of it, or it slides
    /// into the gaps around it, without a second place beside the first. So nothing stays behind that is as large as itself.
    /// Says where it lies from now on. Until its contents are there and `moved` has been called, the old place stays taken too.
    /// `None`: there is no room, which cannot happen to one that becomes smaller.
    pub fn resize(&mut self, start: usize, size: usize, floor: usize) -> Option<usize> {
        let (i, size) = (self.find(start)?, size.checked_next_multiple_of(PAGE)?);
        let above = |i: usize| if i == 0 { self.end } else { self.at[i - 1].0 };
        let up = (0..i).any(|k| above(k) - (self.at[k].0 + self.at[k].1) >= size);
        if up && self.n < self.at.len() {
            return self.take(size, floor);
        }
        let (from, len) = self.at[i];
        let low = if i + 1 < self.n { self.at[i + 1].0 + self.at[i + 1].1 } else { floor + size.min(SPARE) };
        let to = above(i).checked_sub(size).filter(|&to| to >= low || size <= len)?;
        self.at[i] = (to.min(from), (to + size).max(from + len) - to.min(from));
        Some(to)
    }
    /// The contents lie in their new place.
    pub fn moved(&mut self, from: usize, to: usize, size: usize) {
        if from != to && self.find(from).is_some() && self.find(to).is_some() {
            self.give(from);
        } else if let Some(i) = self.find(from.min(to)) {
            self.at[i] = (to, size.next_multiple_of(PAGE));
        }
    }
    /// Number of the pieces, their bytes, and how far down they reach
    pub fn all(&self) -> [usize; 3] {
        [self.n, self.at[..self.n].iter().map(|p| p.1).sum(), self.end - self.bottom()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: usize = 64 << 20;
    fn heap() -> Upper {
        Upper::new(END)
    }
    #[test]
    fn the_highest_gap_that_holds_it() {
        let mut u = heap();
        let [a, b, c] = [300_000, 200_000, 400_000].map(|n| u.take(n, 0).unwrap());
        assert!(END > a && a > b && b > c && u.bottom() == c);
        assert!(u.give(a) && !u.give(a) && !u.give(a + 8));
        assert_eq!(u.take(400_000, 0), Some(c - 401_408));
        assert_eq!(u.take(300_000, 0), Some(a));
        // a piece that becomes smaller goes up into a gap that holds it, or as far up as it can where it is
        assert!(u.give(c - 401_408) && u.give(a));
        assert_eq!(u.resize(c, 200_000, 0), Some(END - 200_704));
        assert_eq!(u.all()[0], 3);
        u.moved(c, END - 200_704, 200_000);
        assert_eq!(u.all(), [2, 401_408, END - b]);
        assert_eq!(u.resize(b, HUGE, 0), Some(END - 200_704 - HUGE));
        assert_eq!(u.bottom(), b);
        u.moved(b, END - 200_704 - HUGE, HUGE);
        assert_eq!(u.all(), [2, 200_704 + HUGE, 200_704 + HUGE]);
    }
    #[test]
    fn the_others_keep_their_room() {
        let mut u = heap();
        // no size is larger than this
        assert_eq!(u.take(isize::MAX as usize, 0), Some(0));
        assert_eq!(u.take(END, 0), Some(0));
        let floor = 40 << 20;
        let p = u.take((24 << 20) - SPARE, floor).unwrap();
        assert_eq!((p, u.take(SPARE / 2 + PAGE, floor)), (floor + SPARE, Some(0)));
        // half of what is left may go
        let q = u.take(SPARE / 2, floor).unwrap();
        assert_eq!((q, u.take(HUGE + PAGE, floor)), (floor + SPARE / 2, Some(0)));
        u.give(q);
        u.give(p);
        assert_eq!(u.bottom(), END);
        assert!((0..64).all(|_| u.take(HUGE, floor) > Some(0)));
        assert_eq!(u.take(HUGE, floor), None);
    }
    #[test]
    fn a_table_that_grows_leaves_no_holes() {
        let mut u = heap();
        let above = u.take(HUGE, 0).unwrap();
        let mut size = HUGE;
        let mut p = u.take(size, 0).unwrap();
        // twenty times as large in the end, and never two of it
        while size < 20 * HUGE {
            let to = u.resize(p, size + PAGE, 0).unwrap();
            size += PAGE;
            u.moved(p, to, size);
            p = to;
            assert_eq!((p + size, u.bottom()), (above, p));
        }
        // no room below: another piece, or everybody else
        let below = u.take(HUGE, 0).unwrap();
        assert_eq!((u.resize(p, size + PAGE, 0), u.resize(below, 2 * HUGE, below - HUGE)), (None, None));
        // the one above it goes: up it slides, and what is behind it is free
        u.give(above);
        assert_eq!(u.resize(p, size + PAGE, 0), Some(END - size - PAGE));
        assert_eq!(u.all(), [2, END - p + HUGE, END - below]);
        u.moved(p, END - size - PAGE, size + PAGE);
        assert_eq!(u.all(), [2, size + PAGE + HUGE, END - below]);
    }
    /// Thousands of pieces that come and go never overlap, and the last one leaves nothing behind.
    #[test]
    fn never_two_in_one_place() {
        let (mut u, mut held, mut seed) = (heap(), Vec::<(usize, usize)>::new(), 7u32);
        let mut changed = 0;
        for _ in 0..20_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = (seed >> 8) as usize;
            if r % 7 == 6 && !held.is_empty() {
                let i = r / 7 % held.len();
                let (from, old) = held[i];
                let size = if r % 2 == 0 { old + r % (1 << 20) } else { old / 2 + 1 };
                let to = u.resize(from, size, 0);
                assert!(to.is_some() || size > old);
                if let Some(to) = to {
                    // nobody gets what it still lies in, nor what it moves into
                    let other = u.take(HUGE, 0).unwrap_or(0);
                    let apart = |at: usize, len: usize| other + HUGE <= at || other >= at + len;
                    assert!(other == 0 || apart(from, old) && apart(to, size));
                    u.give(other);
                    u.moved(from, to, size);
                    held[i] = (to, size);
                    changed += 1;
                }
            } else if r % 5 < 3 {
                let size = HUGE + r % (3 << 20);
                held.extend(u.take(size, 0).filter(|&p| p > 0).map(|p| (p, size)));
            } else if !held.is_empty() {
                let i = r / 5 % held.len();
                assert!(u.give(held.swap_remove(i).0));
            }
            let mut all = held.clone();
            all.sort_unstable();
            assert!(all.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0));
            assert!(all.last().is_none_or(|p| p.0 + p.1 <= END) && all.len() == u.n);
            assert_eq!(u.bottom(), all.first().map_or(END, |p| p.0));
        }
        assert!(changed > 100, "{changed}");
        held.iter().for_each(|p| assert!(u.give(p.0)));
        assert_eq!(u.bottom(), END);
    }
}
