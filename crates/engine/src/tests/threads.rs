// SPDX-License-Identifier: MIT
//! The four parts in four real threads, faster than any console. Nobody knows here what comes first, so this checks what has
//! to be true in any order: nothing old comes back, frames follow each other, songs join, and nobody sleeps while there is
//! work. `cargo miri test` runs it as well and looks at the memory between the threads.
use super::*;
use ft_base::Rng;
use std::collections::{hash_map::RandomState, BTreeSet};
use std::hash::BuildHasher;
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MIRI: bool = cfg!(miri);
/// Miri works slowly, and its clock counts work.
const SLOWER: u64 = if MIRI { 2000 } else { 1 };
/// A millisecond of the parts lasts so many microseconds here.
const MS: u64 = 20 * SLOWER;

#[derive(Default)]
struct Bell(Mutex<bool>, Condvar);
impl Bell {
    fn ring(&self) {
        *self.0.lock().unwrap() = true;
        self.1.notify_all();
    }
    /// True: it rang.
    fn wait(&self, ms: u32) -> bool {
        let t = Duration::from_micros(ms as u64 * MS);
        let (mut rang, _) = self.1.wait_timeout_while(self.0.lock().unwrap(), t, |rang| !*rang).unwrap();
        core::mem::take(&mut *rang)
    }
}
#[derive(Default)]
struct House {
    feeder: Bell,
    cook: Bell,
    voice: Bell,
    main: Bell,
    over: AtomicBool,
    /// Work was found that nobody had rung for
    lost: AtomicU32,
}
impl Wake for House {
    fn feeder(&self) {
        self.feeder.ring();
    }
    fn cook(&self) {
        self.cook.ring();
    }
    fn main(&self) {
        self.main.ring();
    }
    fn voice(&self) {
        self.voice.ring();
    }
}
impl House {
    fn work(&self, bell: &Bell, mut step: impl FnMut() -> Step) {
        let mut overslept = false;
        while !self.over.load(Relaxed) {
            match step() {
                Step::Did if core::mem::take(&mut overslept) && !bell.wait(50_000) => {
                    self.lost.fetch_add(1, Relaxed);
                }
                Step::Did => {}
                Step::Wait(ms) => overslept = !bell.wait(ms) && ms >= 5000,
            }
        }
    }
    /// Returns what was heard: number of the song, first and last position. A new entry wherever something breaks off.
    fn listen(&self, mut v: Voice, mut r: Rng) -> Vec<(u32, u64, u64)> {
        let mut all: Vec<(u32, u64, u64)> = vec![];
        let (mut x, mut y) = (vec![[0; 2]; 1024], vec![[0.0; 2]; 1024]);
        let (mut slow, mut slept) = (false, false);
        while !self.over.load(Relaxed) {
            let n = 1 + r.below(1024) as usize;
            let busy = v.fill(&mut x[..n]);
            y[..n].fill([0.0; 2]);
            v.raw(&mut y[..n]);
            for f in y[..n].iter().filter(|f| **f != [0.0; 2]) {
                let (id, at) = code(*f);
                match all.last_mut() {
                    Some(l) if l.0 == id && l.2 + 1 == at => l.2 = at,
                    _ => all.push((id, at, at)),
                }
            }
            if busy && slept && !self.voice.wait(50_000) {
                self.lost.fetch_add(1, Relaxed);
            }
            slept = !busy && !self.voice.wait(5000);
            if r.below(200) == 0 {
                slow = !slow;
            }
            if slow {
                thread::sleep(Duration::from_micros(n as u64 * MS / 48));
            }
        }
        all
    }
}
fn tape(id: u32) -> Tape {
    let mut r = Rng::new(id);
    let frames =
        if MIRI { 1 + r.below(700) } else { [1, 300, 3_000, 20_000, 60_000][r.below(5) as usize] + r.below(5_000) };
    Tape {
        frames: frames as u64,
        start: r.below(600),
        packet: 100 + r.below(1_500),
        warm: r.below(3) as u64,
        no_open: (id % 16 == 1).then_some(Error::Missing),
        tear: (id % 16 == 2).then_some((3, Error::Bad("made up"))),
        ..Default::default()
    }
}
/// What there is of it: first and last position
fn ends(id: u32) -> (u64, u64) {
    let t = tape(id);
    let start = t.start as u64;
    let end = start + t.frames;
    (start, t.tear.map_or(end, |t| end.min(t.0 * tape(id).packet as u64)).max(start) - 1)
}
/// The songs whose beginning or end may be cut off, because somebody went to another place in them
#[derive(Default)]
struct Wishes {
    played: BTreeSet<u32>,
    moved: BTreeSet<u32>,
}
fn check(heard: &[(u32, u64, u64)], w: &Wishes) -> usize {
    let mut joints = 0;
    for &(id, from, to) in heard {
        let (first, last) = ends(id);
        assert!(first <= from && to <= last, "{id}: {from} to {to} of {first} to {last}");
    }
    for p in heard.windows(2) {
        let [(a, _, to), (b, from, _)] = [p[0], p[1]];
        assert!(a <= b, "{b} after {a}");
        if a == b {
            assert!(w.moved.contains(&a), "{a} goes on at {from} after {to}");
            continue;
        }
        if !w.moved.contains(&b) {
            assert_eq!(from, ends(b).0, "{b} has no beginning");
        }
        // nothing in between that may have begun without a sound
        let clean = |ids: &BTreeSet<u32>| ids.range(a + 1..=b).next().is_none();
        if !w.moved.contains(&a) && clean(&w.moved) && clean(&w.played) {
            assert_eq!(to, ends(a).1, "{a} has no end before {b}");
            joints += 1;
        }
    }
    joints
}
fn all_at_once(seed: u32, wishes: u32) -> usize {
    let house = Arc::new(House::default());
    let card = Arc::new(Card::default());
    let mut r = Rng::new(seed);
    // a repeated piece fills any ring
    let ready_ms = if MIRI { 100 } else { 100 + r.below(1500) };
    let c = Config { packed: 5_000 << r.below(6), ready_ms, start_ms: r.below(100), out: OUT };
    let e = engine(&c, Box::new(Files(card.clone())), Box::new(Machines(card.clone())), house.clone()).unwrap();
    let Engine { control: mut c, mut feeder, mut cook, voice } = e;
    cook.healing = 0;
    let mut w = Wishes::default();
    let heard = thread::scope(|s| {
        s.spawn(|| house.work(&house.feeder, || feeder.step()));
        s.spawn(|| house.work(&house.cook, || cook.step()));
        let ear = s.spawn(|| house.listen(voice, Rng::new(seed + 1)));
        let mut ids = 0;
        let mut song = |r: &mut Rng, sound: bool| {
            ids += 1;
            let id = ids * 16 + if sound { 0 } else { r.below(16) };
            card.tapes.lock().unwrap().insert(id, tape(id));
            track(id)
        };
        let mut last = 0;
        let now = |c: &mut Control, last: &mut u32| {
            while let Some(e) = c.poll() {
                if let Event::Began { id } = e {
                    assert!(id > *last, "{id} began after {last}");
                    *last = id;
                }
            }
        };
        let mut y = vec![[0.0; 2]; 1024];
        for _ in 0..wishes {
            match r.below(20) {
                0..3 => {
                    let t = song(&mut r, false);
                    w.played.insert(t.id);
                    c.play(t, 0, r.below(5) > 0);
                }
                3..11 => c.follow((r.below(10) > 0).then(|| song(&mut r, false))),
                11..13 => {
                    if r.below(4) == 0 {
                        let a = r.below(500);
                        c.ab((r.below(2) == 0).then_some((a, a + 20 + r.below(100))));
                    } else {
                        c.seek(r.below(1500));
                    }
                    // Not the one that is heard: what was moved may be over already, or the one before not yet.
                    w.moved.extend(c.present());
                }
                13 => c.pause(),
                14 => {
                    c.cut();
                }
                15..18 => c.resume(),
                _ => {
                    let n = c.heard(&mut y);
                    let ids = y[..n].iter().filter(|f| **f != [0.0; 2]).map(|f| code(*f).0);
                    assert!(ids.is_sorted(), "a mixture of old and new");
                }
            }
            let rest = [0, 0, 1, 100, 3_000][r.below(5) as usize];
            if r.below(3) > 0 {
                now(&mut c, &mut last);
            }
            if rest > 0 {
                thread::sleep(Duration::from_micros(rest * SLOWER));
            }
        }
        // and at last everybody is needed once more
        let t = song(&mut r, true);
        let id = t.id;
        w.played.insert(id);
        c.play(t, 0, true);
        let begun = Instant::now();
        while c.poll() != Some(Event::Finished { id }) {
            house.main.wait(5000);
            assert!(begun.elapsed() < Duration::from_secs(20 * SLOWER), "{id} never ends: {:?}", c.now());
        }
        house.over.store(true, Relaxed);
        [&house.feeder, &house.cook, &house.voice].into_iter().for_each(Bell::ring);
        ear.join().unwrap()
    });
    // Somebody may look at the very moment between a deed and its bell. That is rare.
    let lost = house.lost.load(Relaxed);
    assert!(MIRI || lost <= 1, "{lost} times nobody rang");
    check(&heard, &w)
}
#[test]
fn four_threads() {
    // every seed of Miri makes other wishes as well
    let any = || RandomState::new().hash_one(0) as u32;
    let joints: usize = if MIRI { all_at_once(any(), 60) } else { (0..8).map(|seed| all_at_once(seed, 600)).sum() };
    println!("{joints} joints");
    assert!(MIRI || joints > 20, "{joints}");
}
#[test]
fn a_door_that_two_want_at_once() {
    // The writer takes back every other song if the reader is not in it yet. What the reader has entered comes whole.
    use crate::packed::{ring, Kind, Rec};
    let last = if MIRI { 400 } else { 300_000 };
    let (mut tx, mut rx, _) = ring(4096).unwrap();
    thread::scope(|s| {
        let reader = s.spawn(move || {
            let (mut entered, mut packets) = (vec![], 0);
            loop {
                let Some(rec) = rx.peek() else {
                    thread::yield_now();
                    continue;
                };
                assert!(rx.data(&rec).iter().all(|b| *b == rec.turn as u8));
                match rec.kind {
                    Kind::Start => entered.push(rec.turn),
                    Kind::Packet => packets += 1,
                    Kind::End => assert_eq!(rec.at, core::mem::take(&mut packets), "packets of {}", rec.turn),
                    _ => {}
                }
                assert_eq!(entered.last(), Some(&rec.turn));
                rx.next(&rec);
                if rec.kind == Kind::End && rec.turn == last {
                    return entered;
                }
            }
        });
        let mut r = Rng::new(1);
        let mut kept = vec![];
        for turn in 1..=last {
            while !tx.start(turn, 0, 0) {
                thread::yield_now();
            }
            let packets = r.below(4);
            for _ in 0..packets {
                let len = r.below(300);
                let room = loop {
                    if let Some(room) = tx.room(len as usize) {
                        break room;
                    }
                    thread::yield_now();
                };
                room.fill(turn as u8);
                tx.put(Rec { at: 0, until: 0, turn, len, frames: 0, dur: 0, kind: Kind::Packet, warm_up: false });
            }
            let whole = r.below(2) == 0;
            if !whole && turn < last && tx.take_back(turn) {
                continue;
            }
            while !tx.note(Kind::End, turn, packets as u64, 0) {
                thread::yield_now();
            }
            if turn == last || r.below(2) == 0 || !tx.take_back(turn) {
                kept.push(turn);
            }
        }
        assert!(reader.join().unwrap() == kept);
    });
}
#[test]
#[ignore = "minutes"]
fn long_four_threads() {
    let joints: usize = (100..200).map(|seed| all_at_once(seed, 10_000)).sum();
    println!("{joints} joints");
}
