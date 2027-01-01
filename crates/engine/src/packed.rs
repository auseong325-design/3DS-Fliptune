// SPDX-License-Identifier: MIT
//! The compressed ring: from Feeder to Cook, one writer and one reader, no locks.
//!
//! Records of any length, each in one piece, so that the file is read straight into the ring and decoded straight out of it.
//! A song is `Start`, `Run`, packets, `End`; after a jump inside of a song comes another `Run`.
//!
//! The writer may take back the last song as long as the reader has not entered it (the follower was changed). `door` holds
//! the place where that song begins. The reader, which knows that it stands behind the end of a song, marks the door as
//! TAKEN before it looks at what follows; the writer marks it as BUSY before it takes something back. Both by
//! compare-exchange, so only one of them gets it. A door somewhere else means that the song here has another one behind it
//! and will not be taken back.
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU32, Ordering::*};
use ft_base::{Error, Res};

const TAKEN: u32 = 1 << 31;
const BUSY: u32 = u32::MAX;
const NOWHERE: u32 = u32::MAX - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// The first record of a song; what there is to know about it is in `Shared::starts`
    Start,
    /// Decoded positions from `at` to `until` come next, and the decoder has to forget what came before
    Run,
    /// The song ends at `until` on the packet clock. Add `at` (signed frames) when reporting a file position.
    Shift,
    Packet,
    End,
    /// Nothing more up to the end of the memory, go on at its beginning
    Wrap,
}
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Rec {
    pub at: u64,
    pub until: u64,
    pub turn: u32,
    pub len: u32,
    pub frames: u32,
    /// Sound in it, in 1/16 ms
    pub dur: u32,
    pub kind: Kind,
    pub warm_up: bool,
}
const HEAD: usize = size_of::<Rec>();
/// Always left free behind a packet, for the short records that may follow it
const SPARE: usize = 4 * HEAD;

struct Ring {
    mem: Box<[UnsafeCell<u64>]>,
    head: AtomicU32,
    tail: AtomicU32,
    door: AtomicU32,
    /// Sound that went in and came out, 1/16 ms
    put: AtomicU32,
    taken: AtomicU32,
}
// The bytes between tail and head belong to the reader, all others to the writer; `head`, `tail` and `door` hand them over.
unsafe impl Send for Ring {}
unsafe impl Sync for Ring {}
impl Ring {
    fn cap(&self) -> usize {
        self.mem.len() * 8
    }
    fn at(&self, o: usize) -> *mut u8 {
        debug_assert!(o < self.cap() && o % 8 == 0);
        UnsafeCell::raw_get(self.mem.as_ptr().wrapping_add(o / 8)).cast()
    }
    fn used(&self) -> usize {
        let (h, t) = (self.head.load(Acquire) as usize, self.tail.load(Acquire) as usize);
        if h >= t {
            h - t
        } else {
            h + self.cap() - t
        }
    }
    fn ms(&self) -> u32 {
        let d = self.put.load(Relaxed).wrapping_sub(self.taken.load(Relaxed)) as i32;
        d.max(0) as u32 / 16
    }
}
pub struct Tx {
    r: Arc<Ring>,
    at: usize,
    /// Where the next record goes, found by `room`
    spot: usize,
    /// The last song: its turn, where it begins, and how much sound had gone in before it
    song: Option<(u32, usize, u32)>,
}
pub struct Rx {
    r: Arc<Ring>,
    at: usize,
    /// Behind the end of a song: what follows may still be taken back
    edge: bool,
}
/// How full it is, for everybody else
pub struct Gauge(Arc<Ring>);

