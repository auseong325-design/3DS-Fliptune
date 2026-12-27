// SPDX-License-Identifier: MIT
//! The player with a made-up engine, a made-up console and an owner who touches everything, hundreds of thousands of times.
//! What must hold whatever happens is written in `World::fact`, `does` and `check`.
use ft_base::Rng;
use ft_play::{Act, Ask, Fact, Id, Names, Notice, Origin, Player, Queue, Repeat, Sleep, Tags};
use std::collections::VecDeque;

/// Songs have themselves for a mark.
struct Same;
impl Names for Same {
    fn mark(&self, id: Id) -> u64 {
        id as u64
    }
    fn id(&self, mark: u64) -> Option<Id> {
        Some(mark as Id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Track {
    tag: u32,
    /// 0: cannot be opened
    ms: u32,
    /// It does not end there, it breaks off
    broken: bool,
}
fn track(tag: u32, id: Id) -> Track {
    let (ms, broken) = match id % 13 {
        5 => (0, true),
        // a whole shelf of broken songs
        _ if id > 40 => (0, true),
        9 => (1_500, true),
        10 => (9_000, true),
        n => (n * 3_000 + 40, false),
    };
    Track { tag, ms, broken }
}
#[derive(Clone, Copy, Debug)]
enum Event {
    Began(u32),
    Finished(u32),
    Failed(u32),
}
/// Does what `ft-engine` promises: the follower stays in force until it is changed, a song that cannot be opened is reported at
/// once, one that breaks off when the ear gets there, and `Play` drops events that nobody has taken yet.
#[derive(Default)]
struct Engine {
    now: Option<Track>,
    ms: u32,
    told: bool,
    run: bool,
    after: Option<Track>,
    /// Milliseconds until it is silent. Stands still while it is paused.
    fade: Option<u32>,
    events: VecDeque<Event>,
}
impl Engine {
    fn play(&mut self, t: Track, ms: u32, run: bool) {
        self.events.clear();
        self.run = run;
        self.begin(t, ms);
    }
    fn begin(&mut self, t: Track, ms: u32) {
        self.told = t.ms == 0;
        if self.told {
            self.events.push_back(Event::Failed(t.tag));
        }
        (self.now, self.ms) = (Some(t), ms);
    }
    fn follow(&mut self, t: Option<Track>) {
        if self.after != t {
            self.after = t;
            self.open_follower();
        }
    }
    fn open_follower(&mut self) {
        if let Some(t) = self.after.filter(|t| t.ms == 0 && self.now.is_some()) {
            self.events.push_back(Event::Failed(t.tag));
        }
    }
    fn sound(&mut self, mut ms: u32) {
        self.fade = self.fade.map(|left| if self.run { left.saturating_sub(ms) } else { left });
        while let Some(t) = self.now.filter(|_| self.run) {
            if !self.told {
                self.told = true;
                self.events.push_back(Event::Began(t.tag));
            }
            let step = ms.min(t.ms.saturating_sub(self.ms));
            self.ms += step;
            ms -= step;
            if self.ms < t.ms {
                return;
            }
            if t.broken && t.ms > 0 {
                self.events.push_back(Event::Failed(t.tag));
            }
            match self.after.filter(|t| t.ms > 0) {
                Some(next) => self.begin(next, 0),
                None => {
                    self.events.push_back(Event::Finished(t.tag));
                    self.now = None;
                }
            }
        }
    }
}

struct World {
    p: Player,
    e: Engine,
    tags: Tags,
    now: u64,
    lid: bool,
    keys: bool,
    contact: Option<u64>,
    away: bool,
    asleep: bool,
    may_sleep: bool,
    lights: bool,
    /// The timer waits for the end of a song, as far as the notices tell
    last_song: bool,
    /// Or it ends at this time. Sleep moves it.
    ends: Option<u64>,
    /// Orders to save, and reasons for them
    saves: u64,
    reasons: u64,
}
impl World {
    fn new(seed: u32) -> World {
        World {
            p: Player::new(Queue::new(seed)),
            e: Engine::default(),
            tags: Tags::default(),
            now: 0,
            lid: false,
            keys: false,
            contact: None,
            away: false,
            asleep: false,
            may_sleep: true,
            lights: true,
            last_song: false,
            ends: None,
            saves: 0,
            reasons: 0,
        }
    }
    fn plug(&self) -> bool {
        self.contact.is_some_and(|t| self.now >= t + 1_000)
    }
    fn ask(&mut self, a: Ask) {
        let (on, place) = (self.p.playing(), self.p.place());
        let shut = self.lid || self.away || self.asleep;
        let key = self.keys && on && matches!(a, Ask::Next | Ask::Prev);
        let edit = matches!(a, Ask::Remove(_) | Ask::Relist(_) | Ask::Push(_) | Ask::Append(_));
        // these may put the same song into the place of the present one
        self.reasons +=
            matches!(a, Ask::Remove(_) | Ask::Relist(_) | Ask::Next | Ask::Prev | Ask::Go(_) | Ask::Start { .. })
                as u64;
        // a place that was looked for is kept soon
        self.reasons += matches!(a, Ask::Seek(_) | Ask::SeekBy(_)) as u64;
        let mut out = Vec::new();
        self.p.ask(self.now, a, &mut out);
        assert!(!shut || on || !self.p.playing(), "started while the console is shut");
        assert!(!shut || key || edit || self.p.place() == place, "moved while the console is shut");
        self.does(out, on, place.map(|p| p.0));
    }
    fn fact(&mut self, f: Fact) {
        let (on, place, next) = (self.p.playing(), self.p.place(), self.p.queue.next());
        let mut out = Vec::new();
        self.p.fact(self.now, f.clone(), &mut out);
        assert!(on || !self.p.playing() || f == Fact::Back, "started by itself");
        self.reasons += matches!(f, Fact::Began(_) | Fact::Lid(true) | Fact::Away | Fact::Asleep) as u64;
        if let Fact::Began(id) = f {
            // what was announced is what comes, and it is not disturbed
            if on && next == Some(id) && next != place.map(|p| p.0) && !self.last_song {
                assert_eq!(self.p.queue.now(), next);
                assert!(!out.iter().any(|a| matches!(a, Act::Play { .. } | Act::Seek(_) | Act::Pause)));
            }
        }
        self.does(out, on, place.map(|p| p.0));
    }
    /// Passes the orders on to the engine and the console. No order may be for what is so already.
    fn does(&mut self, out: Vec<Act>, on: bool, song: Option<Id>) {
        let changed = song != self.p.queue.now();
        assert!(!changed || out.contains(&Act::Save), "another song and nothing saved");
        self.reasons += (changed || on && !self.p.playing()) as u64;
        let e = &mut self.e;
        for a in out {
            match a {
                Act::Play { id, from_ms, run } => {
                    self.reasons += 1;
                    e.play(track(self.tags.play(id), id), from_ms, run);
                }
                Act::Follow(id) => e.follow(id.map(|id| track(self.tags.follow(id), id))),
                Act::Pause | Act::Cut => assert!(core::mem::replace(&mut e.run, false)),
                Act::Resume => assert!(!core::mem::replace(&mut e.run, true)),
                Act::Seek(ms) => e.ms = ms,
                Act::Stop => (e.now, e.run) = (None, false),
                Act::Ab(piece) => assert!(piece.is_none_or(|(a, b)| a + 250 <= b)),
                Act::Fade(v, ms) => {
                    let fade = (v == 0.0).then_some(ms);
                    assert!(e.fade != fade || !e.run);
                    e.fade = fade;
                }
                Act::MaySleep(may) => assert_ne!(core::mem::replace(&mut self.may_sleep, may), may),
                Act::Lights(on) => assert_ne!(core::mem::replace(&mut self.lights, on), on),
                Act::Save => self.saves += 1,
                Act::Tell(Notice::SleepSet(m)) => {
                    self.last_song = m == 0;
                    self.ends = (m > 0).then_some(self.now + m as u64 * 60_000);
                }
                Act::Tell(Notice::SleepOff) => self.ends = None,
                Act::Tell(_) => {}
            }
        }
        self.check();
    }
    fn check(&self) {
        let (p, e) = (&self.p, &self.e);
        assert!(!e.run || !self.lid || self.plug(), "sound out of a closed console");
        assert!(!e.run || !self.away && !self.asleep);
        assert_eq!(self.may_sleep, !(p.playing() && self.plug()));
        assert_eq!(self.lights, !self.lid);
        if p.playing() {
            let left = p.sleep_left(self.now).filter(|&ms| ms <= 20_000 && !p.after_song());
            assert_eq!(e.fade, left, "silent when the timer ends, not sooner and not later");
        }
        if !p.after_song() {
            let left = self.ends.map(|t| t.saturating_sub(self.now)).filter(|&ms| ms > 0);
            assert_eq!(p.sleep_left(self.now).map(u64::from), left);
        }
        assert_ne!(p.due(self.now), Some(0), "would be asked again and again");
        assert!(!p.after_song() || p.ab().1.is_none(), "waits for an end that never comes");
        assert!(self.saves <= self.reasons + self.now / 30_000 + 1);
        // when all is told, the engine does what the player says
        if e.events.is_empty() {
            assert_eq!(e.run && e.now.is_some(), p.playing(), "{:?} {:?}", e.now, p.place());
            if let Some(t) = e.now {
                assert_eq!(self.tags.song(t.tag), p.queue.now());
                let after = e.after.and_then(|t| self.tags.song(t.tag));
                assert!(after == p.queue.next() || after.is_none(), "{after:?} {:?}", p.queue.next());
            }
        }
    }
    fn events(&mut self) {
        while let Some(event) = self.e.events.pop_front() {
            let (Event::Began(tag) | Event::Finished(tag) | Event::Failed(tag)) = event;
            let Some(id) = self.tags.song(tag) else { continue };
            if let Event::Began(_) = event {
                self.tags.began(tag);
            }
            self.fact(match event {
                Event::Began(_) => Fact::Began(id),
                Event::Finished(_) => Fact::Finished(id),
                Event::Failed(_) => Fact::Failed(id),
            });
        }
        if let Some(t) = self.e.now {
            self.fact(Fact::At { ms: self.e.ms, len_ms: t.ms });
        }
    }
    fn wait(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            let due = self.p.due(self.now).map_or(end, |d| self.now + d as u64).clamp(self.now + 1, end);
            self.e.sound((due - self.now) as u32);
            self.ends = self.ends.map(|t| if self.asleep { t + due - self.now } else { t });
            self.now = due;
            self.fact(Fact::Tick);
        }
    }
    fn anything(&mut self, r: &mut Rng) {
        let n = r.below(100);
        let row = r.below(self.p.queue.len() as u32 + 2) as usize;
        match r.below(60) {
            0..=2 => {
                let first = [n, 41, 0][r.below(3) as usize];
                let songs: Vec<Id> = (first..first + 1 + r.below(12)).collect();
                let from = [Origin::Songs, Origin::Tape][r.below(2) as usize];
                self.ask(Ask::Start { at: n as usize % 14, songs, from });
            }
            3 => self.ask(Ask::Go(row)),
            4 | 5 => self.ask(Ask::Toggle),
            6 => self.ask(Ask::Pause),
            7 | 8 => self.ask(Ask::Resume),
            9..=11 => self.ask(Ask::Next),
            12..=14 => self.ask(Ask::Prev),
            15 => self.ask(Ask::Seek(n * 400)),
            16 => self.ask(Ask::SeekBy(n as i32 * 400 - 20_000)),
            17 | 18 => self.ask(Ask::Push(n)),
            19 => self.ask(Ask::Unpush(n)),
            20 => self.ask(Ask::Append(vec![n, n + 1])),
            21 => self.ask(Ask::Remove(row)),
            22 if n < 50 => self.ask(Ask::Shift(row, n as usize % 20)),
            22 => {
                let now = self.p.queue.now().unwrap_or(0);
                self.ask(Ask::Relist((now.saturating_sub(r.below(4))..now + r.below(4)).collect()));
            }
            23 if n < 30 => self.ask(Ask::Clear),
            24 => self.ask(Ask::Shuffle(n < 50)),
            25 => self.ask(Ask::Repeat([Repeat::Off, Repeat::All, Repeat::One][n as usize % 3])),
            26 | 51 | 52 => self.ask(Ask::Ab),
            27 => self.ask(Ask::Sleep([None, Some(Sleep::Minutes(1)), Some(Sleep::EndOfSong)][n as usize % 3])),
            28 => self.ask(Ask::Ready),
            29 => {
                self.keys = n < 50;
                self.p.set_lid_keys(self.keys);
            }
            // more often open than shut
            30..=33 if self.lid || n < 30 => {
                self.lid = !self.lid;
                self.fact(Fact::Lid(self.lid));
            }
            34..=39 => {
                self.contact = if n < 50 { self.contact.or(Some(self.now)) } else { None };
                self.fact(Fact::Plug(n < 50));
            }
            40 | 41 if self.away || n < 30 => {
                self.away = !self.away;
                self.fact(if self.away { Fact::Away } else { Fact::Back });
            }
            42 | 43 if self.asleep || n < 20 => {
                self.asleep = !self.asleep;
                self.fact(if self.asleep { Fact::Asleep } else { Fact::Awake });
                self.contact = self.contact.map(|t| if self.asleep || self.plug() { t } else { self.now });
            }
            53 if n < 20 => {
                let new = |id: Id| (id % 20 != n).then_some(id ^ 1);
                let (on, place, mut out) = (self.p.playing(), self.p.place(), Vec::new());
                self.p.renumber(self.now, &new, &mut out);
                self.tags.renumber(&new);
                assert!(on || !self.p.playing());
                self.does(out, on, place.and_then(|p| new(p.0)));
            }
            44 => {
                let q = Player::restore(&self.p.save(&Same), &Same).unwrap();
                assert_eq!((q.place(), q.playing()), (self.p.place(), false));
                assert!((0..=q.queue.len()).all(|i| q.queue.row(i) == self.p.queue.row(i)));
            }
            45..=50 => self.wait(n as u64 * 200),
            _ => self.wait(n as u64),
        }
        if r.below(4) > 0 {
            self.events();
        }
    }
}

fn live(seed: u32, worlds: u32) {
    let mut r = Rng::new(seed);
    for _ in 0..worlds {
        let mut w = World::new(r.next());
        for _ in 0..500 {
            w.anything(&mut r);
        }
    }
}
#[test]
fn whatever_happens_the_rules_hold() {
    live(20_261_224, 4_000);
}
#[test]
#[ignore]
fn long_whatever_happens_the_rules_hold() {
    (1..200).for_each(|seed| live(seed, 2_000));
}
