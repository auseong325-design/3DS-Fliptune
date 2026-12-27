// SPDX-License-Identifier: GPL-3.0-only
//! Counts the memory of the player, apart from that of the desk, and can run out of it like the console.
//! Every block carries the count it belongs to in front of it, so that it is taken off again wherever it is freed.
//! Large pieces are given places like on the console, in a memory of the same size: it runs out when nothing fits any more
//! between the holes, and not when the sum is reached.
use crate::marks;
use ft_base::upper::{Upper, HUGE, LARGE, PAGE, SPARE};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

/// The memory of one console. Lives for ever, because blocks may outlive it.
#[derive(Default)]
pub struct Count {
    /// The places of the large pieces. `None`: memory without an end
    upper: Option<Mutex<Upper>>,
    size: usize,
    /// Bytes in the large pieces, and the least there ever was between them and all others
    above: AtomicUsize,
    least: AtomicUsize,
    now: AtomicUsize,
    most: AtomicUsize,
    /// The most since somebody asked for it last
    high: AtomicUsize,
    blocks: AtomicUsize,
    largest: AtomicUsize,
    asked: AtomicU64,
    refused: AtomicU64,
    /// Bytes there are, 0 for no end
    limit: AtomicUsize,
    /// The request with this number is refused, 0 for none; counted like `asked`
    refuse: AtomicU64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub now: usize,
    pub most: usize,
    pub largest: usize,
    pub asked: u64,
    pub refused: u64,
    /// Between the large pieces and all others there was at least this much, 0 once something was refused.
    pub least: usize,
}
impl Count {
    /// `limit`: not more than this altogether, 0 for no end. `size`: what the console has
    pub fn new(limit: usize, size: usize) -> &'static Count {
        let upper = (size > 0).then(|| Mutex::new(Upper::new(size)));
        let c = Count { limit: limit.into(), upper, size, least: size.into(), ..Default::default() };
        Box::leak(Box::new(c))
    }
    pub fn read(&self) -> Memory {
        Memory {
            now: self.now.load(Relaxed),
            most: self.most.load(Relaxed),
            largest: self.largest.load(Relaxed),
            asked: self.asked.load(Relaxed),
            refused: self.refused.load(Relaxed),
            least: self.least.load(Relaxed),
        }
    }
    /// How high the small pieces reach. The C library had 4 to 20 % more than was asked for, in the emulator. With less memory
    /// than the console has, they begin higher up.
    fn floor(&self) -> usize {
        let limit = self.limit.load(Relaxed);
        let less = if limit > 0 { self.size.saturating_sub(limit) } else { 0 };
        less + self.now.load(Relaxed).saturating_sub(self.above.load(Relaxed)) * 9 / 8
    }
    /// Does something with the large pieces.
    fn upper<T>(&self, work: impl FnOnce(&mut Upper, usize) -> T) -> Option<T> {
        let mut u = self.upper.as_ref()?.lock().unwrap_or_else(|e| e.into_inner());
        let back = work(&mut u, self.floor());
        self.above.store(u.all()[1], Relaxed);
        self.least.fetch_min(u.bottom().saturating_sub(self.floor()), Relaxed);
        Some(back)
    }
    /// The most there was since the last call, and how many pieces there are now
    pub fn since(&self) -> (usize, usize) {
        (self.high.swap(self.now.load(Relaxed), Relaxed), self.blocks.load(Relaxed))
    }
    /// What is left of the bytes there are, or of `all` if there is no end
    pub fn left(&self, all: usize) -> usize {
        let limit = self.limit.load(Relaxed);
        let sum = if limit > 0 { limit } else { all }.saturating_sub(self.now.load(Relaxed));
        self.upper(|u, floor| u.bottom().saturating_sub(floor)).map_or(sum, |gap| gap.min(sum))
    }
    /// From now on only so much more is there. `None`: as much as before
    pub fn squeeze(&self, more: Option<usize>) {
        self.limit.store(more.map_or(0, |n| self.now.load(Relaxed) + n), Relaxed);
    }
    /// Refuses the `n`th request from now on, once.
    pub fn refuse(&self, n: u64) {
        self.refuse.store(self.asked.load(Relaxed) + n, Relaxed);
    }
    fn refuse_it(&self) {
        self.refused.fetch_add(1, Relaxed);
        self.least.store(0, Relaxed);
    }
    /// Memory that is not taken through Rust: the decoders'
    pub fn add(&self, n: usize) {
        let now = self.now.fetch_add(n, Relaxed) + n;
        self.most.fetch_max(now, Relaxed);
        self.high.fetch_max(now, Relaxed);
    }
    pub fn take_off(&self, n: usize) {
        self.now.fetch_sub(n, Relaxed);
    }
}

