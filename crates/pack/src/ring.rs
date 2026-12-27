// SPDX-License-Identifier: MIT
//! What was unpacked last. New bytes are often copies of older ones.
use alloc::vec::Vec;
use ft_base::{room, Error, Res};

/// In pages, because a window that grows has neither one free place of its size nor memory for the old and the new one at once.
/// It takes a page only when there is something to keep in it.
pub struct Ring {
    pages: Vec<Vec<u8>>,
    size: usize,
    /// Where the next byte goes
    at: usize,
    /// How many bytes are really there, at most the size
    seen: usize,
    /// Not given to anybody yet
    fresh: usize,
    /// A copy that is not finished: distance and length
    copy: (usize, usize),
}
const BAD: Error = Error::Bad("distance");
/// Bits of a place in a page
const PAGE: u32 = 18;
const IN: usize = (1 << PAGE) - 1;
/// Bytes that the decoder of the song and the screens still need
const OTHERS: usize = 3 << 20;
impl Ring {
    pub fn new(size: usize) -> Self {
        Ring { pages: Vec::new(), size: size.max(1), at: 0, seen: 0, fresh: 0, copy: (0, 0) }
    }
    /// See `Unpack::expect`
    pub fn expect(&mut self, n: u64) -> Res<()> {
        self.reach(usize::try_from(n).unwrap_or(usize::MAX).min(self.size))
    }
    /// Makes sure that so many bytes have a place. Goes before the first one and before all others.
    #[inline(always)]
    pub fn reach(&mut self, n: usize) -> Res<()> {
        if self.has() < self.size && self.has() - self.at <= n {
            return self.grow(self.at.saturating_add(n).saturating_add(1).min(self.size));
        }
        Ok(())
    }
    /// So many bytes have a place.
    #[inline(always)]
    fn has(&self) -> usize {
        (self.pages.len() << PAGE).min(self.size)
    }
    #[inline(never)]
    fn grow(&mut self, to: usize) -> Res<()> {
        let left = to.div_ceil(1 << PAGE) - self.pages.len();
        self.pages.try_reserve(left).map_err(|_| Error::NoMemory)?;
        let large = self.size > OTHERS;
        for _ in 0..left {
            let page = room::zeros((self.size - (self.pages.len() << PAGE)).min(1 << PAGE))?;
            if large {
                Vec::<u8>::new().try_reserve_exact(OTHERS).map_err(|_| Error::NoMemory)?;
            }
            self.pages.push(page);
        }
        Ok(())
    }
    /// Nothing before this may be copied.
    pub fn forget(&mut self) {
        self.seen = 0;
    }
    /// The last one written, 0 at the beginning
    #[inline(always)]
    pub fn last(&self) -> u8 {
        self.back(1)
    }
    #[inline(always)]
    pub fn back(&self, far: usize) -> u8 {
        if far > self.seen {
            return 0;
        }
        let i = self.before(far);
        self.pages[i >> PAGE][i & IN]
    }
    #[inline(always)]
    fn before(&self, far: usize) -> usize {
        if far > self.at {
            self.at + self.size - far
        } else {
            self.at - far
        }
    }
    #[inline(always)]
    pub fn push(&mut self, b: u8) {
        self.pages[self.at >> PAGE][self.at & IN] = b;
        self.on(1);
    }
    /// So many more have been written.
    #[inline(always)]
    fn on(&mut self, n: usize) {
        self.at += n;
        if self.at == self.size {
            self.at = 0;
        }
        self.fresh += n;
        self.seen = (self.seen + n).min(self.size);
    }
    /// Several at once, for which there has to be room
    pub fn write(&mut self, mut b: &[u8]) {
        while !b.is_empty() {
            let page = &mut self.pages[self.at >> PAGE][self.at & IN..];
            let (now, later) = b.split_at(b.len().min(page.len()));
            page[..now.len()].copy_from_slice(now);
            self.on(now.len());
            b = later;
        }
    }
    /// Room for new bytes before old ones that nobody has taken would be lost
    pub fn room(&self) -> usize {
        if self.has() < self.size {
            return (self.has() - self.at).saturating_sub(1);
        }
        self.size - self.fresh
    }
    pub fn fresh(&self) -> usize {
        self.fresh
    }
    /// The copy is made by `go`, as far as there is room.
    #[inline]
    pub fn copy(&mut self, far: usize, len: usize) -> Res<()> {
        if far == 0 || far > self.seen {
            return Err(BAD);
        }
        self.copy = (far, len);
        Ok(())
    }
    pub fn copying(&self) -> bool {
        self.copy.1 > 0
    }
    /// At most `most` bytes of the copy
    pub fn go(&mut self, most: usize) {
        let (far, len) = self.copy;
        let n = len.min(most).min(self.room());
        let mut left = n;
        while left > 0 {
            // as much as lies in one piece on both sides; closer than its own length it repeats itself
            let (from, to) = (self.before(far), self.at);
            let (page, there) = (from >> PAGE, to >> PAGE);
            let end = |i: usize| self.pages[i >> PAGE].len() - (i & IN);
            let k = left.min(end(from)).min(end(to));
            let (from, to) = (from & IN, to & IN);
            if page != there {
                let (low, high) = self.pages.split_at_mut(page.max(there));
                let (a, b) = if page < there { (&low[page], &mut high[0]) } else { (&high[0], &mut low[there]) };
                b[to..to + k].copy_from_slice(&a[from..from + k]);
            } else if far >= k {
                self.pages[page].copy_within(from..from + k, to);
            } else {
                let b = &mut self.pages[page];
                for i in 0..k {
                    b[to + i] = b[from + i];
                }
            }
            left -= k;
            self.on(k);
        }
        self.copy.1 -= n;
    }
    pub fn take(&mut self, out: &mut [u8]) -> usize {
        let n = self.fresh.min(out.len());
        self.show(self.fresh, &mut out[..n]);
        self.fresh -= n;
        n
    }
    /// What begins so far back. There have to be as many bytes as fit in.
    fn show(&self, mut far: usize, mut out: &mut [u8]) {
        while !out.is_empty() {
            let from = self.before(far);
            let page = &self.pages[from >> PAGE][from & IN..];
            let (now, later) = out.split_at_mut(out.len().min(page.len()));
            now.copy_from_slice(&page[..now.len()]);
            far -= now.len();
            out = later;
        }
    }
    /// See `Unpack::kept`
    pub fn kept(&self) -> u64 {
        (self.seen - self.fresh.min(self.seen)) as u64
    }
    /// See `Unpack::again`
    pub fn again(&self, back: u64, out: &mut [u8]) -> usize {
        let back = back.min(self.kept()) as usize;
        let n = back.min(out.len());
        self.show(self.fresh + back, &mut out[..n]);
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use ft_base::Rng;

    /// Against a simple list of everything, with windows of odd sizes that are smaller and larger than a page
    #[test]
    fn as_a_plain_list() {
        let mut rng = Rng::new(5);
        for size in [1, 700, 4096, (1 << PAGE) - 1, (1 << PAGE) + 1, (3 << PAGE) + 77] {
            let (mut r, mut all, mut given) = (Ring::new(size), Vec::<u8>::new(), 0);
            let mut out = vec![0; 70_000];
            while all.len() < 5 * size + 3000 {
                let most = size.min(60_000) as u32;
                r.reach(most as usize).unwrap();
                match rng.below(3) {
                    0 => {
                        let b: Vec<u8> = (0..1 + rng.below(most)).map(|_| rng.next() as u8).collect();
                        r.write(&b);
                        all.extend(b);
                    }
                    1 => {
                        r.push(all.len() as u8);
                        all.push(all.len() as u8);
                    }
                    _ if all.is_empty() => assert_eq!(r.copy(1, 1), Err(BAD)),
                    _ => {
                        let far = 1 + rng.below(all.len().min(size) as u32) as usize;
                        let far = if rng.below(2) == 0 { far } else { 1 + far % 9 }.min(all.len()).min(size);
                        assert_eq!(r.back(far), all[all.len() - far]);
                        let len = 1 + rng.below(most) as usize;
                        r.copy(far, len).unwrap();
                        while r.copying() {
                            r.go(1 + rng.below(most) as usize);
                        }
                        (0..len).for_each(|_| all.push(all[all.len() - far]));
                    }
                }
                assert_eq!((r.last(), r.fresh()), (all.last().copied().unwrap_or(0), all.len() - given));
                let n = r.take(&mut out);
                assert!(out[..n] == all[given..given + n]);
                given += n;
                assert_eq!(given, all.len());
                let back = rng.below(r.kept() as u32 + 1) as usize;
                let n = r.again(back as u64, &mut out);
                assert!(n == back.min(out.len()) && out[..n] == all[given - back..][..n]);
            }
            assert_eq!(r.copy(size + 1, 1), Err(BAD));
        }
    }
    /// A large one costs nothing before it is used.
    #[test]
    fn grows_with_its_contents() {
        let mut r = Ring::new(1 << 40);
        r.reach(4096).unwrap();
        assert_eq!(r.pages.len(), 1);
        r.expect(3 << PAGE).unwrap();
        assert_eq!((r.pages.len(), r.room() >= 3 << PAGE), (4, true));
    }
}
