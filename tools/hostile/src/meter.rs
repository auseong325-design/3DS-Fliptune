// SPDX-License-Identifier: GPL-3.0-only
//! What a step costs: memory taken through Rust, reads of the card, time on this PC.
use ft_base::{Res, Source};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Instant;

pub struct Counting;
thread_local! {
    static NOW: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}
// Every request goes to the system unchanged, only numbers are kept.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = System.alloc(l);
        if !p.is_null() {
            let _ = NOW.try_with(|n| {
                n.set(n.get() + l.size() as isize);
                MOST.with(|m| m.set(m.get().max(n.get())));
                LARGEST.with(|m| m.set(m.get().max(l.size())));
            });
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = NOW.try_with(|n| n.set(n.get() - l.size() as isize));
        System.dealloc(p, l)
    }
}

/// The worst of many steps
#[derive(Clone, Copy, Debug, Default)]
pub struct Worst {
    pub steps: u64,
    pub us: u64,
    pub reads: u64,
    pub bytes: u64,
    /// More than there was before the step, and the largest piece
    pub most: usize,
    pub largest: usize,
}
impl Worst {
    pub fn max(&mut self, o: &Worst) {
        self.steps = self.steps.max(o.steps);
        self.us = self.us.max(o.us);
        self.reads = self.reads.max(o.reads);
        self.bytes = self.bytes.max(o.bytes);
        self.most = self.most.max(o.most);
        self.largest = self.largest.max(o.largest);
    }
}
#[derive(Default)]
pub struct Reads {
    calls: AtomicU64,
    bytes: AtomicU64,
}
pub struct File {
    pub data: Arc<Vec<u8>>,
    pub reads: Arc<Reads>,
}
impl Source for File {
    fn len(&self) -> u64 {
        self.data.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        self.reads.calls.fetch_add(1, Relaxed);
        let n = (&self.data[..]).read_at(at, buf)?;
        self.reads.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}
impl Reads {
    pub fn step<T>(&self, w: &mut Worst, f: impl FnOnce() -> T) -> T {
        let (calls, bytes, now) = (self.calls.load(Relaxed), self.bytes.load(Relaxed), NOW.get());
        MOST.set(now);
        LARGEST.set(0);
        let t = Instant::now();
        let r = f();
        w.max(&Worst {
            steps: w.steps + 1,
            us: t.elapsed().as_micros() as u64,
            reads: self.calls.load(Relaxed) - calls,
            bytes: self.bytes.load(Relaxed) - bytes,
            most: (MOST.get() - now).max(0) as usize,
            largest: LARGEST.get(),
        });
        r
    }
}