/// Somebody who asks for a large piece of memory: the way through the code that leads there. The numbers of the requests count like `asked`.
#[derive(Clone, Copy)]
pub struct Place {
    pub first: u64,
    pub last: u64,
}
static PLACES: Mutex<Option<BTreeMap<u64, Place>>> = Mutex::new(None);
static WATCHED: AtomicBool = AtomicBool::new(false);
/// Begins to note them, or ends that and tells them. Needs frame pointers (`-C force-frame-pointers=yes`).
pub fn places(on: bool) -> Vec<Place> {
    WATCHED.store(on, Relaxed);
    let new = on.then(BTreeMap::new);
    let old = std::mem::replace(&mut *PLACES.lock().unwrap_or_else(|e| e.into_inner()), new);
    old.into_iter().flat_map(|m| m.into_values()).collect()
}
#[cfg(target_arch = "x86_64")]
fn note_place(n: u64) {
    let _desk = count_for(None);
    let (mut frame, mut hash): (usize, u64) = (0, 0);
    // the chain of frames on the own stack: each holds where the one before it lies, and the place it was called from
    unsafe {
        std::arch::asm!("mov {}, rbp", out(reg) frame);
        for _ in 0..24 {
            let [up, from] = *(frame as *const [usize; 2]);
            hash = (hash ^ from as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(23);
            if up <= frame || up > frame + (1 << 20) || up % 8 != 0 {
                break;
            }
            frame = up;
        }
    }
    if let Some(m) = &mut *PLACES.lock().unwrap_or_else(|e| e.into_inner()) {
        m.entry(hash).or_insert(Place { first: n, last: n }).last = n;
    }
}
#[cfg(not(target_arch = "x86_64"))]
fn note_place(_: u64) {}

thread_local! { static WHOSE: Cell<Option<&'static Count>> = const { Cell::new(None) }; }
/// From here to the end of the guard memory counts for `c`, or for nobody.
pub fn count_for(c: Option<&'static Count>) -> Guard {
    marks::player(c.is_some());
    Guard(WHOSE.replace(c))
}
/// Inside of `g`: as it was before, for calling back.
pub fn count_as_before(g: &Guard) -> Guard {
    count_for(g.0)
}
pub struct Guard(Option<&'static Count>);
impl Drop for Guard {
    fn drop(&mut self) {
        WHOSE.set(self.0);
        marks::player(self.0.is_some());
    }
}

/// Requests for small pieces that were refused by their number. `desk every memory` means only large ones: if there are some, its
/// runs are not the same.
pub static SMALL: AtomicU64 = AtomicU64::new(0);
pub struct Counting;
/// In front of every block, at the end of a space as large as the alignment asks for: whose it is, and its place among the large
/// pieces, 0 for none
type Mark = (Option<&'static Count>, usize);
fn space(l: Layout) -> usize {
    l.align().max(16)
}
fn outer(l: Layout) -> Option<Layout> {
    Layout::from_size_align(l.size().checked_add(space(l))?, l.align().max(16)).ok()
}
// The marks lie in memory that belongs to the block, in front of what is given out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let whose = WHOSE.try_with(Cell::get).unwrap_or(None);
        let mut place = None;
        if let Some(c) = whose {
            let limit = c.limit.load(Relaxed);
            let n = c.asked.fetch_add(1, Relaxed) + 1;
            let left = if l.size() <= LARGE { 0 } else { l.size().min(SPARE) };
            if left > 0 && WATCHED.load(Relaxed) {
                note_place(n);
            }
            let its_turn = n == c.refuse.load(Relaxed);
            if its_turn && left == 0 {
                SMALL.fetch_add(1, Relaxed);
            }
            if its_turn || limit > 0 && c.now.load(Relaxed) + l.size() + left > limit {
                c.refuse_it();
                return null_mut();
            }
            if l.size() >= HUGE && l.align() <= PAGE {
                place = c.upper(|u, floor| u.take(l.size(), floor)).flatten();
                if place == Some(0) {
                    c.refuse_it();
                    return null_mut();
                }
            }
        }
        let Some(o) = outer(l) else { return null_mut() };
        let p = System.alloc(o);
        if p.is_null() {
            return p;
        }
        let p = p.add(space(l));
        p.cast::<Mark>().sub(1).write((whose, place.unwrap_or(0)));
        if let Some(c) = whose {
            c.add(l.size());
            c.blocks.fetch_add(1, Relaxed);
            c.largest.fetch_max(l.size(), Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let (whose, place) = p.cast::<Mark>().sub(1).read();
        if let Some(c) = whose {
            c.take_off(l.size());
            if place > 0 {
                c.upper(|u, _| u.give(place));
            }
            c.blocks.fetch_sub(1, Relaxed);
        }
        if let Some(o) = outer(l) {
            System.dealloc(p.sub(space(l)), o);
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, l.align());
        let (whose, place) = p.cast::<Mark>().sub(1).read();
        let limit = whose.map_or(0, |c| c.limit.load(Relaxed));
        // A large piece finds its new place with its size, without a second one if there is room around it. Not when it is the turn of this request to be refused, or
        // when the sum is reached: `alloc` sees to that.
        if let Some(c) =
            whose.filter(|c| place > 0 && size >= HUGE && c.asked.load(Relaxed) + 1 != c.refuse.load(Relaxed))
        {
            let fits = limit == 0 || c.now.load(Relaxed) + size - l.size().min(size) <= limit;
            if let Some(to) = c.upper(|u, floor| fits.then(|| u.resize(place, size, floor))).flatten().flatten() {
                c.upper(|u, _| u.moved(place, to, size));
                c.asked.fetch_add(1, Relaxed);
                let _nobody = count_for(None);
                let q = self.alloc(new);
                if q.is_null() {
                    return q;
                }
                q.cast::<Mark>().sub(1).write((whose, to));
                std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
                p.cast::<Mark>().sub(1).write((None, 0));
                self.dealloc(p, l);
                c.add(size);
                c.take_off(l.size());
                c.largest.fetch_max(size, Relaxed);
                return q;
            }
        }
        let q = self.alloc(new);
        if !q.is_null() {
            std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
            self.dealloc(p, l);
        }
        q
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whose_memory_it_is() {
        let c = Count::new(1000, 0);
        let _not_counted = vec![0u8; 5000];
        let g = count_for(Some(c));
        let mut v = vec![0u8; 100];
        let b = {
            let _nobody = count_for(None);
            vec![0u8; 700]
        };
        assert_eq!((c.read().now, c.read().asked), (100, 1));
        c.refuse(1);
        assert!(v.try_reserve_exact(200).is_err() && v.try_reserve_exact(2000).is_err());
        assert_eq!((c.read().refused, c.read().now), (2, 100));
        v.reserve_exact(300);
        // the old block goes only when its contents have moved
        assert_eq!((c.read().now, c.read().most, c.read().largest), (400, 500, 400));
        drop(g);
        drop((v, b));
        assert_eq!(c.read().now, 0);
        #[repr(align(256))]
        struct Wide(#[allow(dead_code)] [u8; 256]);
        let _g = count_for(Some(c));
        let w = std::hint::black_box(Box::new(Wide([1; 256])));
        assert_eq!((&raw const *w as usize % 256, c.read().now), (0, 256));
    }
}
