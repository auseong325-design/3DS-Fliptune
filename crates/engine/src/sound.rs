// SPDX-License-Identifier: MIT
//! The ring of finished sound: from Cook to Voice. Beside it runs a queue of marks that say what begins at which frame.
//! The writer puts a mark before the frames it speaks of; the reader looks at the end of the frames first and at the marks
//! after that. So it never sees sound without knowing whose it is.
//!
//! Places are counted from 0 to twice the size: that tells full from empty and needs no division.
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering::*};
use ft_base::{Error, Res};
use ft_dsp::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The first sound after a jump: everything before it is old. `clean`: the beginning of the song, no fade needed
    Start { clean: bool },
    /// From here on the turn has a part in the sound: to be passed only by claiming it
    Gate,
    /// The first frame of the turn behind a gate
    Begin,
    /// The same song, only to correct the clock
    Here,
    /// All of the turn has been heard
    Over,
}
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: u32,
    pub turn: u32,
    /// Place in the song, in microseconds
    pub us: u64,
    pub what: What,
}
const MARKS: u32 = 64;

struct Ring {
    frames: Box<[UnsafeCell<Frame>]>,
    marks: Box<[UnsafeCell<Mark>]>,
    head: AtomicU32,
    tail: AtomicU32,
    /// These two only grow (and `mark_head` goes back together with `head`)
    mark_head: AtomicU32,
    mark_tail: AtomicU32,
}
// What lies between tail and head belongs to the reader, the rest to the writer. The writer takes something back only
// behind a gate that the reader can no longer pass (see `shared.rs`).
unsafe impl Send for Ring {}
unsafe impl Sync for Ring {}
impl Ring {
    fn cap(&self) -> u32 {
        self.frames.len() as u32
    }
    fn slot(&self, place: u32) -> usize {
        (if place >= self.cap() { place - self.cap() } else { place }) as usize
    }
    fn on(&self, place: u32, n: u32) -> u32 {
        let p = place + n;
        if p >= 2 * self.cap() {
            p - 2 * self.cap()
        } else {
            p
        }
    }
    fn dist(&self, from: u32, to: u32) -> u32 {
        if to >= from {
            to - from
        } else {
            to + 2 * self.cap() - from
        }
    }
    fn fill(&self) -> u32 {
        // from a third thread the two may not fit together for a moment
        self.dist(self.tail.load(Acquire), self.head.load(Acquire)).min(self.cap())
    }
    fn frame(&self, i: usize) -> *mut Frame {
        debug_assert!(i < self.frames.len());
        UnsafeCell::raw_get(self.frames.as_ptr().wrapping_add(i))
    }
    fn mark(&self, i: u32) -> *mut Mark {
        self.marks[(i % MARKS) as usize].get()
    }
}
pub struct Tx {
    r: Arc<Ring>,
    /// How far the last mark lies ahead of the next frame, because marks must stay in order
    ahead: u32,
}
pub struct Rx(Arc<Ring>);
/// How full it is, for everybody else
#[derive(Clone)]
pub struct Gauge(Arc<Ring>);
/// A place in the ring to come back to
#[derive(Clone, Copy)]
pub struct Spot {
    head: u32,
    marks: u32,
    ahead: u32,
}

