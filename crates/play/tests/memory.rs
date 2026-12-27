// SPDX-License-Identifier: MIT
//! What a queue does when there is no memory for a longer one.
use ft_play::{Act, Ask, Notice, Origin, Player, Queue};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Refuses pieces that are larger than this.
struct Tight;
static MOST: AtomicUsize = AtomicUsize::new(usize::MAX);
unsafe impl GlobalAlloc for Tight {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() > MOST.load(Relaxed) {
            return core::ptr::null_mut();
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}
#[global_allocator]
static MEMORY: Tight = Tight;

#[test]
fn a_queue_that_finds_no_memory_says_so_and_stays() {
    let mut p = Player::new(Queue::new(1));
    let mut out = Vec::new();
    p.ask(0, Ask::Start { songs: vec![5, 6, 7], at: 1, from: Origin::Songs }, &mut out);
    assert!(out.iter().any(|a| matches!(a, Act::Play { id: 6, .. })));
    let long: Vec<u32> = (0..20_000).collect();
    let more = long.clone();
    out.clear();
    MOST.store(40_000, Relaxed);
    p.ask(10, Ask::Start { songs: long, at: 0, from: Origin::Songs }, &mut out);
    p.ask(20, Ask::Append(more), &mut out);
    MOST.store(usize::MAX, Relaxed);
    assert_eq!(out.iter().filter(|a| matches!(a, Act::Tell(Notice::NoRoom))).count(), 2, "{out:?}");
    assert!(!out.iter().any(|a| matches!(a, Act::Play { .. } | Act::Seek(_) | Act::Stop)), "{out:?}");
    assert_eq!((p.queue.now(), p.queue.len(), p.playing()), (Some(6), 3, true));
}
