// SPDX-License-Identifier: MIT
//! Songs whose sound says where it comes from: the left side is the position, the right side the number of the song.
//! At the rate of the output nothing changes these numbers on their way, so every frame that is heard can be checked.
use super::*;
use alloc::{collections::BTreeMap, format, vec};
use ft_base::Step;
use ft_dsp::Frame;
use ft_media::{Codec, Packet, Study};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::Mutex;

mod joints;
mod threads;
mod trouble;
mod wishes;

pub const OUT: Rate = Rate::hz(48_000);
/// A fade of 12 ms
pub const FADE: u32 = 576;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    /// Position and number
    Coded,
    /// A sine that goes on from song to song: `shift` frames of it lie before this one
    Sine { shift: u64 },
    /// Always the same value, which goes through every filter: so many 1/64
    Level(i32),
}
/// A song on the made-up card
#[derive(Clone, Debug)]
pub struct Tape {
    pub rate: u32,
    pub start: u32,
    pub frames: u64,
    /// The file does not say how long it is and guesses this
    pub guess: Option<u64>,
    /// Frames in a packet
    pub packet: u32,
    /// Packets before the target that the decoder needs after a jump
    pub warm: u64,
    pub wave: Wave,
    pub no_open: Option<Error>,
    /// Reading fails from this packet on
    pub tear: Option<(u64, Error)>,
    /// These packets cannot be decoded
    pub broken: core::ops::Range<u64>,
    /// After one of them the decoder understands nothing any more.
    pub sticks: bool,
    /// The decoder finds another rate than the file claims
    pub true_rate: u32,
    pub no_decoder: bool,
    /// After a jump the file counts this many frames too many, until 20 packets before its end (see `Demux::seek`)
    pub slip: i64,
    /// So many looks into the file, and it knows better (see `Demux::study`)
    pub looks: u32,
    /// The decoder is behind by a packet, and the file has only rough times
    pub rough: bool,
    /// Only the decoder knows the length, and a jump takes it so many steps.
    pub computed: Option<u32>,
}
impl Default for Tape {
    fn default() -> Self {
        Tape {
            rate: 48_000,
            start: 1105,
            frames: 10_000,
            guess: None,
            packet: 1152,
            warm: 1,
            wave: Wave::Coded,
            no_open: None,
            tear: None,
            broken: 0..0,
            sticks: false,
            true_rate: 0,
            no_decoder: false,
            slip: 0,
            looks: 0,
            rough: false,
            computed: None,
        }
    }
}
#[derive(Default)]
pub struct Card {
    pub tapes: Mutex<BTreeMap<u32, Tape>>,
    pub opened: AtomicU32,
    pub as_usac: AtomicBool,
    pub made: AtomicU32,
    /// So many calls more say that the card is not there
    pub away: AtomicU32,
    /// How often it was put in: files that were opened before cannot be read any more
    pub put_in: AtomicU32,
    /// It is not there
    pub out: AtomicBool,
}
impl Card {
    fn no(&self) -> bool {
        self.out.load(Relaxed) || self.away.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)).is_ok()
    }
}
struct Files(Arc<Card>);
impl Opener for Files {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        self.0.opened.fetch_add(1, Relaxed);
        if self.0.no() {
            return Err(Error::Io(-1));
        }
        let code: u32 = t.path[1..].parse().unwrap();
        let tape = self.0.tapes.lock().unwrap().get(&code).cloned().ok_or(Error::Missing)?;
        if let Some(e) = tape.no_open {
            return Err(e);
        }
        let stream = Stream {
            codec: if self.0.as_usac.load(Relaxed) {
                Codec::Usac
            } else if tape.computed.is_some() {
                Codec::Render
            } else if tape.packet * 2 > LONGEST {
                Codec::Ape
            } else {
                Codec::Mp3
            },
            rate: tape.rate,
            channels: 2,
            bits: 0,
            extra: format!("{code}").into_bytes(),
            start: tape.start,
            frames: (tape.guess.is_none() && tape.computed.is_none()).then_some(tape.frames),
            guess: if tape.computed.is_some() { 0 } else { tape.guess.unwrap_or(tape.frames) },
            packet_frames: tape.packet * 2,
            packet_bytes: 300,
            pcm: None,
            whole: None,
        };
        Ok(Box::new(Reel {
            card: self.0.clone(),
            tape,
            stream,
            code,
            next: 0,
            warm_to: 0,
            put_in: self.0.put_in.load(Relaxed),
        }))
    }
}
struct Reel {
    card: Arc<Card>,
    tape: Tape,
    stream: Stream,
    code: u32,
    next: u64,
    warm_to: u64,
    put_in: u32,
}
impl Demux for Reel {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        assert!(out.len() >= 300);
        if self.card.no() || self.put_in != self.card.put_in.load(Relaxed) {
            return Err(Error::Io(-1));
        }
        if let Some((n, e)) = self.tape.tear {
            if self.next >= n {
                return Err(e);
            }
        }
        // The file pads its last packet, and only a file that says its length may do so.
        let end = if self.tape.computed.is_some() { 1 << 32 } else { self.tape.start as u64 + self.tape.frames };
        let p = self.tape.packet as u64;
        let at = self.next * p;
        if at >= end {
            return Ok(None);
        }
        let frames = if self.tape.guess.is_some() { p.min(end - at) } else { p };
        out[..4].copy_from_slice(&self.code.to_le_bytes());
        out[4..12].copy_from_slice(&at.to_le_bytes());
        out[12..16].copy_from_slice(&(frames as u32).to_le_bytes());
        let warm_up = self.next < self.warm_to;
        self.next += 1;
        // lengths vary, as they do in real files
        let len = 16 + (at * 7 % 280) as usize;
        let at = if self.warm_to > 0 && at + 20 * p < end { at.saturating_add_signed(self.tape.slip) } else { at };
        if self.tape.rough {
            let at = at.saturating_sub(p) + (self.next - 1) / 2 % 3 * 7;
            return Ok(Some(Packet { len, at, frames: 0, warm_up }));
        }
        Ok(Some(Packet { len, at, frames: frames as u32, warm_up }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        if self.card.no() {
            return Err(Error::Io(-1));
        }
        let end = (self.tape.start as u64 + self.tape.frames).div_ceil(self.tape.packet as u64);
        self.warm_to = (to / self.tape.packet as u64).min(end);
        self.next = self.warm_to.saturating_sub(self.tape.warm);
        Ok(self.next * self.tape.packet as u64)
    }
    fn study(&mut self) -> Res<Study> {
        if self.tape.looks == 0 {
            return Ok(Study::default());
        }
        self.tape.looks -= 1;
        let more = self.tape.looks > 0;
        let moved = if more { 0 } else { -core::mem::take(&mut self.tape.slip) };
        Ok(Study { more, moved, length: self.tape.guess.filter(|_| !more).map(|_| self.tape.frames) })
    }
}
struct Machines(Arc<Card>);
impl Decoders for Machines {
    fn make(&mut self, s: &Stream) -> Res<Box<dyn Decoder>> {
        self.0.made.fetch_add(1, Relaxed);
        let code = core::str::from_utf8(&s.extra).unwrap().parse().unwrap();
        let tape = self.0.tapes.lock().unwrap()[&code].clone();
        if tape.no_decoder {
            return Err(Error::Unsupported("codec"));
        }
        let rate = if tape.true_rate > 0 { tape.true_rate } else { tape.rate };
        Ok(Box::new(Machine { tape, rate, next: 0, stuck: false, rest: (0, 0, 0), way: 0 }))
    }
}
struct Machine {
    tape: Tape,
    rate: u32,
    /// Its state is right only for this packet
    next: u64,
    stuck: bool,
    /// What did not fit: song, position, frames
    rest: (u32, u64, usize),
    /// Steps made to the place of a jump
    way: u32,
}
impl Machine {
    fn value(&self, code: u32, at: u64) -> [i32; 2] {
        match self.tape.wave {
            Wave::Coded => [((at + 1) << 8) as i32, (code << 8) as i32],
            Wave::Sine { shift } => {
                let song = at as f64 - self.tape.start as f64;
                let v = ((song + shift as f64) * 1000.0 * core::f64::consts::TAU / self.tape.rate as f64).sin();
                [(v * 0.5 * 2f64.powi(31)) as i32; 2]
            }
            Wave::Level(v) => [v << 25; 2],
        }
    }
}
impl Decoder for Machine {
    fn ready(&mut self, packet: &[u8]) -> Res<bool> {
        let at = u64::from_le_bytes(packet[4..12].try_into().unwrap());
        let Some(steps) = self.tape.computed.filter(|_| at != self.next * self.tape.packet as u64) else {
            return Ok(true);
        };
        self.way += 1;
        if self.way <= steps {
            return Ok(false);
        }
        (self.way, self.next) = (0, at / self.tape.packet as u64);
        Ok(true)
    }
    fn reached(&self) -> u64 {
        self.way as u64 * 48 // a millisecond in each step
    }
    fn frames(&self) -> Option<u64> {
        self.tape.computed.map(|_| self.tape.frames)
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let code = u32::from_le_bytes(packet[..4].try_into().unwrap());
        let at = u64::from_le_bytes(packet[4..12].try_into().unwrap());
        let n = u32::from_le_bytes(packet[12..16].try_into().unwrap()) as usize;
        let number = at / self.tape.packet as u64;
        let right = self.tape.warm == 0 || self.next == number;
        self.next = number + 1;
        if self.stuck || self.tape.broken.contains(&number) {
            self.stuck = self.tape.sticks;
            return Err(Error::Bad("packet"));
        }
        if self.tape.rough {
            let n = self.more(out);
            self.rest = (code, at, self.tape.packet as usize);
            return n;
        }
        let n = if self.tape.computed.is_some() { n.min(self.tape.frames.saturating_sub(at) as usize) } else { n };
        if n > out.len() {
            self.rest = (code, at, n);
            return self.more(out);
        }
        let twice = (self.rate / self.tape.rate) as usize;
        for (i, o) in out[..n * twice].iter_mut().enumerate() {
            // what comes out without the packets before is noise
            *o = if right { self.value(code, at * twice as u64 + i as u64) } else { [-7 << 8; 2] };
        }
        Ok(n * twice)
    }
    fn piece(&self) -> Option<u32> {
        (self.tape.packet * 2 > LONGEST).then_some(4608)
    }
    fn more(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        let (code, at, left) = self.rest;
        let n = left.min(out.len()).min(4608);
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = self.value(code, at + i as u64);
        }
        self.rest = (code, at + n as u64, left - n);
        Ok(n)
    }
    fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        if self.tape.rough {
            self.more(out)
        } else {
            Ok(0)
        }
    }
    fn rate(&self) -> u32 {
        self.rate
    }
    fn flush(&mut self) {
        if self.tape.computed.is_some() {
            return; // its packets name their place
        }
        self.next = 0;
        self.rest = (0, 0, 0);
    }
}
#[derive(Default)]
pub struct Bells {
    pub feeder: AtomicBool,
    pub cook: AtomicBool,
    pub main: AtomicBool,
    pub voice: AtomicBool,
}
impl Wake for Bells {
    fn feeder(&self) {
        self.feeder.store(true, SeqCst);
    }
    fn cook(&self) {
        self.cook.store(true, SeqCst);
    }
    fn main(&self) {
        self.main.store(true, SeqCst);
    }
    fn voice(&self) {
        self.voice.store(true, SeqCst);
    }
}
#[test]
fn usac_seek_retains_predictor_after_follow_prefetch() {
    let tape = |frames| Tape { frames, ..Default::default() };
    for usac in [false, true] {
        let mut d = Desk::new([(1, tape(48_000 * 10)), (2, tape(48_000 * 10))]);
        d.card.as_usac.store(usac, Relaxed);
        d.e.control.play(track(1), 0, true);
        d.e.control.follow(Some(track(2)));
        d.run(500);
        assert_eq!(d.card.opened.load(Relaxed), 2);
        assert_eq!(d.card.made.load(Relaxed), 1);
        d.e.control.seek(3000);
        d.run(500);
        assert!(d.card.opened.load(Relaxed) >= 3);
        let made = if usac { 1 } else { 2 };
        assert_eq!(d.card.made.load(Relaxed), made);
        let (id, at) = code(*d.raw.last().unwrap());
        assert_eq!(id, 1);
        assert!(at >= 3 * 48_000);

        // Even for the same path, a changed stream must not inherit a predictor.
        d.card.tapes.lock().unwrap().get_mut(&1).unwrap().start += 7;
        d.e.control.seek(5500);
        d.run(500);
        assert_eq!(d.card.made.load(Relaxed), made + 1);
        d.e.control.play(track(2), 4000, true);
        d.run(500);
        assert_eq!(d.card.made.load(Relaxed), made + 2);
        assert_eq!(code(*d.raw.last().unwrap()).0, 2);
    }
}