pub fn ring(bytes: usize) -> Res<(Tx, Rx, Gauge)> {
    let n = bytes.clamp(4096, 1 << 30) / 8;
    let mut mem = Vec::new();
    mem.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    mem.resize_with(n, || UnsafeCell::new(0));
    let zero = || AtomicU32::new(0);
    let r = Arc::new(Ring {
        mem: mem.into(),
        head: zero(),
        tail: zero(),
        door: AtomicU32::new(NOWHERE),
        put: zero(),
        taken: zero(),
    });
    Ok((Tx { r: r.clone(), at: 0, spot: 0, song: None }, Rx { r: r.clone(), at: 0, edge: true }, Gauge(r)))
}
fn size(len: usize) -> usize {
    HEAD + len.next_multiple_of(8)
}
impl Tx {
    /// A packet that fits even when the empty ring straddles its end.
    pub fn longest(&self) -> usize {
        // A free area can split into two spans. Reserve four short records
        // (including a possible Wrap), the packet header and room after it.
        // For N returned here, 2*(size(N)+SPARE)+HEAD < cap-SPARE.
        // Thus find() cannot reject both spans with just the preamble queued.
        (self.r.cap() / 2 & !7).saturating_sub(2 * SPARE)
    }
    /// Is at least a quarter free?
    pub fn airy(&self) -> bool {
        self.r.used() <= self.r.cap() / 4 * 3
    }
    /// Sound in the ring, in ms
    pub fn ms(&self) -> u32 {
        self.r.ms()
    }
    fn find(&mut self, need: usize) -> bool {
        let (h, t, cap) = (self.at, self.r.tail.load(Acquire) as usize, self.r.cap());
        // always strictly more than needed: the head never reaches the tail, and a `Wrap` always finds its place
        self.spot = match h >= t {
            true if cap - h > need + HEAD => h,
            true if t > need => 0,
            false if t - h > need => h,
            _ => return false,
        };
        true
    }
    /// Room for a packet of at most `len` bytes, to be followed by `put`
    pub fn room(&mut self, len: usize) -> Option<&mut [u8]> {
        self.find(size(len) + SPARE).then(|| {
            // free by `find`, and the reader comes here only after `put`
            unsafe { core::slice::from_raw_parts_mut(self.r.at(self.spot).add(HEAD), len) }
        })
    }
    /// The packet whose `rec.len` bytes were written to `room`
    pub fn put(&mut self, rec: Rec) {
        // `find` left room for both records; `Rec` is plain data and the places are aligned to 8
        unsafe { self.r.at(self.spot).cast::<Rec>().write(rec) };
        if self.spot != self.at {
            unsafe { self.r.at(self.at).cast::<Rec>().write(Rec { kind: Kind::Wrap, ..rec }) };
        }
        self.at = self.spot + size(rec.len as usize);
        self.r.put.store(self.r.put.load(Relaxed).wrapping_add(rec.dur), Relaxed);
        self.r.head.store(self.at as u32, Release);
    }
    /// A record without data. False: no room at the moment.
    pub fn note(&mut self, kind: Kind, turn: u32, at: u64, until: u64) -> bool {
        let ok = self.find(HEAD);
        if ok {
            self.put(Rec { at, until, turn, len: 0, frames: 0, dur: 0, kind, warm_up: false });
        }
        ok
    }
    /// Begins a song: `Start` and its first `Run`, both or nothing.
    pub fn start(&mut self, turn: u32, at: u64, until: u64) -> bool {
        if !self.find(3 * HEAD) {
            return false;
        }
        self.song = Some((turn, self.at, self.r.put.load(Relaxed)));
        // Before the head moves. After `take_back` it stands here already, and the reader may be taking it at this moment.
        if self.r.door.load(Relaxed) & !TAKEN != self.at as u32 {
            self.r.door.store(self.at as u32, Release);
        }
        self.note(Kind::Start, turn, at, until) && self.note(Kind::Run, turn, at, until)
    }
    /// Takes back this song. False: it is not the last one, or the reader is in it already.
    pub fn take_back(&mut self, turn: u32) -> bool {
        let Some((_, at, put)) = self.song.take_if(|s| s.0 == turn) else { return false };
        if self.r.door.compare_exchange(at as u32, BUSY, AcqRel, Relaxed).is_err() {
            return false;
        }
        self.at = at;
        self.r.put.store(put, Relaxed);
        self.r.head.store(at as u32, Release);
        self.r.door.store(at as u32, Release);
        true
    }
}
impl Rx {
    /// The next record, if there is one.
    pub fn peek(&mut self) -> Option<Rec> {
        loop {
            if self.at == self.r.head.load(Acquire) as usize {
                return None;
            }
            if self.edge {
                let door = self.r.door.load(Acquire);
                let here = self.at as u32;
                if door == BUSY
                    || door == here && self.r.door.compare_exchange(here, here | TAKEN, AcqRel, Relaxed).is_err()
                {
                    return None;
                }
                self.edge = false;
                continue; // the head may have been put back before the door was ours
            }
            // between tail and head, so a whole record is here and stays until `next`
            let rec = unsafe { self.r.at(self.at).cast::<Rec>().read() };
            if rec.kind != Kind::Wrap {
                return Some(rec);
            }
            self.at = 0;
            self.r.tail.store(0, Release);
        }
    }
    /// The bytes of the record that `peek` has just shown
    pub fn data(&self, rec: &Rec) -> &[u8] {
        unsafe { core::slice::from_raw_parts(self.r.at(self.at).add(HEAD), rec.len as usize) }
    }
    /// Done with it
    pub fn next(&mut self, rec: &Rec) {
        self.at += size(rec.len as usize);
        self.edge = rec.kind == Kind::End;
        self.r.taken.store(self.r.taken.load(Relaxed).wrapping_add(rec.dur), Relaxed);
        self.r.tail.store(self.at as u32, Release);
    }
    pub fn airy(&self) -> bool {
        self.r.used() <= self.r.cap() / 4 * 3
    }
}
impl Gauge {
    /// Sound in the ring, in ms
    pub fn ms(&self) -> u32 {
        self.0.ms()
    }
}

#[test]
fn large_packets_fit_either_side_of_the_wrap_after_start() {
    // Stereo 24-bit TTA at 192 kHz can exceed a quarter of the old system's
    // 3 MiB ring, even when more than enough contiguous space is available.
    let old = ring(3 << 20).unwrap().0.longest();
    assert!(old >= 192000 * 256 / 245 * 6 + (64 << 10));
    for cap in [4096usize, 4104, 12000] {
        for at in (0..=cap - HEAD).step_by(8) {
            let (mut tx, mut rx, _) = ring(cap).unwrap();
            // Both cursors at the same valid boundary represent an empty ring.
            tx.at = at;
            rx.at = at;
            tx.r.head.store(at as u32, Relaxed);
            tx.r.tail.store(at as u32, Relaxed);
            let n = tx.longest();
            assert!(2 * (size(n) + SPARE) + HEAD < cap - SPARE);
            assert!(tx.start(1, 0, 100));
            tx.room(n).unwrap().fill(0x5a);
            tx.put(Rec {
                at: 0,
                until: 0,
                turn: 1,
                len: n as u32,
                frames: 100,
                dur: 8,
                kind: Kind::Packet,
                warm_up: false,
            });
            assert!(tx.note(Kind::End, 1, 100, 0));
            for expected in [Kind::Start, Kind::Run, Kind::Packet, Kind::End] {
                let rec = rx.peek().unwrap();
                assert_eq!(rec.kind, expected);
                if expected == Kind::Packet {
                    assert_eq!(rx.data(&rec).len(), n);
                    assert!(rx.data(&rec).iter().all(|&b| b == 0x5a));
                }
                rx.next(&rec);
            }
            assert!(rx.peek().is_none());
            assert!(tx.room(n).is_some());
        }
    }
}