pub fn ring(frames: usize) -> Res<(Tx, Rx, Gauge)> {
    // the least that Voice can work with: a block, and what it keeps in hand, several times
    let n = frames.clamp(4096, 1 << 24);
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    v.resize_with(n, || UnsafeCell::new([0.0; 2]));
    let none = Mark { at: 0, turn: 0, us: 0, what: What::Here };
    let zero = || AtomicU32::new(0);
    let r = Arc::new(Ring {
        frames: v.into(),
        marks: (0..MARKS).map(|_| UnsafeCell::new(none)).collect(),
        head: zero(),
        tail: zero(),
        mark_head: zero(),
        mark_tail: zero(),
    });
    Ok((Tx { r: r.clone(), ahead: 0 }, Rx(r.clone()), Gauge(r)))
}
impl Tx {
    pub fn cap(&self) -> u32 {
        self.r.cap()
    }
    pub fn fill(&self) -> u32 {
        self.r.fill()
    }
    /// Free room in one piece; empty when the ring is full
    pub fn space(&mut self) -> &mut [Frame] {
        let head = self.r.head.load(Relaxed);
        let i = self.r.slot(head);
        let n = (self.r.cap() - self.fill()).min(self.r.cap() - i as u32) as usize;
        // not between tail and head, so nobody else looks at it
        unsafe { core::slice::from_raw_parts_mut(self.r.frame(i), n) }
    }
    /// So many frames of `space` are written now.
    pub fn put(&mut self, n: usize) {
        debug_assert!(n as u32 <= self.r.cap() - self.fill());
        self.ahead = self.ahead.saturating_sub(n as u32);
        self.r.head.store(self.r.on(self.r.head.load(Relaxed), n as u32), Release);
    }
    pub fn marks_free(&self) -> u32 {
        MARKS - self.r.mark_head.load(Relaxed).wrapping_sub(self.r.mark_tail.load(Acquire))
    }
    /// May a mark stand at the next frame? Not while the last one lies ahead of it.
    pub fn in_order(&self) -> bool {
        self.ahead == 0
    }
    /// Marks the frame that will be written `ahead` frames from now, or the one that was marked last if that comes later.
    /// `marks_free` has been asked.
    pub fn mark(&mut self, what: What, turn: u32, ahead: u32, us: u64) {
        debug_assert!(self.marks_free() > 0);
        // before `Start` nothing counts any more
        let ahead = if matches!(what, What::Start { .. }) { 0 } else { ahead.max(self.ahead) };
        let i = self.r.mark_head.load(Relaxed);
        let at = self.r.on(self.r.head.load(Relaxed), ahead);
        unsafe { self.r.mark(i).write(Mark { at, turn, us, what }) };
        self.ahead = ahead;
        self.r.mark_head.store(i.wrapping_add(1), Release);
    }
    pub fn spot(&self) -> Spot {
        Spot { head: self.r.head.load(Relaxed), marks: self.r.mark_head.load(Relaxed), ahead: self.ahead }
    }
    /// Takes back all that was written since. Only when the reader cannot have come here.
    pub fn back(&mut self, s: Spot) {
        self.r.mark_head.store(s.marks, Release);
        self.r.head.store(s.head, Release);
        self.ahead = s.ahead;
    }
}
impl Rx {
    pub fn cap(&self) -> u32 {
        self.0.cap()
    }
    /// Frames that are there
    pub fn fill(&self) -> u32 {
        self.r().fill()
    }
    fn r(&self) -> &Ring {
        &self.0
    }
    /// The mark number `i` from here, and how many frames away it stands. Not to be called for marks behind a closed gate.
    pub fn mark(&self, i: u32) -> Option<(u32, Mark)> {
        let r = self.r();
        let at = r.mark_tail.load(Relaxed).wrapping_add(i);
        let n = r.mark_head.load(Acquire).wrapping_sub(at);
        if n == 0 || n > MARKS {
            return None;
        }
        let m = unsafe { r.mark(at).read() };
        Some((r.dist(r.tail.load(Relaxed), m.at), m))
    }
    /// Done with the first mark
    pub fn drop_mark(&mut self) {
        let r = self.r();
        r.mark_tail.store(r.mark_tail.load(Relaxed).wrapping_add(1), Release);
    }
    /// Copies the next frames; there are at least so many.
    pub fn take(&mut self, out: &mut [Frame]) {
        let r = self.r();
        let i = r.slot(r.tail.load(Relaxed));
        let a = out.len().min(r.cap() as usize - i);
        let (x, y) = out.split_at_mut(a);
        for (out, i) in [(x, i), (y, 0)] {
            if !out.is_empty() {
                // between tail and head: written, and left alone until the tail moves on
                out.copy_from_slice(unsafe { core::slice::from_raw_parts(r.frame(i), out.len()) });
            }
        }
        self.skip(out.len() as u32);
    }
    pub fn skip(&mut self, n: u32) {
        let r = self.r();
        r.tail.store(r.on(r.tail.load(Relaxed), n), Release);
    }
}
impl Gauge {
    pub fn fill(&self) -> u32 {
        self.0.fill()
    }
}