pub fn track(code: u32) -> Track {
    Track { id: code, path: format!("/{code}").into(), part: None, gain: 1.0, measure: false }
}
/// What a coded frame says: number and song position (the start of the decoder not taken off)
pub fn code(f: Frame) -> (u32, u64) {
    let n = |v: f32| (v as f64 * 8_388_608.0) as i64;
    (n(f[1]) as u32, (n(f[0]) - 1) as u64)
}

/// The four parts in made-up time: 5 ms after 5 ms, each part only when it is due or was woken.
pub struct Desk {
    pub e: Engine,
    pub card: Arc<Card>,
    pub bells: Arc<Bells>,
    pub ms: u64,
    feeder_due: u64,
    cook_due: u64,
    /// The card stands still
    pub stuck: bool,
    /// Cook makes no more than so many hundredths of what is heard
    pub slow: Option<u64>,
    /// The output rests
    pub resting: bool,
    /// Everything that was heard: the music as it came, and what went to the output
    pub raw: Vec<Frame>,
    pub out: Vec<[i16; 2]>,
    /// How often Feeder and Cook had to be awake
    pub woken: [u32; 2],
    /// Frames in 5 ms
    tick: usize,
}
impl Desk {
    pub fn with(c: Config, tapes: impl IntoIterator<Item = (u32, Tape)>) -> Self {
        let card = Arc::new(Card { tapes: Mutex::new(tapes.into_iter().collect()), ..Default::default() });
        let bells = Arc::new(Bells::default());
        let mut e = engine(&c, Box::new(Files(card.clone())), Box::new(Machines(card.clone())), bells.clone()).unwrap();
        e.cook.healing = 0;
        let raw = vec![];
        let out = vec![];
        let tick = c.out.frames(5) as usize;
        Desk {
            e,
            card,
            bells,
            ms: 0,
            feeder_due: 0,
            cook_due: 0,
            stuck: false,
            slow: None,
            resting: true,
            raw,
            out,
            woken: [0; 2],
            tick,
        }
    }
    pub fn new(tapes: impl IntoIterator<Item = (u32, Tape)>) -> Self {
        Self::with(Config { packed: 200_000, ready_ms: 1500, start_ms: 200, out: OUT }, tapes)
    }
    pub fn work(&mut self) {
        let mut awake = [0; 2];
        for _ in 0..100_000 {
            let mut did = false;
            if !self.stuck && (self.bells.feeder.swap(false, SeqCst) || self.feeder_due <= self.ms) {
                awake[0] = 1;
                did = true;
                self.feeder_due = match self.e.feeder.step() {
                    Step::Did => 0,
                    Step::Wait(n) => self.ms + n as u64,
                };
            }
            let late = self.slow.is_some_and(|p| self.e.cook.made() as u64 * 100 > self.ms * self.tick as u64 / 5 * p);
            if !late && (self.bells.cook.swap(false, SeqCst) || self.cook_due <= self.ms) {
                awake[1] = 1;
                did = true;
                self.cook_due = match self.e.cook.step() {
                    Step::Did => 0,
                    Step::Wait(n) => self.ms + n as u64,
                };
            }
            if !did {
                self.woken = [self.woken[0] + awake[0], self.woken[1] + awake[1]];
                return;
            }
        }
        panic!("somebody works without an end");
    }
    /// 5 ms
    pub fn tick(&mut self) {
        self.work();
        self.ms += 5;
        self.resting &= !self.bells.voice.swap(false, SeqCst);
        let (mut x, mut y) = (vec![[0i16; 2]; self.tick], vec![[0.0; 2]; self.tick]);
        if !self.resting {
            self.resting = !self.e.voice.fill(&mut x);
            assert!(!self.resting || !self.e.voice.expects(), "nobody will ring");
            self.e.control.heard(&mut y);
        }
        self.out.extend(x);
        self.raw.extend(y);
    }
    pub fn run(&mut self, ms: u32) {
        for _ in 0..ms / 5 {
            self.tick();
        }
    }
    /// Runs until the engine says that it is over; answers `Began` with the next song of the list.
    pub fn play_all(&mut self, songs: &[Track]) -> Vec<Event> {
        self.e.control.play(songs[0].clone(), 0, true);
        if let Some(t) = songs.get(1) {
            self.e.control.follow(Some(t.clone()));
        }
        let mut events = vec![];
        let mut next = 2;
        for _ in 0..100_000 {
            while let Some(e) = self.e.control.poll() {
                if let Event::Began { .. } = e {
                    if events.iter().any(|e| matches!(e, Event::Began { .. })) {
                        self.e.control.follow(songs.get(next).cloned());
                        next += 1;
                    }
                }
                events.push(e.clone());
                if let Event::Finished { .. } = e {
                    self.run(50);
                    return events;
                }
            }
            self.tick();
        }
        panic!("it never ends: {events:?}");
    }
    pub fn heard(&self) -> Vec<Frame> {
        self.raw.iter().copied().filter(|f| *f != [0.0; 2]).collect()
    }
}
pub fn whole(code: u32, t: &Tape) -> impl Iterator<Item = (u32, u64)> {
    let start = t.start as u64;
    (start..start + t.frames).map(move |p| (code, p))
}
/// Every frame of every song, in order, none missing, none twice. Returns the lengths of the silences in between.
pub fn all_of(tapes: &[(u32, Tape)], d: &Desk) -> Vec<usize> {
    all_these(tapes.iter().flat_map(|(c, t)| whole(*c, t)).collect(), d)
}
/// The same with these frames
pub fn all_these(want: Vec<(u32, u64)>, d: &Desk) -> Vec<usize> {
    let got: Vec<_> = d.heard().into_iter().map(code).collect();
    let wrong = want.iter().zip(&got).position(|(a, b)| a != b);
    assert!(wrong.is_none() && want.len() == got.len(), "{wrong:?} {:?}", wrong.map(|i| (want[i], got[i])));
    let first = d.raw.iter().position(|f| *f != [0.0; 2]).unwrap();
    let last = d.raw.iter().rposition(|f| *f != [0.0; 2]).unwrap();
    let mut gaps = vec![];
    let mut n = 0;
    for f in &d.raw[first..=last] {
        if *f == [0.0; 2] {
            n += 1;
        } else if n > 0 {
            gaps.push(n);
            n = 0;
        }
    }
    gaps
}
pub fn began(events: &[Event]) -> Vec<u32> {
    events.iter().filter_map(|e| if let Event::Began { id } = e { Some(*id) } else { None }).collect()
}
