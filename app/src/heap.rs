// SPDX-License-Identifier: GPL-3.0-only
//! Memory comes from the C library, which the decoders use as well, so that there is one heap and not two that starve each other.
//! Its lock lends rank to the thread inside (`csrc/sys.c`): nobody waits longer than one call takes.
//!
//! Only the large pieces have a place of their own, at the upper end (`ft_base::upper`).
use crate::sys::{self, c};
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering::*};
use ft_base::upper::{self, Upper, HUGE, PAGE, SPARE};

struct Heap;
#[cfg_attr(not(test), global_allocator)]
#[cfg_attr(test, allow(dead_code))]
static HEAP: Heap = Heap;

/// What malloc promises without being asked
const USUAL: usize = 8;
/// What is larger than this is moved here when it grows. The C library would keep everybody else out while it copies, and 5 MB
/// of names take a twentieth of a second: estimated, with 100 MB/s.
const LARGE: usize = upper::LARGE;
struct Inside(UnsafeCell<Option<Upper>>);
// only `upper` looks inside
unsafe impl Sync for Inside {}
static UPPER: Inside = Inside(UnsafeCell::new(None));

/// Does something with the large pieces while nobody else is at the heap, and tells the C library where they now begin.
unsafe fn upper<T>(work: impl FnOnce(&mut Upper, usize) -> T) -> T {
    c::__malloc_lock(core::ptr::null_mut());
    let u = (*UPPER.0.get()).get_or_insert_with(|| Upper::new(c::fake_heap_end as usize));
    let back = work(u, c::sbrk(0) as usize);
    c::fake_heap_end = u.bottom() as *mut u8;
    c::__malloc_unlock(core::ptr::null_mut());
    back
}
/// Large pieces: their number, their bytes, and how far down they reach. Only in builds with checks.
#[cfg(debug_assertions)]
pub fn large() -> [usize; 3] {
    unsafe { upper(|u, _| u.all()) }
}

static LEAST: AtomicU32 = AtomicU32::new(u32::MAX);
/// The least that was ever left between the large pieces and the others, 0 once something was refused
pub fn least() -> u32 {
    LEAST.load(Relaxed)
}

// malloc, realloc and free of the C library, with the alignment asked for; or a place at the upper end
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        check();
        let large = l.size() >= HUGE && l.align() <= PAGE;
        let place = if large { upper(|u, floor| u.take(l.size(), floor)) } else { None };
        let mut p = match place {
            Some(place) => place as *mut u8,
            None => c::memalign(l.align().max(USUAL), l.size()).cast(),
        };
        if place.is_none() && l.size() > LARGE && !p.is_null() && sys::untouched() < SPARE as u32 {
            // there may still be a hole for all others
            let rest = c::memalign(USUAL, l.size().min(SPARE));
            c::free(if rest.is_null() { core::mem::replace(&mut p, core::ptr::null_mut()).cast() } else { rest });
        }
        if l.size() >= LARGE || p.is_null() {
            LEAST.fetch_min(if p.is_null() { 0 } else { sys::untouched() }, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        check();
        if l.size() < HUGE || !upper(|u, _| u.give(p as usize)) {
            c::free(p.cast())
        }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        check();
        if l.align() <= USUAL && l.size() < HUGE && (size <= LARGE || size <= l.size()) {
            return c::realloc(p.cast(), size).cast();
        }
        if l.size().min(size) >= HUGE {
            if let Some(to) = upper(|u, floor| u.resize(p as usize, size, floor)) {
                LEAST.fetch_min(sys::untouched(), Relaxed);
                if to != p as usize {
                    core::ptr::copy(p, to as *mut u8, l.size().min(size));
                }
                upper(|u, _| u.moved(p as usize, to, size));
                return to as *mut u8;
            }
        }
        let q = self.alloc(Layout::from_size_align_unchecked(size, l.align()));
        if !q.is_null() {
            core::ptr::copy_nonoverlapping(p, q, l.size().min(size));
            self.dealloc(p, l);
        }
        q
    }
}

/// The thread of the sound. It must never ask for memory; builds with checks stop when it does.
#[cfg(debug_assertions)]
static VOICE: AtomicU32 = AtomicU32::new(0);
#[cfg(debug_assertions)]
fn check() {
    if VOICE.load(Relaxed) == crate::sys::mark() {
        VOICE.store(0, Relaxed); // the message itself needs memory
        panic!("the voice asked for memory");
    }
}
#[cfg(debug_assertions)]
pub fn never_here(on: bool) {
    VOICE.store(if on { crate::sys::mark() } else { 0 }, Relaxed)
}
#[cfg(not(debug_assertions))]
fn check() {}
/// From now on this thread has to do without memory, or may ask again.
#[cfg(not(debug_assertions))]
pub fn never_here(_: bool) {}
