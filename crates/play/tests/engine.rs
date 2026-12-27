// SPDX-License-Identifier: MIT
//! The player with the real engine, a made-up card and made-up time: what is heard is what the queue says, and the music never
//! gets stuck. Orders are passed on and events are told as the shell does it, once in a frame of the screen.
use ft_base::{Error, Res, Rng, Step};
use ft_dsp::Rate;
use ft_engine::{engine, Config, Decoder, Decoders, Engine, Event, Opener, State, Track, Wake};
use ft_media::{Codec, Demux, Packet, Stream};
use ft_play::{Act, Ask, Fact, Id, Origin, Player, Queue, Repeat, Sleep, Tags};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;

const RATE: u32 = 8_000;
const PACKET: u64 = 256;
/// One frame of the screen
const FRAME_MS: u64 = 16;

/// Length in milliseconds, and whether it breaks off there. 0: cannot be opened.
fn song(id: Id) -> (u32, bool) {
    match id % 13 {
        5 => (0, true),
        _ if id > 40 => (0, true),
        9 => (1_500, true),
        10 => (9_000, true),
        n => (n * 1_500 + 40, false),
    }
}
struct Card;
impl Opener for Card {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        let (ms, torn) = song(t.path.parse().unwrap());
        if ms == 0 {
            return Err(Error::Missing);
        }
        let end = (ms * (RATE / 1_000)) as u64;
        let stream = Stream {
            codec: Codec::Mp3,
            rate: RATE,
            channels: 2,
            bits: 0,
            extra: vec![],
            start: 0,
            frames: Some(if torn { end * 2 } else { end }),
            guess: end,
            packet_frames: PACKET as u32,
            packet_bytes: 100,
            pcm: None,
            whole: None,
        };
        Ok(Box::new(Reel { stream, at: 0, end, torn }))
    }
}
struct Reel {
    stream: Stream,
    at: u64,
    end: u64,
    torn: bool,
}
impl Demux for Reel {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, _out: &mut [u8]) -> Res<Option<Packet>> {
        if self.at >= self.end {
            return if self.torn { Err(Error::Bad("torn")) } else { Ok(None) };
        }
        let at = self.at;
        self.at += PACKET;
        Ok(Some(Packet { len: 100, at, frames: PACKET as u32, warm_up: false }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.at = to / PACKET * PACKET;
        Ok(self.at)
    }
}
struct Tone;
impl Decoders for Tone {
    fn make(&mut self, _: &Stream) -> Res<Box<dyn Decoder>> {
        Ok(Box::new(Tone))
    }
}
impl Decoder for Tone {
    fn decode(&mut self, _: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        out[..PACKET as usize].fill([1 << 28; 2]);
        Ok(PACKET as usize)
    }
    fn rate(&self) -> u32 {
        RATE
    }
    fn flush(&mut self) {}
}
#[derive(Default)]
struct Bells([AtomicBool; 2]);
impl Wake for Bells {
    fn feeder(&self) {
        self.0[0].store(true, SeqCst);
    }
    fn cook(&self) {
        self.0[1].store(true, SeqCst);
    }
    fn main(&self) {}
}

struct World {
    p: Player,
    tags: Tags,
    e: Engine,
    bells: Arc<Bells>,
    due: [u64; 2],
    now: u64,
    /// When the engine was last ordered to do something else, or told of another song
    stirred: u64,
    began: u32,
}
impl World {
    fn new(seed: u32) -> World {
        let c = Config { packed: 40_000, ready_ms: 500, start_ms: 100, out: Rate::hz(RATE) };
        let bells = Arc::new(Bells::default());
        World {
            p: Player::new(Queue::new(seed)),
            tags: Tags::default(),
            e: engine(&c, Box::new(Card), Box::new(Tone), bells.clone()).unwrap(),
            bells,
            due: [0; 2],
            now: 0,
            stirred: 0,
            began: 0,
        }
    }
    fn ask(&mut self, a: Ask) {
        let mut out = Vec::new();
        self.p.ask(self.now, a, &mut out);
        self.does(out);
    }
    fn fact(&mut self, f: Fact) {
        let mut out = Vec::new();
        self.p.fact(self.now, f, &mut out);
        self.does(out);
    }
    fn does(&mut self, out: Vec<Act>) {
        let track = |tag, id: Id| Track { id: tag, path: id.to_string().into(), part: None, gain: 1.0, measure: false };
        let c = &mut self.e.control;
        for a in out {
            match a {
                Act::Play { id, from_ms, run } => c.play(track(self.tags.play(id), id), from_ms, run),
                Act::Follow(id) => {
                    c.follow(id.map(|id| track(self.tags.follow(id), id)));
                    continue;
                }
                Act::Pause => c.pause(),
                Act::Cut => c.cut(),
                Act::Resume => c.resume(),
                Act::Seek(ms) => c.seek(ms),
                Act::Stop => c.stop(),
                Act::Ab(piece) => c.ab(piece),
                Act::Fade(v, ms) => c.fade(v, ms),
                _ => continue,
            }
            self.stirred = self.now;
        }
    }
    /// The threads of the engine, until they have nothing to do
    fn work(&mut self) {
        loop {
            let mut did = false;
            for i in 0..2 {
                if self.bells.0[i].swap(false, SeqCst) || self.due[i] <= self.now {
                    did = true;
                    let step = if i == 0 { self.e.feeder.step() } else { self.e.cook.step() };
                    self.due[i] = if let Step::Wait(ms) = step { self.now + ms.max(1) as u64 } else { 0 };
                }
            }
            if !did {
                return;
            }
        }
    }
    fn frame(&mut self) {
        self.work();
        self.e.voice.fill(&mut [[0; 2]; (RATE as u64 * FRAME_MS / 1_000) as usize]);
        self.now += FRAME_MS;
        while let Some(event) = self.e.control.poll() {
            let (tag, fact): (u32, fn(Id) -> Fact) = match event {
                Event::Began { id } => (id, Fact::Began),
                Event::Finished { id } => (id, Fact::Finished),
                Event::Failed { id, .. } => (id, Fact::Failed),
                // the shortest songs are over before the next one could be named
                Event::Length { .. } | Event::Loud { .. } | Event::Dry { .. } => continue,
            };
            self.stirred = self.now;
            let Some(id) = self.tags.song(tag) else { continue };
            if let Event::Began { .. } = event {
                self.tags.began(tag);
                self.began += 1;
            }
            self.fact(fact(id));
        }
        let n = self.e.control.now();
        if n.state != State::Empty {
            self.fact(Fact::At { ms: n.ms, len_ms: n.len_ms });
        } else if self.p.due(self.now) == Some(0) {
            self.fact(Fact::Tick);
        }
        self.check();
    }
    fn check(&self) {
        let n = self.e.control.now();
        let quiet = self.now - self.stirred;
        if self.p.playing() {
            assert!(quiet < 500 || n.state == State::Playing, "stuck: {n:?} {:?} since {quiet} ms", self.p.place());
        } else {
            assert!(matches!(n.state, State::Paused | State::Empty), "{n:?}");
        }
        if n.state != State::Empty {
            let (id, ms) = self.p.place().unwrap();
            assert_eq!(self.tags.song(n.id), Some(id));
            // right after a jump the player does not believe everything
            assert!(quiet < 1_500 || ms == n.ms, "{ms} {n:?}");
            if let (Some(a), Some(b)) = self.p.ab() {
                assert!(quiet < 500 || (a..=b).contains(&ms), "{ms} is not in {a}..{b}");
            }
        }
    }
    fn anything(&mut self, r: &mut Rng) {
        let n = r.below(100);
        let row = r.below(self.p.queue.len() as u32 + 2) as usize;
        if r.below(10) == 0 {
            self.fact(Fact::Plug(n < 60));
        }
        self.ask(match r.below(21) {
            0 | 1 => {
                let first = [n, 41, 0][r.below(3) as usize];
                let songs = (first..first + 1 + r.below(12)).collect();
                Ask::Start { songs, at: n as usize % 14, from: [Origin::Songs, Origin::Tape][r.below(2) as usize] }
            }
            2 => Ask::Go(row),
            3 => Ask::Toggle,
            4..=6 => Ask::Resume,
            7 => Ask::Next,
            8 => Ask::Prev,
            9 => Ask::Seek(n * 200),
            // to the end, where the next one is on its way already
            10 | 11 => Ask::SeekBy(20_000),
            12 => Ask::Push(n),
            13 => Ask::Unpush(n),
            14 => Ask::Append(vec![n, n + 1]),
            15 => Ask::Remove(row),
            16 => Ask::Shuffle(n < 50),
            17 => Ask::Repeat([Repeat::Off, Repeat::All, Repeat::One][n as usize % 3]),
            18 => Ask::Ab,
            19 => {
                let now = self.p.queue.now().unwrap_or(0);
                Ask::Relist((now.saturating_sub(r.below(4))..now + r.below(4)).collect())
            }
            _ => Ask::Sleep([None, Some(Sleep::Minutes(1)), Some(Sleep::EndOfSong)][n as usize % 3]),
        });
        for _ in 0..[0, 1, r.below(20), r.below(200)][r.below(4) as usize] {
            self.frame();
        }
    }
}

fn live(seed: u32, worlds: u32) {
    let mut r = Rng::new(seed);
    let mut began = 0;
    for _ in 0..worlds {
        let mut w = World::new(r.next());
        for _ in 0..300 {
            w.anything(&mut r);
        }
        began += w.began;
    }
    assert!(began > worlds * 50, "{began}");
}
#[test]
fn what_is_heard_is_what_the_queue_says() {
    live(20_261_225, 40);
}
#[test]
#[ignore]
fn long_what_is_heard_is_what_the_queue_says() {
    (1..30).for_each(|seed| live(seed, 100));
}
