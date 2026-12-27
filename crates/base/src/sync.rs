// SPDX-License-Identifier: MIT
//! Handing things from one thread to another without ever waiting. On the console a thread that waits for a lock held by a
//! less important thread of the same core never gets it, so nothing here can wait: a queue is full or empty, a lock is free or not.
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

struct Ring<T> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// both only ever grow; the difference is how many are inside
    put: AtomicUsize,
    taken: AtomicUsize,
}
unsafe impl<T: Send> Sync for Ring<T> {}
unsafe impl<T: Send> Send for Ring<T> {}
impl<T> Ring<T> {
    fn slot(&self, i: usize) -> *mut T {
        self.slots[i & (self.slots.len() - 1)].get().cast()
    }
}
impl<T> Drop for Ring<T> {
    fn drop(&mut self) {
        for i in 0..self.put.load(Acquire).wrapping_sub(self.taken.load(Acquire)) {
            unsafe { self.slot(self.taken.load(Relaxed).wrapping_add(i)).drop_in_place() }
        }
    }
}
/// The end that puts in. One thread at a time.
pub struct Tx<T>(Arc<Ring<T>>);
/// The end that takes out. One thread at a time.
pub struct Rx<T>(Arc<Ring<T>>);

/// A queue for at least `room` things.
pub fn fifo<T>(room: usize) -> (Tx<T>, Rx<T>) {
    let n = room.max(1).next_power_of_two();
    let slots: Vec<_> = (0..n).map(|_| UnsafeCell::new(MaybeUninit::uninit())).collect();
    let r = Arc::new(Ring { slots: slots.into(), put: AtomicUsize::new(0), taken: AtomicUsize::new(0) });
    (Tx(r.clone()), Rx(r))
}
impl<T> Tx<T> {
    /// Gives the thing back when the queue is full.
    pub fn put(&mut self, v: T) -> Result<(), T> {
        let i = self.0.put.load(Relaxed);
        if i.wrapping_sub(self.0.taken.load(Acquire)) >= self.0.slots.len() {
            return Err(v);
        }
        unsafe { self.0.slot(i).write(v) };
        self.0.put.store(i.wrapping_add(1), Release);
        Ok(())
    }
    pub fn is_full(&self) -> bool {
        self.0.put.load(Relaxed).wrapping_sub(self.0.taken.load(Acquire)) >= self.0.slots.len()
    }
}
impl<T> Rx<T> {
    pub fn take(&mut self) -> Option<T> {
        let i = self.0.taken.load(Relaxed);
        if i == self.0.put.load(Acquire) {
            return None;
        }
        let v = unsafe { self.0.slot(i).read() };
        self.0.taken.store(i.wrapping_add(1), Release);
        Some(v)
    }
    pub fn is_empty(&self) -> bool {
        self.0.taken.load(Relaxed) == self.0.put.load(Acquire)
    }
}

/// A value two threads share. `get` gives it or says no at once; whoever is told no comes back later.
/// Hold it only to copy or swap something, never while the card is read or written.
#[derive(Default)]
pub struct Try<T> {
    busy: AtomicBool,
    v: UnsafeCell<T>,
}
unsafe impl<T: Send> Sync for Try<T> {}
unsafe impl<T: Send> Send for Try<T> {}
pub struct Held<'a, T>(&'a Try<T>);
impl<T> Try<T> {
    pub const fn new(v: T) -> Self {
        Try { busy: AtomicBool::new(false), v: UnsafeCell::new(v) }
    }
    pub fn get(&self) -> Option<Held<'_, T>> {
        self.busy.compare_exchange(false, true, Acquire, Relaxed).ok().map(|_| Held(self))
    }
}
impl<T> Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.0.v.get() }
    }
}
impl<T> DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.0.v.get() }
    }
}
impl<T> Drop for Held<'_, T> {
    fn drop(&mut self) {
        self.0.busy.store(false, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_order_and_nothing_lost() {
        let (mut tx, mut rx) = fifo::<Box<u32>>(5);
        let t = std::thread::spawn(move || {
            for i in 0..200_000u32 {
                let mut v = Box::new(i);
                while let Err(back) = tx.put(v) {
                    v = back;
                    std::thread::yield_now();
                }
            }
        });
        let mut want = 0;
        while want < 200_000 {
            match rx.take() {
                Some(v) => {
                    assert_eq!(*v, want);
                    want += 1;
                }
                None => std::thread::yield_now(),
            }
        }
        t.join().unwrap();
        assert!(rx.is_empty());
    }
    #[test]
    fn what_is_left_inside_is_freed() {
        let v = Arc::new(());
        let (mut tx, mut rx) = fifo(4);
        for _ in 0..4 {
            tx.put(v.clone()).unwrap();
        }
        assert!(tx.is_full() && tx.put(v.clone()).is_err());
        drop(rx.take());
        drop((tx, rx));
        assert_eq!(Arc::strong_count(&v), 1);
    }
    #[test]
    fn a_lock_says_no() {
        let l = Try::new(1);
        let mut a = l.get().unwrap();
        assert!(l.get().is_none());
        *a = 2;
        drop(a);
        assert_eq!(*l.get().unwrap(), 2);
    }
}
